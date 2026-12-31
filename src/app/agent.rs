use super::ai::{
    self, AiConfig, AiModel, ChatMessage as ApiMessage, NativeToolCall, ReasoningReplay,
    StreamChunk,
};
use super::icons;
use super::python::silent_command;
use super::syntax;
use super::theme;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_AGENT_STEPS: usize = 8;
const MAX_TOOL_OUTPUT_CHARS: usize = 8000;
const EST_CONTEXT_TOKENS: usize = 32_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgentMode {
    Chat,
    Plan,
    Agent,
}

impl AgentMode {
    pub fn label(self) -> &'static str {
        match self {
            AgentMode::Chat => "Chat",
            AgentMode::Plan => "Plan",
            AgentMode::Agent => "Agent",
        }
    }

    pub fn next(self) -> Self {
        match self {
            AgentMode::Chat => AgentMode::Plan,
            AgentMode::Plan => AgentMode::Agent,
            AgentMode::Agent => AgentMode::Chat,
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AgentMode::Chat => "All tools disabled",
            AgentMode::Plan => "Read-only tools only",
            AgentMode::Agent => "All tools available",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolStatus {
    Generating,
    PendingApproval,
    Running,
    Done,
    Errored,
    Canceled,
}

#[derive(Clone, Debug)]
pub struct ToolUndoInfo {
    pub path: PathBuf,
    pub prev_content: Option<String>, // None = file was newly created
    pub undone: bool,
}

#[derive(Clone, Debug)]
pub struct ToolCallItem {
    pub id: u64,
    pub api_call_id: String,
    pub name: String,
    pub args: HashMap<String, String>,
    pub args_json: String,
    pub status: ToolStatus,
    pub output: String,
    pub summary: String,
    pub target_path: Option<PathBuf>,
    pub expanded: bool,
    pub undo: Option<ToolUndoInfo>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MsgRole {
    User,
    Assistant,
}

#[derive(Clone)]
pub struct AgentMessage {
    pub id: u64,
    pub role: MsgRole,
    pub content: String,
    pub reasoning: String,
    pub reasoning_open: bool,
    pub reasoning_start: Option<Instant>,
    pub reasoning_secs: Option<f32>,
    pub tool_calls: Vec<ToolCallItem>,
    pub group_open: bool,
    pub created_at: Instant,
    pub attached_labels: Vec<String>,
    pub error_text: Option<String>,
    pub is_summary: bool,
    pub raw_for_api: String,
    pub reasoning_replay: Option<ReasoningReplay>,
    pub reasoning_model_key: Option<String>,
}

impl AgentMessage {
    fn user(id: u64, content: String, api_content: String, attached_labels: Vec<String>) -> Self {
        Self {
            id,
            role: MsgRole::User,
            content,
            reasoning: String::new(),
            reasoning_open: false,
            reasoning_start: None,
            reasoning_secs: None,
            tool_calls: Vec::new(),
            group_open: true,
            created_at: Instant::now(),
            attached_labels,
            error_text: None,
            is_summary: false,
            raw_for_api: api_content,
            reasoning_replay: None,
            reasoning_model_key: None,
        }
    }

    fn assistant(id: u64) -> Self {
        Self {
            id,
            role: MsgRole::Assistant,
            content: String::new(),
            reasoning: String::new(),
            reasoning_open: false,
            reasoning_start: None,
            reasoning_secs: None,
            tool_calls: Vec::new(),
            group_open: true,
            created_at: Instant::now(),
            attached_labels: Vec::new(),
            error_text: None,
            is_summary: false,
            raw_for_api: String::new(),
            reasoning_replay: None,
            reasoning_model_key: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PendingFileProposal {
    pub path: PathBuf,
    /// `None` means delete file (only performed after user accepts).
    pub proposed: Option<String>,
    pub label: String,
    pub snapshot_mtime: Option<std::time::SystemTime>,
}

pub enum AgentAction {
    OpenFile(PathBuf),
    ReloadFile(PathBuf),
    ProposeEdit {
        path: PathBuf,
        proposed: Option<String>,
        is_full_file: bool,
        block_id: Option<u64>,
        label: String,
        snapshot_mtime: Option<std::time::SystemTime>,
    },
    JumpToReview(PathBuf),
    Notify(String),
}

struct RunningToolJob {
    msg_id: u64,
    call_id: u64,
    rx: Receiver<(bool, String, Option<ToolUndoInfo>, Option<PathBuf>, Option<PendingFileProposal>)>,
}

pub struct AgentContext<'a> {
    pub root: Option<&'a Path>,
    pub active_file: Option<&'a Path>,
    pub active_content: Option<&'a str>,
    pub show_hidden: bool,
    pub font_size: f32,
    pub accent: Color32,
    pub ai_config: &'a mut AiConfig,
    pub block_badges: &'a HashMap<u64, super::review::BlockBadgeInfo>,
    pub workspace_sandbox: bool,
    pub confirm_shell_cmds: bool,
    pub confirm_recursive_delete: bool,
}

pub struct AgentPanelState {
    pub mode: AgentMode,
    pub messages: Vec<AgentMessage>,
    pub draft: String,
    pub attached_files: Vec<PathBuf>,
    pub use_active_file: bool,
    pub reasoning_enabled: bool,
    pub auto_approve_edits: bool,
    pub is_streaming: bool,
    pub show_context_picker: bool,
    pub context_query: String,
    pub context_files_cache: Vec<PathBuf>,
    pub todo_items: Vec<(String, bool)>,
    pub todo_collapsed: bool,
    todo_anim: f32,
    pub context_cache_root: Option<PathBuf>,
    next_id: u64,
    stream_rx: Option<Receiver<StreamChunk>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    tool_cancel_flag: Option<Arc<AtomicBool>>,
    active_msg_id: Option<u64>,
    active_model_key: Option<String>,
    session_id: String,
    truncated_turn: bool,
    running_tool: Option<RunningToolJob>,
    steps_in_turn: usize,
    needs_followup: bool,
    followup_hint: Option<String>,
    reasoning_retry_used: bool,
    tool_repair_attempts: u8,
    pending_actions: Vec<AgentAction>,
    scroll_to_bottom: bool,
    tool_buffer: String,
    last_copied: Option<(String, Instant)>,
    anim_expand: HashMap<u64, f32>,
    native_tools_unsupported: HashSet<String>,
    retry_without_native_tools: bool,
}

impl Default for AgentPanelState {
    fn default() -> Self {
        Self {
            mode: AgentMode::Agent,
            messages: Vec::new(),
            draft: String::new(),
            attached_files: Vec::new(),
            use_active_file: true,
            reasoning_enabled: true,
            auto_approve_edits: false,
            is_streaming: false,
            show_context_picker: false,
            context_query: String::new(),
            context_files_cache: Vec::new(),
            todo_items: Vec::new(),
            todo_collapsed: false,
            todo_anim: 1.0,
            context_cache_root: None,
            next_id: 1,
            stream_rx: None,
            cancel_flag: None,
            tool_cancel_flag: None,
            active_msg_id: None,
            active_model_key: None,
            session_id: make_session_id(),
            truncated_turn: false,
            running_tool: None,
            steps_in_turn: 0,
            needs_followup: false,
            followup_hint: None,
            reasoning_retry_used: false,
            tool_repair_attempts: 0,
            pending_actions: Vec::new(),
            scroll_to_bottom: false,
            tool_buffer: String::new(),
            last_copied: None,
            anim_expand: HashMap::new(),
            native_tools_unsupported: HashSet::new(),
            retry_without_native_tools: false,
        }
    }
}

impl AgentPanelState {
    pub fn cycle_mode(&mut self) {
        self.mode = self.mode.next();
    }

    pub fn new_session(&mut self) {
        self.stop_generation();
        self.messages.clear();
        self.attached_files.clear();
        self.draft.clear();
        self.tool_buffer.clear();
        self.todo_items.clear();
        self.show_context_picker = false;
        self.context_query.clear();
        self.active_msg_id = None;
        self.session_id = make_session_id();
        self.active_model_key = None;
        self.truncated_turn = false;
        self.steps_in_turn = 0;
        self.needs_followup = false;
        self.followup_hint = None;
        self.reasoning_retry_used = false;
        self.tool_repair_attempts = 0;
        self.anim_expand.clear();
    }

    pub fn stop_generation(&mut self) {
        if let Some(flag) = self.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(tflag) = self.tool_cancel_flag.take() {
            tflag.store(true, Ordering::Relaxed);
        }
        self.stream_rx = None;
        self.is_streaming = false;
        self.needs_followup = false;
        self.truncated_turn = false;
        if let Some(mid) = self.active_msg_id.take() {
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                    m.reasoning_secs = m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                }
                for tc in &mut m.tool_calls {
                    if tc.status == ToolStatus::Generating || tc.status == ToolStatus::Running {
                        tc.status = ToolStatus::Canceled;
                    }
                }
            }
        }
        self.running_tool = None;
    }

    pub fn take_actions(&mut self) -> Vec<AgentAction> {
        std::mem::take(&mut self.pending_actions)
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn context_percentage(&self) -> f32 {
        let chars: usize = self
            .messages
            .iter()
            .map(|m| {
                m.raw_for_api.len()
                    + m.content.len()
                    + m.tool_calls.iter().map(|t| t.output.len()).sum::<usize>()
            })
            .sum();
        let est_tokens = chars / 4;
        (est_tokens as f32 / EST_CONTEXT_TOKENS as f32).clamp(0.0, 1.0)
    }

    fn submit_prompt(&mut self, text: String, ctx: &AgentContext<'_>) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(model) = ctx.ai_config.active_model().cloned() else {
            self.pending_actions.push(AgentAction::Notify(
                "No AI model configured — add one in Settings → AI Providers".to_string(),
            ));
            return;
        };

        let mut api_parts = Vec::new();
        let mut attached_labels = Vec::new();

        if self.use_active_file {
            if let (Some(ap), Some(content)) = (ctx.active_file, ctx.active_content) {
                let name = ap
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("active_file");
                let rel = make_rel(ap, ctx.root);
                let clipped = clip_chars(content, 10_000);
                api_parts.push(format!("Currently open file `{rel}`:\n```\n{clipped}\n```"));
                attached_labels.push(name.to_string());
            }
        }
        for fp in &self.attached_files {
            if Some(fp.as_path()) == ctx.active_file && self.use_active_file {
                continue;
            }
            if let Ok(content) = fs::read_to_string(fp) {
                let rel = make_rel(fp, ctx.root);
                let clipped = clip_chars(&content, 8_000);
                api_parts.push(format!("Attached file `{rel}`:\n```\n{clipped}\n```"));
                if let Some(n) = fp.file_name().and_then(|n| n.to_str()) {
                    attached_labels.push(n.to_string());
                }
            }
        }

        let api_content = if api_parts.is_empty() {
            trimmed.to_string()
        } else {
            format!("{}\n\n{}", api_parts.join("\n\n"), trimmed)
        };

        let uid = self.alloc_id();
        self.messages.push(AgentMessage::user(
            uid,
            trimmed.to_string(),
            api_content,
            attached_labels,
        ));
        self.draft.clear();
        self.show_context_picker = false;
        self.steps_in_turn = 0;
        self.reasoning_retry_used = false;
        self.followup_hint = None;
        self.tool_repair_attempts = 0;
        self.scroll_to_bottom = true;
        self.start_llm_turn(&model, ctx.root, ctx.active_file, ctx.show_hidden);
    }

    fn start_llm_turn(
        &mut self,
        model: &AiModel,
        root: Option<&Path>,
        active_file: Option<&Path>,
        show_hidden: bool,
    ) {
        self.steps_in_turn += 1;
        let aid = self.alloc_id();
        self.messages.push(AgentMessage::assistant(aid));
        self.active_msg_id = Some(aid);
        let model_key = model_cache_key(model);
        self.active_model_key = Some(model_key.clone());
        self.is_streaming = true;
        self.needs_followup = false;
        self.truncated_turn = false;
        self.tool_buffer.clear();
        self.scroll_to_bottom = true;

        let use_native_tools =
            self.mode != AgentMode::Chat && !self.native_tools_unsupported.contains(&model_key);
        let tools_schema = if use_native_tools {
            build_tool_schemas(self.mode)
        } else {
            Vec::new()
        };
        let system_prompt =
            build_system_prompt(self.mode, root, active_file, show_hidden, use_native_tools);
        let system_prompt = format!("{system_prompt}\n\nFor task lists and multi-step work, call the `todo_update` tool with the full current task list before starting work. Update it as tasks finish and mark tasks done when complete. Do not use a markdown block or write todo.txt for the panel.");
        let mut api_msgs = self.build_api_messages(use_native_tools, &model_key);
        if let Some(hint) = self.followup_hint.take() {
            api_msgs.push(ApiMessage::text("user", hint));
        }

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.stream_rx = Some(rx);
        self.cancel_flag = Some(cancel.clone());

        let m_clone = model.clone();
        let reasoning_on = self.reasoning_enabled;
        let max_tokens = if model.reasoning && reasoning_on {
            8192
        } else {
            4096
        };
        let sid = self.session_id.clone();
        thread::spawn(move || {
            ai::stream_chat_completion(
                m_clone,
                system_prompt,
                api_msgs,
                tools_schema,
                max_tokens,
                reasoning_on,
                sid,
                cancel,
                tx,
            );
        });
    }

    fn build_api_messages(
        &self,
        use_native_tools: bool,
        target_model_key: &str,
    ) -> Vec<ApiMessage> {
        // Keep from latest summary if compacted
        let start_idx = self
            .messages
            .iter()
            .rposition(|m| m.is_summary)
            .unwrap_or(0);
        let mut out = Vec::new();
        for m in &self.messages[start_idx..] {
            if m.id == self.active_msg_id.unwrap_or(u64::MAX) {
                continue;
            }
            match m.role {
                MsgRole::User => {
                    out.push(ApiMessage::text(
                        "user",
                        if m.raw_for_api.is_empty() {
                            m.content.clone()
                        } else {
                            m.raw_for_api.clone()
                        },
                    ));
                }
                MsgRole::Assistant => {
                    // Only replay reasoning/signatures produced by the same model (matching B:\pi transform-messages.ts)
                    let same_model_replay =
                        if m.reasoning_model_key.as_deref() == Some(target_model_key) {
                            m.reasoning_replay.clone()
                        } else {
                            None
                        };
                    let native_items: Vec<&ToolCallItem> = if use_native_tools {
                        m.tool_calls
                            .iter()
                            .filter(|tc| !tc.api_call_id.is_empty())
                            .collect()
                    } else {
                        Vec::new()
                    };

                    if use_native_tools && !native_items.is_empty() {
                        let native_calls: Vec<NativeToolCall> = native_items
                            .iter()
                            .map(|tc| NativeToolCall {
                                id: tc.api_call_id.clone(),
                                name: tc.name.clone(),
                                args_json: if tc.args_json.trim().is_empty() {
                                    serde_json::to_string(&tc.args)
                                        .unwrap_or_else(|_| "{}".to_string())
                                } else {
                                    tc.args_json.clone()
                                },
                            })
                            .collect();
                        out.push(ApiMessage {
                            role: "assistant".to_string(),
                            content: m.content.clone(),
                            tool_calls: native_calls,
                            tool_call_id: None,
                            reasoning_replay: same_model_replay,
                        });
                        // Emit a tool result for EVERY api_call_id (synthetic if orphaned/unexecuted)
                        // so providers never reject history with HTTP 400.
                        for tc in native_items {
                            let body = match tc.status {
                                ToolStatus::Done => format!(
                                    "(success)\n{}",
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                ),
                                ToolStatus::Errored => format!(
                                    "(error)\n{}",
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                ),
                                ToolStatus::Canceled => format!(
                                    "(canceled by user)\n{}",
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                ),
                                _ => "No result provided".to_string(),
                            };
                            out.push(ApiMessage::tool_result(tc.api_call_id.clone(), body));
                        }
                    } else {
                        let completed_tools: Vec<&ToolCallItem> = m
                            .tool_calls
                            .iter()
                            .filter(|tc| {
                                matches!(
                                    tc.status,
                                    ToolStatus::Done | ToolStatus::Errored | ToolStatus::Canceled
                                )
                            })
                            .collect();
                        if !m.content.trim().is_empty() || !m.raw_for_api.trim().is_empty() {
                            let txt = if !m.raw_for_api.trim().is_empty() {
                                m.raw_for_api.clone()
                            } else {
                                m.content.clone()
                            };
                            let mut amsg = ApiMessage::text("assistant", txt);
                            amsg.reasoning_replay = same_model_replay;
                            out.push(amsg);
                        }
                        let completed: Vec<String> = completed_tools
                            .iter()
                            .map(|tc| {
                                let status = match tc.status {
                                    ToolStatus::Done => "success",
                                    ToolStatus::Errored => "error",
                                    ToolStatus::Canceled => "canceled by user",
                                    _ => "pending",
                                };
                                format!(
                                    "Tool `{}` ({}) result:\n{}",
                                    tc.name,
                                    status,
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                )
                            })
                            .collect();
                        if !completed.is_empty() {
                            out.push(ApiMessage::text("user", completed.join("\n\n")));
                        }
                    }
                }
            }
        }
        out
    }

    fn compact_conversation(&mut self) {
        if self.messages.len() < 4 {
            return;
        }
        let keep_tail = 2.min(self.messages.len());
        let cut = self.messages.len() - keep_tail;
        let mut bullet_lines = Vec::new();
        for m in &self.messages[..cut] {
            let role = if m.role == MsgRole::User {
                "User"
            } else {
                "Agent"
            };
            let snippet = m
                .content
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim();
            if !snippet.is_empty() {
                bullet_lines.push(format!("- {role}: {}", clip_chars(snippet, 110)));
            }
            for tc in &m.tool_calls {
                if tc.status == ToolStatus::Done {
                    bullet_lines.push(format!("  - Ran tool `{}` ({})", tc.name, tc.summary));
                }
            }
        }
        let summary_text = format!(
            "Previous conversation compacted ({} messages):\n{}",
            cut,
            bullet_lines.join("\n")
        );
        let sid = self.alloc_id();
        let mut summary_msg =
            AgentMessage::user(sid, summary_text.clone(), summary_text, Vec::new());
        summary_msg.is_summary = true;
        let tail = self.messages.split_off(cut);
        self.messages.clear();
        self.messages.push(summary_msg);
        self.messages.extend(tail);
    }

    fn poll_background(&mut self, ctx_egui: &egui::Context, ac: &AgentContext<'_>) {
        // 1. Poll active LLM stream
        let mut finished_stream = false;
        let mut errored_stream: Option<String> = None;
        if let Some(rx) = self.stream_rx.take() {
            let mut keep = true;
            loop {
                match rx.try_recv() {
                    Ok(StreamChunk::Thinking(th)) => {
                        if let Some(mid) = self.active_msg_id {
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if m.reasoning_start.is_none() {
                                    m.reasoning_start = Some(Instant::now());
                                }
                                m.reasoning.push_str(&th);
                            }
                        }
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::Content(text)) => {
                        if let Some(mid) = self.active_msg_id {
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                                    m.reasoning_secs =
                                        m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                                }
                                m.raw_for_api.push_str(&text);
                                m.content.push_str(&text);
                                if let Some(items) = parse_todo_block(&m.content) {
                                    self.todo_items = items;
                                }
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::ReasoningReplay(replay)) => {
                        if let Some(mid) = self.active_msg_id {
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                m.reasoning_replay = Some(replay);
                                m.reasoning_model_key = self.active_model_key.clone();
                            }
                        }
                    }
                    Ok(StreamChunk::ToolCallStart { id, name }) => {
                        if let Some(mid) = self.active_msg_id {
                            let cid = self.alloc_id();
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                                    m.reasoning_secs =
                                        m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                                }
                                if !m.tool_calls.iter().any(|tc| tc.api_call_id == id) {
                                    m.group_open = true;
                                    m.tool_calls.push(ToolCallItem {
                                        id: cid,
                                        api_call_id: id,
                                        name,
                                        args: HashMap::new(),
                                        args_json: String::new(),
                                        status: ToolStatus::Generating,
                                        output: String::new(),
                                        summary: String::new(),
                                        target_path: None,
                                        expanded: false,
                                        undo: None,
                                    });
                                }
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::ToolCallComplete {
                        id,
                        name,
                        args_json,
                    }) => {
                        if let Some(mid) = self.active_msg_id {
                            let (mut parsed_args, json_err) =
                                parse_json_args_map_strict(&args_json);
                            if json_err.is_none() {
                                normalize_tool_args(&name, &mut parsed_args);
                            }
                            let allowed_in_mode = is_tool_allowed_in_mode(&name, self.mode);
                            let (summary, target_path) =
                                describe_tool_call(&name, &parsed_args, ac.root);
                            let validation_error =
                                json_err.or_else(|| validate_tool_call(&name, &parsed_args));
                            let requires_approval = if !allowed_in_mode {
                                true
                            } else if name == "run_terminal_command" && ac.confirm_shell_cmds {
                                true
                            } else if name == "delete_folder" && ac.confirm_recursive_delete {
                                true
                            } else if is_readonly_tool(&name) {
                                if ac.workspace_sandbox {
                                    match (&target_path, ac.root) {
                                        (Some(tp), Some(r)) => !is_within_workspace(tp, r),
                                        _ => false,
                                    }
                                } else {
                                    false
                                }
                            } else {
                                !self.auto_approve_edits
                            };
                            let status = if !allowed_in_mode || validation_error.is_some() {
                                ToolStatus::Errored
                            } else if requires_approval {
                                ToolStatus::PendingApproval
                            } else {
                                ToolStatus::Generating
                            };
                            let output = if !allowed_in_mode {
                                format!("Tool `{name}` is disabled in {} mode.", self.mode.label())
                            } else if let Some(err) = validation_error {
                                err
                            } else {
                                String::new()
                            };

                            let new_cid = self.alloc_id();
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if let Some(tc) =
                                    m.tool_calls.iter_mut().find(|tc| tc.api_call_id == id)
                                {
                                    tc.name = name;
                                    tc.args = parsed_args;
                                    tc.args_json = args_json;
                                    tc.summary = summary;
                                    tc.target_path = target_path;
                                    tc.status = status;
                                    tc.output = output;
                                } else {
                                    m.group_open = true;
                                    m.tool_calls.push(ToolCallItem {
                                        id: new_cid,
                                        api_call_id: id,
                                        name,
                                        args: parsed_args,
                                        args_json,
                                        status,
                                        output,
                                        summary,
                                        target_path,
                                        expanded: false,
                                        undo: None,
                                    });
                                }
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::ToolsUnsupported) => {
                        if let Some(key) = self
                            .active_model_key
                            .clone()
                            .or_else(|| ac.ai_config.active_model().map(model_cache_key))
                        {
                            self.native_tools_unsupported.insert(key);
                        }
                        self.retry_without_native_tools = true;
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Ok(StreamChunk::Truncated) => {
                        self.truncated_turn = true;
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Ok(StreamChunk::Error(err)) => {
                        errored_stream = Some(err);
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Ok(StreamChunk::Done) => {
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                }
            }
            if keep {
                self.stream_rx = Some(rx);
            }
        }

        if finished_stream {
            self.is_streaming = false;
            self.cancel_flag = None;
            if self.retry_without_native_tools {
                self.retry_without_native_tools = false;
                if let Some(mid) = self.active_msg_id.take() {
                    self.messages.retain(|m| m.id != mid);
                }
                if let Some(model) = ac.ai_config.active_model().cloned() {
                    self.steps_in_turn = self.steps_in_turn.saturating_sub(1);
                    self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                }
                return;
            }
            let stream_failed = errored_stream.is_some();
            let was_truncated = self.truncated_turn;
            self.truncated_turn = false;
            if let Some(mid) = self.active_msg_id {
                let (parsed_tools, reasoning_only) = if let Some(m) =
                    self.messages.iter_mut().find(|m| m.id == mid)
                {
                    if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                        m.reasoning_secs = m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                    }
                    if let Some(err) = errored_stream {
                        m.error_text = Some(err);
                    }
                    // Match B:\pi agent-loop.ts: fail tool calls from a token-limited response
                    // instead of executing silently truncated arguments.
                    if was_truncated && !m.tool_calls.is_empty() {
                        for tc in &mut m.tool_calls {
                            if matches!(
                                tc.status,
                                ToolStatus::Generating | ToolStatus::PendingApproval
                            ) {
                                tc.status = ToolStatus::Errored;
                                tc.output = format!(
                                    "Tool call `{}` was not executed: the response hit the output token limit, so its arguments may be truncated. Re-issue the tool call with complete arguments.",
                                    tc.name
                                );
                            }
                        }
                    } else if !m.tool_calls.is_empty() {
                        // Fail any native tool call that started without receiving ToolCallComplete
                        for tc in &mut m.tool_calls {
                            if tc.status == ToolStatus::Generating
                                && tc.summary.is_empty()
                                && tc.args.is_empty()
                                && tc.args_json.is_empty()
                            {
                                tc.status = ToolStatus::Errored;
                                tc.output = format!(
                                    "Tool call `{}` did not finish streaming and was not executed.",
                                    tc.name
                                );
                            }
                        }
                    }
                    if self.mode != AgentMode::Chat {
                        // Only parse fallback text/XML tool blocks when no native tool calls arrived
                        // (prevents duplicate execution if a model emitted both).
                        let tools = if m.tool_calls.is_empty() && !was_truncated {
                            let (cleaned, parsed) = extract_tool_calls(&m.raw_for_api);
                            if !parsed.is_empty() {
                                m.content = cleaned;
                            }
                            parsed
                        } else {
                            Vec::new()
                        };
                        let only_reasoning = !stream_failed
                            && !was_truncated
                            && tools.is_empty()
                            && m.tool_calls.is_empty()
                            && m.raw_for_api.trim().is_empty()
                            && m.content.trim().is_empty()
                            && !m.reasoning.trim().is_empty();
                        (tools, only_reasoning)
                    } else {
                        (Vec::new(), false)
                    }
                } else {
                    (Vec::new(), false)
                };

                if reasoning_only {
                    if !self.reasoning_retry_used && self.steps_in_turn < MAX_AGENT_STEPS {
                        self.reasoning_retry_used = true;
                        self.followup_hint = Some(
                            "Your previous turn produced internal reasoning only. Continue the user's request now. Do not send more thinking or an explanation first. Perform the requested change using exactly one complete tool call with every required argument, then stop. If the request is already complete, give a short final answer.".to_string(),
                        );
                        self.needs_followup = true;
                    } else if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.error_text = Some(
                            "The model returned internal reasoning but no answer or tool call. Try again, or turn off reasoning for this model in Settings → AI Providers.".to_string(),
                        );
                    }
                }

                if !parsed_tools.is_empty() {
                    let mut created = Vec::new();
                    for (name, mut args) in parsed_tools {
                        normalize_tool_args(&name, &mut args);
                        let cid = self.alloc_id();
                        let allowed_in_mode = is_tool_allowed_in_mode(&name, self.mode);
                        let (summary, target_path) = describe_tool_call(&name, &args, ac.root);
                        let validation_error = validate_tool_call(&name, &args);
                        let requires_approval = if !allowed_in_mode {
                            true
                        } else if name == "run_terminal_command" && ac.confirm_shell_cmds {
                            true
                        } else if name == "delete_folder" && ac.confirm_recursive_delete {
                            true
                        } else if is_readonly_tool(&name) {
                            // Still ask if target path escapes workspace when sandbox is enabled!
                            if ac.workspace_sandbox {
                                match (&target_path, ac.root) {
                                    (Some(tp), Some(r)) => !is_within_workspace(tp, r),
                                    _ => false,
                                }
                            } else {
                                false
                            }
                        } else {
                            !self.auto_approve_edits
                        };
                        let status = if !allowed_in_mode || validation_error.is_some() {
                            ToolStatus::Errored
                        } else if requires_approval {
                            ToolStatus::PendingApproval
                        } else {
                            ToolStatus::Generating
                        };
                        let output = if !allowed_in_mode {
                            format!("Tool `{name}` is disabled in {} mode.", self.mode.label())
                        } else if let Some(error) = validation_error {
                            error
                        } else {
                            String::new()
                        };
                        created.push(ToolCallItem {
                            id: cid,
                            api_call_id: String::new(),
                            name,
                            args,
                            args_json: String::new(),
                            status,
                            output,
                            summary,
                            target_path,
                            expanded: false,
                            undo: None,
                        });
                    }
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.tool_calls.extend(created);
                    }
                }
            }
            if !self.needs_followup && !stream_failed {
                self.start_next_ready_tool(ac);
            }
        }

        // 2. Poll running background tool execution
        if let Some(job) = self.running_tool.take() {
            match job.rx.try_recv() {
                Ok((ok, output, undo, reload_path, proposal)) => {
                    self.tool_cancel_flag = None;
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == job.msg_id) {
                        if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == job.call_id) {
                            tc.status = if ok {
                                ToolStatus::Done
                            } else {
                                ToolStatus::Errored
                            };
                            tc.output = output.clone();
                            tc.undo = undo;
                        }
                        if !m.tool_calls.is_empty()
                            && m.tool_calls.iter().all(|tc| {
                                matches!(
                                    tc.status,
                                    ToolStatus::Done | ToolStatus::Errored | ToolStatus::Canceled
                                )
                            })
                        {
                            m.group_open = false;
                        }
                    }
                    if ok {
                        if let Some(payload) = output.strip_prefix("TODO_ITEMS:") {
                            if let Ok(items) = serde_json::from_str::<Vec<(String, bool)>>(payload)
                            {
                                self.todo_items = items;
                            }
                        }
                    }
                    if let Some(prop) = proposal {
                        self.pending_actions.push(AgentAction::ProposeEdit {
                            path: prop.path,
                            proposed: prop.proposed,
                            is_full_file: true,
                            block_id: None,
                            label: prop.label,
                            snapshot_mtime: prop.snapshot_mtime,
                        });
                    } else if let Some(rp) = reload_path {
                        self.pending_actions.push(AgentAction::ReloadFile(rp));
                    }
                    if ok {
                        self.tool_repair_attempts = 0;
                    }
                    self.scroll_to_bottom = true;
                    ctx_egui.request_repaint();
                    self.start_next_ready_tool(ac);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.running_tool = Some(job);
                    ctx_egui.request_repaint();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.tool_cancel_flag = None;
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == job.msg_id) {
                        if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == job.call_id) {
                            tc.status = ToolStatus::Errored;
                            tc.output = "Tool thread terminated unexpectedly.".to_string();
                        }
                    }
                    self.start_next_ready_tool(ac);
                }
            }
        }

        // 3. Continue agent loop after all tools for active message finish
        if self.needs_followup && !self.is_streaming && self.running_tool.is_none() {
            self.needs_followup = false;
            if self.steps_in_turn < MAX_AGENT_STEPS {
                if let Some(model) = ac.ai_config.active_model().cloned() {
                    self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                }
            }
        }
    }

    fn start_next_ready_tool(&mut self, ac: &AgentContext<'_>) {
        if self.running_tool.is_some() {
            return;
        }
        let Some(mid) = self.active_msg_id else {
            return;
        };
        let mut next_to_run: Option<(u64, String, HashMap<String, String>)> = None;
        let mut has_pending = false;
        let mut had_any_tools = false;
        let mut has_failed_tool = false;
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
            had_any_tools = !m.tool_calls.is_empty();
            for tc in &mut m.tool_calls {
                has_failed_tool |= tc.status == ToolStatus::Errored;
                if tc.status == ToolStatus::PendingApproval {
                    has_pending = true;
                } else if tc.status == ToolStatus::Generating && next_to_run.is_none() {
                    tc.status = ToolStatus::Running;
                    next_to_run = Some((tc.id, tc.name.clone(), tc.args.clone()));
                }
            }
        }
        if let Some((cid, name, args)) = next_to_run {
            let root = ac.root.map(Path::to_path_buf);
            let active_file = ac.active_file.map(Path::to_path_buf);
            let active_content = ac.active_content.map(|s| s.to_string());
            let show_hidden = ac.show_hidden;
            let sandbox = ac.workspace_sandbox;
            let cancel_flag = Arc::new(AtomicBool::new(false));
            self.tool_cancel_flag = Some(cancel_flag.clone());
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let res = execute_tool(
                    &name,
                    &args,
                    root.as_deref(),
                    active_file.as_deref(),
                    active_content.as_deref(),
                    show_hidden,
                    sandbox,
                    &cancel_flag,
                );
                let _ = tx.send(res);
            });
            self.running_tool = Some(RunningToolJob {
                msg_id: mid,
                call_id: cid,
                rx,
            });
        } else if had_any_tools && !has_pending && self.steps_in_turn < MAX_AGENT_STEPS {
            if has_failed_tool && self.tool_repair_attempts >= 3 {
                self.needs_followup = false;
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                    m.error_text = Some(
                        "The model repeated a tool call with invalid arguments. Check the tool details and try again with a larger or more capable model.".to_string(),
                    );
                }
            } else {
                if has_failed_tool {
                    self.tool_repair_attempts += 1;
                } else {
                    self.tool_repair_attempts = 0;
                }
                self.needs_followup = true;
            }
        }
    }

    fn approve_tool(&mut self, msg_id: u64, call_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == call_id) {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Generating;
                }
            }
        }
        self.active_msg_id = Some(msg_id);
        self.start_next_ready_tool(ac);
    }

    fn reject_tool(&mut self, msg_id: u64, call_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == call_id) {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Canceled;
                    tc.output = "Rejected by user.".to_string();
                }
            }
        }
        self.active_msg_id = Some(msg_id);
        self.start_next_ready_tool(ac);
    }

    fn first_pending_approval(&self) -> Option<(u64, u64, String, String)> {
        for m in self.messages.iter().rev() {
            for tc in &m.tool_calls {
                if tc.status == ToolStatus::PendingApproval {
                    return Some((m.id, tc.id, tc.name.clone(), tc.summary.clone()));
                }
            }
        }
        None
    }

    fn ensure_context_files(&mut self, root: Option<&Path>, show_hidden: bool) {
        let rbuf = root.map(Path::to_path_buf);
        if self.context_cache_root != rbuf || self.context_files_cache.is_empty() {
            self.context_cache_root = rbuf;
            self.context_files_cache.clear();
            if let Some(r) = root {
                collect_workspace_files(r, show_hidden, 0, &mut self.context_files_cache);
            }
        }
    }

    pub fn draw(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, ac: &mut AgentContext<'_>) {
        self.poll_background(ctx, ac);

        let pal = theme::palette();
        let t = ctx.input(|i| i.time) as f32;
        let has_running = self.is_streaming || self.running_tool.is_some();
        if has_running {
            ctx.request_repaint();
        }

        // Keyboard shortcuts while Agent panel is active:
        // Ctrl+Enter approves pending tool call; Ctrl+Backspace cancels/stops.
        let (ctrl_enter, ctrl_bs, ctrl_dot) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            (
                ctrl && i.key_pressed(Key::Enter),
                ctrl && i.key_pressed(Key::Backspace),
                ctrl && !i.modifiers.shift && i.key_pressed(Key::Period),
            )
        });
        if ctrl_dot && !ctx.memory(|m| m.has_focus(Id::new("coder_pty_focus"))) {
            self.cycle_mode();
        }
        if let Some((mid, cid, _, _)) = self.first_pending_approval() {
            if ctrl_enter {
                self.approve_tool(mid, cid, ac);
            } else if ctrl_bs {
                self.reject_tool(mid, cid, ac);
            }
        } else if has_running && ctrl_bs {
            self.stop_generation();
        }

        // Clear copied feedback after 1.5s
        if let Some((_, at)) = &self.last_copied {
            if at.elapsed() > Duration::from_millis(1500) {
                self.last_copied = None;
            }
        }

        let total_w = ui.available_width();
        let total_h = ui.available_height();

        // 1. Compact Header Bar
        let header_h = 30.0;
        let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, header_h), Sense::hover());
        ui.painter().line_segment(
            [
                Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
                Pos2::new(hdr_rect.right(), hdr_rect.bottom()),
            ],
            Stroke::new(1.0_f32, pal.border),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hdr_rect), |ui| {
            ui.horizontal_centered(|ui| {
                ui.add_space(10.0);
                let dot_col = if has_running {
                    ac.accent
                } else {
                    theme::ACCENT_GREEN
                };
                let (dr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                draw_blinking_dot(ui, dr.center(), dot_col, t, has_running);
                ui.label(
                    RichText::new(self.mode.label())
                        .size(11.5)
                        .strong()
                        .color(pal.text_bright),
                );
                if self.steps_in_turn > 1 && has_running {
                    ui.label(
                        RichText::new(format!("step {}/{MAX_AGENT_STEPS}", self.steps_in_turn))
                            .size(10.0)
                            .color(pal.text_dim),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);
                    if icon_btn(
                        ui,
                        "new_chat",
                        "New Conversation",
                        pal.text_muted,
                        pal.bg_hover,
                    )
                    .clicked()
                    {
                        self.new_session();
                    }
                    let auto_col = if self.auto_approve_edits {
                        ac.accent
                    } else {
                        pal.text_muted
                    };
                    let auto_tip = if self.auto_approve_edits {
                        "Auto-approve mode: ON (auto-runs edits & commands — click to ask first)"
                    } else {
                        "Auto-approve mode: OFF (click to auto-run)"
                    };
                    if icon_btn(ui, "shield", auto_tip, auto_col, pal.bg_hover).clicked() {
                        self.auto_approve_edits = !self.auto_approve_edits;
                    }
                });
            });
        });

        // Reserve bottom composer space dynamically
        let chips_h = if !self.attached_files.is_empty()
            || (self.use_active_file && ac.active_file.is_some())
        {
            24.0
        } else {
            0.0
        };
        let todo_h = if !self.todo_items.is_empty() {
            let content_h = (self.todo_items.len() as f32 * 21.0).min(120.0);
            29.0 + content_h * self.todo_anim.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let composer_h = 90.0 + chips_h + todo_h;
        let feed_h = (total_h - header_h - composer_h).max(60.0);

        // 2. Scrollable Conversation Feed
        let mut action_delete_msg: Option<u64> = None;
        let mut action_continue = false;
        let mut action_compact = false;
        let mut action_approve: Option<(u64, u64)> = None;
        let mut action_reject: Option<(u64, u64)> = None;
        let mut action_undo: Option<(u64, u64)> = None;

        let feed_rect = Rect::from_min_size(
            Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
            Vec2::new(total_w, feed_h),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(feed_rect), |ui| {
            ui.set_clip_rect(feed_rect);
            let sa = ScrollArea::vertical()
                .id_salt("agent_feed_scroll")
                .auto_shrink([false, false])
                .stick_to_bottom(true);
            self.scroll_to_bottom = false;
            sa.show(ui, |ui| {
                ui.add_space(10.0);
                if !self.messages.is_empty() {
                    let msg_count = self.messages.len();
                    let active_mid = self.active_msg_id;
                    let root = ac.root;
                    let fs = ac.font_size;
                    let accent = ac.accent;
                    let pct = self.context_percentage();

                    for idx in 0..msg_count {
                        let is_last = idx + 1 == msg_count;
                        let msg = &mut self.messages[idx];
                        let age = msg.created_at.elapsed().as_secs_f32();
                        let fade = (age / 0.25).clamp(0.0, 1.0);
                        if fade < 1.0 {
                            ctx.request_repaint();
                        }

                        if msg.is_summary {
                            // Continue-style compaction divider
                            Frame::none()
                                .outer_margin(Margin::symmetric(12.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let w = (ui.available_width() - 180.0).max(12.0) * 0.5;
                                        let (l, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
                                        ui.painter().line_segment([l.left_center(), l.right_center()], Stroke::new(1.0_f32, pal.border));
                                        ui.label(
                                            RichText::new("Previous Conversation Compacted")
                                                .size(10.5)
                                                .color(pal.text_dim),
                                        );
                                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
                                        ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, pal.border));
                                    });
                                });
                            continue;
                        }

                        match msg.role {
                            MsgRole::User => {
                                let bubble_bg = if pal.is_light {
                                    Color32::from_rgb(235, 240, 248)
                                } else {
                                    blend_alpha(pal.bg_input, fade)
                                };
                                Frame::none()
                                    .fill(bubble_bg)
                                    .stroke(Stroke::new(1.0_f32, blend_alpha(pal.border, fade)))
                                    .rounding(Rounding::same(8.0))
                                    .inner_margin(Margin::symmetric(10.0, 7.0))
                                    .outer_margin(Margin::symmetric(10.0, 4.0))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        if !msg.attached_labels.is_empty() {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                                                for lbl in &msg.attached_labels {
                                                    Frame::none()
                                                        .fill(pal.bg_hover)
                                                        .rounding(Rounding::same(4.0))
                                                        .inner_margin(Margin::symmetric(5.0, 1.0))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(format!("@{lbl}"))
                                                                    .size(10.0)
                                                                    .color(accent),
                                                            );
                                                        });
                                                }
                                            });
                                            ui.add_space(3.0);
                                        }
                                        ui.label(
                                            RichText::new(&msg.content)
                                                .size((fs - 0.8).clamp(11.5, 15.0))
                                                .color(blend_alpha(pal.text_bright, fade)),
                                        );
                                    });
                            }
                            MsgRole::Assistant => {
                                let is_active_streaming =
                                    self.is_streaming && active_mid == Some(msg.id);
                                Frame::none()
                                    .inner_margin(Margin::symmetric(12.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());

                                        // Collapsible ThinkingBlockPeek (matching B:\continue)
                                        if !msg.reasoning.trim().is_empty() {
                                            let in_prog =
                                                is_active_streaming && msg.reasoning_secs.is_none();
                                            let key = msg.id.wrapping_mul(31) ^ 7;
                                            let target = if msg.reasoning_open { 1.0_f32 } else { 0.0_f32 };
                                            let cur = self.anim_expand.entry(key).or_insert(target);
                                            *cur += (target - *cur) * 0.25;
                                            if (*cur - target).abs() > 0.01 {
                                                ctx.request_repaint();
                                            } else {
                                                *cur = target;
                                            }
                                            let elapsed_txt = if let Some(secs) = msg.reasoning_secs {
                                                format!("Thought for {secs:.1}s")
                                            } else if let Some(st) = msg.reasoning_start {
                                                format!("Thinking ({:.0}s)", st.elapsed().as_secs_f32())
                                            } else {
                                                "Thought".to_string()
                                            };
                                            let pill_resp = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                                                    let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    if in_prog {
                                                        draw_spinner(ui, sr.center(), 4.3, accent, t);
                                                    } else {
                                                        ui.painter().circle_filled(sr.center(), 2.0, pal.text_dim);
                                                    }
                                                    let label = if in_prog {
                                                        format!("Thinking{}", ellipsis_str(t))
                                                    } else {
                                                        elapsed_txt
                                                    };
                                                    ui.label(RichText::new(label).size(10.8).color(pal.text_muted));
                                                    let (cr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                                                    draw_chevron(ui, cr.center(), msg.reasoning_open, pal.text_dim);
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if pill_resp.clicked() {
                                                msg.reasoning_open = !msg.reasoning_open;
                                            }
                                            if *cur > 0.02 {
                                                ui.add_space(3.0);
                                                let alpha = *cur;
                                                Frame::none()
                                                    .fill(if pal.is_light {
                                                        Color32::from_rgb(248, 249, 251)
                                                    } else {
                                                        pal.bg_popup
                                                    })
                                                    .stroke(Stroke::new(
                                                        0.8_f32,
                                                        blend_alpha(pal.border, alpha),
                                                    ))
                                                    .rounding(Rounding::same(5.0))
                                                    .inner_margin(Margin::symmetric(8.0, 5.0))
                                                    .show(ui, |ui| {
                                                        ScrollArea::vertical()
                                                            .id_salt(("agent_think_scroll", msg.id))
                                                            .max_height(150.0)
                                                            .auto_shrink([false, true])
                                                            .stick_to_bottom(in_prog)
                                                            .scroll_bar_visibility(
                                                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                                            )
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    RichText::new(msg.reasoning.trim())
                                                                        .size((fs - 1.8).clamp(10.5, 13.0))
                                                                        .italics()
                                                                        .color(blend_alpha(pal.text_muted, alpha)),
                                                                );
                                                            });
                                                    });
                                            }
                                            ui.add_space(5.0);
                                        }

                                        // Waiting placeholder before first token arrives
                                        if is_active_streaming
                                            && msg.content.is_empty()
                                            && msg.reasoning.is_empty()
                                            && msg.tool_calls.is_empty()
                                        {
                                            ui.horizontal(|ui| {
                                                let (sr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                                draw_spinner(ui, sr.center(), 4.8, accent, t);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Thinking{}",
                                                        ellipsis_str(t)
                                                    ))
                                                    .size(11.5)
                                                    .color(pal.text_muted),
                                                );
                                            });
                                        }

                                        // Assistant Markdown body
                                        if !msg.content.trim().is_empty() {
                                            let copied_ref = &mut self.last_copied;
                                            let acts = draw_inline_markdown(
                                                ui,
                                                &msg.content,
                                                (fs - 0.8).clamp(11.5, 15.0),
                                                &pal,
                                                accent,
                                                root,
                                                ac.active_file,
                                                ac.block_badges,
                                                msg.id,
                                                t,
                                                copied_ref,
                                            );
                                            self.pending_actions.extend(acts);
                                        }

                                        // Grouped Tool Calls (matching GroupedToolCallHeader + SimpleToolCallUI)
                                        if !msg.tool_calls.is_empty() {
                                            ui.add_space(6.0);
                                            let verb = group_action_verb(&msg.tool_calls);
                                            let n = msg.tool_calls.len();
                                            let noun = if n == 1 { "action" } else { "actions" };
                                            let g_hdr = ui
                                                .horizontal(|ui| {
                                                    let (cr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                                                    draw_chevron(ui, cr.center(), msg.group_open, pal.text_dim);
                                                    if verb == "Performing" || verb == "Generating" {
                                                        let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                        draw_spinner(ui, sr.center(), 4.2, accent, t);
                                                    }
                                                    ui.label(
                                                        RichText::new(format!("{verb} {n} {noun}"))
                                                            .size(11.0)
                                                            .strong()
                                                            .color(pal.text_muted),
                                                    );
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if g_hdr.clicked() {
                                                msg.group_open = !msg.group_open;
                                            }
                                            if msg.group_open {
                                                ui.add_space(3.0);
                                                for tc in &mut msg.tool_calls {
                                                    draw_tool_call_card(
                                                        ui,
                                                        tc,
                                                        msg.id,
                                                        t,
                                                        &pal,
                                                        accent,
                                                        root,
                                                        &mut action_approve,
                                                        &mut action_reject,
                                                        &mut action_undo,
                                                        &mut self.pending_actions,
                                                    );
                                                }
                                            }
                                        }

                                        // Error callout
                                        if let Some(err) = &msg.error_text {
                                            ui.add_space(5.0);
                                            Frame::none()
                                                .fill(if pal.is_light {
                                                    Color32::from_rgb(254, 242, 242)
                                                } else {
                                                    Color32::from_rgb(56, 32, 30)
                                                })
                                                .stroke(Stroke::new(0.8_f32, theme::ACCENT_RED))
                                                .rounding(Rounding::same(5.0))
                                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(err)
                                                            .size(11.0)
                                                            .color(theme::ACCENT_RED),
                                                    );
                                                });
                                        }

                                        // ResponseActions bar (matching ResponseActions.tsx)
                                        let show_actions = !is_active_streaming
                                            && (!msg.content.is_empty() || msg.error_text.is_some());
                                        if show_actions {
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                                        if icon_btn(ui, "copy", "Copy message", pal.text_dim, pal.bg_hover).clicked() {
                                                            ui.ctx().copy_text(msg.content.clone());
                                                            self.last_copied = Some((format!("msg_{}", msg.id), Instant::now()));
                                                        }
                                                        if icon_btn(ui, "trash", "Delete message", pal.text_dim, pal.bg_hover).clicked() {
                                                            action_delete_msg = Some(msg.id);
                                                        }
                                                        if is_last && pct >= 0.55 {
                                                            if icon_btn(ui, "compact", "Compact conversation", theme::ACCENT_YELLOW, pal.bg_hover).clicked() {
                                                                action_compact = true;
                                                            }
                                                        }
                                                        if is_last && is_likely_truncated(&msg.content) {
                                                            if icon_btn(ui, "continue", "Continue generation", pal.text_dim, pal.bg_hover).clicked() {
                                                                action_continue = true;
                                                            }
                                                        }
                                                    },
                                                );
                                            });
                                        }
                                    });
                            }
                        }
                    }
                }
                ui.add_space(10.0);
            });
        });

        // Handle deferred feed actions
        if let Some(id) = action_delete_msg {
            self.messages.retain(|m| m.id != id);
        }
        if action_compact {
            self.compact_conversation();
        }
        if let Some((mid, cid)) = action_approve {
            self.approve_tool(mid, cid, ac);
        }
        if let Some((mid, cid)) = action_reject {
            self.reject_tool(mid, cid, ac);
        }
        if let Some((mid, cid)) = action_undo {
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == cid) {
                    if let Some(u) = tc.undo.as_mut() {
                        if !u.undone {
                            u.undone = true;
                            let fname = u
                                .path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("file")
                                .to_string();
                            self.pending_actions.push(AgentAction::ProposeEdit {
                                path: u.path.clone(),
                                proposed: u.prev_content.clone(),
                                is_full_file: true,
                                block_id: None,
                                label: format!("Undo AI edit ({fname})"),
                                snapshot_mtime: None,
                            });
                        }
                    }
                }
            }
        }
        if action_continue {
            self.submit_prompt(
                "Continue your response exactly where you left off.".to_string(),
                ac,
            );
        }

        let mut cur_y = feed_rect.bottom();

        // 4. Context chips row
        if chips_h > 0.0 {
            let chips_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.left() + 10.0, cur_y + 2.0),
                Vec2::new((total_w - 20.0).max(80.0), chips_h - 2.0),
            );
            let mut remove_attached: Option<usize> = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(chips_rect), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                    if self.use_active_file {
                        if let Some(ap) = ac.active_file {
                            let name = ap.file_name().and_then(|n| n.to_str()).unwrap_or("active");
                            let chip_resp = Frame::none()
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(0.8_f32, ac.accent))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::symmetric(8.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(name).size(10.0).color(pal.text_primary),
                                    );
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_text("Right-click to remove active file");
                            chip_resp.context_menu(|ui| {
                                if ui.button("Remove").clicked() {
                                    self.use_active_file = false;
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                    for (i, fp) in self.attached_files.iter().enumerate() {
                        let name = fp.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                        let chip_resp = Frame::none()
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(0.8_f32, pal.border_strong))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(8.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("@{name}"))
                                        .size(10.0)
                                        .color(pal.text_primary),
                                );
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_text("Right-click to remove");
                        chip_resp.context_menu(|ui| {
                            if ui.button("Remove").clicked() {
                                remove_attached = Some(i);
                                ui.close_menu();
                            }
                        });
                    }
                });
            });
            if let Some(i) = remove_attached {
                self.attached_files.remove(i);
            }
            cur_y += chips_h;
        }

        // 5. `@` File Context Picker popup above input
        if self.show_context_picker {
            self.ensure_context_files(ac.root, ac.show_hidden);
            let q = self.context_query.to_lowercase();
            let matches: Vec<PathBuf> = self
                .context_files_cache
                .iter()
                .filter(|p| q.is_empty() || make_rel(p, ac.root).to_lowercase().contains(&q))
                .take(8)
                .cloned()
                .collect();
            let ph = (matches.len() as f32 * 22.0 + 36.0).min(220.0);
            let pop_rect = Rect::from_min_size(
                Pos2::new(
                    hdr_rect.left() + 8.0,
                    (cur_y - ph - 4.0).max(hdr_rect.bottom()),
                ),
                Vec2::new((total_w - 16.0).max(160.0), ph),
            );
            egui::Area::new(Id::new("agent_ctx_picker"))
                .order(egui::Order::Foreground)
                .fixed_pos(pop_rect.min)
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(1.0_f32, pal.border_strong))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.set_width(pop_rect.width() - 12.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    TextEdit::singleline(&mut self.context_query)
                                        .hint_text("Filter files to attach...")
                                        .desired_width(ui.available_width() - 22.0),
                                );
                                if ui.small_button("×").clicked() {
                                    self.show_context_picker = false;
                                }
                            });
                            ui.add_space(3.0);
                            for fp in matches {
                                let rel = make_rel(&fp, ac.root);
                                let resp = ui
                                    .horizontal(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(
                                            Vec2::new(14.0, 14.0),
                                            Sense::hover(),
                                        );
                                        icons::draw_file_type_icon(ui, ir.center(), &fp);
                                        ui.label(
                                            RichText::new(&rel).size(11.0).color(pal.text_primary),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if resp.clicked() {
                                    if !self.attached_files.contains(&fp) {
                                        self.attached_files.push(fp);
                                    }
                                    self.show_context_picker = false;
                                    self.context_query.clear();
                                }
                            }
                        });
                });
        }

        // Compute Main Input Box rect first (leaving room for To Do panel above it)
        let todo_top_y = cur_y + 2.0;
        let box_top_y = cur_y + 2.0 + todo_h;
        let box_rect = Rect::from_min_max(
            Pos2::new(hdr_rect.left() + 10.0, box_top_y),
            Pos2::new(
                hdr_rect.right() - 10.0,
                (hdr_rect.top() + total_h - 10.0).max(box_top_y + 60.0),
            ),
        );

        // 5b. `/` Slash-command popup (`/agent`, `/model`) wrapping behind input box
        // Lower half sits behind the input box (blank); upper visible half holds commands
        // with a 2px gap above the input box's upper border.
        if self.draft.starts_with('/') && !self.draft.contains('\n') {
            let cmd = self.draft.trim().to_lowercase();
            let show_modes = cmd == "/agent" || cmd.starts_with("/agent ");
            let show_models = cmd == "/model" || cmd.starts_with("/model ");
            let item_count = if show_modes {
                3
            } else if show_models {
                ac.ai_config.models.len().max(1)
            } else {
                let mut c = 0usize;
                if "/agent".starts_with(&cmd) || cmd == "/" {
                    c += 1;
                }
                if "/model".starts_with(&cmd) || cmd == "/" {
                    c += 1;
                }
                if "/new".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/compress".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/clear".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/help".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/fix".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/explain".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/refactor".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/test".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/review".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/enable".starts_with(&cmd) || cmd == "/" { c += 1; }
                if "/disable".starts_with(&cmd) || cmd == "/" { c += 1; }
                c.max(1)
            };
            let cmds_h = (31.0 + item_count as f32 * 22.0) * 1.3;
            let pop_rect = Rect::from_min_max(
                Pos2::new(
                    box_rect.left() + box_rect.width() * 0.0075,
                    (box_rect.top() - 5.0 - cmds_h).max(hdr_rect.bottom()),
                ),
                Pos2::new(
                    box_rect.right() - box_rect.width() * 0.0075,
                    box_rect.bottom(),
                ),
            );
            // Paint outer popup container with exact input-box width and bottom edge
            ui.painter().rect(
                pop_rect,
                Rounding::same(10.0),
                pal.bg_popup,
                Stroke::new(1.0_f32, pal.border_strong),
            );
            let cmds_rect = Rect::from_min_max(
                Pos2::new(pop_rect.left() + 8.0, pop_rect.top() + 6.0),
                Pos2::new(
                    pop_rect.right() - 8.0,
                    (box_rect.top() - 5.0).max(pop_rect.top() + 26.0),
                ),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(cmds_rect), |ui| {
                ui.set_clip_rect(cmds_rect);
                egui::ScrollArea::vertical()
                    .id_salt("slash_cmds_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                if show_modes {
                    ui.label(
                        RichText::new("Select Mode")
                            .size(10.0)
                            .strong()
                            .color(pal.text_dim),
                    );
                    ui.add_space(3.0);
                    for m in [AgentMode::Chat, AgentMode::Plan, AgentMode::Agent] {
                        let active = self.mode == m;
                        let lbl = if active { format!("★ {} — {}", m.label(), m.description()) } else { format!("{} — {}", m.label(), m.description()) };
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(lbl).size(11.0).color(pal.text_primary),
                            )
                            .clicked()
                        {
                            self.mode = m;
                            self.draft.clear();
                        }
                    }
                } else if show_models {
                    ui.label(
                        RichText::new("Select Model")
                            .size(10.0)
                            .strong()
                            .color(pal.text_dim),
                    );
                    ui.add_space(3.0);
                    if ac.ai_config.models.is_empty() {
                        ui.label(
                            RichText::new("Add models in Settings → AI Providers")
                                .size(10.5)
                                .color(pal.text_muted),
                        );
                    } else {
                        for (idx, m) in ac.ai_config.models.iter().enumerate() {
                            let active = ac.ai_config.active_idx == Some(idx);
                            let lbl = if active { format!("★ {} ({})", short_model_name(&m.model), m.provider) } else { format!("{} ({})", short_model_name(&m.model), m.provider) };
                            if ui
                                .selectable_label(
                                    false,
                                    RichText::new(lbl).size(11.0).color(pal.text_primary),
                                )
                                .clicked()
                            {
                                ac.ai_config.active_idx = Some(idx);
                                ac.ai_config.save();
                                self.draft.clear();
                            }
                        }
                    }
                } else {
                    ui.label(
                        RichText::new("Commands")
                            .size(10.0)
                            .strong()
                            .color(pal.text_dim),
                    );
                    ui.add_space(3.0);
                    if "/agent".starts_with(&cmd) || cmd == "/" {
                        if ui
                            .selectable_label(
                                false,
                                RichText::new("/agent  — Switch mode (Chat / Plan / Agent)")
                                    .size(11.0)
                                    .color(pal.text_primary),
                            )
                            .clicked()
                        {
                            self.draft = "/agent".to_string();
                        }
                    }
                    if "/model".starts_with(&cmd) || cmd == "/" {
                        if ui
                            .selectable_label(
                                false,
                                RichText::new("/model  — Choose AI model")
                                    .size(11.0)
                                    .color(pal.text_primary),
                            )
                            .clicked()
                        {
                            self.draft = "/model".to_string();
                        }
                    }
                    for (slash, desc, fill) in [
                        ("/new", "Start a new chat", "/new"),
                        ("/compress", "Compact chat & start new with context", "/compress"),
                        ("/clear", "Clear chat history", "/clear"),
                        ("/help", "Show available commands", "/help"),
                        ("/fix", "Fix errors in the active file", "Fix all errors and issues in the currently open file."),
                        ("/explain", "Explain the active file", "Explain what the currently open file does step by step."),
                        ("/refactor", "Refactor and clean up code", "Refactor the currently open file for clarity and maintainability without changing behavior."),
                        ("/test", "Write unit tests for active file", "Write unit tests covering the main functions and edge cases in the currently open file."),
                        ("/review", "Review code for bugs", "Review the currently open file for bugs, edge cases, and potential improvements."),
                        ("/enable allow mode", "Auto-approve edits", "/enable allow mode"),
                        ("/disable allow mode", "Require approval for edits", "/disable allow mode"),
                    ] {
                        let key = slash.split_whitespace().next().unwrap_or(slash);
                        if slash.starts_with(&cmd) || key.starts_with(&cmd) || cmd == "/" {
                            if ui
                                .selectable_label(
                                    false,
                                    RichText::new(format!("{slash}  — {desc}"))
                                        .size(11.0)
                                        .color(pal.text_primary),
                                )
                                .clicked()
                            {
                                self.draft = fill.to_string();
                            }
                        }
                    }
                }
            });
                });
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.draft.clear();
            }
        }

        // To Do panel, kept directly above the composer.
        if !self.todo_items.is_empty() {
            let target = if self.todo_collapsed { 0.0 } else { 1.0 };
            self.todo_anim += (target - self.todo_anim) * 0.22;
            if (target - self.todo_anim).abs() > 0.01 {
                ctx.request_repaint();
            } else {
                self.todo_anim = target;
            }
            let content_h = (self.todo_items.len() as f32 * 21.0).min(120.0);
            let todo_rect = Rect::from_min_max(
                Pos2::new(hdr_rect.left() + 10.0, todo_top_y),
                Pos2::new(
                    hdr_rect.right() - 10.0,
                    (todo_top_y + 25.0 + content_h * self.todo_anim).min(box_rect.top() - 4.0).max(todo_top_y + 25.0),
                ),
            );
            let header_rect =
                Rect::from_min_size(todo_rect.min, Vec2::new(todo_rect.width(), 25.0));
            ui.painter()
                .rect_filled(todo_rect, Rounding::same(6.0), pal.bg_popup);
            let header = ui
                .allocate_new_ui(egui::UiBuilder::new().max_rect(header_rect), |ui| {
                    ui.horizontal(|ui| {
                        let (ar, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                        draw_chevron(ui, ar.center(), self.todo_anim > 0.5, pal.text_dim);
                        ui.label(
                            RichText::new("To Do")
                                .size(10.5)
                                .strong()
                                .color(pal.text_muted),
                        );
                    })
                    .response
                })
                .inner
                .interact(Sense::click());
            if header.clicked() {
                self.todo_collapsed = !self.todo_collapsed;
            }
            if todo_rect.height() > 27.0 {
                let list_rect = Rect::from_min_max(
                    Pos2::new(todo_rect.left() + 8.0, todo_rect.top() + 24.0),
                    todo_rect.max,
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                    ui.set_clip_rect(list_rect);
                    ui.vertical(|ui| {
                        for (task, done) in &mut self.todo_items {
                            ui.horizontal(|ui| {
                                ui.checkbox(done, "");
                                ui.label(RichText::new(task.as_str()).size(10.5).color(if *done {
                                    pal.text_dim
                                } else {
                                    pal.text_primary
                                }));
                            });
                        }
                    });
                });
            }
        }

        // 6. Main Input Box & Continue-style InputToolbar
        let mut send_now = false;
        ui.painter().rect(
            box_rect,
            Rounding::same(10.0),
            pal.bg_input,
            Stroke::new(1.0_f32, pal.border_strong),
        );
        let box_inner = Rect::from_min_max(
            Pos2::new(box_rect.left() + 10.0, box_rect.top() + 7.0),
            Pos2::new(box_rect.right() - 10.0, box_rect.bottom() - 6.0),
        );
        let toolbar_h = 24.0;
        let text_area_rect = Rect::from_min_max(
            box_inner.min,
            Pos2::new(
                box_inner.right(),
                (box_inner.bottom() - toolbar_h - 4.0).max(box_inner.top() + 18.0),
            ),
        );
        let toolbar_rect = Rect::from_min_max(
            Pos2::new(box_inner.left(), box_inner.bottom() - toolbar_h),
            box_inner.max,
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(text_area_rect), |ui| {
            let input_id = Id::new("agent_chat_input");
            let te_h = text_area_rect.height().max(24.0);
            let te_resp = ScrollArea::vertical()
                .id_salt("agent_input_scroll")
                .max_height(te_h)
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut self.draft)
                            .id(input_id)
                            .desired_width(f32::INFINITY)
                            .desired_rows(1)
                            .frame(false)
                            .font(FontId::new(12.5, FontFamily::Proportional)),
                    )
                })
                .inner;
            if te_resp.has_focus()
                && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift && !i.modifiers.ctrl)
            {
                // Strip trailing newline inserted by multiline TextEdit on Enter
                if self.draft.ends_with('\n') {
                    self.draft.pop();
                }
                if self.draft.ends_with('\r') {
                    self.draft.pop();
                }
                send_now = true;
            }
        });
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(toolbar_rect), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                if icon_btn(
                    ui,
                    "new_chat",
                    "Attach files or images",
                    pal.text_muted,
                    pal.bg_hover,
                )
                .clicked()
                {
                    let mut dialog = rfd::FileDialog::new().set_title("Attach files or images");
                    if let Some(r) = ac.root {
                        dialog = dialog.set_directory(r);
                    }
                    if let Some(paths) = dialog.pick_files() {
                        for p in paths {
                            if !self.attached_files.contains(&p) {
                                self.attached_files.push(p);
                            }
                        }
                    }
                }

                // Subtle read-only badge showing current model / mode
                let cur_model_label = ac
                    .ai_config
                    .active_model()
                    .map(|m| short_model_name(&m.model))
                    .unwrap_or_else(|| "No model".to_string());
                ui.label(
                    RichText::new(format!("{} · {}", self.mode.label(), cur_model_label))
                        .size(10.0)
                        .color(pal.text_dim),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if has_running {
                        if send_stop_btn(ui, true, ac.accent, pal.text_bright)
                            .on_hover_text("Stop (Ctrl+Backspace)")
                            .clicked()
                        {
                            self.stop_generation();
                        }
                    } else if send_stop_btn(ui, false, ac.accent, pal.text_bright)
                        .on_hover_text("Send (Enter)")
                        .clicked()
                    {
                        send_now = true;
                    }
                });
            });
        });

        if send_now && !has_running {
            let raw_trim = self.draft.trim().to_string();
            let trimmed = raw_trim.to_lowercase();
            if trimmed == "/model" || trimmed == "/agent" {
                // Keep slash command popup open showing models/modes instead of sending to AI
                self.draft = trimmed;
            } else if trimmed == "/new" || trimmed == "/clear" {
                self.new_session();
            } else if trimmed == "/compress" {
                self.compact_conversation();
                self.draft.clear();
            } else if trimmed == "/help" {
                let id = self.alloc_id();
                let mut msg = AgentMessage::assistant(id);
                msg.content = "**Slash commands**\n- `/new` / `/clear` — Start a new chat\n- `/compress` — Compact chat history\n- `/agent [chat|plan|agent]` — Switch mode\n- `/model [name]` — Choose AI model\n- `/enable allow mode` — Turn auto-approve ON\n- `/disable allow mode` — Turn auto-approve OFF\n- `/help` — Show this help".to_string();
                self.messages.push(msg);
                self.draft.clear();
            } else if trimmed == "/enable allow mode" {
                self.auto_approve_edits = true;
                self.draft.clear();
                self.pending_actions.push(AgentAction::Notify("Auto-approve mode enabled.".to_string()));
            } else if trimmed == "/disable allow mode" {
                self.auto_approve_edits = false;
                self.draft.clear();
                self.pending_actions.push(AgentAction::Notify("Auto-approve mode disabled.".to_string()));
            } else if let Some(rest) = trimmed.strip_prefix("/agent ") {
                match rest.trim() {
                    "chat" => { self.mode = AgentMode::Chat; self.draft.clear(); }
                    "plan" => { self.mode = AgentMode::Plan; self.draft.clear(); }
                    "agent" => { self.mode = AgentMode::Agent; self.draft.clear(); }
                    _ => { self.draft = "/agent".to_string(); }
                }
            } else if let Some(rest) = trimmed.strip_prefix("/model ") {
                let needle = rest.trim();
                if let Some(idx) = ac.ai_config.models.iter().position(|m| {
                    m.model.to_lowercase().contains(needle)
                        || m.provider.to_lowercase().contains(needle)
                }) {
                    ac.ai_config.active_idx = Some(idx);
                    ac.ai_config.save();
                    self.draft.clear();
                } else {
                    self.draft = "/model".to_string();
                }
            } else {
                let prompt = self.draft.clone();
                self.submit_prompt(prompt, ac);
            }
        }
    }
}

fn parse_todo_block(text: &str) -> Option<Vec<(String, bool)>> {
    let start = text.find("```todo")? + "```todo".len();
    let rest = &text[start..];
    let end = rest.find("```")?;
    let items: Vec<_> = rest[..end]
        .lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches(['-', '*', ' ']).trim();
            if let Some(task) = line.strip_prefix("[ ]") {
                Some((task.trim().to_string(), false))
            } else if let Some(task) = line
                .strip_prefix("[x]")
                .or_else(|| line.strip_prefix("[X]"))
            {
                Some((task.trim().to_string(), true))
            } else {
                None
            }
        })
        .filter(|(task, _)| !task.is_empty())
        .collect();
    Some(items)
}

fn build_system_prompt(
    mode: AgentMode,
    root: Option<&Path>,
    active_file: Option<&Path>,
    show_hidden: bool,
    use_native_tools: bool,
) -> String {
    let ws = root
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(no folder open)".to_string());
    let af = active_file
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(none)".to_string());
    let workspace_tree = root
        .map(|r| format_workspace_tree(r, show_hidden))
        .unwrap_or_else(|| "(no folder open)".to_string());

    let mode_rules = match mode {
        AgentMode::Chat => {
            "You are in Chat mode. Answer concisely and clearly. Use fenced code blocks with language tags (e.g. ```python). No tools are enabled in this mode."
        }
        AgentMode::Plan => {
            "You are in Plan mode. Inspect the codebase using read-only tools and formulate a clear plan. Do NOT modify files or run commands."
        }
        AgentMode::Agent => {
            "You are in Agent mode inside a code editor. Inspect before editing, prefer single_find_and_replace for targeted edits and create_new_file/edit_existing_file for new or full-file rewrites, and call your tools directly to create files, create folders, edit code, delete items, and run commands instead of asking the user to do them manually. Never guess file contents or claim an action succeeded if a tool returned an error. The terminal runs Windows cmd.exe, not bash."
        }
    };

    let tool_spec = if mode == AgentMode::Chat || use_native_tools {
        ""
    } else {
        r#"

<tool_use_instructions>
To call a tool, output a ```tool code block in EXACTLY this format:
```tool
TOOL_NAME: create_folder
BEGIN_ARG: path
Hello
END_ARG
```
Rules:
1. Only call ONE tool per block. Put tool blocks at the end of your response and stop.
2. Paths may be relative to the workspace root.
3. Tools & arguments:
   - read_file: path
   - read_file_range: path, start_line, end_line
   - read_currently_open_file: (no args)
   - ls: path (optional)
   - grep_search: query, path (optional)
   - file_glob_search: pattern
   - view_diff: (no args)
   - create_new_file: path, contents
   - create_folder: path
   - delete_file: path
   - delete_folder: path
   - rename_path: old_path, new_path
   - single_find_and_replace: path, old_string, new_string
   - edit_existing_file: path, contents
   - run_terminal_command: command
4. Never guess file contents — use read_file or grep_search first.
5. Include every required argument. Never put markdown fences around text inside BEGIN_ARG/END_ARG.
</tool_use_instructions>"#
    };

    format!(
        "You are an expert AI coding assistant.\nWorkspace: {ws}\nActive file: {af}\n\nWorkspace structure (partial, use tools to inspect more):\n{workspace_tree}\n\n{mode_rules}{tool_spec}"
    )
}

fn build_tool_schemas(mode: AgentMode) -> Vec<Value> {
    let fn_def = |name: &str, desc: &str, props: Value, required: Vec<&str>| {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": desc,
                "parameters": {
                    "type": "object",
                    "properties": props,
                    "required": required,
                }
            }
        })
    };
    let mut tools = vec![
        fn_def(
            "todo_update",
            "Create or replace the visible To Do list for the current request. Always call this tool when the user asks for tasks, a plan, or work that has multiple steps. Pass every task and its current completion state.",
            json!({ "items": { "type": "array", "items": { "type": "object", "properties": { "task": { "type": "string" }, "done": { "type": "boolean" } }, "required": ["task", "done"] } } }),
            vec!["items"],
        ),
        fn_def(
            "read_file",
            "Read the full contents of a file in the workspace.",
            json!({ "path": { "type": "string", "description": "File path relative to workspace or absolute" } }),
            vec!["path"],
        ),
        fn_def(
            "read_file_range",
            "Read a range of lines from a file.",
            json!({
                "path": { "type": "string" },
                "start_line": { "type": "integer" },
                "end_line": { "type": "integer" }
            }),
            vec!["path", "start_line", "end_line"],
        ),
        fn_def(
            "read_currently_open_file",
            "Read the file currently active in the editor.",
            json!({}),
            vec![],
        ),
        fn_def(
            "ls",
            "List entries in a directory.",
            json!({ "path": { "type": "string", "description": "Directory path (defaults to workspace root)" } }),
            vec![],
        ),
        fn_def(
            "grep_search",
            "Search for text across files in the workspace.",
            json!({
                "query": { "type": "string" },
                "path": { "type": "string", "description": "Optional directory to scope search" }
            }),
            vec!["query"],
        ),
        fn_def(
            "file_glob_search",
            "Find files matching a glob or substring pattern.",
            json!({ "pattern": { "type": "string" } }),
            vec!["pattern"],
        ),
        fn_def(
            "view_diff",
            "Show unstaged git diff in the workspace.",
            json!({}),
            vec![],
        ),
    ];
    if mode == AgentMode::Agent {
        tools.extend([
            fn_def(
                "create_folder",
                "Create a folder (including missing parent folders).",
                json!({ "path": { "type": "string", "description": "Folder path relative to workspace or absolute" } }),
                vec!["path"],
            ),
            fn_def(
                "create_new_file",
                "Create a new file with the given contents (overwrites if it exists).",
                json!({
                    "path": { "type": "string" },
                    "contents": { "type": "string" }
                }),
                vec!["path", "contents"],
            ),
            fn_def(
                "edit_existing_file",
                "Replace the full contents of an existing file.",
                json!({
                    "path": { "type": "string" },
                    "contents": { "type": "string" }
                }),
                vec!["path", "contents"],
            ),
            fn_def(
                "single_find_and_replace",
                "Replace one exact occurrence of old_string with new_string in a file.",
                json!({
                    "path": { "type": "string" },
                    "old_string": { "type": "string" },
                    "new_string": { "type": "string" }
                }),
                vec!["path", "old_string", "new_string"],
            ),
            fn_def(
                "delete_file",
                "Delete a file from disk.",
                json!({ "path": { "type": "string" } }),
                vec!["path"],
            ),
            fn_def(
                "delete_folder",
                "Recursively delete a folder from disk.",
                json!({ "path": { "type": "string" } }),
                vec!["path"],
            ),
            fn_def(
                "rename_path",
                "Rename or move a file or folder.",
                json!({
                    "old_path": { "type": "string" },
                    "new_path": { "type": "string" }
                }),
                vec!["old_path", "new_path"],
            ),
            fn_def(
                "run_terminal_command",
                "Run a shell command in the workspace using Windows cmd.exe.",
                json!({ "command": { "type": "string" } }),
                vec!["command"],
            ),
        ]);
    }
    tools
}

fn parse_json_args_map(args_json: &str) -> HashMap<String, String> {
    parse_json_args_map_strict(args_json).0
}

fn parse_json_args_map_strict(args_json: &str) -> (HashMap<String, String>, Option<String>) {
    let mut map = HashMap::new();
    let trimmed = args_json.trim();
    if trimmed.is_empty() {
        return (map, None);
    }
    let val = match serde_json::from_str::<Value>(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return (
                map,
                Some(format!(
                    "Invalid JSON arguments ({e}). Retry the tool call with valid JSON."
                )),
            );
        }
    };
    if let Some(obj) = val.as_object() {
        for (k, v) in obj {
            let s = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            map.insert(k.clone(), s);
        }
    }
    (map, None)
}

fn model_cache_key(model: &AiModel) -> String {
    format!("{}::{}", model.provider, model.model)
}

fn make_session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("editor-{nanos:x}")
}

fn format_workspace_tree(root: &Path, show_hidden: bool) -> String {
    fn visit(dir: &Path, root: &Path, depth: usize, show_hidden: bool, out: &mut Vec<String>) {
        if depth >= 4 || out.len() >= 160 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
        for entry in entries {
            if out.len() >= 160 {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(
                name.as_str(),
                ".git" | "target" | "node_modules" | "__pycache__" | ".venv" | "dist"
            ) || (!show_hidden && name.starts_with('.'))
            {
                continue;
            }
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let is_dir = path.is_dir();
            out.push(format!(
                "{}{} {}",
                "  ".repeat(depth),
                if is_dir { "📁" } else { "📄" },
                rel
            ));
            if is_dir {
                visit(&path, root, depth + 1, show_hidden, out);
            }
        }
    }

    let mut lines = Vec::new();
    visit(root, root, 0, show_hidden, &mut lines);
    if lines.is_empty() {
        "(empty or unreadable workspace)".to_string()
    } else {
        lines.join("\n")
    }
}

/// Parses Continue-style ```` ```tool ... ``` ```` blocks out of the assistant response.
/// Handles nested markdown fences inside `contents:` so blocks are never truncated early.
fn extract_tool_calls(raw: &str) -> (String, Vec<(String, HashMap<String, String>)>) {
    let (without_xml, mut calls) = extract_xml_tool_calls(raw);
    let mut cleaned = String::new();
    let mut rest = without_xml.as_str();

    while let Some(start) = rest.find("```tool") {
        let after_marker = &rest[start + 7..];
        let Some(nl) = after_marker.find('\n') else {
            break;
        };
        let header_tail = after_marker[..nl].trim();
        if !header_tail.is_empty() && header_tail != "call" {
            // Not a tool block (e.g. ```toml)
            cleaned.push_str(&rest[..start + 7 + nl + 1]);
            rest = &after_marker[nl + 1..];
            continue;
        }
        cleaned.push_str(&rest[..start]);
        let body_start = &after_marker[nl + 1..];

        // Track nested code fences so e.g. ```python inside contents doesn't close the tool block
        let mut depth: i32 = 0;
        let mut close_byte: Option<usize> = None;
        let mut offset = 0usize;
        for line in body_start.split_inclusive('\n') {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                if trimmed == "```" {
                    if depth == 0 {
                        close_byte = Some(offset);
                        break;
                    } else {
                        depth -= 1;
                    }
                } else {
                    depth += 1;
                }
            }
            offset += line.len();
        }
        let end = close_byte.unwrap_or(body_start.len());
        let block = &body_start[..end];
        if let Some(parsed) = parse_tool_block(block) {
            calls.push(parsed);
        }
        if let Some(cb) = close_byte {
            let after_close = &body_start[cb..];
            let skip = after_close
                .find('\n')
                .map(|i| i + 1)
                .unwrap_or(after_close.len());
            rest = &after_close[skip..];
        } else {
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);
    (cleaned.trim().to_string(), calls)
}

fn extract_xml_tool_calls(raw: &str) -> (String, Vec<(String, HashMap<String, String>)>) {
    let mut cleaned = String::new();
    let mut calls = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find("<tool_call>") {
        let after_open = &rest[start + "<tool_call>".len()..];
        let Some(end) = after_open.find("</tool_call>") else {
            cleaned.push_str(rest);
            return (cleaned, calls);
        };
        cleaned.push_str(&rest[..start]);
        let body = &after_open[..end];
        if let Some(call) = parse_xml_tool_call(body) {
            calls.push(call);
        } else {
            cleaned
                .push_str(&rest[start..start + "<tool_call>".len() + end + "</tool_call>".len()]);
        }
        rest = &after_open[end + "</tool_call>".len()..];
    }
    cleaned.push_str(rest);
    (cleaned, calls)
}

fn parse_xml_tool_call(body: &str) -> Option<(String, HashMap<String, String>)> {
    let mut name = None;
    let mut args = HashMap::new();
    let leading = body.trim_start();
    let name_end = leading.find('<').unwrap_or(leading.len());
    let bare_name = leading[..name_end].trim();
    if is_known_tool(bare_name) {
        name = Some(bare_name.to_string());
    }
    let mut rest = &leading[name_end..];
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let Some(tag_end) = rest.find('>') else { break };
        let tag = rest[..tag_end].trim();
        rest = &rest[tag_end + 1..];
        if let Some(tool_name) = tag.strip_prefix("function=") {
            let tool_name = tool_name.trim().trim_end_matches('/').trim();
            if is_known_tool(tool_name) {
                name = Some(tool_name.to_string());
            }
        } else if let Some(arg_name) = tag.strip_prefix("parameter=") {
            let arg_name = arg_name.trim().trim_end_matches('/').trim();
            let close = format!("</parameter>");
            if let Some(value_end) = rest.find(&close) {
                args.insert(arg_name.to_string(), rest[..value_end].trim().to_string());
                rest = &rest[value_end + close.len()..];
            }
        } else if tag == "arg_key" {
            if let Some(key_end) = rest.find("</arg_key>") {
                let arg_name = rest[..key_end].trim().to_string();
                rest = rest[key_end + "</arg_key>".len()..].trim_start();
                if let Some(value_start) = rest.strip_prefix("<arg_value>") {
                    if let Some(value_end) = value_start.find("</arg_value>") {
                        args.insert(arg_name, value_start[..value_end].trim().to_string());
                        rest = &value_start[value_end + "</arg_value>".len()..];
                    }
                }
            }
        } else if matches!(
            tag,
            "path"
                | "filepath"
                | "file"
                | "contents"
                | "content"
                | "old_path"
                | "new_path"
                | "query"
                | "pattern"
                | "command"
                | "old_string"
                | "new_string"
                | "start_line"
                | "end_line"
        ) {
            let close = format!("</{tag}>");
            if let Some(value_end) = rest.find(&close) {
                args.insert(tag.to_string(), rest[..value_end].trim().to_string());
                rest = &rest[value_end + close.len()..];
            }
        } else if tag == "arg_value" {
            if let Some(value_end) = rest.find("</arg_value>") {
                args.insert(
                    "arg value".to_string(),
                    rest[..value_end].trim().to_string(),
                );
                rest = &rest[value_end + "</arg_value>".len()..];
            }
        }
    }
    name.map(|name| (name, args))
}

fn strip_inner_code_fence(s: &str) -> String {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let after_lang = rest.split_once('\n').map(|(_, r)| r).unwrap_or(rest);
        after_lang
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(after_lang)
            .trim_end()
            .to_string()
    } else {
        s.to_string()
    }
}

fn parse_tool_block(block: &str) -> Option<(String, HashMap<String, String>)> {
    let trimmed_block = block.trim();
    if trimmed_block.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed_block) {
            if let Some(n) = v
                .get("name")
                .or_else(|| v.get("tool"))
                .or_else(|| v.get("function").and_then(|f| f.get("name")))
                .and_then(|x| x.as_str())
            {
                let mut args = HashMap::new();
                let arg_obj = v
                    .get("arguments")
                    .or_else(|| v.get("args"))
                    .or_else(|| v.get("parameters"))
                    .or_else(|| v.get("function").and_then(|f| f.get("arguments")));
                if let Some(obj) = arg_obj.and_then(|a| a.as_object()) {
                    for (k, val) in obj {
                        let s = val
                            .as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| val.to_string());
                        args.insert(k.clone(), s);
                    }
                } else if let Some(s) = arg_obj.and_then(|a| a.as_str()) {
                    args = parse_json_args_map(s);
                }
                if !n.trim().is_empty() {
                    return Some((n.trim().to_string(), args));
                }
            }
        }
    }
    let mut name = String::new();
    let mut args = HashMap::new();
    let mut cur_arg: Option<String> = None;
    let mut cur_val = Vec::new();

    for line in block.lines() {
        let t = line.trim_end_matches('\r');
        let trimmed = t.trim();
        if cur_arg.is_none() {
            if let Some(rest) = trimmed.strip_prefix("TOOL_NAME:") {
                name = rest.trim().to_string();
                continue;
            }
            // Accept the compact format commonly emitted by models, such as
            // `create_folder: path` followed by a BEGIN_ARG block.
            if name.is_empty() {
                if let Some((candidate, _)) = trimmed.split_once(':') {
                    let candidate = candidate.trim();
                    if is_known_tool(candidate) {
                        name = candidate.to_string();
                        continue;
                    }
                }
            }
            if let Some(rest) = trimmed.strip_prefix("BEGIN_ARG:") {
                cur_arg = Some(rest.trim().to_string());
                cur_val.clear();
                continue;
            }
            if name.is_empty() && !trimmed.is_empty() && !trimmed.contains(':') {
                // Loose model format: first bare line is tool name (e.g. `create_new_file`)
                name = trimmed.to_string();
                continue;
            }
            if let Some((k, v)) = t.split_once(':') {
                let key = k.trim();
                if matches!(
                    key,
                    "path"
                        | "filepath"
                        | "file"
                        | "old_path"
                        | "new_path"
                        | "query"
                        | "pattern"
                        | "command"
                        | "old_string"
                        | "new_string"
                        | "start_line"
                        | "end_line"
                ) {
                    args.insert(key.to_string(), v.trim().to_string());
                    continue;
                }
                if matches!(key, "contents" | "content") {
                    cur_arg = Some(key.to_string());
                    cur_val.clear();
                    let first = v.trim();
                    if !first.is_empty() {
                        cur_val.push(first);
                    }
                    continue;
                }
            }
        } else if trimmed == "END_ARG" {
            if let Some(k) = cur_arg.take() {
                let raw_v = cur_val.join("\n");
                let cleaned = if k == "contents" || k == "content" {
                    strip_inner_code_fence(&raw_v)
                } else {
                    raw_v
                };
                args.insert(k, cleaned);
            }
            cur_val.clear();
        } else {
            cur_val.push(t);
        }
    }
    if let Some(k) = cur_arg.take() {
        let raw_v = cur_val.join("\n");
        let cleaned = if k == "contents" || k == "content" {
            strip_inner_code_fence(&raw_v)
        } else {
            raw_v
        };
        args.insert(k, cleaned);
    }
    if name.is_empty() {
        None
    } else {
        Some((name, args))
    }
}

fn is_known_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "read_file_range"
            | "read_currently_open_file"
            | "ls"
            | "grep_search"
            | "file_glob_search"
            | "view_diff"
            | "todo_update"
            | "create_new_file"
            | "create_folder"
            | "delete_file"
            | "delete_folder"
            | "rename_path"
            | "single_find_and_replace"
            | "edit_existing_file"
            | "run_terminal_command"
    )
}

fn validate_tool_call(name: &str, args: &HashMap<String, String>) -> Option<String> {
    let has_value = |key: &str| args.get(key).is_some_and(|v| !v.trim().is_empty());
    let has_path = has_value("path") || has_value("filepath") || has_value("file");
    let missing = match name {
        "read_file" | "create_folder" | "delete_file" | "delete_folder" => {
            (!has_path).then_some("path")
        }
        "read_file_range" => {
            if !has_path {
                Some("path")
            } else if !has_value("start_line") {
                Some("start_line")
            } else if !has_value("end_line") {
                Some("end_line")
            } else {
                None
            }
        }
        "grep_search" => {
            if !has_value("query") {
                Some("query")
            } else {
                None
            }
        }
        "file_glob_search" => {
            if !has_value("pattern") {
                Some("pattern")
            } else {
                None
            }
        }
        "create_new_file" | "edit_existing_file" => {
            if !has_path {
                Some("path")
            } else if !args.contains_key("contents") && !args.contains_key("content") {
                Some("contents")
            } else {
                None
            }
        }
        "rename_path" => {
            if !has_value("old_path") {
                Some("old_path")
            } else if !has_value("new_path") {
                Some("new_path")
            } else {
                None
            }
        }
        "single_find_and_replace" => {
            if !has_path {
                Some("path")
            } else if !args.contains_key("old_string") {
                Some("old_string")
            } else if !args.contains_key("new_string") {
                Some("new_string")
            } else {
                None
            }
        }
        "run_terminal_command" => {
            if !has_value("command") {
                Some("command")
            } else {
                None
            }
        }
        "todo_update" => {
            if !has_value("items") {
                Some("items")
            } else {
                None
            }
        }
        _ => None,
    };
    missing.map(|arg| format!("Tool `{name}` needs `{arg}`. No changes were made. Retry the call with all required arguments."))
}

fn normalize_tool_args(name: &str, args: &mut HashMap<String, String>) {
    if let (Some(key), Some(value)) = (args.get("arg_key").cloned(), args.get("arg_value").cloned())
    {
        let key = key
            .trim()
            .trim_matches(|ch| matches!(ch, '<' | '>' | '"' | '\''))
            .to_lowercase();
        if matches!(
            key.as_str(),
            "path" | "filepath" | "file" | "contents" | "content" | "command"
        ) {
            args.entry(key).or_insert(value);
        }
    }
    for key in ["path", "filepath", "file", "old_path", "new_path"] {
        if let Some(value) = args.get(key).cloned() {
            args.insert(key.to_string(), clean_model_path(&value));
        }
    }
    if !args.contains_key("path") {
        if let Some(value) = args.get("filepath").or_else(|| args.get("file")).cloned() {
            args.insert("path".to_string(), clean_model_path(&value));
        }
    }
    if !args.contains_key("path")
        && matches!(
            name,
            "read_file"
                | "read_file_range"
                | "create_new_file"
                | "edit_existing_file"
                | "create_folder"
                | "delete_file"
                | "delete_folder"
                | "single_find_and_replace"
        )
    {
        if let Some(value) = args
            .get("arg value")
            .or_else(|| args.get("arg_value"))
            .or_else(|| args.get("value"))
            .cloned()
        {
            args.insert("path".to_string(), clean_model_path(&value));
        }
    }
    let path_tool = matches!(
        name,
        "read_file"
            | "read_file_range"
            | "create_new_file"
            | "edit_existing_file"
            | "create_folder"
            | "delete_file"
            | "delete_folder"
            | "single_find_and_replace"
    );
    if path_tool && !args.get("path").is_some_and(|v| !v.trim().is_empty()) {
        let candidate = args.iter().find_map(|(key, value)| {
            let cleaned = clean_model_path(value);
            let path_like = Path::new(&cleaned).extension().is_some()
                || cleaned.contains('/')
                || cleaned.contains('\\');
            (path_like && !matches!(key.as_str(), "contents" | "content" | "command"))
                .then_some(cleaned)
        });
        if let Some(candidate) = candidate {
            args.insert("path".to_string(), candidate);
        }
    }
    if matches!(name, "create_new_file" | "edit_existing_file")
        && !args.contains_key("contents")
        && !args.contains_key("content")
    {
        if let Some((_, value)) = args.iter().find(|(key, value)| {
            !matches!(
                key.as_str(),
                "path" | "filepath" | "file" | "arg value" | "arg_value"
            ) && !value.trim().is_empty()
        }) {
            args.insert("contents".to_string(), value.clone());
        }
    }
}

fn clean_model_path(raw: &str) -> String {
    let mut value = raw.trim();
    for prefix in ["arg value:", "path:", "filepath:", "file:", "value:"] {
        if value
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        {
            value = value[prefix.len()..].trim();
            break;
        }
    }
    loop {
        let trimmed = value.trim();
        if trimmed.len() >= 2 {
            let first = trimmed.chars().next().unwrap();
            let last = trimmed.chars().last().unwrap();
            if (first == '"' && last == '"')
                || (first == '\'' && last == '\'')
                || (first == '`' && last == '`')
            {
                value = &trimmed[first.len_utf8()..trimmed.len() - last.len_utf8()];
                continue;
            }
        }
        return trimmed.to_string();
    }
}

fn is_readonly_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "read_file_range"
            | "read_currently_open_file"
            | "ls"
            | "grep_search"
            | "file_glob_search"
            | "view_diff"
            | "todo_update"
    )
}

fn is_tool_allowed_in_mode(name: &str, mode: AgentMode) -> bool {
    match mode {
        AgentMode::Chat => false,
        AgentMode::Plan => is_readonly_tool(name),
        AgentMode::Agent => true,
    }
}

fn normalize_path_with_ancestor(target: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(target) {
        return canon;
    }
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = target;
    loop {
        if let Ok(canon) = fs::canonicalize(cur) {
            let mut out = canon;
            for part in missing.into_iter().rev() {
                if part == ".." {
                    out.pop();
                } else if part != "." {
                    out.push(part);
                }
            }
            return out;
        }
        let Some(name) = cur.file_name() else {
            break;
        };
        missing.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            break;
        };
        if parent == cur {
            break;
        }
        cur = parent;
    }
    let mut out = PathBuf::new();
    for comp in target.components() {
        match comp {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn is_within_workspace(target: &Path, root: &Path) -> bool {
    let canon_root = normalize_path_with_ancestor(root);
    let canon_target = normalize_path_with_ancestor(target);
    canon_target.starts_with(&canon_root)
}

fn resolve_path(raw: &str, root: Option<&Path>) -> PathBuf {
    let p = PathBuf::from(raw.trim().trim_matches('"'));
    if p.is_absolute() {
        p
    } else if let Some(r) = root {
        r.join(p)
    } else {
        p
    }
}

fn make_rel(path: &Path, root: Option<&Path>) -> String {
    if let Some(r) = root {
        if let Ok(rel) = path.strip_prefix(r) {
            return rel.to_string_lossy().replace('\\', "/");
        }
    }
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

fn describe_tool_call(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
) -> (String, Option<PathBuf>) {
    let path_str = args
        .get("path")
        .or_else(|| args.get("filepath"))
        .or_else(|| args.get("file"))
        .cloned();
    let target = path_str.as_deref().map(|p| resolve_path(p, root));
    let summary = match name {
        "read_file"
        | "read_file_range"
        | "create_new_file"
        | "create_folder"
        | "delete_file"
        | "delete_folder"
        | "edit_existing_file"
        | "single_find_and_replace" => target
            .as_deref()
            .map(|p| make_rel(p, root))
            .unwrap_or_else(|| "(no path)".to_string()),
        "rename_path" => {
            let o = args.get("old_path").map(String::as_str).unwrap_or("");
            let n = args.get("new_path").map(String::as_str).unwrap_or("");
            format!("{o} -> {n}")
        }
        "ls" => path_str.unwrap_or_else(|| ".".to_string()),
        "grep_search" => format!(
            "\"{}\"",
            args.get("query").map(String::as_str).unwrap_or("")
        ),
        "file_glob_search" => args.get("pattern").cloned().unwrap_or_default(),
        "run_terminal_command" => {
            clip_chars(args.get("command").map(String::as_str).unwrap_or(""), 48)
        }
        "view_diff" => "git diff".to_string(),
        "todo_update" => "update todo list".to_string(),
        "read_currently_open_file" => "active editor file".to_string(),
        _ => String::new(),
    };
    (summary, target)
}

thread_local! {
    static PENDING_FILE_PROPOSAL: std::cell::RefCell<Option<PendingFileProposal>> =
        const { std::cell::RefCell::new(None) };
}

fn execute_tool(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
    active_file: Option<&Path>,
    active_content: Option<&str>,
    show_hidden: bool,
    workspace_sandbox: bool,
    cancel: &Arc<AtomicBool>,
) -> (bool, String, Option<ToolUndoInfo>, Option<PathBuf>, Option<PendingFileProposal>) {
    PENDING_FILE_PROPOSAL.with(|c| *c.borrow_mut() = None);
    let (ok, out, undo, reload) = execute_tool_inner(
        name,
        args,
        root,
        active_file,
        active_content,
        show_hidden,
        workspace_sandbox,
        cancel,
    );
    let prop = PENDING_FILE_PROPOSAL.with(|c| c.borrow_mut().take());
    (ok, out, undo, reload, prop)
}

fn execute_tool_inner(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
    active_file: Option<&Path>,
    active_content: Option<&str>,
    show_hidden: bool,
    workspace_sandbox: bool,
    cancel: &Arc<AtomicBool>,
) -> (bool, String, Option<ToolUndoInfo>, Option<PathBuf>) {
    if workspace_sandbox {
        if let Some(r) = root {
            let check_key = |k: &str| {
                if let Some(raw) = args.get(k) {
                    let p = resolve_path(raw, Some(r));
                    if !is_within_workspace(&p, r) {
                        return Some(format!(
                            "Blocked by Strict Workspace Sandbox: `{}` is outside the workspace.",
                            raw.trim()
                        ));
                    }
                }
                None
            };
            if matches!(
                name,
                "read_file"
                    | "read_file_range"
                    | "create_new_file"
                    | "edit_existing_file"
                    | "single_find_and_replace"
                    | "create_folder"
                    | "delete_file"
                    | "delete_folder"
                    | "ls"
            ) {
                if let Some(err) = check_key("path")
                    .or_else(|| check_key("filepath"))
                    .or_else(|| check_key("file"))
                {
                    return (false, err, None, None);
                }
            }
            if name == "rename_path" {
                if let Some(err) = check_key("old_path").or_else(|| check_key("new_path")) {
                    return (false, err, None, None);
                }
            }
        }
    }
    match name {
        "todo_update" => {
            let Some(raw) = args.get("items") else {
                return (false, "Missing `items` argument.".to_string(), None, None);
            };
            let Ok(values) = serde_json::from_str::<Vec<Value>>(raw) else {
                return (
                    false,
                    "`items` must be an array of task objects.".to_string(),
                    None,
                    None,
                );
            };
            let items: Vec<(String, bool)> = values
                .into_iter()
                .filter_map(|value| {
                    let task = value.get("task")?.as_str()?.trim();
                    if task.is_empty() {
                        return None;
                    }
                    Some((
                        task.to_string(),
                        value.get("done").and_then(Value::as_bool).unwrap_or(false),
                    ))
                })
                .collect();
            match serde_json::to_string(&items) {
                Ok(json) => (true, format!("TODO_ITEMS:{json}"), None, None),
                Err(e) => (
                    false,
                    format!("Could not encode todo items: {e}"),
                    None,
                    None,
                ),
            }
        }
        "read_currently_open_file" => match (active_file, active_content) {
            (Some(p), Some(c)) => (
                true,
                format!(
                    "File `{}`:\n{}",
                    make_rel(p, root),
                    clip_chars(c, MAX_TOOL_OUTPUT_CHARS)
                ),
                None,
                None,
            ),
            _ => (false, "No file is currently open.".to_string(), None, None),
        },
        "read_file" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            match fs::read_to_string(&path) {
                Ok(txt) => (true, clip_chars(&txt, MAX_TOOL_OUTPUT_CHARS), None, None),
                Err(e) => (
                    false,
                    format!("Failed to read {}: {e}", path.display()),
                    None,
                    None,
                ),
            }
        }
        "read_file_range" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let start: usize = args
                .get("start_line")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(1)
                .max(1);
            let end: usize = args
                .get("end_line")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(start.saturating_add(100));
            let path = resolve_path(p_raw, root);
            match fs::read_to_string(&path) {
                Ok(txt) => {
                    let lines: Vec<String> = txt
                        .lines()
                        .enumerate()
                        .filter(|(i, _)| i + 1 >= start && i + 1 <= end)
                        .map(|(i, l)| format!("{}: {l}", i + 1))
                        .collect();
                    (
                        true,
                        clip_chars(&lines.join("\n"), MAX_TOOL_OUTPUT_CHARS),
                        None,
                        None,
                    )
                }
                Err(e) => (
                    false,
                    format!("Failed to read {}: {e}", path.display()),
                    None,
                    None,
                ),
            }
        }
        "ls" => {
            let dir = args
                .get("path")
                .map(|p| resolve_path(p, root))
                .or_else(|| root.map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("."));
            match fs::read_dir(&dir) {
                Ok(entries) => {
                    let mut out: Vec<String> = entries
                        .filter_map(|e| e.ok())
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().to_string();
                            if !show_hidden && n.starts_with('.') {
                                return None;
                            }
                            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                            Some(if is_dir { format!("{n}/") } else { n })
                        })
                        .collect();
                    out.sort();
                    (true, out.join("\n"), None, None)
                }
                Err(e) => (
                    false,
                    format!("Failed to list {}: {e}", dir.display()),
                    None,
                    None,
                ),
            }
        }
        "grep_search" => {
            let Some(query) = args.get("query") else {
                return (false, "Missing `query` argument.".to_string(), None, None);
            };
            let base = args
                .get("path")
                .map(|p| resolve_path(p, root))
                .or_else(|| root.map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("."));
            let q = query.trim().to_lowercase();
            let mut hits = Vec::new();
            let mut files = Vec::new();
            collect_workspace_files(&base, show_hidden, 0, &mut files);
            for fp in files {
                if hits.len() >= 80 {
                    break;
                }
                if let Ok(txt) = fs::read_to_string(&fp) {
                    let rel = make_rel(&fp, root);
                    for (i, line) in txt.lines().enumerate() {
                        if line.to_lowercase().contains(&q) {
                            hits.push(format!("{rel}:{}: {}", i + 1, clip_chars(line.trim(), 140)));
                            if hits.len() >= 80 {
                                break;
                            }
                        }
                    }
                }
            }
            if hits.is_empty() {
                (true, format!("No matches found for `{query}`."), None, None)
            } else {
                (true, hits.join("\n"), None, None)
            }
        }
        "file_glob_search" => {
            let pattern = args
                .get("pattern")
                .map(|s| s.trim().to_lowercase())
                .unwrap_or_default();
            let base = root.unwrap_or_else(|| Path::new("."));
            let mut files = Vec::new();
            collect_workspace_files(base, show_hidden, 0, &mut files);
            let matches: Vec<String> = files
                .iter()
                .map(|p| make_rel(p, root))
                .filter(|rel| {
                    let low = rel.to_lowercase();
                    if pattern.is_empty() {
                        true
                    } else if pattern.starts_with("*.") {
                        low.ends_with(&pattern[1..])
                    } else {
                        low.contains(pattern.trim_matches('*'))
                    }
                })
                .take(100)
                .collect();
            (
                true,
                if matches.is_empty() {
                    "No matching files found.".to_string()
                } else {
                    matches.join("\n")
                },
                None,
                None,
            )
        }
        "view_diff" => {
            let base = root.unwrap_or_else(|| Path::new("."));
            match silent_command("git")
                .args(["diff", "--no-color"])
                .current_dir(base)
                .output()
            {
                Ok(out) => {
                    let txt = String::from_utf8_lossy(&out.stdout).to_string();
                    (
                        true,
                        if txt.trim().is_empty() {
                            "No unstaged git diff.".to_string()
                        } else {
                            clip_chars(&txt, MAX_TOOL_OUTPUT_CHARS)
                        },
                        None,
                        None,
                    )
                }
                Err(e) => (false, format!("Failed to run git diff: {e}"), None, None),
            }
        }
        "create_folder" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            match fs::create_dir_all(&path) {
                Ok(()) => (
                    true,
                    format!("Created folder {}", make_rel(&path, root)),
                    None,
                    Some(path),
                ),
                Err(e) => (false, format!("Failed to create folder: {e}"), None, None),
            }
        }
        "delete_file" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            let prev = fs::read_to_string(&path).ok();
            if prev.is_none() {
                return (false, format!("File not found: {}", make_rel(&path, root)), None, None);
            }
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let rel = make_rel(&path, root);
            PENDING_FILE_PROPOSAL.with(|c| {
                *c.borrow_mut() = Some(PendingFileProposal {
                    path: path.clone(),
                    proposed: None,
                    label: format!("Delete {rel}"),
                    snapshot_mtime: mtime,
                });
            });
            (
                true,
                format!("Proposed deleting {rel} (awaiting review)."),
                prev.map(|p| ToolUndoInfo {
                    path: path.clone(),
                    prev_content: Some(p),
                    undone: false,
                }),
                None,
            )
        }
        "delete_folder" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            if let Some(r) = root {
                if !is_within_workspace(&path, r) {
                    return (false, "Refusing to delete folder outside the workspace.".to_string(), None, None);
                }
                if normalize_path_with_ancestor(&path) == normalize_path_with_ancestor(r) {
                    return (false, "Refusing to delete the workspace root folder.".to_string(), None, None);
                }
            }
            match fs::remove_dir_all(&path) {
                Ok(()) => (
                    true,
                    format!("Deleted folder {}", make_rel(&path, root)),
                    None,
                    Some(path),
                ),
                Err(e) => (false, format!("Failed to delete folder: {e}"), None, None),
            }
        }
        "rename_path" => {
            let Some(old_raw) = args.get("old_path") else {
                return (
                    false,
                    "Missing `old_path` argument.".to_string(),
                    None,
                    None,
                );
            };
            let Some(new_raw) = args.get("new_path") else {
                return (
                    false,
                    "Missing `new_path` argument.".to_string(),
                    None,
                    None,
                );
            };
            let old_p = resolve_path(old_raw, root);
            let new_p = resolve_path(new_raw, root);
            if let Some(r) = root {
                if !is_within_workspace(&old_p, r) || !is_within_workspace(&new_p, r) {
                    return (false, "Refusing to rename paths outside the workspace.".to_string(), None, None);
                }
            }
            if let Some(parent) = new_p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::rename(&old_p, &new_p) {
                Ok(()) => (
                    true,
                    format!(
                        "Renamed {} -> {}",
                        make_rel(&old_p, root),
                        make_rel(&new_p, root)
                    ),
                    None,
                    Some(new_p),
                ),
                Err(e) => (false, format!("Failed to rename: {e}"), None, None),
            }
        }
        "create_new_file" | "edit_existing_file" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let contents = args
                .get("contents")
                .or_else(|| args.get("content"))
                .cloned()
                .unwrap_or_default();
            let path = resolve_path(p_raw, root);
            let prev = fs::read_to_string(&path).ok();
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let rel = make_rel(&path, root);
            let label = format!("{} {rel}", if prev.is_some() { "Edit" } else { "Create" });
            PENDING_FILE_PROPOSAL.with(|c| {
                *c.borrow_mut() = Some(PendingFileProposal {
                    path: path.clone(),
                    proposed: Some(contents.clone()),
                    label,
                    snapshot_mtime: mtime,
                });
            });
            (
                true,
                format!(
                    "Proposed {} {} ({} lines, awaiting review).",
                    if prev.is_some() { "updating" } else { "creating" },
                    rel,
                    contents.lines().count()
                ),
                Some(ToolUndoInfo {
                    path: path.clone(),
                    prev_content: prev,
                    undone: false,
                }),
                None,
            )
        }
        "single_find_and_replace" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let old_s = args.get("old_string").cloned().unwrap_or_default();
            let new_s = args.get("new_string").cloned().unwrap_or_default();
            let path = resolve_path(p_raw, root);
            let Ok(orig) = fs::read_to_string(&path) else {
                return (false, format!("Cannot read {}", path.display()), None, None);
            };
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let rel = make_rel(&path, root);
            match apply_find_and_replace(&orig, &old_s, &new_s) {
                Ok(updated) => {
                    PENDING_FILE_PROPOSAL.with(|c| {
                        *c.borrow_mut() = Some(PendingFileProposal {
                            path: path.clone(),
                            proposed: Some(updated),
                            label: format!("Replace in {rel}"),
                            snapshot_mtime: mtime,
                        });
                    });
                    (
                        true,
                        format!("Proposed edit to {rel} (awaiting review)."),
                        Some(ToolUndoInfo {
                            path: path.clone(),
                            prev_content: Some(orig),
                            undone: false,
                        }),
                        None,
                    )
                }
                Err(msg) => (false, msg, None, None),
            }
        }
        "run_terminal_command" => {
            let Some(cmd_str) = args.get("command") else {
                return (false, "Missing `command` argument.".to_string(), None, None);
            };
            let base = root.unwrap_or_else(|| Path::new("."));
            let mut child = match silent_command("cmd.exe")
                .args(["/C", cmd_str])
                .current_dir(base)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => return (false, format!("Command failed: {e}"), None, None),
            };
            let pid = child.id();
            let (out_tx, out_rx) = mpsc::channel();
            let (err_tx, err_rx) = mpsc::channel();
            const MAX_CMD_BYTES: u64 = 512 * 1024;
            if let Some(s) = child.stdout.take() {
                thread::spawn(move || {
                    let mut buf = Vec::new();
                    let _ = s.take(MAX_CMD_BYTES).read_to_end(&mut buf);
                    let _ = out_tx.send(buf);
                });
            } else {
                drop(out_tx);
            }
            if let Some(s) = child.stderr.take() {
                thread::spawn(move || {
                    let mut buf = Vec::new();
                    let _ = s.take(MAX_CMD_BYTES).read_to_end(&mut buf);
                    let _ = err_tx.send(buf);
                });
            } else {
                drop(err_tx);
            }
            let start = Instant::now();
            let timeout = Duration::from_secs(20);
            let exit_status = loop {
                if cancel.load(Ordering::Relaxed) {
                    let _ = silent_command("taskkill")
                        .args(["/T", "/F", "/PID", &pid.to_string()])
                        .output();
                    let _ = child.kill();
                    let _ = child.wait();
                    return (false, "Command canceled by user.".to_string(), None, None);
                }
                if start.elapsed() > timeout {
                    let _ = silent_command("taskkill")
                        .args(["/T", "/F", "/PID", &pid.to_string()])
                        .output();
                    let _ = child.kill();
                    let _ = child.wait();
                    return (
                        false,
                        "Command timed out after 20s and was terminated.".to_string(),
                        None,
                        None,
                    );
                }
                match child.try_wait() {
                    Ok(Some(status)) => break Some(status),
                    Ok(None) => thread::sleep(Duration::from_millis(25)),
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                }
            };
            let stdout_bytes = out_rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default();
            let stderr_bytes = err_rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default();
            let stdout = String::from_utf8_lossy(&stdout_bytes);
            let stderr = String::from_utf8_lossy(&stderr_bytes);
            let mut combined = String::new();
            if !stdout.trim().is_empty() {
                combined.push_str(&stdout);
            }
            if !stderr.trim().is_empty() {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(&stderr);
            }
            let ok = exit_status.map(|s| s.success()).unwrap_or(false);
            if combined.trim().is_empty() {
                combined = format!("Exited with code {:?}", exit_status.and_then(|s| s.code()));
            }
            (ok, clip_chars(&combined, MAX_TOOL_OUTPUT_CHARS), None, None)
        }
        _ => (false, format!("Unknown tool `{name}`."), None, None),
    }
}

fn apply_find_and_replace(orig: &str, old_s: &str, new_s: &str) -> Result<String, String> {
    if old_s.is_empty() {
        return Err("old_string must not be empty.".to_string());
    }
    // Strip BOM for matching and restore it when writing back (matching B:\pi edit-diff.ts).
    let (bom, body) = match orig.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", orig),
    };
    let uses_crlf = body.contains("\r\n");
    let norm_body = body.replace("\r\n", "\n").replace('\r', "\n");
    let norm_old = old_s.replace("\r\n", "\n").replace('\r', "\n");
    let norm_new = new_s.replace("\r\n", "\n").replace('\r', "\n");

    // 1. Exact match (with CRLF/LF normalized)
    let matches: Vec<usize> = norm_body.match_indices(&norm_old).map(|(i, _)| i).collect();
    if matches.len() > 1 {
        return Err(format!(
            "old_string matched {} locations. Include more surrounding context to make it unique.",
            matches.len()
        ));
    }
    if matches.len() == 1 {
        let updated_lf = norm_body.replacen(&norm_old, &norm_new, 1);
        let final_body = if uses_crlf {
            updated_lf.replace('\n', "\r\n")
        } else {
            updated_lf
        };
        return Ok(format!("{bom}{final_body}"));
    }

    // 2. Fuzzy line-based fallback (ignore trailing whitespace and Unicode quotes/dashes/spaces)
    let body_lines: Vec<&str> = norm_body.split('\n').collect();
    let old_lines: Vec<&str> = norm_old.split('\n').collect();
    if !old_lines.is_empty() && old_lines.len() <= body_lines.len() {
        let norm_line = |s: &str| -> String {
            s.trim_end()
                .chars()
                .map(|c| match c {
                    '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => '\'',
                    '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' => '"',
                    '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}'
                    | '\u{2212}' => '-',
                    '\u{00A0}' | '\u{2002}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => {
                        ' '
                    }
                    other => other,
                })
                .collect()
        };
        let target: Vec<String> = old_lines.iter().map(|l| norm_line(l)).collect();
        let hay: Vec<String> = body_lines.iter().map(|l| norm_line(l)).collect();
        let mut hits = Vec::new();
        for start in 0..=(hay.len() - target.len()) {
            if hay[start..start + target.len()] == target[..] {
                hits.push(start);
            }
        }
        if hits.len() > 1 {
            return Err(format!(
                "old_string matched {} locations (fuzzy). Include more surrounding context to make it unique.",
                hits.len()
            ));
        }
        if hits.len() == 1 {
            let start = hits[0];
            let mut out_lines: Vec<String> = Vec::with_capacity(body_lines.len());
            for l in &body_lines[..start] {
                out_lines.push((*l).to_string());
            }
            for l in norm_new.split('\n') {
                out_lines.push(l.to_string());
            }
            for l in &body_lines[start + target.len()..] {
                out_lines.push((*l).to_string());
            }
            let updated_lf = out_lines.join("\n");
            let final_body = if uses_crlf {
                updated_lf.replace('\n', "\r\n")
            } else {
                updated_lf
            };
            return Ok(format!("{bom}{final_body}"));
        }
    }

    Err("old_string not found in file. Read the file first and copy the exact lines.".to_string())
}

fn collect_workspace_files(dir: &Path, show_hidden: bool, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 || out.len() >= 400 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if matches!(
            name.as_str(),
            ".git" | "target" | "node_modules" | "__pycache__" | ".venv" | "dist"
        ) {
            continue;
        }
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let path = e.path();
        if path.is_dir() {
            collect_workspace_files(&path, show_hidden, depth + 1, out);
        } else {
            out.push(path);
            if out.len() >= 400 {
                return;
            }
        }
    }
}

fn group_action_verb(tools: &[ToolCallItem]) -> &'static str {
    if tools.iter().any(|t| t.status == ToolStatus::Running) {
        "Performing"
    } else if tools.iter().any(|t| t.status == ToolStatus::Generating) {
        "Generating"
    } else if tools
        .iter()
        .any(|t| t.status == ToolStatus::PendingApproval)
    {
        "Pending"
    } else if tools.iter().any(|t| t.status == ToolStatus::Done) {
        "Performed"
    } else {
        "Attempted"
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tool_call_card(
    ui: &mut egui::Ui,
    tc: &mut ToolCallItem,
    msg_id: u64,
    t: f32,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    action_approve: &mut Option<(u64, u64)>,
    action_reject: &mut Option<(u64, u64)>,
    action_undo: &mut Option<(u64, u64)>,
    pending_actions: &mut Vec<AgentAction>,
) {
    let is_active = matches!(tc.status, ToolStatus::Generating | ToolStatus::Running);
    let verb = match tc.status {
        ToolStatus::Generating => format!("Preparing{}", ellipsis_str(t)),
        ToolStatus::PendingApproval => "Needs approval".to_string(),
        ToolStatus::Running => format!("Running{}", ellipsis_str(t)),
        ToolStatus::Done => "Completed".to_string(),
        ToolStatus::Errored => "Failed".to_string(),
        ToolStatus::Canceled => "Canceled".to_string(),
    };
    let card_border = match tc.status {
        ToolStatus::PendingApproval => accent,
        ToolStatus::Running | ToolStatus::Generating => blend_alpha(accent, 0.7),
        ToolStatus::Errored => blend_alpha(theme::ACCENT_RED, 0.75),
        _ => pal.border,
    };

    let fr = Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(0.9_f32, card_border))
        .rounding(Rounding::same(7.0))
        .inner_margin(Margin::symmetric(9.0, 6.0))
        .outer_margin(Margin::symmetric(0.0, 2.5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let row = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                    let (ir, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                    match tc.status {
                        ToolStatus::Generating | ToolStatus::Running => {
                            draw_spinner(ui, ir.center(), 5.0, accent, t);
                        }
                        ToolStatus::PendingApproval => {
                            draw_blinking_dot(ui, ir.center(), accent, t, true);
                        }
                        ToolStatus::Done => {
                            let c = ir.center();
                            let s = Stroke::new(1.6_f32, theme::ACCENT_GREEN);
                            ui.painter().line_segment(
                                [c + Vec2::new(-3.5, 0.2), c + Vec2::new(-1.0, 3.0)],
                                s,
                            );
                            ui.painter().line_segment(
                                [c + Vec2::new(-1.0, 3.0), c + Vec2::new(3.8, -3.0)],
                                s,
                            );
                        }
                        ToolStatus::Errored | ToolStatus::Canceled => {
                            let c = ir.center();
                            let col = if tc.status == ToolStatus::Errored {
                                theme::ACCENT_RED
                            } else {
                                pal.text_dim
                            };
                            let s = Stroke::new(1.5_f32, col);
                            ui.painter().line_segment(
                                [c + Vec2::new(-3.0, -3.0), c + Vec2::new(3.0, 3.0)],
                                s,
                            );
                            ui.painter().line_segment(
                                [c + Vec2::new(3.0, -3.0), c + Vec2::new(-3.0, 3.0)],
                                s,
                            );
                        }
                    }

                    let (tr, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                    draw_tool_kind_icon(ui, tr.center(), &tc.name, pal.text_muted);

                    ui.label(
                        RichText::new(&tc.name)
                            .size(10.8)
                            .strong()
                            .color(pal.text_bright),
                    );
                    if let Some(tp) = tc.target_path.clone() {
                        let chip = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                let (fr, _) =
                                    ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                if matches!(tc.name.as_str(), "create_folder" | "delete_folder") {
                                    icons::draw_folder_icon(ui, fr.center(), accent);
                                } else {
                                    icons::draw_file_type_icon(ui, fr.center(), &tp);
                                }
                                ui.label(
                                    RichText::new(make_rel(&tp, root)).size(10.5).color(accent),
                                );
                            })
                            .response
                            .interact(Sense::click());
                        if chip.clicked() {
                            pending_actions.push(AgentAction::OpenFile(tp));
                        }
                    } else if !tc.summary.is_empty() {
                        let popup_id = ui.make_persistent_id(("tool_cmd_popup", msg_id, tc.id));
                        let resp = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("...")
                                        .size(10.5)
                                        .monospace()
                                        .color(pal.text_dim),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Click to view full command");
                        if resp.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(popup_id));
                        }
                        egui::popup_below_widget(
                            ui,
                            popup_id,
                            &resp,
                            egui::PopupCloseBehavior::CloseOnClickOutside,
                            |ui| {
                                ui.set_max_width(360.0);
                                ui.label(
                                    RichText::new(&tc.summary)
                                        .size(11.0)
                                        .monospace()
                                        .color(pal.text_primary),
                                );
                            },
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tc.status == ToolStatus::PendingApproval {
                            if small_pill_btn(ui, "Accept", accent, Color32::WHITE).clicked() {
                                *action_approve = Some((msg_id, tc.id));
                            }
                            if small_pill_btn(ui, "Reject", pal.bg_hover, pal.text_primary)
                                .clicked()
                            {
                                *action_reject = Some((msg_id, tc.id));
                            }
                        } else if let Some(u) = &tc.undo {
                            if !u.undone
                                && small_pill_btn(ui, "Undo", pal.bg_hover, pal.text_primary)
                                    .clicked()
                            {
                                *action_undo = Some((msg_id, tc.id));
                            } else if u.undone {
                                ui.label(RichText::new("Undone").size(9.8).color(pal.text_dim));
                            }
                        } else {
                            let vcol = match tc.status {
                                ToolStatus::Done => theme::ACCENT_GREEN,
                                ToolStatus::Errored => theme::ACCENT_RED,
                                ToolStatus::Running | ToolStatus::Generating => accent,
                                _ => pal.text_dim,
                            };
                            ui.label(RichText::new(&verb).size(9.8).color(vcol));
                        }
                    });
                })
                .response
                .interact(Sense::click());
            if row.clicked() && !tc.output.is_empty() {
                tc.expanded = !tc.expanded;
            }
            if tc.expanded && !tc.output.is_empty() {
                ui.add_space(4.0);
                Frame::none()
                    .fill(pal.bg_popup)
                    .rounding(Rounding::same(4.0))
                    .inner_margin(Margin::symmetric(6.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(clip_chars(&tc.output, 1600))
                                .monospace()
                                .size(10.2)
                                .color(pal.text_primary),
                        );
                    });
            }
        });

    if is_active {
        let r = fr.response.rect;
        let bar_y = r.bottom() - 2.0;
        let bar_w = (r.width() * 0.28).max(32.0);
        let travel = (r.width() - bar_w).max(1.0);
        let frac = ((t * 1.15) % 1.0 + 1.0) % 1.0;
        let x0 = r.left() + 6.0 + travel * frac * 0.92;
        let seg_r = Rect::from_min_max(
            Pos2::new(x0.min(r.right() - 8.0), bar_y),
            Pos2::new((x0 + bar_w).min(r.right() - 6.0), bar_y + 1.8),
        );
        ui.painter()
            .rect_filled(seg_r, Rounding::same(1.0), blend_alpha(accent, 0.85));
    }
}

fn draw_tool_kind_icon(ui: &egui::Ui, c: Pos2, name: &str, color: Color32) {
    let s = Stroke::new(1.25_f32, color);
    let p = ui.painter();
    match name {
        "run_terminal_command" => {
            p.line_segment([c + Vec2::new(-4.5, -2.8), c + Vec2::new(-1.5, 0.0)], s);
            p.line_segment([c + Vec2::new(-1.5, 0.0), c + Vec2::new(-4.5, 2.8)], s);
            p.line_segment([c + Vec2::new(0.0, 2.8), c + Vec2::new(4.2, 2.8)], s);
        }
        "grep_search" | "file_glob_search" => {
            p.circle_stroke(c + Vec2::new(-1.0, -1.0), 3.0, s);
            p.line_segment([c + Vec2::new(1.2, 1.2), c + Vec2::new(4.2, 4.2)], s);
        }
        "create_folder" | "delete_folder" | "ls" => {
            p.rect_stroke(
                Rect::from_center_size(c + Vec2::new(0.0, 0.8), Vec2::new(8.5, 6.2)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment([c + Vec2::new(-4.2, -2.3), c + Vec2::new(-1.0, -2.3)], s);
        }
        "delete_file" => {
            p.line_segment([c + Vec2::new(-4.0, -2.8), c + Vec2::new(4.0, -2.8)], s);
            p.rect_stroke(
                Rect::from_center_size(c + Vec2::new(0.0, 1.2), Vec2::new(6.0, 6.0)),
                Rounding::same(1.0),
                s,
            );
        }
        "edit_existing_file" | "single_find_and_replace" | "create_new_file" => {
            p.line_segment([c + Vec2::new(-3.8, 3.8), c + Vec2::new(3.5, -3.5)], s);
            p.line_segment([c + Vec2::new(-4.2, 4.2), c + Vec2::new(-1.8, 3.8)], s);
        }
        "rename_path" => {
            p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(4.0, 0.0)], s);
            p.line_segment([c + Vec2::new(1.5, -2.5), c + Vec2::new(4.0, 0.0)], s);
            p.line_segment([c + Vec2::new(1.5, 2.5), c + Vec2::new(4.0, 0.0)], s);
        }
        _ => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(7.2, 8.6)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment([c + Vec2::new(-2.0, -1.5), c + Vec2::new(2.0, -1.5)], s);
            p.line_segment([c + Vec2::new(-2.0, 1.5), c + Vec2::new(2.0, 1.5)], s);
        }
    }
}

fn draw_live_tool_pill(
    ui: &mut egui::Ui,
    label: &str,
    t: f32,
    pal: &theme::Palette,
    accent: Color32,
) {
    let fr = Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(0.9_f32, blend_alpha(accent, 0.65)))
        .rounding(Rounding::same(7.0))
        .inner_margin(Margin::symmetric(9.0, 6.0))
        .outer_margin(Margin::symmetric(0.0, 2.5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                draw_spinner(ui, sr.center(), 4.8, accent, t);
                ui.label(
                    RichText::new(format!("{label}{}", ellipsis_str(t)))
                        .size(10.8)
                        .color(pal.text_primary),
                );
            });
        });
    let r = fr.response.rect;
    let bar_w = (r.width() * 0.28).max(32.0);
    let travel = (r.width() - bar_w).max(1.0);
    let frac = ((t * 1.15) % 1.0 + 1.0) % 1.0;
    let x0 = r.left() + 6.0 + travel * frac * 0.92;
    let seg_r = Rect::from_min_max(
        Pos2::new(x0.min(r.right() - 8.0), r.bottom() - 2.0),
        Pos2::new((x0 + bar_w).min(r.right() - 6.0), r.bottom() - 0.2),
    );
    ui.painter()
        .rect_filled(seg_r, Rounding::same(1.0), blend_alpha(accent, 0.85));
}

enum MdSpan {
    Text {
        text: String,
        bold: bool,
        italic: bool,
        strike: bool,
    },
    Code(String),
    Link {
        label: String,
        target: String,
    },
}

fn push_md_text(out: &mut Vec<MdSpan>, buf: &mut String, bold: bool, italic: bool, strike: bool) {
    if !buf.is_empty() {
        out.push(MdSpan::Text {
            text: std::mem::take(buf),
            bold,
            italic,
            strike,
        });
    }
}

fn parse_md_spans(input: &str) -> Vec<MdSpan> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;
    let bytes = input.as_bytes();
    let len = bytes.len();

    while i < len {
        // Inline code: `...` or ``...``
        if bytes[i] == b'`' {
            let mut ticks = 0;
            while i + ticks < len && bytes[i + ticks] == b'`' {
                ticks += 1;
            }
            let delim = &input[i..i + ticks];
            if let Some(rel_end) = input[i + ticks..].find(delim) {
                push_md_text(&mut out, &mut buf, false, false, false);
                let code = &input[i + ticks..i + ticks + rel_end];
                out.push(MdSpan::Code(code.to_string()));
                i += ticks + rel_end + ticks;
                continue;
            }
        }

        // Link: [label](target)
        if bytes[i] == b'[' {
            if let Some(close_br) = input[i + 1..].find(']') {
                let after_br = i + 1 + close_br + 1;
                if bytes.get(after_br) == Some(&b'(') {
                    if let Some(close_paren) = input[after_br + 1..].find(')') {
                        let label = &input[i + 1..i + 1 + close_br];
                        let target = &input[after_br + 1..after_br + 1 + close_paren];
                        if !label.is_empty() && !target.trim().is_empty() {
                            push_md_text(&mut out, &mut buf, false, false, false);
                            out.push(MdSpan::Link {
                                label: label.to_string(),
                                target: target.trim().to_string(),
                            });
                            i = after_br + 1 + close_paren + 1;
                            continue;
                        }
                    }
                }
            }
        }

        // Bold + Italic: ***...***
        if input[i..].starts_with("***") {
            if let Some(rel_end) = input[i + 3..].find("***") {
                if rel_end > 0 {
                    push_md_text(&mut out, &mut buf, false, false, false);
                    out.push(MdSpan::Text {
                        text: input[i + 3..i + 3 + rel_end].to_string(),
                        bold: true,
                        italic: true,
                        strike: false,
                    });
                    i += 3 + rel_end + 3;
                    continue;
                }
            }
        }

        // Bold: **...** or __...__
        if input[i..].starts_with("**") || input[i..].starts_with("__") {
            let delim = &input[i..i + 2];
            if let Some(rel_end) = input[i + 2..].find(delim) {
                if rel_end > 0 && !input[i + 2..].starts_with(' ') {
                    push_md_text(&mut out, &mut buf, false, false, false);
                    let inner = &input[i + 2..i + 2 + rel_end];
                    // Support nested `code` inside **bold**
                    let inner_spans = parse_md_spans(inner);
                    for sp in inner_spans {
                        match sp {
                            MdSpan::Text {
                                text,
                                italic,
                                strike,
                                ..
                            } => out.push(MdSpan::Text {
                                text,
                                bold: true,
                                italic,
                                strike,
                            }),
                            other => out.push(other),
                        }
                    }
                    i += 2 + rel_end + 2;
                    continue;
                }
            }
        }

        // Strikethrough: ~~...~~
        if input[i..].starts_with("~~") {
            if let Some(rel_end) = input[i + 2..].find("~~") {
                if rel_end > 0 {
                    push_md_text(&mut out, &mut buf, false, false, false);
                    out.push(MdSpan::Text {
                        text: input[i + 2..i + 2 + rel_end].to_string(),
                        bold: false,
                        italic: false,
                        strike: true,
                    });
                    i += 2 + rel_end + 2;
                    continue;
                }
            }
        }

        // Italic: *...* or word-bounded _..._
        if bytes[i] == b'*' || bytes[i] == b'_' {
            let ch = bytes[i] as char;
            let prev_is_word = if i == 0 {
                false
            } else {
                input[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric())
            };
            let next_is_space = input[i + 1..].starts_with(' ') || input[i + 1..].is_empty();
            if !(ch == '_' && prev_is_word) && !next_is_space {
                if let Some(rel_end) = input[i + 1..].find(ch) {
                    let after_pos = i + 1 + rel_end + 1;
                    let next_after_is_word = input[after_pos..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphanumeric());
                    let inner = &input[i + 1..i + 1 + rel_end];
                    if rel_end > 0 && !inner.ends_with(' ') && !(ch == '_' && next_after_is_word) {
                        push_md_text(&mut out, &mut buf, false, false, false);
                        out.push(MdSpan::Text {
                            text: inner.to_string(),
                            bold: false,
                            italic: true,
                            strike: false,
                        });
                        i = after_pos;
                        continue;
                    }
                }
            }
        }

        let ch = input[i..].chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }

    push_md_text(&mut out, &mut buf, false, false, false);
    out
}

fn resolve_md_file_target(raw: &str, root: Option<&Path>) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed
        .strip_prefix("file:///")
        .or_else(|| trimmed.strip_prefix("file://"))
    {
        let without_frag = rest.split('#').next().unwrap_or(rest);
        let decoded = percent_decode_basic(without_frag);
        let p = PathBuf::from(&decoded);
        return if p.exists() { Some(p) } else { None };
    }
    // Check if an inline code path matches an existing file in the workspace
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('.') {
        if !trimmed.contains(' ')
            && !trimmed.starts_with("http://")
            && !trimmed.starts_with("https://")
        {
            let candidate = PathBuf::from(trimmed);
            if candidate.is_absolute() && candidate.exists() && candidate.is_file() {
                return Some(candidate);
            }
            if let Some(r) = root {
                let joined = r.join(trimmed);
                if joined.exists() && joined.is_file() {
                    return Some(joined);
                }
            }
        }
    }
    None
}

fn percent_decode_basic(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn render_md_inline(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    base_color: Color32,
    force_bold: bool,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    actions: &mut Vec<AgentAction>,
) {
    let spans = parse_md_spans(text);
    if spans.is_empty() {
        return;
    }

    let code_bg = if pal.is_light {
        Color32::from_rgb(230, 235, 242)
    } else {
        Color32::from_rgb(40, 42, 38)
    };
    let code_fg = if pal.is_light {
        Color32::from_rgb(30, 41, 59)
    } else {
        Color32::from_rgb(218, 224, 216)
    };
    let link_fg = if pal.is_light {
        Color32::from_rgb(29, 78, 216)
    } else {
        accent
    };

    // Fast path: if there are no interactive links or clickable file pills, use a single
    // egui LayoutJob so inline code pills, bold, italic, and strikethrough wrap seamlessly.
    let has_interactive = spans.iter().any(|sp| match sp {
        MdSpan::Link { .. } => true,
        MdSpan::Code(c) => resolve_md_file_target(c, root).is_some(),
        _ => false,
    });

    if !has_interactive {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width().max(20.0);
        for sp in spans {
            match sp {
                MdSpan::Text {
                    text,
                    bold,
                    italic,
                    strike,
                } => {
                    let is_bold = bold || force_bold;
                    let col = if is_bold { pal.text_bright } else { base_color };
                    let mut fmt = egui::TextFormat {
                        font_id: FontId::new(size, FontFamily::Proportional),
                        color: col,
                        italics: italic,
                        ..Default::default()
                    };
                    if strike {
                        fmt.strikethrough = Stroke::new(1.0_f32, col);
                    }
                    if is_bold {
                        // Subtle visual weight boost using slightly larger crisp size if proportional
                        fmt.color = pal.text_bright;
                        fmt.font_id = FontId::new(size, FontFamily::Proportional);
                        fmt.underline = Stroke::NONE;
                        // Simulate bold with slight stroke isn't supported in TextFormat; use Name("Bold") fallback?
                        // egui default fonts have no separate Bold family, so bright color + tight extra emphasis works cleanly.
                    }
                    job.append(&text, 0.0, fmt);
                }
                MdSpan::Code(code) => {
                    let fmt = egui::TextFormat {
                        font_id: FontId::new((size - 0.8).max(10.0), FontFamily::Monospace),
                        color: code_fg,
                        background: code_bg,
                        ..Default::default()
                    };
                    job.append(&format!(" {code} "), 0.0, fmt);
                }
                MdSpan::Link { label, .. } => {
                    let fmt = egui::TextFormat {
                        font_id: FontId::new(size, FontFamily::Proportional),
                        color: link_fg,
                        underline: Stroke::new(0.8_f32, link_fg),
                        ..Default::default()
                    };
                    job.append(&label, 0.0, fmt);
                }
            }
        }
        ui.label(job);
        return;
    }

    // Interactive path: wraps text chunks, inline code pills, and clickable file/web links.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
        for sp in spans {
            match sp {
                MdSpan::Text {
                    text,
                    bold,
                    italic,
                    strike,
                } => {
                    let is_bold = bold || force_bold;
                    let col = if is_bold { pal.text_bright } else { base_color };
                    let mut rt = RichText::new(text).size(size).color(col);
                    if is_bold {
                        rt = rt.strong();
                    }
                    if italic {
                        rt = rt.italics();
                    }
                    if strike {
                        rt = rt.strikethrough();
                    }
                    ui.label(rt);
                }
                MdSpan::Code(code) => {
                    if let Some(fp) = resolve_md_file_target(&code, root) {
                        let resp = Frame::none()
                            .fill(code_bg)
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(5.0, 1.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    let (ir, _) = ui
                                        .allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                    icons::draw_file_type_icon(ui, ir.center(), &fp);
                                    ui.label(
                                        RichText::new(&code)
                                            .size((size - 0.8).max(10.0))
                                            .monospace()
                                            .color(link_fg),
                                    );
                                });
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_text(format!("Open {}", fp.display()));
                        if resp.clicked() {
                            actions.push(AgentAction::OpenFile(fp));
                        }
                    } else {
                        Frame::none()
                            .fill(code_bg)
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(4.5, 1.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&code)
                                        .size((size - 0.8).max(10.0))
                                        .monospace()
                                        .color(code_fg),
                                );
                            });
                    }
                }
                MdSpan::Link { label, target } => {
                    if let Some(fp) = resolve_md_file_target(&target, root) {
                        let resp = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::new(11.5, 11.5), Sense::hover());
                                icons::draw_file_type_icon(ui, ir.center(), &fp);
                                ui.label(RichText::new(&label).size(size).color(link_fg));
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_text(format!("Open {}", fp.display()));
                        if resp.clicked() {
                            actions.push(AgentAction::OpenFile(fp));
                        }
                    } else {
                        let resp = ui
                            .add(
                                egui::Label::new(
                                    RichText::new(&label).size(size).color(link_fg).underline(),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_text(&target);
                        if resp.clicked()
                            && (target.starts_with("http://") || target.starts_with("https://"))
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(target));
                        }
                    }
                }
            }
        }
    });
}

fn parse_ordered_list_item(trimmed: &str) -> Option<(&str, &str)> {
    let dot_pos = trimmed.find(". ")?;
    let num = &trimmed[..dot_pos];
    if !num.is_empty() && num.len() <= 4 && num.bytes().all(|b| b.is_ascii_digit()) {
        Some((num, &trimmed[dot_pos + 2..]))
    } else {
        None
    }
}

fn is_md_hr(trimmed: &str) -> bool {
    let t = trimmed.replace(' ', "");
    t.len() >= 3
        && (t.chars().all(|c| c == '-')
            || t.chars().all(|c| c == '*')
            || t.chars().all(|c| c == '_'))
}

fn is_table_sep(line: &str) -> bool {
    let t = line.trim();
    if !t.contains('|') && !t.contains('-') {
        return false;
    }
    let inner = t.trim_matches('|').trim();
    !inner.is_empty()
        && inner.split('|').all(|cell| {
            let c = cell.trim().trim_matches(':');
            c.len() >= 2 && c.chars().all(|ch| ch == '-')
        })
}

fn split_table_row(line: &str) -> Vec<String> {
    let t = line.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').map(|c| c.trim().to_string()).collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_inline_markdown(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    active_file: Option<&Path>,
    block_badges: &HashMap<u64, super::review::BlockBadgeInfo>,
    msg_id: u64,
    t: f32,
    last_copied: &mut Option<(String, Instant)>,
) -> Vec<AgentAction> {
    let mut actions = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut idx = 0usize;
    let mut in_code = false;
    let mut in_xml_tool = false;
    let mut code_lang = String::new();
    let mut code_buf = Vec::new();
    let mut block_idx = 0usize;

    while idx < lines.len() {
        let raw = lines[idx];
        let trimmed = raw.trim_start();
        let indent_spaces = raw.len().saturating_sub(trimmed.len());
        let nested_level = (indent_spaces / 2).min(3);

        if !in_code {
            if in_xml_tool {
                if trimmed.contains("</tool_call>") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                    in_xml_tool = false;
                }
                idx += 1;
                continue;
            }
            if trimmed.starts_with("<tool_call>") {
                if trimmed.contains("</tool_call>") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                } else {
                    in_xml_tool = true;
                }
                idx += 1;
                continue;
            }
        }
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_code {
                in_code = true;
                code_lang = rest.split_whitespace().next().unwrap_or("txt").to_string();
                code_buf.clear();
            } else {
                let code = code_buf.join("\n");
                if code_lang.eq_ignore_ascii_case("tool") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                } else {
                    let key = format!("cb_{msg_id}_{block_idx}");
                    let copied = last_copied.as_ref().is_some_and(|(k, _)| k == &key);
                    let egui_ctx = ui.ctx().clone();
                    let bid = super::review::stable_block_id(msg_id, &code);
                    let badge = block_badges.get(&bid);
                    draw_code_block_card(
                        ui,
                        &code,
                        &code_lang,
                        size - 0.8,
                        pal,
                        accent,
                        copied,
                        bid,
                        active_file,
                        badge,
                        || {
                            egui_ctx.copy_text(code.clone());
                            *last_copied = Some((key.clone(), Instant::now()));
                        },
                        &mut actions,
                    );
                    block_idx += 1;
                }
                in_code = false;
                code_lang.clear();
                code_buf.clear();
            }
            idx += 1;
            continue;
        }
        if in_code {
            code_buf.push(raw);
            idx += 1;
            continue;
        }

        // Markdown table
        if trimmed.contains('|') && idx + 1 < lines.len() && is_table_sep(lines[idx + 1]) {
            let header = split_table_row(trimmed);
            let mut rows = Vec::new();
            idx += 2;
            while idx < lines.len()
                && lines[idx].trim().contains('|')
                && !lines[idx].trim().is_empty()
            {
                rows.push(split_table_row(lines[idx]));
                idx += 1;
            }
            let tbl_border = pal.border;
            let hdr_bg = if pal.is_light {
                Color32::from_rgb(236, 240, 246)
            } else {
                pal.bg_input
            };
            ui.add_space(4.0);
            Frame::none()
                .stroke(Stroke::new(0.8_f32, tbl_border))
                .rounding(Rounding::same(5.0))
                .show(ui, |ui| {
                    egui::Grid::new(("agent_md_tbl", msg_id, idx))
                        .striped(true)
                        .spacing(Vec2::new(10.0, 5.0))
                        .min_col_width(40.0)
                        .show(ui, |ui| {
                            for h in &header {
                                Frame::none()
                                    .fill(hdr_bg)
                                    .inner_margin(Margin::symmetric(6.0, 3.0))
                                    .show(ui, |ui| {
                                        render_md_inline(
                                            ui,
                                            h,
                                            (size - 0.5).max(10.5),
                                            pal.text_bright,
                                            true,
                                            pal,
                                            accent,
                                            root,
                                            &mut actions,
                                        );
                                    });
                            }
                            ui.end_row();
                            for row in &rows {
                                for cell in row {
                                    Frame::none()
                                        .inner_margin(Margin::symmetric(6.0, 2.0))
                                        .show(ui, |ui| {
                                            render_md_inline(
                                                ui,
                                                cell,
                                                (size - 0.5).max(10.5),
                                                pal.text_primary,
                                                false,
                                                pal,
                                                accent,
                                                root,
                                                &mut actions,
                                            );
                                        });
                                }
                                ui.end_row();
                            }
                        });
                });
            ui.add_space(4.0);
            continue;
        }

        if let Some(h) = trimmed.strip_prefix("#### ") {
            ui.add_space(4.0);
            render_md_inline(
                ui,
                h,
                size + 0.3,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                &mut actions,
            );
            ui.add_space(2.0);
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            ui.add_space(6.0);
            render_md_inline(
                ui,
                h,
                size + 0.8,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                &mut actions,
            );
            ui.add_space(2.0);
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            ui.add_space(7.0);
            render_md_inline(
                ui,
                h,
                size + 1.5,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                &mut actions,
            );
            ui.add_space(3.0);
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ui.add_space(8.0);
            render_md_inline(
                ui,
                h,
                size + 2.5,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                &mut actions,
            );
            ui.add_space(4.0);
        } else if is_md_hr(trimmed) {
            ui.add_space(5.0);
            let w = ui.available_width().max(20.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
            ui.painter().line_segment(
                [r.left_center(), r.right_center()],
                Stroke::new(1.0_f32, pal.border),
            );
            ui.add_space(5.0);
        } else if let Some(quote) = trimmed
            .strip_prefix("> ")
            .or_else(|| (trimmed == ">").then_some(""))
        {
            let q_rect = ui
                .horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        render_md_inline(
                            ui,
                            quote,
                            size,
                            pal.text_muted,
                            false,
                            pal,
                            accent,
                            root,
                            &mut actions,
                        );
                    });
                })
                .response
                .rect;
            ui.painter().line_segment(
                [
                    Pos2::new(q_rect.left() + 3.0, q_rect.top() + 1.0),
                    Pos2::new(q_rect.left() + 3.0, q_rect.bottom() - 1.0),
                ],
                Stroke::new(2.2_f32, blend_alpha(accent, 0.7)),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
        {
            ui.horizontal(|ui| {
                ui.add_space(4.0 + nested_level as f32 * 12.0);
                let (br, _) = ui.allocate_exact_size(Vec2::new(10.0, size + 2.0), Sense::hover());
                let bc = Pos2::new(br.center().x, br.top() + size * 0.56);
                if nested_level == 0 {
                    ui.painter().circle_filled(bc, 2.0, pal.text_muted);
                } else {
                    ui.painter()
                        .circle_stroke(bc, 2.0, Stroke::new(1.0_f32, pal.text_dim));
                }
                ui.vertical(|ui| {
                    render_md_inline(
                        ui,
                        item,
                        size,
                        pal.text_primary,
                        false,
                        pal,
                        accent,
                        root,
                        &mut actions,
                    );
                });
            });
        } else if let Some((num, item)) = parse_ordered_list_item(trimmed) {
            ui.horizontal(|ui| {
                ui.add_space(2.0 + nested_level as f32 * 12.0);
                ui.label(
                    RichText::new(format!("{num}."))
                        .size(size)
                        .color(pal.text_muted),
                );
                ui.vertical(|ui| {
                    render_md_inline(
                        ui,
                        item,
                        size,
                        pal.text_primary,
                        false,
                        pal,
                        accent,
                        root,
                        &mut actions,
                    );
                });
            });
        } else if trimmed.is_empty() {
            ui.add_space(5.0);
        } else {
            render_md_inline(
                ui,
                raw,
                size,
                pal.text_primary,
                false,
                pal,
                accent,
                root,
                &mut actions,
            );
        }

        idx += 1;
    }

    // Unclosed streaming code fence or XML tool call
    if in_xml_tool {
        draw_live_tool_pill(ui, "Preparing tool call", t, pal, accent);
    }
    if in_code {
        if code_lang.eq_ignore_ascii_case("tool") {
            draw_live_tool_pill(ui, "Preparing tool call", t, pal, accent);
        } else if !code_buf.is_empty() {
            let code = code_buf.join("\n");
            let dummy = lang_to_path(&code_lang);
            Frame::none()
                .fill(if pal.is_light {
                    Color32::from_rgb(243, 244, 246)
                } else {
                    Color32::from_rgb(26, 26, 22)
                })
                .stroke(Stroke::new(0.8_f32, pal.border))
                .rounding(Rounding::same(5.0))
                .inner_margin(Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    let job = syntax::highlight_code_for(
                        &dummy,
                        &code,
                        (size - 0.8).max(10.0),
                        ui.available_width(),
                    );
                    ui.label(job);
                });
        }
    }
    actions
}

#[allow(clippy::too_many_arguments)]
fn draw_code_block_card(
    ui: &mut egui::Ui,
    code: &str,
    lang: &str,
    font_size: f32,
    pal: &theme::Palette,
    accent: Color32,
    copied: bool,
    block_id: u64,
    active_file: Option<&Path>,
    badge: Option<&super::review::BlockBadgeInfo>,
    on_copy: impl FnOnce(),
    actions: &mut Vec<AgentAction>,
) {
    let dummy = lang_to_path(lang);
    Frame::none()
        .fill(if pal.is_light {
            Color32::from_rgb(243, 244, 246)
        } else {
            Color32::from_rgb(26, 26, 22)
        })
        .stroke(Stroke::new(0.8_f32, pal.border))
        .rounding(Rounding::same(5.0))
        .outer_margin(Margin::symmetric(0.0, 3.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Frame::none()
                .fill(pal.bg_input)
                .rounding(Rounding {
                    nw: 5.0,
                    ne: 5.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(Margin::symmetric(8.0, 3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lang).size(10.0).color(pal.text_muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                            if let Some(b) = badge {
                                let st_col = match b.status {
                                    super::review::BlockApplyStatus::Accepted => theme::ACCENT_GREEN,
                                    super::review::BlockApplyStatus::Rejected => theme::ACCENT_RED,
                                    super::review::BlockApplyStatus::PartlyAccepted => theme::ACCENT_YELLOW,
                                    _ => accent,
                                };
                                let lbl = format!(
                                    "{} · {} (+{} / -{})",
                                    b.status.label(),
                                    b.file_name,
                                    b.added,
                                    b.removed
                                );
                                if small_pill_btn(ui, &lbl, pal.bg_hover, st_col)
                                    .on_hover_text("Jump to first chunk in review")
                                    .clicked()
                                {
                                    actions.push(AgentAction::JumpToReview(b.file_path.clone()));
                                }
                            } else if small_pill_btn(ui, "Apply", pal.bg_hover, accent).clicked() {
                                if let Some(fp) = active_file {
                                    actions.push(AgentAction::ProposeEdit {
                                        path: fp.to_path_buf(),
                                        proposed: Some(code.to_string()),
                                        is_full_file: false,
                                        block_id: Some(block_id),
                                        label: format!(
                                            "Apply snippet to {}",
                                            fp.file_name()
                                                .and_then(|n| n.to_str())
                                                .unwrap_or("file")
                                        ),
                                        snapshot_mtime: None,
                                    });
                                } else {
                                    actions.push(AgentAction::Notify(
                                        "Open a file first to apply code snippet".to_string(),
                                    ));
                                }
                            }
                            let c_lbl = if copied { "Copied" } else { "Copy" };
                            let c_col = if copied {
                                theme::ACCENT_GREEN
                            } else {
                                pal.text_primary
                            };
                            if small_pill_btn(ui, c_lbl, pal.bg_hover, c_col).clicked() {
                                on_copy();
                            }
                        });
                    });
                });
            Frame::none()
                .inner_margin(Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    let job = syntax::highlight_code_for(
                        &dummy,
                        code,
                        font_size.max(10.0),
                        ui.available_width(),
                    );
                    ui.label(job);
                });
        });
}

fn lang_to_path(lang: &str) -> PathBuf {
    let ext = match lang.to_ascii_lowercase().as_str() {
        "py" | "python" | "pyi" => "py",
        "c" | "h" => "c",
        "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hh" | "hxx" | "cuda" | "cu" => "cpp",
        "rs" | "rust" => "rs",
        "lua" | "luau" => "lua",
        "js" | "javascript" | "jsx" | "mjs" | "cjs" => "js",
        "ts" | "typescript" | "tsx" | "mts" | "cts" => "ts",
        "java" => "java",
        "rb" | "ruby" | "rake" => "rb",
        "go" | "golang" => "go",
        "cs" | "csharp" | "c#" => "cs",
        "zig" => "zig",
        "asm" | "s" | "nasm" | "assembly" | "x86" => "asm",
        "swift" => "swift",
        "kt" | "kotlin" => "kt",
        "dart" => "dart",
        "php" => "php",
        "sh" | "bash" | "zsh" | "shell" | "fish" => "sh",
        "ps1" | "powershell" | "pwsh" => "ps1",
        "bat" | "cmd" | "batch" => "bat",
        "sql" | "sqlite" | "postgres" | "postgresql" | "mysql" => "sql",
        "scala" => "scala",
        "hs" | "haskell" => "hs",
        "ex" | "exs" | "elixir" => "ex",
        "r" => "r",
        "pl" | "perl" => "pl",
        "glsl" | "hlsl" | "wgsl" | "vert" | "frag" | "shader" => "glsl",
        "css" | "scss" | "sass" | "less" => "css",
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => "html",
        "json" | "jsonc" | "json5" => "json",
        "toml" | "yaml" | "yml" | "ini" | "cfg" | "env" => "toml",
        "md" | "markdown" | "mdx" => "md",
        "dockerfile" | "docker" => "dockerfile",
        "makefile" | "make" | "mk" | "cmake" => "mk",
        "proto" | "protobuf" => "proto",
        "graphql" | "gql" => "graphql",
        "tf" | "terraform" | "hcl" => "tf",
        "nix" => "nix",
        "jl" | "julia" => "jl",
        "nim" => "nim",
        "odin" => "odin",
        "v" | "vlang" => "v",
        "sol" | "solidity" => "sol",
        "f90" | "f95" | "fortran" => "f90",
        "pas" | "pascal" => "pas",
        "matlab" | "m" => "m",
        "objc" | "objective-c" | "mm" => "mm",
        "groovy" | "gradle" => "groovy",
        "clj" | "clojure" => "clj",
        "erl" | "erlang" => "erl",
        "ml" | "ocaml" => "ml",
        "fs" | "fsharp" | "f#" => "fs",
        _ => "txt",
    };
    PathBuf::from(format!("agent.{ext}"))
}

fn is_likely_truncated(content: &str) -> bool {
    let t = content.trim();
    if t.len() < 40 {
        return false;
    }
    !(t.ends_with('.')
        || t.ends_with('?')
        || t.ends_with('!')
        || t.ends_with(':')
        || t.ends_with("```"))
}

fn draw_chevron(ui: &egui::Ui, center: Pos2, open: bool, color: Color32) {
    let s = Stroke::new(1.3_f32, color);
    let p = ui.painter();
    if open {
        p.line_segment(
            [center + Vec2::new(-3.0, -1.5), center + Vec2::new(0.0, 2.0)],
            s,
        );
        p.line_segment(
            [center + Vec2::new(0.0, 2.0), center + Vec2::new(3.0, -1.5)],
            s,
        );
    } else {
        p.line_segment(
            [center + Vec2::new(-1.5, -3.0), center + Vec2::new(2.0, 0.0)],
            s,
        );
        p.line_segment(
            [center + Vec2::new(2.0, 0.0), center + Vec2::new(-1.5, 3.0)],
            s,
        );
    }
}

fn draw_spinner(ui: &egui::Ui, center: Pos2, radius: f32, color: Color32, time_s: f32) {
    let start = time_s * 5.2;
    let span = std::f32::consts::TAU * 0.65;
    let segs = 12;
    let pts: Vec<Pos2> = (0..=segs)
        .map(|i| {
            let a = start + span * (i as f32 / segs as f32);
            Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(pts, Stroke::new(1.6_f32, color)));
}

fn draw_blinking_dot(ui: &egui::Ui, center: Pos2, color: Color32, time_s: f32, pulse: bool) {
    let alpha = if pulse {
        0.35 + 0.65 * (0.5 + 0.5 * (time_s * 3.0).sin())
    } else {
        1.0
    };
    if pulse {
        ui.painter()
            .circle_filled(center, 4.6, blend_alpha(color, alpha * 0.25));
    }
    ui.painter()
        .circle_filled(center, 2.7, blend_alpha(color, alpha));
}

fn ellipsis_str(time_s: f32) -> &'static str {
    match ((time_s * 2.0) as u32) % 4 {
        0 => "",
        1 => ".",
        2 => "..",
        _ => "...",
    }
}

fn blend_alpha(c: Color32, factor: f32) -> Color32 {
    let a = (c.a() as f32 * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn small_pill_btn(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(10.0).color(fg))
            .fill(bg)
            .rounding(Rounding::same(4.0))
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(0.0, 18.0)),
    );
    resp
}

fn send_stop_btn(
    ui: &mut egui::Ui,
    is_stop: bool,
    accent: Color32,
    _fg: Color32,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), Sense::click());
    let bg = if is_stop {
        theme::ACCENT_RED
    } else if resp.hovered() {
        accent
    } else {
        blend_alpha(accent, 0.9)
    };
    ui.painter().rect_filled(r, Rounding::same(5.0), bg);
    let c = r.center();
    if is_stop {
        ui.painter().rect_filled(
            Rect::from_center_size(c, Vec2::new(7.5, 7.5)),
            Rounding::same(1.2),
            Color32::WHITE,
        );
    } else {
        let s = Stroke::new(1.7_f32, Color32::WHITE);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, 4.5), c + Vec2::new(0.0, -4.2)], s);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(-3.6, -0.6)], s);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(3.6, -0.6)], s);
    }
    resp
}

fn icon_btn(
    ui: &mut egui::Ui,
    kind: &str,
    tooltip: &str,
    color: Color32,
    hover_bg: Color32,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, Rounding::same(4.0), hover_bg);
    }
    let c = r.center();
    let s = Stroke::new(1.3_f32, color);
    let p = ui.painter();
    match kind {
        "new_chat" => {
            p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(4.0, 0.0)], s);
            p.line_segment([c + Vec2::new(0.0, -4.0), c + Vec2::new(0.0, 4.0)], s);
        }
        "shield" => {
            let pts = vec![
                c + Vec2::new(0.0, -5.0),
                c + Vec2::new(4.2, -3.2),
                c + Vec2::new(3.6, 1.8),
                c + Vec2::new(0.0, 5.2),
                c + Vec2::new(-3.6, 1.8),
                c + Vec2::new(-4.2, -3.2),
            ];
            p.add(egui::Shape::closed_line(pts, s));
        }
        "at" => {
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                "@",
                FontId::proportional(12.5),
                color,
            );
        }
        "bulb" => {
            p.circle_stroke(c + Vec2::new(0.0, -1.2), 3.2, s);
            p.line_segment([c + Vec2::new(-1.8, 3.0), c + Vec2::new(1.8, 3.0)], s);
            p.line_segment([c + Vec2::new(-1.2, 4.6), c + Vec2::new(1.2, 4.6)], s);
        }
        "copy" => {
            p.rect_stroke(
                Rect::from_center_size(c + Vec2::new(1.2, 1.2), Vec2::new(6.0, 6.8)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment([c + Vec2::new(-3.5, 2.0), c + Vec2::new(-3.5, -4.2)], s);
            p.line_segment([c + Vec2::new(-3.5, -4.2), c + Vec2::new(1.8, -4.2)], s);
        }
        "trash" => {
            p.line_segment([c + Vec2::new(-4.0, -2.8), c + Vec2::new(4.0, -2.8)], s);
            p.rect_stroke(
                Rect::from_center_size(c + Vec2::new(0.0, 1.4), Vec2::new(6.0, 6.5)),
                Rounding::same(1.0),
                s,
            );
        }
        "compact" => {
            p.line_segment([c + Vec2::new(-4.0, -3.0), c + Vec2::new(0.0, -0.5)], s);
            p.line_segment([c + Vec2::new(4.0, -3.0), c + Vec2::new(0.0, -0.5)], s);
            p.line_segment([c + Vec2::new(-4.0, 3.0), c + Vec2::new(0.0, 0.5)], s);
            p.line_segment([c + Vec2::new(4.0, 3.0), c + Vec2::new(0.0, 0.5)], s);
        }
        "continue" => {
            p.line_segment([c + Vec2::new(0.0, -4.0), c + Vec2::new(0.0, 4.0)], s);
            p.line_segment([c + Vec2::new(-3.0, 1.0), c + Vec2::new(0.0, 4.0)], s);
            p.line_segment([c + Vec2::new(3.0, 1.0), c + Vec2::new(0.0, 4.0)], s);
        }
        _ => {}
    }
    resp.on_hover_text(tooltip)
}

fn short_model_name(name: &str) -> String {
    let base = name.rsplit('/').next().unwrap_or(name);
    clip_chars(base, 22)
}

fn clip_chars(s: &str, max: usize) -> String {
    let mut it = s.chars();
    let out: String = it.by_ref().take(max).collect();
    if it.next().is_some() {
        format!("{out}...")
    } else {
        out
    }
}
