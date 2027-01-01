use crate::app::agent::sessions::{
    now_unix, SessionStore,
};
use crate::app::ai::{
    AiConfig, ReasoningReplay,
    StreamChunk,
};
use crate::app::agent::core::make_session_id;
use crate::app::editor::review;
use eframe::egui::{
    self, Color32,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;

pub(in crate::app::agent) const MAX_AGENT_STEPS: usize = 8;
pub(in crate::app::agent) const MAX_TOOL_OUTPUT_CHARS: usize = 8000;
pub(in crate::app::agent) const EST_CONTEXT_TOKENS: usize = 32_000;
pub(in crate::app::agent) const MAX_PROMPT_HISTORY: usize = 100;
pub(in crate::app::agent) const MAX_CODE_HL_CACHE: usize = 64;
pub(in crate::app::agent) const CODE_COLLAPSE_LINES: usize = 18;
pub(in crate::app::agent) static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app::agent) enum CopyTarget {
    Msg(u64),
    CodeBlock(u64),
    ToolOut(u64, u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app::agent) enum AgentIcon {
    NewChat,
    Shield,
    At,
    Paperclip,
    Copy,
    Check,
    Edit,
    Regen,
    Fork,
    Trash,
    Continue,
    Settings,
}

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
    pub target_is_dir: bool,
    pub target_exists: bool,
    pub expanded: bool,
    pub undo: Option<ToolUndoInfo>,
    pub started_at: Option<Instant>,
    pub elapsed_secs: Option<f32>,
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
    pub created_at_unix: u64,
    pub attached_labels: Vec<String>,
    pub error_text: Option<String>,
    pub is_summary: bool,
    pub hit_step_limit: bool,
    pub raw_for_api: String,
    pub reasoning_replay: Option<ReasoningReplay>,
    pub reasoning_model_key: Option<String>,
}

impl AgentMessage {
    pub(in crate::app::agent) fn user(id: u64, content: String, api_content: String, attached_labels: Vec<String>) -> Self {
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
            created_at_unix: now_unix(),
            attached_labels,
            error_text: None,
            is_summary: false,
            hit_step_limit: false,
            raw_for_api: api_content,
            reasoning_replay: None,
            reasoning_model_key: None,
        }
    }

    pub(in crate::app::agent) fn assistant(id: u64) -> Self {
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
            created_at_unix: now_unix(),
            attached_labels: Vec::new(),
            error_text: None,
            is_summary: false,
            hit_step_limit: false,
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
    OpenFileAtLine(PathBuf, usize),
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
    OpenAgentSettings,
}

pub(in crate::app::agent) struct RunningToolJob {
    pub(in crate::app::agent) msg_id: u64,
    pub(in crate::app::agent) call_id: u64,
    pub(in crate::app::agent) rx: Receiver<(bool, String, Option<ToolUndoInfo>, Option<PathBuf>, Option<PendingFileProposal>)>,
}

pub struct AgentContext<'a> {
    pub root: Option<&'a Path>,
    pub active_file: Option<&'a Path>,
    pub active_content: Option<&'a str>,
    pub show_hidden: bool,
    pub font_size: f32,
    pub accent: Color32,
    pub ai_config: &'a mut AiConfig,
    pub block_badges: &'a HashMap<u64, review::BlockBadgeInfo>,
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
    pub(in crate::app::agent) todo_anim: f32,
    pub context_cache_root: Option<PathBuf>,
    pub(in crate::app::agent) next_id: u64,
    pub(in crate::app::agent) stream_rx: Option<Receiver<StreamChunk>>,
    pub(in crate::app::agent) cancel_flag: Option<Arc<AtomicBool>>,
    pub(in crate::app::agent) tool_cancel_flag: Option<Arc<AtomicBool>>,
    pub(in crate::app::agent) active_msg_id: Option<u64>,
    pub(in crate::app::agent) active_model_key: Option<String>,
    pub(in crate::app::agent) session_id: String,
    pub(in crate::app::agent) truncated_turn: bool,
    pub(in crate::app::agent) running_tool: Option<RunningToolJob>,
    pub(in crate::app::agent) steps_in_turn: usize,
    pub(in crate::app::agent) needs_followup: bool,
    pub(in crate::app::agent) followup_hint: Option<String>,
    pub(in crate::app::agent) reasoning_retry_used: bool,
    pub(in crate::app::agent) tool_repair_attempts: u8,
    pub(in crate::app::agent) pending_actions: Vec<AgentAction>,
    pub(in crate::app::agent) scroll_to_bottom: bool,
    pub(in crate::app::agent) feed_pinned_to_bottom: bool,
    pub(in crate::app::agent) tool_buffer: String,
    pub(in crate::app::agent) last_copied: Option<(CopyTarget, Instant)>,
    pub(in crate::app::agent) anim_expand: HashMap<u64, f32>,
    pub(in crate::app::agent) native_tools_unsupported: HashSet<String>,
    pub(in crate::app::agent) retry_without_native_tools: bool,
    // Sessions & header popovers
    pub(in crate::app::agent) sessions: SessionStore,
    pub(in crate::app::agent) session_title: String,
    pub(in crate::app::agent) session_title_custom: bool,
    pub(in crate::app::agent) session_created_at_unix: u64,
    pub(in crate::app::agent) sessions_filter: String,
    pub(in crate::app::agent) renaming_session_id: Option<String>,
    pub(in crate::app::agent) rename_buffer: String,
    pub(in crate::app::agent) pending_delete_session_id: Option<String>,
    // Composer history & pickers
    pub(in crate::app::agent) prompt_history: Vec<String>,
    pub(in crate::app::agent) history_idx: Option<usize>,
    pub(in crate::app::agent) history_draft_stash: String,
    pub(in crate::app::agent) slash_sel: usize,
    pub(in crate::app::agent) slash_dismissed: bool,
    pub(in crate::app::agent) last_draft_for_slash: String,
    pub(in crate::app::agent) context_sel: usize,
    pub(in crate::app::agent) context_focus_pending: bool,
    pub(in crate::app::agent) context_trigger_range: Option<(usize, usize)>,
    pub(in crate::app::agent) context_files_dirty: bool,
    pub(in crate::app::agent) composer_text_h: f32,
    pub(in crate::app::agent) attached_token_cache: HashMap<PathBuf, usize>,
    // Feed editing, folding & caches
    pub(in crate::app::agent) editing_msg: Option<(u64, String)>,
    pub(in crate::app::agent) collapsed_code_blocks: HashMap<u64, bool>,
    pub(in crate::app::agent) md_file_cache_root: Option<PathBuf>,
    pub(in crate::app::agent) md_file_cache: HashMap<String, Option<PathBuf>>,
    pub(in crate::app::agent) code_hl_cache: HashMap<(u64, u32, bool), egui::text::LayoutJob>,
}

impl Default for AgentPanelState {
    fn default() -> Self {
        let sessions = SessionStore::load();
        let next_id = sessions.max_item_id().saturating_add(1).max(1);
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
            next_id,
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
            feed_pinned_to_bottom: true,
            tool_buffer: String::new(),
            last_copied: None,
            anim_expand: HashMap::new(),
            native_tools_unsupported: HashSet::new(),
            retry_without_native_tools: false,
            sessions,
            session_title: "New Chat".to_string(),
            session_title_custom: false,
            session_created_at_unix: now_unix(),
            sessions_filter: String::new(),
            renaming_session_id: None,
            rename_buffer: String::new(),
            pending_delete_session_id: None,
            prompt_history: Vec::new(),
            history_idx: None,
            history_draft_stash: String::new(),
            slash_sel: 0,
            slash_dismissed: false,
            last_draft_for_slash: String::new(),
            context_sel: 0,
            context_focus_pending: false,
            context_trigger_range: None,
            context_files_dirty: true,
            composer_text_h: 22.0,
            attached_token_cache: HashMap::new(),
            editing_msg: None,
            collapsed_code_blocks: HashMap::new(),
            md_file_cache_root: None,
            md_file_cache: HashMap::new(),
            code_hl_cache: HashMap::new(),
        }
    }
}

