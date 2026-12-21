use super::ai::{self, AiConfig, AiModel, ChatMessage as ApiMessage, StreamChunk};
use super::icons;
use super::python::silent_command;
use super::syntax;
use super::theme;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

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
    pub name: String,
    pub args: HashMap<String, String>,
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
        }
    }
}

pub enum AgentAction {
    OpenFile(PathBuf),
    ReloadFile(PathBuf),
    ApplyCode(String),
    Notify(String),
}

struct RunningToolJob {
    msg_id: u64,
    call_id: u64,
    rx: Receiver<(bool, String, Option<ToolUndoInfo>, Option<PathBuf>)>,
}

pub struct AgentContext<'a> {
    pub root: Option<&'a Path>,
    pub active_file: Option<&'a Path>,
    pub active_content: Option<&'a str>,
    pub show_hidden: bool,
    pub font_size: f32,
    pub accent: Color32,
    pub ai_config: &'a mut AiConfig,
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
    pub context_cache_root: Option<PathBuf>,
    next_id: u64,
    stream_rx: Option<Receiver<StreamChunk>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    active_msg_id: Option<u64>,
    running_tool: Option<RunningToolJob>,
    steps_in_turn: usize,
    needs_followup: bool,
    pending_actions: Vec<AgentAction>,
    scroll_to_bottom: bool,
    tool_buffer: String,
    last_copied: Option<(String, Instant)>,
    anim_expand: HashMap<u64, f32>,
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
            context_cache_root: None,
            next_id: 1,
            stream_rx: None,
            cancel_flag: None,
            active_msg_id: None,
            running_tool: None,
            steps_in_turn: 0,
            needs_followup: false,
            pending_actions: Vec::new(),
            scroll_to_bottom: false,
            tool_buffer: String::new(),
            last_copied: None,
            anim_expand: HashMap::new(),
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
        self.steps_in_turn = 0;
        self.needs_followup = false;
        self.anim_expand.clear();
    }

    pub fn stop_generation(&mut self) {
        if let Some(flag) = self.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.stream_rx = None;
        self.is_streaming = false;
        self.needs_followup = false;
        if let Some(mid) = self.active_msg_id.take() {
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                    m.reasoning_secs =
                        m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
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
        self.scroll_to_bottom = true;
        self.start_llm_turn(&model, ctx.root, ctx.active_file);
    }

    fn start_llm_turn(
        &mut self,
        model: &AiModel,
        root: Option<&Path>,
        active_file: Option<&Path>,
    ) {
        self.steps_in_turn += 1;
        let aid = self.alloc_id();
        self.messages.push(AgentMessage::assistant(aid));
        self.active_msg_id = Some(aid);
        self.is_streaming = true;
        self.needs_followup = false;
        self.tool_buffer.clear();
        self.scroll_to_bottom = true;

        let system_prompt = build_system_prompt(self.mode, root, active_file);
        let api_msgs = self.build_api_messages();

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.stream_rx = Some(rx);
        self.cancel_flag = Some(cancel.clone());

        let m_clone = model.clone();
        let reasoning_on = self.reasoning_enabled;
        thread::spawn(move || {
            ai::stream_chat_completion(
                m_clone,
                system_prompt,
                api_msgs,
                2048,
                reasoning_on,
                cancel,
                tx,
            );
        });
    }

    fn build_api_messages(&self) -> Vec<ApiMessage> {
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
                    out.push(ApiMessage {
                        role: "user".to_string(),
                        content: if m.raw_for_api.is_empty() {
                            m.content.clone()
                        } else {
                            m.raw_for_api.clone()
                        },
                    });
                }
                MsgRole::Assistant => {
                    if !m.content.trim().is_empty() || !m.raw_for_api.trim().is_empty() {
                        let txt = if !m.raw_for_api.trim().is_empty() {
                            m.raw_for_api.clone()
                        } else {
                            m.content.clone()
                        };
                        out.push(ApiMessage {
                            role: "assistant".to_string(),
                            content: txt,
                        });
                    }
                    // Feed back tool outputs as user context message (works on every provider!)
                    let completed: Vec<String> = m
                        .tool_calls
                        .iter()
                        .filter(|tc| {
                            matches!(
                                tc.status,
                                ToolStatus::Done | ToolStatus::Errored | ToolStatus::Canceled
                            )
                        })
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
                        out.push(ApiMessage {
                            role: "user".to_string(),
                            content: completed.join("\n\n"),
                        });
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
        let mut summary_msg = AgentMessage::user(sid, summary_text.clone(), summary_text, Vec::new());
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
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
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
            if let Some(mid) = self.active_msg_id {
                let parsed_tools = if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                    if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                        m.reasoning_secs = m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                    }
                    if let Some(err) = errored_stream {
                        m.error_text = Some(err);
                    }
                    if self.mode != AgentMode::Chat {
                        let (cleaned, tools) = extract_tool_calls(&m.raw_for_api);
                        if !tools.is_empty() {
                            m.content = cleaned;
                        }
                        tools
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };

                if !parsed_tools.is_empty() {
                    let mut created = Vec::new();
                    for (name, args) in parsed_tools {
                        let cid = self.alloc_id();
                        let allowed_in_mode = is_tool_allowed_in_mode(&name, self.mode);
                        let (summary, target_path) = describe_tool_call(&name, &args, ac.root);
                        let requires_approval = if !allowed_in_mode {
                            true
                        } else if is_readonly_tool(&name) {
                            // Still ask if target path escapes workspace!
                            match (&target_path, ac.root) {
                                (Some(tp), Some(r)) => !is_within_workspace(tp, r),
                                _ => false,
                            }
                        } else {
                            !self.auto_approve_edits
                        };
                        let status = if !allowed_in_mode {
                            ToolStatus::Errored
                        } else if requires_approval {
                            ToolStatus::PendingApproval
                        } else {
                            ToolStatus::Generating
                        };
                        let output = if !allowed_in_mode {
                            format!("Tool `{name}` is disabled in {} mode.", self.mode.label())
                        } else {
                            String::new()
                        };
                        created.push(ToolCallItem {
                            id: cid,
                            name,
                            args,
                            status,
                            output,
                            summary,
                            target_path,
                            expanded: false,
                            undo: None,
                        });
                    }
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.tool_calls = created;
                    }
                }
            }
            self.start_next_ready_tool(ac);
        }

        // 2. Poll running background tool execution
        if let Some(job) = self.running_tool.take() {
            match job.rx.try_recv() {
                Ok((ok, output, undo, reload_path)) => {
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == job.msg_id) {
                        if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == job.call_id) {
                            tc.status = if ok {
                                ToolStatus::Done
                            } else {
                                ToolStatus::Errored
                            };
                            tc.output = output;
                            tc.undo = undo;
                        }
                    }
                    if let Some(rp) = reload_path {
                        self.pending_actions.push(AgentAction::ReloadFile(rp));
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
                    self.start_llm_turn(&model, ac.root, ac.active_file);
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
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
            had_any_tools = !m.tool_calls.is_empty();
            for tc in &mut m.tool_calls {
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
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let res = execute_tool(
                    &name,
                    &args,
                    root.as_deref(),
                    active_file.as_deref(),
                    active_content.as_deref(),
                    show_hidden,
                );
                let _ = tx.send(res);
            });
            self.running_tool = Some(RunningToolJob {
                msg_id: mid,
                call_id: cid,
                rx,
            });
        } else if had_any_tools && !has_pending && self.steps_in_turn < MAX_AGENT_STEPS {
            self.needs_followup = true;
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
                    if icon_btn(ui, "new_chat", "New Conversation", pal.text_muted, pal.bg_hover)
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
                        "Auto-approve edits: ON (click to ask first)"
                    } else {
                        "Auto-approve edits: OFF (click to auto-run)"
                    };
                    if icon_btn(ui, "shield", auto_tip, auto_col, pal.bg_hover).clicked() {
                        self.auto_approve_edits = !self.auto_approve_edits;
                    }
                    // Continue-style mini context gauge
                    let pct = self.context_percentage();
                    if !self.messages.is_empty() {
                        draw_context_gauge(ui, pct, ac.accent, &pal, || {
                            // handled below via response click
                        });
                    }
                });
            });
        });

        // Reserve bottom composer space dynamically
        let pending_approval = self.first_pending_approval();
        let has_notch = has_running || pending_approval.is_some();
        let notch_h = if has_notch { 34.0 } else { 0.0 };
        let chips_h = if !self.attached_files.is_empty() || (self.use_active_file && ac.active_file.is_some()) {
            24.0
        } else {
            0.0
        };
        let composer_h = 82.0 + chips_h + notch_h;
        let feed_h = (total_h - header_h - composer_h).max(60.0);

        // 2. Scrollable Conversation Feed
        let mut action_delete_msg: Option<u64> = None;
        let mut action_continue = false;
        let mut action_compact = false;
        let mut action_starter: Option<String> = None;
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
                if self.messages.is_empty() {
                    action_starter = draw_empty_state(ui, &pal, ac.accent, ac.ai_config);
                } else {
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
                                            let pill_resp = Frame::none()
                                                .fill(pal.bg_input)
                                                .stroke(Stroke::new(0.8_f32, pal.border))
                                                .rounding(Rounding::same(12.0))
                                                .inner_margin(Margin::symmetric(9.0, 3.0))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                                        if in_prog {
                                                            let (sr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                                                            draw_spinner(ui, sr.center(), 4.2, pal.text_muted, t);
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "Thinking{}",
                                                                    ellipsis_str(t)
                                                                ))
                                                                .size(10.8)
                                                                .color(pal.text_muted),
                                                            );
                                                        } else {
                                                            ui.label(
                                                                RichText::new(elapsed_txt)
                                                                    .size(10.8)
                                                                    .color(pal.text_muted),
                                                            );
                                                        }
                                                        let (cr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                                                        draw_chevron(ui, cr.center(), msg.reasoning_open, pal.text_dim);
                                                    });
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
                                                msg.id,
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
                            let res = match &u.prev_content {
                                Some(prev) => fs::write(&u.path, prev),
                                None => fs::remove_file(&u.path),
                            };
                            if res.is_ok() {
                                u.undone = true;
                                self.pending_actions
                                    .push(AgentAction::ReloadFile(u.path.clone()));
                                self.pending_actions.push(AgentAction::Notify(format!(
                                    "Undid edit to {}",
                                    u.path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
                                )));
                            }
                        }
                    }
                }
            }
        }
        if let Some(prompt) = action_starter {
            self.submit_prompt(prompt, ac);
        }
        if action_continue {
            self.submit_prompt("Continue your response exactly where you left off.".to_string(), ac);
        }

        // 3. Contextual Notch (`LumpToolbar`) directly above composer
        let mut cur_y = feed_rect.bottom();
        if has_notch {
            let notch_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.left() + 8.0, cur_y + 2.0),
                Vec2::new((total_w - 16.0).max(100.0), notch_h - 4.0),
            );
            Frame::none()
                .fill(pal.bg_popup)
                .stroke(Stroke::new(1.0_f32, pal.border_strong))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(8.0, 4.0))
                .show(
                    &mut ui.new_child(egui::UiBuilder::new().max_rect(notch_rect)),
                    |ui| {
                        ui.horizontal_centered(|ui| {
                            if let Some((mid, cid, name, summary)) = pending_approval.clone() {
                                ui.label(
                                    RichText::new(format!("{name}: {summary}"))
                                        .size(10.8)
                                        .italics()
                                        .color(pal.text_primary),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                    if small_pill_btn(ui, "Accept", ac.accent, Color32::WHITE).clicked() {
                                        self.approve_tool(mid, cid, ac);
                                    }
                                    if small_pill_btn(ui, "Reject", pal.bg_hover, pal.text_primary).clicked() {
                                        self.reject_tool(mid, cid, ac);
                                    }
                                });
                            } else {
                                let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                draw_spinner(ui, sr.center(), 4.2, ac.accent, t);
                                let status_lbl = if self.running_tool.is_some() {
                                    format!("Running tool{}", ellipsis_str(t))
                                } else {
                                    format!("Generating{}", ellipsis_str(t))
                                };
                                ui.label(
                                    RichText::new(status_lbl)
                                        .size(11.0)
                                        .color(pal.text_muted),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if small_pill_btn(ui, "Stop", pal.bg_hover, pal.text_primary).clicked() {
                                        self.stop_generation();
                                    }
                                });
                            }
                        });
                    },
                );
            cur_y += notch_h;
        }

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
                            Frame::none()
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(0.8_f32, ac.accent))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::symmetric(6.0, 1.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                        ui.label(RichText::new(name).size(10.0).color(pal.text_primary));
                                        if ui.small_button("×").on_hover_text("Exclude active file").clicked() {
                                            self.use_active_file = false;
                                        }
                                    });
                                });
                        }
                    }
                    for (i, fp) in self.attached_files.iter().enumerate() {
                        let name = fp.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                        Frame::none()
                            .fill(pal.bg_input)
                            .stroke(Stroke::new(0.8_f32, pal.border_strong))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(6.0, 1.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    ui.label(RichText::new(format!("@{name}")).size(10.0).color(pal.text_primary));
                                    if ui.small_button("×").clicked() {
                                        remove_attached = Some(i);
                                    }
                                });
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
                .filter(|p| {
                    q.is_empty()
                        || make_rel(p, ac.root).to_lowercase().contains(&q)
                })
                .take(8)
                .cloned()
                .collect();
            let ph = (matches.len() as f32 * 22.0 + 36.0).min(220.0);
            let pop_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.left() + 8.0, (cur_y - ph - 4.0).max(hdr_rect.bottom())),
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
                                        let (ir, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                                        icons::draw_file_type_icon(ui, ir.center(), &fp);
                                        ui.label(RichText::new(&rel).size(11.0).color(pal.text_primary));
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

        // 5b. `/` Slash-command popup (`/agent`, `/model`) above input
        if self.draft.starts_with('/') && !self.draft.contains('\n') {
            let cmd = self.draft.trim().to_lowercase();
            let show_modes = cmd == "/agent" || cmd.starts_with("/agent ");
            let show_models = cmd == "/model" || cmd.starts_with("/model ");
            let pop_w = (total_w - 20.0).max(160.0);
            egui::Area::new(Id::new("agent_slash_popup"))
                .order(egui::Order::Foreground)
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(Pos2::new(hdr_rect.left() + 10.0, cur_y + 1.0))
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(1.0_f32, pal.border_strong))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.set_width(pop_w - 12.0);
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
                                    let lbl = format!("{} — {}", m.label(), m.description());
                                    if ui
                                        .selectable_label(
                                            active,
                                            RichText::new(lbl).size(11.0).color(if active {
                                                ac.accent
                                            } else {
                                                pal.text_primary
                                            }),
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
                                        let lbl = format!("{} ({})", short_model_name(&m.model), m.provider);
                                        if ui
                                            .selectable_label(
                                                active,
                                                RichText::new(lbl).size(11.0).color(if active {
                                                    ac.accent
                                                } else {
                                                    pal.text_primary
                                                }),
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
                            }
                        });
                });
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.draft.clear();
            }
        }

        // 6. Main Input Box & Continue-style InputToolbar
        let box_rect = Rect::from_min_max(
            Pos2::new(hdr_rect.left() + 10.0, cur_y + 2.0),
            Pos2::new(
                hdr_rect.right() - 10.0,
                (hdr_rect.top() + total_h - 10.0).max(cur_y + 62.0),
            ),
        );
        let mut send_now = false;
        Frame::none()
            .fill(pal.bg_input)
            .stroke(Stroke::new(1.0_f32, pal.border_strong))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(10.0, 7.0))
            .show(
                &mut ui.new_child(egui::UiBuilder::new().max_rect(box_rect)),
                |ui| {
                    let input_id = Id::new("agent_chat_input");
                    let te_h = 26.0;
                    let te_resp = ScrollArea::vertical()
                        .id_salt("agent_input_scroll")
                        .max_height(te_h)
                        .auto_shrink([false, true])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                        )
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
                        && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift)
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

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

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
                },
            );

        if send_now && !has_running {
            let prompt = self.draft.clone();
            self.submit_prompt(prompt, ac);
        }
    }
}

fn build_system_prompt(mode: AgentMode, root: Option<&Path>, active_file: Option<&Path>) -> String {
    let ws = root
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(no folder open)".to_string());
    let af = active_file
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(none)".to_string());

    let mode_rules = match mode {
        AgentMode::Chat => {
            "You are in Chat mode. Answer concisely and clearly. Use fenced code blocks with language tags (e.g. ```python). No tools are enabled in this mode."
        }
        AgentMode::Plan => {
            "You are in Plan mode. Inspect the codebase using read-only tools and formulate a clear plan. Do NOT modify files or run commands. Available tools: read_file, read_file_range, read_currently_open_file, ls, grep_search, file_glob_search, view_diff."
        }
        AgentMode::Agent => {
            "You are in Agent mode inside a code editor. Inspect before editing, make minimal accurate edits, and use your tools to execute tasks directly instead of asking the user to do them manually. Available tools: read_file, read_file_range, read_currently_open_file, ls, grep_search, file_glob_search, view_diff, create_new_file, create_folder, delete_file, delete_folder, rename_path, single_find_and_replace, edit_existing_file, run_terminal_command."
        }
    };

    let tool_spec = if mode == AgentMode::Chat {
        ""
    } else {
        r#"

<tool_use_instructions>
To call a tool, output a ```tool code block in EXACTLY this format:
```tool
TOOL_NAME: tool_name
BEGIN_ARG: arg_name
arg value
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
</tool_use_instructions>"#
    };

    format!(
        "You are an expert AI coding assistant.\nWorkspace: {ws}\nActive file: {af}\n\n{mode_rules}{tool_spec}"
    )
}

/// Parses Continue-style ```` ```tool ... ``` ```` blocks out of the assistant response.
/// Handles nested markdown fences inside `contents:` so blocks are never truncated early.
fn extract_tool_calls(raw: &str) -> (String, Vec<(String, HashMap<String, String>)>) {
    let mut cleaned = String::new();
    let mut calls = Vec::new();
    let mut rest = raw;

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
            let skip = after_close.find('\n').map(|i| i + 1).unwrap_or(after_close.len());
            rest = &after_close[skip..];
        } else {
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);
    (cleaned.trim().to_string(), calls)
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
                    "path" | "filepath" | "file" | "old_path" | "new_path" | "query" | "pattern" | "command" | "old_string" | "new_string" | "start_line" | "end_line"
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
    )
}

fn is_tool_allowed_in_mode(name: &str, mode: AgentMode) -> bool {
    match mode {
        AgentMode::Chat => false,
        AgentMode::Plan => is_readonly_tool(name),
        AgentMode::Agent => true,
    }
}

fn is_within_workspace(target: &Path, root: &Path) -> bool {
    let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let canon_target = fs::canonicalize(target).unwrap_or_else(|_| {
        target
            .parent()
            .and_then(|p| fs::canonicalize(p).ok())
            .map(|p| p.join(target.file_name().unwrap_or_default()))
            .unwrap_or_else(|| target.to_path_buf())
    });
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
        "read_file" | "read_file_range" | "create_new_file" | "create_folder"
        | "delete_file" | "delete_folder" | "edit_existing_file"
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
        "grep_search" => format!("\"{}\"", args.get("query").map(String::as_str).unwrap_or("")),
        "file_glob_search" => args.get("pattern").cloned().unwrap_or_default(),
        "run_terminal_command" => clip_chars(
            args.get("command").map(String::as_str).unwrap_or(""),
            48,
        ),
        "view_diff" => "git diff".to_string(),
        "read_currently_open_file" => "active editor file".to_string(),
        _ => String::new(),
    };
    (summary, target)
}

fn execute_tool(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
    active_file: Option<&Path>,
    active_content: Option<&str>,
    show_hidden: bool,
) -> (bool, String, Option<ToolUndoInfo>, Option<PathBuf>) {
    match name {
        "read_currently_open_file" => match (active_file, active_content) {
            (Some(p), Some(c)) => (
                true,
                format!("File `{}`:\n{}", make_rel(p, root), clip_chars(c, MAX_TOOL_OUTPUT_CHARS)),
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
                Err(e) => (false, format!("Failed to read {}: {e}", path.display()), None, None),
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
                .unwrap_or(start + 100);
            let path = resolve_path(p_raw, root);
            match fs::read_to_string(&path) {
                Ok(txt) => {
                    let lines: Vec<String> = txt
                        .lines()
                        .enumerate()
                        .filter(|(i, _)| i + 1 >= start && i + 1 <= end)
                        .map(|(i, l)| format!("{}: {l}", i + 1))
                        .collect();
                    (true, clip_chars(&lines.join("\n"), MAX_TOOL_OUTPUT_CHARS), None, None)
                }
                Err(e) => (false, format!("Failed to read {}: {e}", path.display()), None, None),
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
                Err(e) => (false, format!("Failed to list {}: {e}", dir.display()), None, None),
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
            match fs::remove_file(&path) {
                Ok(()) => (
                    true,
                    format!("Deleted file {}", make_rel(&path, root)),
                    prev.map(|p| ToolUndoInfo {
                        path: path.clone(),
                        prev_content: Some(p),
                        undone: false,
                    }),
                    Some(path),
                ),
                Err(e) => (false, format!("Failed to delete file: {e}"), None, None),
            }
        }
        "delete_folder" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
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
                return (false, "Missing `old_path` argument.".to_string(), None, None);
            };
            let Some(new_raw) = args.get("new_path") else {
                return (false, "Missing `new_path` argument.".to_string(), None, None);
            };
            let old_p = resolve_path(old_raw, root);
            let new_p = resolve_path(new_raw, root);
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
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::write(&path, &contents) {
                Ok(()) => (
                    true,
                    format!(
                        "{} {} ({} lines)",
                        if prev.is_some() { "Updated" } else { "Created" },
                        make_rel(&path, root),
                        contents.lines().count()
                    ),
                    Some(ToolUndoInfo {
                        path: path.clone(),
                        prev_content: prev,
                        undone: false,
                    }),
                    Some(path),
                ),
                Err(e) => (false, format!("Write failed: {e}"), None, None),
            }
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
            if old_s.is_empty() || !orig.contains(&old_s) {
                return (
                    false,
                    "old_string not found in file.".to_string(),
                    None,
                    None,
                );
            }
            let updated = orig.replacen(&old_s, &new_s, 1);
            match fs::write(&path, &updated) {
                Ok(()) => (
                    true,
                    format!("Updated {}", make_rel(&path, root)),
                    Some(ToolUndoInfo {
                        path: path.clone(),
                        prev_content: Some(orig),
                        undone: false,
                    }),
                    Some(path),
                ),
                Err(e) => (false, format!("Write failed: {e}"), None, None),
            }
        }
        "run_terminal_command" => {
            let Some(cmd_str) = args.get("command") else {
                return (false, "Missing `command` argument.".to_string(), None, None);
            };
            let base = root.unwrap_or_else(|| Path::new("."));
            let output = silent_command("cmd.exe")
                .args(["/C", cmd_str])
                .current_dir(base)
                .output();
            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);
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
                    if combined.trim().is_empty() {
                        combined = format!("Exited with code {:?}", out.status.code());
                    }
                    (
                        out.status.success(),
                        clip_chars(&combined, MAX_TOOL_OUTPUT_CHARS),
                        None,
                        None,
                    )
                }
                Err(e) => (false, format!("Command failed: {e}"), None, None),
            }
        }
        _ => (false, format!("Unknown tool `{name}`."), None, None),
    }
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
    } else if tools.iter().any(|t| t.status == ToolStatus::PendingApproval) {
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
    let verb = match tc.status {
        ToolStatus::Generating => "will",
        ToolStatus::PendingApproval => "wants to",
        ToolStatus::Running => "is running",
        ToolStatus::Done => "ran",
        ToolStatus::Errored => "failed",
        ToolStatus::Canceled => "canceled",
    };

    Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(
            0.8_f32,
            if tc.status == ToolStatus::PendingApproval {
                accent
            } else {
                pal.border
            },
        ))
        .rounding(Rounding::same(5.0))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .outer_margin(Margin::symmetric(0.0, 2.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let row = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                    let (ir, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                    match tc.status {
                        ToolStatus::Generating | ToolStatus::Running => {
                            draw_spinner(ui, ir.center(), 4.5, accent, t);
                        }
                        ToolStatus::PendingApproval => {
                            ui.painter().circle_filled(ir.center(), 3.2, accent);
                        }
                        ToolStatus::Done => {
                            let c = ir.center();
                            let s = Stroke::new(1.5_f32, theme::ACCENT_GREEN);
                            ui.painter().line_segment([c + Vec2::new(-3.2, 0.0), c + Vec2::new(-0.8, 2.6)], s);
                            ui.painter().line_segment([c + Vec2::new(-0.8, 2.6), c + Vec2::new(3.5, -2.8)], s);
                        }
                        ToolStatus::Errored | ToolStatus::Canceled => {
                            let c = ir.center();
                            let col = if tc.status == ToolStatus::Errored {
                                theme::ACCENT_RED
                            } else {
                                pal.text_dim
                            };
                            let s = Stroke::new(1.4_f32, col);
                            ui.painter().line_segment([c + Vec2::new(-2.8, -2.8), c + Vec2::new(2.8, 2.8)], s);
                            ui.painter().line_segment([c + Vec2::new(2.8, -2.8), c + Vec2::new(-2.8, 2.8)], s);
                        }
                    }

                    ui.label(
                        RichText::new(format!("{verb} {}", tc.name))
                            .size(10.8)
                            .color(pal.text_muted),
                    );
                    if let Some(tp) = tc.target_path.clone() {
                        let chip = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                let (fr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                icons::draw_file_type_icon(ui, fr.center(), &tp);
                                ui.label(
                                    RichText::new(make_rel(&tp, root))
                                        .size(10.8)
                                        .color(accent),
                                );
                            })
                            .response
                            .interact(Sense::click());
                        if chip.clicked() {
                            pending_actions.push(AgentAction::OpenFile(tp));
                        }
                    } else if !tc.summary.is_empty() {
                        ui.label(
                            RichText::new(&tc.summary)
                                .size(10.8)
                                .monospace()
                                .color(pal.text_primary),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tc.status == ToolStatus::PendingApproval {
                            if small_pill_btn(ui, "Accept", accent, Color32::WHITE).clicked() {
                                *action_approve = Some((msg_id, tc.id));
                            }
                            if small_pill_btn(ui, "Reject", pal.bg_hover, pal.text_primary).clicked() {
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
}

fn draw_empty_state(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    accent: Color32,
    ai_config: &AiConfig,
) -> Option<String> {
    let mut picked = None;
    ui.add_space(28.0);
    ui.vertical_centered(|ui| {
        let (ir, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::hover());
        let c = ir.center();
        let s = Stroke::new(1.8_f32, accent);
        ui.painter().circle_stroke(c, 11.0, Stroke::new(1.2_f32, pal.border_strong));
        ui.painter().line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], s);
        ui.painter().line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], s);
        ui.add_space(8.0);
        ui.label(
            RichText::new("Agent Mode")
                .size(14.0)
                .strong()
                .color(pal.text_bright),
        );
        ui.add_space(3.0);
        let subtitle = match ai_config.active_model() {
            Some(m) => format!("Using {} · {}", m.model, m.provider),
            None => "Add a model in Settings → AI Providers to start".to_string(),
        };
        ui.label(RichText::new(subtitle).size(11.0).color(pal.text_muted));
        ui.add_space(16.0);
        for (title, prompt) in [
            ("Explain active file", "Explain what the currently open file does step by step."),
            ("Find bugs in workspace", "Inspect the workspace files and point out any bugs or issues."),
            ("Suggest improvements", "Review the open file and suggest clean improvements."),
        ] {
            let resp = Frame::none()
                .fill(pal.bg_input)
                .stroke(Stroke::new(0.9_f32, pal.border))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(12.0, 7.0))
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 36.0).clamp(140.0, 260.0));
                    ui.label(RichText::new(title).size(11.2).color(pal.text_primary));
                })
                .response
                .interact(Sense::click());
            if resp.clicked() {
                picked = Some(prompt.to_string());
            }
            ui.add_space(6.0);
        }
    });
    picked
}

fn draw_inline_markdown(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    pal: &theme::Palette,
    accent: Color32,
    msg_id: u64,
    last_copied: &mut Option<(String, Instant)>,
) -> Vec<AgentAction> {
    let mut actions = Vec::new();
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_buf = Vec::new();
    let mut block_idx = 0usize;

    for raw in text.lines() {
        let trimmed = raw.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_code {
                in_code = true;
                code_lang = rest.split_whitespace().next().unwrap_or("txt").to_string();
                code_buf.clear();
            } else {
                let code = code_buf.join("\n");
                let key = format!("cb_{msg_id}_{block_idx}");
                let copied = last_copied.as_ref().is_some_and(|(k, _)| k == &key);
                let egui_ctx = ui.ctx().clone();
                draw_code_block_card(
                    ui,
                    &code,
                    &code_lang,
                    size - 0.8,
                    pal,
                    accent,
                    copied,
                    || {
                        egui_ctx.copy_text(code.clone());
                        *last_copied = Some((key.clone(), Instant::now()));
                    },
                    &mut actions,
                );
                block_idx += 1;
                in_code = false;
                code_lang.clear();
                code_buf.clear();
            }
            continue;
        }
        if in_code {
            code_buf.push(raw);
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("### ") {
            ui.label(RichText::new(h).size(size + 0.8).strong().color(pal.text_bright));
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            ui.label(RichText::new(h).size(size + 1.5).strong().color(pal.text_bright));
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ui.label(RichText::new(h).size(size + 2.5).strong().color(pal.text_bright));
        } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("•").size(size).color(accent));
                ui.label(RichText::new(item).size(size).color(pal.text_primary));
            });
        } else if trimmed.is_empty() {
            ui.add_space(4.0);
        } else {
            ui.label(RichText::new(raw).size(size).color(pal.text_primary));
        }
    }

    // Unclosed streaming code fence
    if in_code && !code_buf.is_empty() {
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
                            if small_pill_btn(ui, "Apply", pal.bg_hover, accent).clicked() {
                                actions.push(AgentAction::ApplyCode(code.to_string()));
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
        "py" | "python" => "py",
        "rs" | "rust" => "rs",
        "js" | "javascript" | "jsx" | "ts" | "typescript" | "tsx" => "js",
        "json" => "json",
        "toml" | "yaml" | "yml" => "toml",
        "html" | "css" | "xml" => "html",
        "md" | "markdown" => "md",
        _ => "txt",
    };
    PathBuf::from(format!("agent.{ext}"))
}

fn is_likely_truncated(content: &str) -> bool {
    let t = content.trim();
    if t.len() < 40 {
        return false;
    }
    !(t.ends_with('.') || t.ends_with('?') || t.ends_with('!') || t.ends_with(':') || t.ends_with("```"))
}

fn draw_context_gauge(
    ui: &mut egui::Ui,
    pct: f32,
    accent: Color32,
    pal: &theme::Palette,
    _on_click: impl FnOnce(),
) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(7.0, 14.0), Sense::hover());
    ui.painter()
        .rect_stroke(r, Rounding::same(1.5), Stroke::new(0.8_f32, pal.border_strong));
    let fill_h = (r.height() * pct.clamp(0.05, 1.0)).round();
    let fill_r = Rect::from_min_max(Pos2::new(r.left() + 1.0, r.bottom() - fill_h), Pos2::new(r.right() - 1.0, r.bottom() - 1.0));
    let fill_col = if pct >= 0.85 {
        theme::ACCENT_RED
    } else if pct >= 0.6 {
        theme::ACCENT_YELLOW
    } else {
        accent
    };
    ui.painter().rect_filled(fill_r, Rounding::same(1.0), fill_col);
    resp.on_hover_text(format!("Context ~{}% used", (pct * 100.0).round() as u32));
}

fn draw_chevron(ui: &egui::Ui, center: Pos2, open: bool, color: Color32) {
    let s = Stroke::new(1.3_f32, color);
    let p = ui.painter();
    if open {
        p.line_segment([center + Vec2::new(-3.0, -1.5), center + Vec2::new(0.0, 2.0)], s);
        p.line_segment([center + Vec2::new(0.0, 2.0), center + Vec2::new(3.0, -1.5)], s);
    } else {
        p.line_segment([center + Vec2::new(-1.5, -3.0), center + Vec2::new(2.0, 0.0)], s);
        p.line_segment([center + Vec2::new(2.0, 0.0), center + Vec2::new(-1.5, 3.0)], s);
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
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.6_f32, color)));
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

fn send_stop_btn(ui: &mut egui::Ui, is_stop: bool, accent: Color32, _fg: Color32) -> egui::Response {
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
        ui.painter()
            .rect_filled(Rect::from_center_size(c, Vec2::new(7.5, 7.5)), Rounding::same(1.2), Color32::WHITE);
    } else {
        let s = Stroke::new(1.7_f32, Color32::WHITE);
        ui.painter().line_segment([c + Vec2::new(0.0, 4.5), c + Vec2::new(0.0, -4.2)], s);
        ui.painter().line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(-3.6, -0.6)], s);
        ui.painter().line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(3.6, -0.6)], s);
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
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(1.2, 1.2), Vec2::new(6.0, 6.8)), Rounding::same(1.0), s);
            p.line_segment([c + Vec2::new(-3.5, 2.0), c + Vec2::new(-3.5, -4.2)], s);
            p.line_segment([c + Vec2::new(-3.5, -4.2), c + Vec2::new(1.8, -4.2)], s);
        }
        "trash" => {
            p.line_segment([c + Vec2::new(-4.0, -2.8), c + Vec2::new(4.0, -2.8)], s);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.4), Vec2::new(6.0, 6.5)), Rounding::same(1.0), s);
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
