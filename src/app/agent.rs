use super::agent_sessions::{
    derive_auto_title, export_session_markdown, now_unix, relative_age, sanitize_filename,
    SavedSession, SessionStore,
};
use super::ai::{
    self, AiConfig, AiModel, ChatMessage as ApiMessage, NativeToolCall, ReasoningReplay,
    StreamChunk,
};
use super::icons;
use super::python::silent_command;
use super::syntax;
use super::theme;
use super::window::fuzzy_score;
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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_AGENT_STEPS: usize = 8;
const MAX_TOOL_OUTPUT_CHARS: usize = 8000;
const EST_CONTEXT_TOKENS: usize = 32_000;
const MAX_PROMPT_HISTORY: usize = 100;
const MAX_CODE_HL_CACHE: usize = 64;
const CODE_COLLAPSE_LINES: usize = 18;
static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyTarget {
    Msg(u64),
    CodeBlock(u64),
    ToolOut(u64, u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AgentIcon {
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
    feed_pinned_to_bottom: bool,
    tool_buffer: String,
    last_copied: Option<(CopyTarget, Instant)>,
    anim_expand: HashMap<u64, f32>,
    native_tools_unsupported: HashSet<String>,
    retry_without_native_tools: bool,
    // Sessions & header popovers
    sessions: SessionStore,
    session_title: String,
    session_title_custom: bool,
    session_created_at_unix: u64,
    sessions_filter: String,
    renaming_session_id: Option<String>,
    rename_buffer: String,
    pending_delete_session_id: Option<String>,
    // Composer history & pickers
    prompt_history: Vec<String>,
    history_idx: Option<usize>,
    history_draft_stash: String,
    slash_sel: usize,
    slash_dismissed: bool,
    last_draft_for_slash: String,
    context_sel: usize,
    context_focus_pending: bool,
    context_trigger_range: Option<(usize, usize)>,
    context_files_dirty: bool,
    composer_text_h: f32,
    attached_token_cache: HashMap<PathBuf, usize>,
    // Feed editing, folding & caches
    editing_msg: Option<(u64, String)>,
    collapsed_code_blocks: HashMap<u64, bool>,
    md_file_cache_root: Option<PathBuf>,
    md_file_cache: HashMap<String, Option<PathBuf>>,
    code_hl_cache: HashMap<(u64, u32, bool), egui::text::LayoutJob>,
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

impl AgentPanelState {
    pub fn cycle_mode(&mut self) {
        self.mode = self.mode.next();
    }

    pub fn new_session(&mut self) {
        self.stop_generation();
        self.snapshot_current_session();
        self.sessions.save();
        self.apply_clean_reset();
    }

    fn apply_clean_reset(&mut self) {
        self.messages.clear();
        self.attached_files.clear();
        self.attached_token_cache.clear();
        self.draft.clear();
        self.tool_buffer.clear();
        self.todo_items.clear();
        self.todo_collapsed = false;
        self.todo_anim = 1.0;
        self.show_context_picker = false;
        self.context_query.clear();
        self.context_sel = 0;
        self.context_focus_pending = false;
        self.context_trigger_range = None;
        self.active_msg_id = None;
        self.session_id = make_session_id();
        self.session_title = "New Chat".to_string();
        self.session_title_custom = false;
        self.session_created_at_unix = now_unix();
        self.active_model_key = None;
        self.truncated_turn = false;
        self.steps_in_turn = 0;
        self.needs_followup = false;
        self.followup_hint = None;
        self.reasoning_retry_used = false;
        self.tool_repair_attempts = 0;
        self.retry_without_native_tools = false;
        self.last_copied = None;
        self.scroll_to_bottom = false;
        self.feed_pinned_to_bottom = true;
        self.anim_expand.clear();
        self.editing_msg = None;
        self.collapsed_code_blocks.clear();
        self.code_hl_cache.clear();
        self.history_idx = None;
        self.history_draft_stash.clear();
        self.slash_sel = 0;
        self.slash_dismissed = false;
        self.last_draft_for_slash.clear();
        self.composer_text_h = 22.0;
        self.pending_delete_session_id = None;
        self.renaming_session_id = None;
        self.rename_buffer.clear();
    }

    pub fn save_sessions(&mut self) {
        self.snapshot_current_session();
        self.sessions.save();
    }

    pub fn session_summaries(&self) -> Vec<(String, String, usize, &'static str, String)> {
        let q = self.sessions_filter.trim().to_lowercase();
        self.sessions
            .sessions
            .iter()
            .filter(|s| q.is_empty() || s.title.to_lowercase().contains(&q))
            .map(|s| {
                (
                    s.id.clone(),
                    s.title.clone(),
                    s.messages.len(),
                    s.mode.label(),
                    relative_age(s.updated_at_unix),
                )
            })
            .collect()
    }

    /// Renders standalone compact Agent Settings as a tab inside the editor area.
    /// Returns `true` if the user clicked to open AI Providers settings.
    pub fn draw_settings_tab(
        &mut self,
        ui: &mut egui::Ui,
        ai_config: &mut AiConfig,
        accent: Color32,
    ) -> bool {
        let mut open_ai_providers = false;
        let pal = theme::palette();
        let bg_card = pal.bg_card;
        let card_border = pal.border;
        let divider_col = pal.divider;
        let hover_bg = pal.bg_hover;
        let nav_active_bg = pal.bg_nav_active;
        let text_bright = pal.text_bright;
        let text_primary = pal.text_primary;
        let text_muted = pal.text_muted;
        let text_dim = pal.text_dim;
        let accent_fg = theme::contrast_fg(accent);
        let subtle_btn_bg = if pal.is_light {
            theme::mix_color(pal.bg_card, pal.bg_hover, 0.7)
        } else {
            theme::mix_color(pal.bg_card, pal.border_strong, 0.35)
        };

        // Compact header bar
        let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::hover());
        let ic_pos = Pos2::new(hr.left() + 26.0, hr.center().y);
        icons::draw_agent_mode_icon(ui, ic_pos, accent);
        ui.painter().text(
            Pos2::new(hr.left() + 42.0, hr.top() + 18.0),
            egui::Align2::LEFT_CENTER,
            "Agent Settings",
            FontId::proportional(15.2),
            text_bright,
        );
        ui.painter().text(
            Pos2::new(hr.left() + 42.0, hr.top() + 35.0),
            egui::Align2::LEFT_CENTER,
            "Mode, model, context window, and saved conversation history.",
            FontId::proportional(10.8),
            text_muted,
        );
        ui.painter().line_segment(
            [
                Pos2::new(hr.left() + 22.0, hr.bottom() - 1.0),
                Pos2::new(hr.right() - 22.0, hr.bottom() - 1.0),
            ],
            Stroke::new(1.0_f32, divider_col),
        );

        let draw_sec_hdr = |ui: &mut egui::Ui, label: &str| {
            ui.label(
                RichText::new(label.to_ascii_uppercase())
                    .size(10.0)
                    .strong()
                    .color(text_dim),
            );
            ui.add_space(4.0);
        };
        let draw_toggle = |ui: &mut egui::Ui, id_s: &str, val: &mut bool| {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
            let t = ui.ctx().animate_bool(Id::new(id_s), *val);
            let bg = theme::mix_color(pal.border_strong, accent, t);
            ui.painter().rect_filled(r, Rounding::same(9.0), bg);
            let kx = egui::lerp((r.left() + 9.0)..=(r.right() - 9.0), t);
            ui.painter()
                .circle_filled(Pos2::new(kx, r.center().y), 6.5, Color32::WHITE);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                *val = !*val;
            }
        };
        let draw_row = |ui: &mut egui::Ui, title: &str, desc: &str, right: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                ui.add_space(0.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).size(12.0).color(text_bright));
                    ui.label(RichText::new(desc).size(10.4).color(text_dim));
                    ui.add_space(6.0);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    right(ui);
                });
            });
        };
        let draw_div = |ui: &mut egui::Ui| {
            let (dr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().line_segment([dr.left_center(), dr.right_center()], Stroke::new(1.0_f32, divider_col));
        };

        Frame::none()
            .inner_margin(Margin {
                left: 22.0,
                right: 14.0,
                top: 10.0,
                bottom: 16.0,
            })
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("agent_standalone_settings_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let body_w = (ui.available_width() - 12.0).clamp(320.0, 760.0);
                        ui.set_min_width(body_w);
                        ui.set_max_width(body_w);

                        let active_model_opt = ai_config.active_model();
                        let (est_tok, tok_limit, pct) = self.context_usage(active_model_opt);
                        let model_supports_reasoning = active_model_opt.is_some_and(|m| m.reasoning);
                        let has_running = self.is_streaming;

                        draw_sec_hdr(ui, "Mode & Behavior");
                        Frame::none()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0_f32, card_border))
                            .rounding(Rounding::same(9.0))
                            .inner_margin(Margin::symmetric(14.0, 2.0))
                            .show(ui, |ui| {
                                ui.set_width(body_w - 28.0);
                                let mut cur_mode = self.mode;
                                draw_row(ui, "Mode", cur_mode.description(), &mut |ui| {
                                    Frame::none()
                                        .fill(pal.bg_input)
                                        .stroke(Stroke::new(0.8_f32, card_border))
                                        .rounding(Rounding::same(6.0))
                                        .inner_margin(Margin::symmetric(2.0, 2.0))
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                            for m in [AgentMode::Agent, AgentMode::Plan, AgentMode::Chat] {
                                                let act = cur_mode == m;
                                                let resp = ui.add(
                                                    egui::Button::new(
                                                        RichText::new(m.label())
                                                            .size(10.8)
                                                            .color(if act { accent_fg } else { text_muted }),
                                                    )
                                                    .fill(if act { accent } else { Color32::TRANSPARENT })
                                                    .stroke(Stroke::NONE)
                                                    .rounding(Rounding::same(4.5))
                                                    .min_size(Vec2::new(50.0, 22.0)),
                                                );
                                                if resp.clicked() {
                                                    cur_mode = m;
                                                }
                                            }
                                        });
                                });
                                self.mode = cur_mode;
                                draw_div(ui);

                                draw_row(ui, "Model", "Active provider & model for new prompts.", &mut |ui| {
                                    if ai_config.models.is_empty() {
                                        if ui.button("Add model...").clicked() {
                                            open_ai_providers = true;
                                        }
                                    } else {
                                        if small_pill_btn(ui, "Manage", subtle_btn_bg, text_primary)
                                            .on_hover_text("Open AI Providers settings")
                                            .clicked()
                                        {
                                            open_ai_providers = true;
                                        }
                                        let cur_name = ai_config
                                            .active_model()
                                            .map(|m| m.model.rsplit('/').next().unwrap_or(&m.model).to_string())
                                            .unwrap_or_else(|| "Select model".to_string());
                                        egui::ComboBox::from_id_salt("agent_tab_model_cb")
                                            .selected_text(cur_name)
                                            .width(190.0)
                                            .show_ui(ui, |ui| {
                                                for (idx, m) in ai_config.models.iter().enumerate() {
                                                    let active = ai_config.active_idx == Some(idx);
                                                    let short = m.model.rsplit('/').next().unwrap_or(&m.model);
                                                    if ui.selectable_label(active, format!("{} ({})", short, m.provider)).clicked() {
                                                        ai_config.active_idx = Some(idx);
                                                        ai_config.save();
                                                    }
                                                }
                                            });
                                    }
                                });
                                draw_div(ui);

                                let mut r_on = self.reasoning_enabled;
                                draw_row(
                                    ui,
                                    "Thinking / Reasoning",
                                    if model_supports_reasoning {
                                        "Emit reasoning tokens before final answers."
                                    } else {
                                        "Current model has reasoning disabled in AI Providers."
                                    },
                                    &mut |ui| draw_toggle(ui, "agent_tab_think_tgl", &mut r_on),
                                );
                                self.reasoning_enabled = r_on;
                                draw_div(ui);

                                let mut aa = self.auto_approve_edits;
                                draw_row(
                                    ui,
                                    "Auto-Approve Edits",
                                    "Apply file edits without asking (shell & deletes follow Security).",
                                    &mut |ui| draw_toggle(ui, "agent_tab_auto_tgl", &mut aa),
                                );
                                self.auto_approve_edits = aa;
                                draw_div(ui);

                                let mut uaf = self.use_active_file;
                                draw_row(
                                    ui,
                                    "Include Active File",
                                    "Attach the open editor tab automatically.",
                                    &mut |ui| draw_toggle(ui, "agent_tab_active_file_tgl", &mut uaf),
                                );
                                self.use_active_file = uaf;
                            });

                        ui.add_space(12.0);
                        draw_sec_hdr(ui, "Context & Session");
                        Frame::none()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0_f32, card_border))
                            .rounding(Rounding::same(9.0))
                            .inner_margin(Margin::symmetric(14.0, 9.0))
                            .show(ui, |ui| {
                                ui.set_width(body_w - 28.0);
                                let pct_i = (pct * 100.0).round() as i32;
                                let bar_col = if pct >= 0.80 {
                                    theme::ACCENT_RED
                                } else if pct >= 0.55 {
                                    theme::ACCENT_YELLOW
                                } else {
                                    theme::ACCENT_GREEN
                                };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "~{:.1}k / {:.0}k ({pct_i}%)",
                                            est_tok as f32 / 1000.0,
                                            tok_limit as f32 / 1000.0
                                        ))
                                        .size(11.0)
                                        .monospace()
                                        .color(if pct >= 0.55 { bar_col } else { text_primary }),
                                    );
                                    let bar_w = (ui.available_width() - 236.0).clamp(40.0, 180.0);
                                    let (br, _) = ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                                    ui.painter().rect_filled(br, Rounding::same(3.0), hover_bg);
                                    if pct > 0.005 {
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(br.min, Vec2::new(br.width() * pct, br.height())),
                                            Rounding::same(3.0),
                                            bar_col,
                                        );
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                                        let can_compact = !has_running && self.messages.len() >= 4;
                                        let draw_act = |ui: &mut egui::Ui, label: &str, w: f32, enabled: bool, kind: u8| -> bool {
                                            let (ar, aresp) = ui.allocate_exact_size(
                                                Vec2::new(w, 24.0),
                                                if enabled { Sense::click() } else { Sense::hover() },
                                            );
                                            let bg = if enabled && aresp.hovered() { hover_bg } else { subtle_btn_bg };
                                            let fg = if enabled { text_primary } else { text_dim };
                                            ui.painter().rect_filled(ar, Rounding::same(6.0), bg);
                                            ui.painter().rect_stroke(ar, Rounding::same(6.0), Stroke::new(0.9_f32, if enabled && aresp.hovered() { pal.border_strong } else { card_border }));
                                            let ip = Pos2::new(ar.left() + 12.0, ar.center().y);
                                            match kind {
                                                0 => icons::draw_compact_icon(ui, ip, fg),
                                                1 => icons::draw_mini_plus_icon(ui, ip, fg),
                                                _ => icons::draw_export_icon(ui, ip, fg),
                                            }
                                            ui.painter().text(
                                                Pos2::new(ar.left() + 23.0, ar.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                label,
                                                FontId::proportional(10.8),
                                                fg,
                                            );
                                            if enabled && aresp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            enabled && aresp.clicked()
                                        };
                                        if draw_act(ui, "Export", 68.0, !self.messages.is_empty(), 2) {
                                            let sid = self.session_id.clone();
                                            self.export_session_with_dialog(&sid);
                                        }
                                        if draw_act(ui, "New", 56.0, true, 1) {
                                            self.new_session();
                                        }
                                        if draw_act(ui, "Compact", 78.0, can_compact, 0) {
                                            self.compact_conversation();
                                        }
                                    });
                                });
                            });

                        ui.add_space(12.0);
                        draw_sec_hdr(ui, "Chat History");
                        Frame::none()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0_f32, card_border))
                            .rounding(Rounding::same(9.0))
                            .inner_margin(Margin::symmetric(14.0, 9.0))
                            .show(ui, |ui| {
                                ui.set_width(body_w - 28.0);
                                ui.add(
                                    TextEdit::singleline(&mut self.sessions_filter)
                                        .hint_text("Search conversations...")
                                        .desired_width(ui.available_width()),
                                );
                                ui.add_space(5.0);
                                let list = self.session_summaries();
                                let active_id = self.session_id.clone();
                                if list.is_empty() {
                                    ui.label(RichText::new("No saved conversations yet.").size(10.8).color(text_dim));
                                } else {
                                    let mut act_switch: Option<String> = None;
                                    let mut act_export: Option<String> = None;
                                    let mut act_delete: Option<String> = None;
                                    let mut act_rename: Option<(String, String)> = None;
                                    ScrollArea::vertical()
                                        .id_salt("agent_tab_history_scroll")
                                        .max_height(210.0)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            for (idx, (sid, stitle, mcnt, mlabel, age)) in list.into_iter().enumerate() {
                                                if idx > 0 {
                                                    draw_div(ui);
                                                }
                                                let is_cur = sid == active_id;
                                                let is_renaming = self.renaming_session_id.as_deref() == Some(sid.as_str());
                                                let is_armed_del = self.pending_delete_session_id.as_deref() == Some(sid.as_str());
                                                let fr = Frame::none()
                                                    .fill(if is_cur { nav_active_bg } else { Color32::TRANSPARENT })
                                                    .rounding(Rounding::same(5.0))
                                                    .inner_margin(Margin::symmetric(8.0, 4.0))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            if is_renaming {
                                                                let re = ui.add(
                                                                    TextEdit::singleline(&mut self.rename_buffer)
                                                                        .desired_width((ui.available_width() - 96.0).max(100.0)),
                                                                );
                                                                if re.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                                                    act_rename = Some((sid.clone(), self.rename_buffer.clone()));
                                                                }
                                                                if ui.small_button("Save").clicked() {
                                                                    act_rename = Some((sid.clone(), self.rename_buffer.clone()));
                                                                }
                                                                if ui.small_button("Cancel").clicked() {
                                                                    self.renaming_session_id = None;
                                                                    self.rename_buffer.clear();
                                                                }
                                                            } else {
                                                                let row_r = ui
                                                                    .horizontal(|ui| {
                                                                        ui.set_width((ui.available_width() - 84.0).max(120.0));
                                                                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                RichText::new(&stitle)
                                                                                    .size(11.3)
                                                                                    .strong()
                                                                                    .color(if is_cur { text_bright } else { text_primary }),
                                                                            )
                                                                            .truncate(),
                                                                        );
                                                                        ui.label(
                                                                            RichText::new(format!("{mcnt} | {mlabel} | {age}"))
                                                                                .size(9.6)
                                                                                .monospace()
                                                                                .color(text_dim),
                                                                        );
                                                                    })
                                                                    .response
                                                                    .interact(Sense::click());
                                                                if row_r.hovered() {
                                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                                }
                                                                if row_r.on_hover_text("Click to switch to this chat").clicked() {
                                                                    act_switch = Some(sid.clone());
                                                                }
                                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                                                    let draw_mini = |ui: &mut egui::Ui, tip: &str, fg: Color32, kind: u8| -> bool {
                                                                        let (mr, mresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                                                        if mresp.hovered() {
                                                                            ui.painter().rect_filled(mr, Rounding::same(4.0), hover_bg);
                                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                                        }
                                                                        match kind {
                                                                            0 => icons::draw_toolbar_delete(ui, mr.center(), fg),
                                                                            1 => icons::draw_export_icon(ui, mr.center(), fg),
                                                                            _ => icons::draw_edit_pencil_icon(ui, mr.center(), fg),
                                                                        }
                                                                        mresp.on_hover_text(tip).clicked()
                                                                    };
                                                                    if draw_mini(
                                                                        ui,
                                                                        if is_armed_del { "Click again to delete" } else { "Delete" },
                                                                        if is_armed_del { theme::ACCENT_RED } else { text_dim },
                                                                        0,
                                                                    ) {
                                                                        if is_armed_del {
                                                                            act_delete = Some(sid.clone());
                                                                        } else {
                                                                            self.pending_delete_session_id = Some(sid.clone());
                                                                        }
                                                                    }
                                                                    if draw_mini(ui, "Export to Markdown", text_dim, 1) {
                                                                        act_export = Some(sid.clone());
                                                                    }
                                                                    if draw_mini(ui, "Rename", text_dim, 2) {
                                                                        self.renaming_session_id = Some(sid.clone());
                                                                        self.rename_buffer = stitle.clone();
                                                                    }
                                                                });
                                                            }
                                                        });
                                                    });
                                                if is_cur {
                                                    let rr = fr.response.rect;
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_size(Pos2::new(rr.left(), rr.top() + 4.0), Vec2::new(2.5, (rr.height() - 8.0).max(4.0))),
                                                        Rounding::same(1.5),
                                                        accent,
                                                    );
                                                }
                                            }
                                        });
                                    if let Some((sid, nt)) = act_rename {
                                        self.rename_session(&sid, nt);
                                        self.renaming_session_id = None;
                                        self.rename_buffer.clear();
                                    }
                                    if let Some(sid) = act_export {
                                        self.export_session_with_dialog(&sid);
                                    }
                                    if let Some(sid) = act_delete {
                                        self.delete_session(&sid);
                                    }
                                    if let Some(sid) = act_switch {
                                        self.switch_session(&sid);
                                    }
                                }
                            });

                        ui.add_space(12.0);
                        draw_sec_hdr(ui, "Quick Commands");
                        Frame::none()
                            .fill(bg_card)
                            .stroke(Stroke::new(1.0_f32, card_border))
                            .rounding(Rounding::same(9.0))
                            .inner_margin(Margin::symmetric(12.0, 9.0))
                            .show(ui, |ui| {
                                ui.set_width(body_w - 24.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                    for (cmd, tip) in [
                                        ("@file", "Attach workspace files"),
                                        ("/agent", "Switch mode"),
                                        ("/model", "Switch AI model"),
                                        ("/new", "New chat"),
                                        ("/compress", "Compact history"),
                                        ("/fix", "Fix active file"),
                                        ("/explain", "Explain active file"),
                                        ("/refactor", "Refactor code"),
                                        ("/test", "Write unit tests"),
                                        ("/review", "Review for bugs"),
                                    ] {
                                        Frame::none()
                                            .fill(subtle_btn_bg)
                                            .stroke(Stroke::new(0.8_f32, card_border))
                                            .rounding(Rounding::same(5.0))
                                            .inner_margin(Margin::symmetric(7.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(cmd).size(10.2).monospace().color(accent))
                                                    .on_hover_text(tip);
                                            });
                                    }
                                });
                            });
                    });
            });

        open_ai_providers
    }

    fn snapshot_current_session(&mut self) {
        let already_saved = self.sessions.sessions.iter().any(|s| s.id == self.session_id);
        if self.messages.is_empty() && !already_saved {
            return;
        }
        if !self.session_title_custom {
            self.session_title = derive_auto_title(&self.messages);
        }
        let saved = SavedSession {
            id: self.session_id.clone(),
            title: self.session_title.clone(),
            title_custom: self.session_title_custom,
            mode: self.mode,
            model_key: self.active_model_key.clone(),
            created_at_unix: self.session_created_at_unix,
            updated_at_unix: now_unix(),
            messages: self.messages.clone(),
            todo_items: self.todo_items.clone(),
            todo_collapsed: self.todo_collapsed,
            use_active_file: self.use_active_file,
            reasoning_enabled: self.reasoning_enabled,
            auto_approve_edits: self.auto_approve_edits,
            attached_files: self.attached_files.clone(),
        };
        self.sessions.upsert(saved);
    }

    fn switch_session(&mut self, id: &str) {
        if id == self.session_id {
            return;
        }
        let Some(target) = self.sessions.sessions.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        self.stop_generation();
        self.snapshot_current_session();
        self.apply_clean_reset();
        self.session_id = target.id;
        self.session_title = target.title;
        self.session_title_custom = target.title_custom;
        self.session_created_at_unix = target.created_at_unix;
        self.mode = target.mode;
        self.active_model_key = target.model_key;
        self.messages = target.messages;
        self.todo_items = target.todo_items;
        self.todo_collapsed = target.todo_collapsed;
        self.todo_anim = if target.todo_collapsed { 0.0 } else { 1.0 };
        self.use_active_file = target.use_active_file;
        self.reasoning_enabled = target.reasoning_enabled;
        self.auto_approve_edits = target.auto_approve_edits;
        self.attached_files = target.attached_files;
        for fp in &self.attached_files {
            if let Ok(m) = fs::metadata(fp) {
                self.attached_token_cache
                    .insert(fp.clone(), (m.len() as usize).min(8_000) / 4);
            }
        }
        self.scroll_to_bottom = true;
        self.feed_pinned_to_bottom = true;
        self.sessions.save();
    }

    fn rename_session(&mut self, id: &str, new_title: String) {
        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return;
        }
        if id == self.session_id {
            self.session_title = trimmed.to_string();
            self.session_title_custom = true;
            self.snapshot_current_session();
        } else if let Some(s) = self.sessions.sessions.iter_mut().find(|s| s.id == id) {
            s.title = trimmed.to_string();
            s.title_custom = true;
            s.updated_at_unix = now_unix();
            self.sessions.dirty = true;
        }
        self.sessions.save();
    }

    fn delete_session(&mut self, id: &str) {
        let deleting_active = id == self.session_id;
        self.sessions.remove(id);
        self.pending_delete_session_id = None;
        if self.renaming_session_id.as_deref() == Some(id) {
            self.renaming_session_id = None;
            self.rename_buffer.clear();
        }
        if deleting_active {
            self.stop_generation();
            let next_id = self.sessions.sessions.first().map(|s| s.id.clone());
            self.apply_clean_reset();
            if let Some(nid) = next_id {
                if let Some(target) = self.sessions.sessions.iter().find(|s| s.id == nid).cloned() {
                    self.session_id = target.id;
                    self.session_title = target.title;
                    self.session_title_custom = target.title_custom;
                    self.session_created_at_unix = target.created_at_unix;
                    self.mode = target.mode;
                    self.active_model_key = target.model_key;
                    self.messages = target.messages;
                    self.todo_items = target.todo_items;
                    self.todo_collapsed = target.todo_collapsed;
                    self.todo_anim = if target.todo_collapsed { 0.0 } else { 1.0 };
                    self.use_active_file = target.use_active_file;
                    self.reasoning_enabled = target.reasoning_enabled;
                    self.auto_approve_edits = target.auto_approve_edits;
                    self.attached_files = target.attached_files;
                }
            }
        }
        self.sessions.save();
    }

    fn export_session_with_dialog(&mut self, id: &str) {
        self.snapshot_current_session();
        let Some(s) = self.sessions.sessions.iter().find(|s| s.id == id).cloned() else {
            self.pending_actions
                .push(AgentAction::Notify("No messages to export yet.".to_string()));
            return;
        };
        let default_name = format!("{}.md", sanitize_filename(&s.title));
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name(&default_name)
            .save_file()
        {
            let md = export_session_markdown(&s);
            match fs::write(&path, md) {
                Ok(()) => self.pending_actions.push(AgentAction::Notify(format!(
                    "Exported chat to {}",
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file.md")
                ))),
                Err(e) => self
                    .pending_actions
                    .push(AgentAction::Notify(format!("Export failed: {e}"))),
            }
        }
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
        self.followup_hint = None;
        self.retry_without_native_tools = false;
        self.steps_in_turn = 0;
        self.tool_repair_attempts = 0;
        if let Some(mid) = self.active_msg_id.take() {
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                    m.reasoning_secs = m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                }
                for tc in &mut m.tool_calls {
                    if matches!(
                        tc.status,
                        ToolStatus::Generating | ToolStatus::Running | ToolStatus::PendingApproval
                    ) {
                        if let Some(st) = tc.started_at.take() {
                            tc.elapsed_secs = Some(st.elapsed().as_secs_f32());
                        }
                        tc.status = ToolStatus::Canceled;
                        if tc.output.is_empty() {
                            tc.output = "Canceled by user.".to_string();
                        }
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

    fn context_usage(&self, model: Option<&AiModel>) -> (usize, usize, f32) {
        let limit = model
            .map(|m| estimated_model_context_tokens(&m.model))
            .unwrap_or(EST_CONTEXT_TOKENS);
        let start_idx = self
            .messages
            .iter()
            .rposition(|m| m.is_summary)
            .unwrap_or(0);
        let mut chars = 0usize;
        for m in &self.messages[start_idx..] {
            match m.role {
                MsgRole::User => {
                    let src = if m.raw_for_api.is_empty() {
                        &m.content
                    } else {
                        &m.raw_for_api
                    };
                    chars += src.chars().count();
                }
                MsgRole::Assistant => {
                    let src = if m.content.is_empty() {
                        &m.raw_for_api
                    } else {
                        &m.content
                    };
                    chars += src.chars().count();
                    if self.active_msg_id == Some(m.id) {
                        chars += m.reasoning.chars().count();
                    }
                    for tc in &m.tool_calls {
                        chars += tc.args_json.chars().count();
                        chars += tc.output.chars().count().min(MAX_TOOL_OUTPUT_CHARS);
                    }
                }
            }
        }
        let est_tokens = chars.div_ceil(4);
        let pct = (est_tokens as f32 / limit.max(1) as f32).clamp(0.0, 1.0);
        (est_tokens, limit, pct)
    }

    fn submit_prompt(&mut self, text: String, ctx: &AgentContext<'_>) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(model) = ctx.ai_config.active_model().cloned() else {
            self.pending_actions.push(AgentAction::Notify(
                "No AI model configured - add one in Settings -> AI Providers".to_string(),
            ));
            return;
        };

        if self.prompt_history.last().map(String::as_str) != Some(trimmed) {
            self.prompt_history.push(trimmed.to_string());
            if self.prompt_history.len() > MAX_PROMPT_HISTORY {
                self.prompt_history.remove(0);
            }
        }
        self.history_idx = None;
        self.history_draft_stash.clear();
        self.slash_sel = 0;
        self.slash_dismissed = false;
        self.context_trigger_range = None;
        self.composer_text_h = 22.0;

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
        if !self.session_title_custom && self.session_title == "New Chat" {
            self.session_title = derive_auto_title(&self.messages);
        }
        self.draft.clear();
        self.show_context_picker = false;
        self.steps_in_turn = 0;
        self.reasoning_retry_used = false;
        self.followup_hint = None;
        self.tool_repair_attempts = 0;
        self.scroll_to_bottom = true;
        self.feed_pinned_to_bottom = true;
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
        if self.is_streaming || self.running_tool.is_some() {
            self.pending_actions.push(AgentAction::Notify(
                "Stop the active response before compacting.".to_string(),
            ));
            return;
        }
        if self.messages.len() < 4 {
            self.pending_actions.push(AgentAction::Notify(
                "Need at least 4 messages to compact.".to_string(),
            ));
            return;
        }
        let start_idx = self
            .messages
            .iter()
            .rposition(|m| m.is_summary)
            .unwrap_or(0);
        let keep_tail = 2.min(self.messages.len().saturating_sub(start_idx));
        let cut = self.messages.len().saturating_sub(keep_tail);
        if cut <= start_idx {
            self.pending_actions.push(AgentAction::Notify(
                "Nothing older to compact yet.".to_string(),
            ));
            return;
        }
        let mut bullet_lines = Vec::new();
        let mut compacted_count = 0usize;
        for m in &self.messages[start_idx..cut] {
            if m.is_summary {
                for line in m.content.lines().skip(1) {
                    if !line.trim().is_empty() {
                        bullet_lines.push(line.to_string());
                    }
                }
                continue;
            }
            compacted_count += 1;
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
                let st = match tc.status {
                    ToolStatus::Done => "ok",
                    ToolStatus::Errored => "err",
                    ToolStatus::Canceled => "canceled",
                    _ => continue,
                };
                bullet_lines.push(format!(
                    "  - Tool `{}` [{st}] ({})",
                    tc.name,
                    clip_chars(&tc.summary, 60)
                ));
            }
        }
        let summary_text = format!(
            "Previous conversation compacted ({compacted_count} messages):\n{}",
            bullet_lines.join("\n")
        );
        let sid = self.alloc_id();
        let mut summary_msg =
            AgentMessage::user(sid, summary_text.clone(), summary_text, Vec::new());
        summary_msg.is_summary = true;
        // Insert divider instead of wiping scrollback/export history.
        self.messages.insert(cut, summary_msg);
        self.save_sessions();
        self.pending_actions
            .push(AgentAction::Notify("Conversation compacted.".to_string()));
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
                                        target_is_dir: false,
                                        target_exists: false,
                                        expanded: false,
                                        undo: None,
                                        started_at: None,
                                        elapsed_secs: None,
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
                            let (target_is_dir, target_exists) =
                                inspect_tool_target(&name, target_path.as_deref());
                            let requires_approval = !allowed_in_mode
                                || classify_tool_approval(
                                    &name,
                                    &parsed_args,
                                    target_path.as_deref(),
                                    ac,
                                    self.auto_approve_edits,
                                );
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
                                    tc.target_is_dir = target_is_dir;
                                    tc.target_exists = target_exists;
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
                                        target_is_dir,
                                        target_exists,
                                        expanded: false,
                                        undo: None,
                                        started_at: None,
                                        elapsed_secs: None,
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
                            "The model returned internal reasoning but no answer or tool call. Try again, or toggle Thinking off in the header bar.".to_string(),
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
                        let (target_is_dir, target_exists) =
                            inspect_tool_target(&name, target_path.as_deref());
                        let requires_approval = !allowed_in_mode
                            || classify_tool_approval(
                                &name,
                                &args,
                                target_path.as_deref(),
                                ac,
                                self.auto_approve_edits,
                            );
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
                            target_is_dir,
                            target_exists,
                            expanded: false,
                            undo: None,
                            started_at: None,
                            elapsed_secs: None,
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
            if !self.needs_followup && self.running_tool.is_none() {
                self.save_sessions();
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
                            if let Some(st) = tc.started_at.take() {
                                tc.elapsed_secs = Some(st.elapsed().as_secs_f32());
                            }
                            let (is_dir, exists) =
                                inspect_tool_target(&tc.name, tc.target_path.as_deref());
                            tc.target_is_dir = is_dir;
                            tc.target_exists = exists;
                            tc.output = output.clone();
                            tc.undo = undo;
                            if !ok {
                                tc.expanded = true;
                            }
                        }
                        if !m.tool_calls.is_empty()
                            && m.tool_calls.iter().all(|tc| tc.status == ToolStatus::Done)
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
                            if let Some(st) = tc.started_at.take() {
                                tc.elapsed_secs = Some(st.elapsed().as_secs_f32());
                            }
                            tc.status = ToolStatus::Errored;
                            tc.output = "Tool thread terminated unexpectedly.".to_string();
                            tc.expanded = true;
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
            } else {
                if let Some(mid) = self.active_msg_id {
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.hit_step_limit = true;
                    }
                }
                self.save_sessions();
            }
        }
    }

    fn start_next_ready_tool(&mut self, ac: &AgentContext<'_>) {
        if self.running_tool.is_some() || self.is_streaming {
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
                    tc.started_at = Some(Instant::now());
                    tc.elapsed_secs = None;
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
        } else if had_any_tools && !has_pending {
            if self.steps_in_turn >= MAX_AGENT_STEPS {
                self.needs_followup = false;
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                    m.hit_step_limit = true;
                }
                self.save_sessions();
            } else if has_failed_tool && self.tool_repair_attempts >= 3 {
                self.needs_followup = false;
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                    m.error_text = Some(
                        "The model repeated a tool call with invalid arguments. Check the tool details and try again with a larger or more capable model.".to_string(),
                    );
                }
                self.save_sessions();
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

    fn is_latest_assistant(&self, msg_id: u64) -> bool {
        self.messages
            .iter()
            .rev()
            .find(|m| m.role == MsgRole::Assistant)
            .map(|m| m.id)
            == Some(msg_id)
    }

    fn approve_tool(&mut self, msg_id: u64, call_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == call_id) {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Generating;
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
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
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    fn approve_all_pending(&mut self, msg_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            for tc in &mut m.tool_calls {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Generating;
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    fn reject_all_pending(&mut self, msg_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            for tc in &mut m.tool_calls {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Canceled;
                    tc.output = "Rejected by user.".to_string();
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    fn first_pending_approval(&self) -> Option<(u64, u64, String, String)> {
        let scope_mid = if self.is_streaming || self.running_tool.is_some() {
            self.active_msg_id
        } else {
            None
        };
        for m in self.messages.iter().rev() {
            if let Some(sm) = scope_mid {
                if m.id != sm {
                    continue;
                }
            }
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
        if self.context_cache_root != rbuf || self.context_files_dirty {
            self.context_cache_root = rbuf;
            self.context_files_dirty = false;
            self.context_files_cache.clear();
            if let Some(r) = root {
                collect_workspace_files(r, show_hidden, 0, &mut self.context_files_cache);
                self.context_files_cache
                    .sort_by_key(|p| make_rel(p, root).to_lowercase());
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

        // Clear copied feedback after 1.5s (and schedule wakeup so it never sticks when idle)
        if let Some((_, at)) = &self.last_copied {
            let elapsed = at.elapsed();
            if elapsed >= Duration::from_millis(1500) {
                self.last_copied = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(1500) - elapsed);
            }
        }

        // Sync markdown file lookup cache when workspace root changes
        let cur_root_buf = ac.root.map(Path::to_path_buf);
        if self.md_file_cache_root != cur_root_buf {
            self.md_file_cache_root = cur_root_buf;
            self.md_file_cache.clear();
        }

        let total_w = ui.available_width();
        let total_h = ui.available_height();
        let active_model_ref = ac.ai_config.active_model();
        let (_, _, pct) = self.context_usage(active_model_ref);

        // 1. Minimal Single Header Bar (+, Auto-approve, Settings)
        let header_h = 34.0;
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

                let header_label = if self.messages.is_empty() {
                    "Agent".to_string()
                } else {
                    let max_chars = if total_w < 250.0 { 12 } else if total_w < 340.0 { 20 } else { 28 };
                    clip_chars(&self.session_title, max_chars)
                };
                ui.label(
                    RichText::new(header_label)
                        .size(11.6)
                        .strong()
                        .color(pal.text_bright),
                );
                if self.steps_in_turn > 1 && has_running {
                    ui.label(
                        RichText::new(format!("step {}/{MAX_AGENT_STEPS}", self.steps_in_turn))
                            .size(9.8)
                            .color(pal.text_dim),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);

                    // Settings gear -> opens Agent tab in editor Settings page
                    if icon_btn_state(
                        ui,
                        AgentIcon::Settings,
                        "Agent Settings (mode, model, context & history)",
                        pal.text_muted,
                        pal.bg_hover,
                        false,
                        ac.accent,
                    )
                    .clicked()
                    {
                        self.snapshot_current_session();
                        self.pending_actions.push(AgentAction::OpenAgentSettings);
                    }

                    // Auto-approve shield toggle
                    let auto_tip = match (
                        self.auto_approve_edits,
                        ac.confirm_shell_cmds,
                        ac.confirm_recursive_delete,
                    ) {
                        (true, true, true) => {
                            "Auto-approve: ON (file edits only; shell & folder deletes still ask)"
                        }
                        (true, true, false) => {
                            "Auto-approve: ON (edits & folder deletes; shell cmds still ask)"
                        }
                        (true, false, true) => {
                            "Auto-approve: ON (edits & shell cmds; folder deletes still ask)"
                        }
                        (true, false, false) => {
                            "Auto-approve: ON (auto-runs edits, shell & deletes - click to ask)"
                        }
                        (false, _, _) => "Auto-approve: OFF (click to auto-run safe file edits)",
                    };
                    if icon_btn_state(
                        ui,
                        AgentIcon::Shield,
                        auto_tip,
                        if self.auto_approve_edits {
                            ac.accent
                        } else {
                            pal.text_muted
                        },
                        pal.bg_hover,
                        self.auto_approve_edits,
                        ac.accent,
                    )
                    .clicked()
                    {
                        self.auto_approve_edits = !self.auto_approve_edits;
                    }

                    // New Chat (+)
                    if icon_btn_state(
                        ui,
                        AgentIcon::NewChat,
                        "New Conversation",
                        pal.text_muted,
                        pal.bg_hover,
                        false,
                        ac.accent,
                    )
                    .clicked()
                    {
                        self.new_session();
                    }
                });
            });
        });

        // Reserve bottom composer space dynamically (auto-grows smoothly, never overflows)
        let chips_h = if ac.active_file.is_some() || !self.attached_files.is_empty() {
            26.0
        } else {
            0.0
        };
        let todo_h = if !self.todo_items.is_empty() {
            let content_h = (self.todo_items.len() as f32 * 22.0).min(120.0);
            29.0 + content_h * self.todo_anim.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let max_box_h = (total_h - header_h - chips_h - todo_h - 60.0 - 12.0).max(56.0);
        let input_box_h = (self.composer_text_h.clamp(22.0, 150.0) + 41.0).min(max_box_h);
        let composer_h = input_box_h + 12.0 + chips_h + todo_h;
        let feed_h = (total_h - header_h - composer_h).max(60.0);

        // 2. Scrollable Conversation Feed
        let mut action_delete_msg: Option<u64> = None;
        let mut action_regen_msg: Option<u64> = None;
        let mut action_fork_msg: Option<u64> = None;
        let mut action_edit_save: Option<(u64, String)> = None;
        let mut action_continue = false;
        let mut action_continue_steps: Option<u64> = None;
        let mut action_approve: Option<(u64, u64)> = None;
        let mut action_reject: Option<(u64, u64)> = None;
        let mut action_approve_all: Option<u64> = None;
        let mut action_reject_all: Option<u64> = None;
        let mut action_undo: Option<(u64, u64)> = None;

        let feed_rect = Rect::from_min_size(
            Pos2::new(hdr_rect.left(), hdr_rect.bottom()),
            Vec2::new(total_w, feed_h),
        );
        let force_bottom = std::mem::take(&mut self.scroll_to_bottom);
        if force_bottom {
            self.feed_pinned_to_bottom = true;
        }
        let mut dist_from_bottom = 0.0_f32;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(feed_rect), |ui| {
            ui.set_clip_rect(feed_rect);
            let sa = ScrollArea::vertical()
                .id_salt("agent_feed_scroll")
                .auto_shrink([false, false])
                .stick_to_bottom(self.feed_pinned_to_bottom);
            let sa_out = sa.show(ui, |ui| {
                ui.add_space(10.0);
                if self.messages.is_empty() {
                    // Clean background with a compact, subtle centered watermark emblem
                    let wm_size = 44.0_f32;
                    let wm_col = if pal.is_light {
                        Color32::from_rgba_unmultiplied(90, 100, 118, 42)
                    } else {
                        Color32::from_rgba_unmultiplied(210, 214, 206, 30)
                    };
                    icons::draw_agent_watermark(ui, feed_rect.center(), wm_size, wm_col);
                } else {
                    let msg_count = self.messages.len();
                    let active_mid = self.active_msg_id;
                    let running_tool_mid = self.running_tool.as_ref().map(|j| j.msg_id);
                    let root = ac.root;
                    let fs = ac.font_size;
                    let accent = ac.accent;
                    let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
                    let first_user_idx = self
                        .messages
                        .iter()
                        .position(|m| m.role == MsgRole::User && !m.is_summary);

                    for idx in 0..msg_count {
                        let is_last = idx + 1 == msg_count;
                        let can_regen_here =
                            !has_running && first_user_idx.is_some_and(|fi| idx > fi);
                        let msg = &mut self.messages[idx];
                        let age = msg.created_at.elapsed().as_secs_f32();
                        let fade = (age / 0.25).clamp(0.0, 1.0);
                        if fade < 1.0 {
                            ctx.request_repaint();
                        }

                        if msg.is_summary {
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
                                let is_editing = self
                                    .editing_msg
                                    .as_ref()
                                    .is_some_and(|(eid, _)| *eid == msg.id);
                                Frame::none()
                                    .fill(bubble_bg)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_editing {
                                            accent
                                        } else {
                                            blend_alpha(pal.border, fade)
                                        },
                                    ))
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
                                        if is_editing {
                                            let mut cancel_edit = false;
                                            if let Some((_, ref mut buf)) = self.editing_msg {
                                                ui.add(
                                                    TextEdit::multiline(buf)
                                                        .desired_width(f32::INFINITY)
                                                        .desired_rows(2)
                                                        .font(FontId::proportional((fs - 0.8).clamp(11.5, 14.5))),
                                                );
                                                ui.add_space(4.0);
                                                ui.horizontal(|ui| {
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                                                        if small_pill_btn(ui, "Save & Send", accent, Color32::WHITE).clicked() && !has_running {
                                                            action_edit_save = Some((msg.id, buf.clone()));
                                                        }
                                                        if small_pill_btn(ui, "Cancel", pal.bg_hover, pal.text_primary).clicked() {
                                                            cancel_edit = true;
                                                        }
                                                    });
                                                });
                                            }
                                            if cancel_edit {
                                                self.editing_msg = None;
                                            }
                                        } else {
                                            ui.label(
                                                RichText::new(&msg.content)
                                                    .size((fs - 0.8).clamp(11.5, 15.0))
                                                    .color(blend_alpha(pal.text_bright, fade)),
                                            );
                                            ui.add_space(2.0);
                                            ui.horizontal(|ui| {
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(1.0, 0.0);
                                                    let is_copied = self
                                                        .last_copied
                                                        .as_ref()
                                                        .is_some_and(|(ct, _)| *ct == CopyTarget::Msg(msg.id));
                                                    if !has_running
                                                        && icon_btn_state(
                                                            ui,
                                                            AgentIcon::Trash,
                                                            "Delete message",
                                                            pal.text_dim,
                                                            pal.bg_hover,
                                                            false,
                                                            theme::ACCENT_RED,
                                                        )
                                                        .clicked()
                                                    {
                                                        action_delete_msg = Some(msg.id);
                                                    }
                                                    if !has_running
                                                        && icon_btn_state(
                                                            ui,
                                                            AgentIcon::Fork,
                                                            "Fork conversation from here",
                                                            pal.text_dim,
                                                            pal.bg_hover,
                                                            false,
                                                            accent,
                                                        )
                                                        .clicked()
                                                    {
                                                        action_fork_msg = Some(msg.id);
                                                    }
                                                    if !has_running
                                                        && icon_btn_state(
                                                            ui,
                                                            AgentIcon::Edit,
                                                            "Edit & resend",
                                                            pal.text_dim,
                                                            pal.bg_hover,
                                                            false,
                                                            accent,
                                                        )
                                                        .clicked()
                                                    {
                                                        self.editing_msg = Some((msg.id, msg.content.clone()));
                                                    }
                                                    if icon_btn_state(
                                                        ui,
                                                        if is_copied { AgentIcon::Check } else { AgentIcon::Copy },
                                                        if is_copied { "Copied" } else { "Copy prompt" },
                                                        if is_copied { theme::ACCENT_GREEN } else { pal.text_dim },
                                                        pal.bg_hover,
                                                        false,
                                                        accent,
                                                    )
                                                    .clicked()
                                                    {
                                                        ui.ctx().copy_text(msg.content.clone());
                                                        self.last_copied = Some((CopyTarget::Msg(msg.id), Instant::now()));
                                                    }
                                                });
                                            });
                                        }
                                    });
                            }
                            MsgRole::Assistant => {
                                let is_active_streaming =
                                    self.is_streaming && active_mid == Some(msg.id);
                                let can_delete =
                                    !is_active_streaming && running_tool_mid != Some(msg.id);
                                Frame::none()
                                    .inner_margin(Margin::symmetric(12.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());

                                        // Collapsible Reasoning / Thinking block with terax-ai easing, rotating chevron & shimmer
                                        if !msg.reasoning.trim().is_empty() {
                                            let in_prog =
                                                is_active_streaming && msg.reasoning_secs.is_none();
                                            let key = msg.id.wrapping_mul(31) ^ 7;
                                            let cur = animate_terax_reveal(ctx, &mut self.anim_expand, key, msg.reasoning_open, dt);
                                            let r_trimmed = msg.reasoning.trim();
                                            let r_chars = r_trimmed.len();
                                            let r_tok = (r_chars + 3) / 4;
                                            let tok_badge = if r_tok >= 20 {
                                                format!("~{r_tok} tok")
                                            } else {
                                                format!("{r_chars} ch")
                                            };
                                            let label = if in_prog {
                                                match msg.reasoning_start {
                                                    Some(st) => format!(
                                                        "Thinking ({:.1}s)",
                                                        st.elapsed().as_secs_f32()
                                                    ),
                                                    None => "Thinking".to_string(),
                                                }
                                            } else if let Some(secs) = msg.reasoning_secs {
                                                format!("Thought for {secs:.1}s")
                                            } else {
                                                "Thought".to_string()
                                            };
                                            let pill_resp = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                                                    let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    if in_prog {
                                                        draw_spinner(ui, sr.center(), 4.2, pal.text_muted, t);
                                                    } else {
                                                        ui.painter().circle_filled(sr.center(), 2.0, pal.text_dim);
                                                    }
                                                    if in_prog {
                                                        draw_shimmer_label(ui, &label, 10.8, pal.text_muted, pal.text_bright, t);
                                                    } else {
                                                        ui.label(RichText::new(&label).size(10.8).color(pal.text_muted));
                                                    }
                                                    Frame::none()
                                                        .fill(pal.bg_hover)
                                                        .rounding(Rounding::same(4.0))
                                                        .inner_margin(Margin::symmetric(4.0, 0.5))
                                                        .show(ui, |ui| {
                                                            ui.label(RichText::new(tok_badge).size(9.0).monospace().color(pal.text_dim));
                                                        });
                                                    let (cr, _) = ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                                                    draw_rotating_chevron(ui, cr.center(), cur, pal.text_dim);
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if pill_resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if pill_resp.clicked() {
                                                msg.reasoning_open = !msg.reasoning_open;
                                            }
                                            if cur > 0.015 {
                                                ui.add_space(3.0);
                                                let alpha = cur;
                                                let max_h = 160.0 * cur;
                                                Frame::none()
                                                    .fill(if pal.is_light {
                                                        blend_alpha(Color32::from_rgb(248, 249, 251), alpha)
                                                    } else {
                                                        blend_alpha(pal.bg_popup, alpha)
                                                    })
                                                    .stroke(Stroke::new(
                                                        0.8_f32,
                                                        blend_alpha(pal.border, alpha * 0.7),
                                                    ))
                                                    .rounding(Rounding::same(5.0))
                                                    .inner_margin(Margin::symmetric(8.0, 5.0 * cur.max(0.2)))
                                                    .show(ui, |ui| {
                                                        ScrollArea::vertical()
                                                            .id_salt(("agent_think_scroll", msg.id))
                                                            .max_height(max_h.max(1.0))
                                                            .auto_shrink([false, true])
                                                            .stick_to_bottom(in_prog)
                                                            .scroll_bar_visibility(
                                                                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                                                            )
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    RichText::new(r_trimmed)
                                                                        .size((fs - 1.8).clamp(10.5, 13.0))
                                                                        .italics()
                                                                        .color(blend_alpha(pal.text_muted, alpha)),
                                                                );
                                                            });
                                                    });
                                            }
                                            ui.add_space(5.0);
                                        }

                                        // Waiting placeholder before first token arrives (terax-ai spinner + shimmer)
                                        if is_active_streaming
                                            && msg.content.is_empty()
                                            && msg.reasoning.is_empty()
                                            && msg.tool_calls.is_empty()
                                        {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                                let (sr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                                draw_spinner(ui, sr.center(), 4.6, pal.text_muted, t);
                                                draw_shimmer_label(ui, "Thinking...", 11.2, pal.text_muted, pal.text_bright, t);
                                            });
                                        }

                                        // Assistant Markdown body
                                        if !msg.content.trim().is_empty() {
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
                                                is_active_streaming,
                                                &mut self.last_copied,
                                                &mut self.collapsed_code_blocks,
                                                &mut self.md_file_cache,
                                                &mut self.code_hl_cache,
                                            );
                                            self.pending_actions.extend(acts);
                                        }

                                        // Grouped Tool Calls + Batch Approval Bar
                                        if !msg.tool_calls.is_empty() {
                                            ui.add_space(6.0);
                                            let risks = summarize_pending_risks(&msg.tool_calls, root);
                                            if risks.total >= 2 {
                                                let high_risk = risks.shell_cmds + risks.folder_deletes + risks.outside_ws;
                                                Frame::none()
                                                    .fill(if high_risk > 0 {
                                                        blend_alpha(theme::ACCENT_YELLOW, 0.10)
                                                    } else {
                                                        blend_alpha(accent, 0.08)
                                                    })
                                                    .stroke(Stroke::new(
                                                        0.9_f32,
                                                        if high_risk > 0 {
                                                            blend_alpha(theme::ACCENT_YELLOW, 0.55)
                                                        } else {
                                                            blend_alpha(accent, 0.45)
                                                        },
                                                    ))
                                                    .rounding(Rounding::same(6.0))
                                                    .inner_margin(Margin::symmetric(8.0, 5.0))
                                                    .show(ui, |ui| {
                                                        ui.horizontal_wrapped(|ui| {
                                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 3.0);
                                                            if high_risk > 0 {
                                                                let (wr, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                                                icons::draw_warning_icon(ui, wr.center(), theme::ACCENT_YELLOW);
                                                            }
                                                            ui.label(
                                                                RichText::new(risks.summary_text())
                                                                    .size(10.3)
                                                                    .color(pal.text_bright),
                                                            );
                                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                                                                let ap_bg = if high_risk > 0 { theme::ACCENT_YELLOW } else { accent };
                                                                let ap_fg = theme::contrast_fg(ap_bg);
                                                                let ap_lbl = if high_risk > 0 {
                                                                    "Approve All (risky)"
                                                                } else {
                                                                    "Approve All"
                                                                };
                                                                if small_pill_btn(ui, ap_lbl, ap_bg, ap_fg).clicked() {
                                                                    action_approve_all = Some(msg.id);
                                                                }
                                                                if small_pill_btn(ui, "Reject All", pal.bg_hover, pal.text_primary).clicked() {
                                                                    action_reject_all = Some(msg.id);
                                                                }
                                                            });
                                                        });
                                                    });
                                                ui.add_space(4.0);
                                            }
                                            let verb = group_action_verb(&msg.tool_calls);
                                            let is_grp_active = verb == "Performing" || verb == "Generating";
                                            let grp_key = msg.id.wrapping_mul(37) ^ 13;
                                            let grp_t = animate_terax_reveal(ctx, &mut self.anim_expand, grp_key, msg.group_open, dt);
                                            let n = msg.tool_calls.len();
                                            let all_reads = n > 1
                                                && msg.tool_calls.iter().all(|tc| {
                                                    matches!(
                                                        tc.name.as_str(),
                                                        "read_file" | "read_file_range" | "read_currently_open_file"
                                                    )
                                                });
                                            let g_hdr = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                                                    let (cr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    draw_rotating_chevron(ui, cr.center(), grp_t, pal.text_dim);
                                                    if all_reads {
                                                        let (ir, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                                        icons::draw_terax_file_edit_icon(ui, ir.center(), pal.text_muted);
                                                        ui.label(
                                                            RichText::new("Read")
                                                                .size(10.8)
                                                                .strong()
                                                                .color(pal.text_primary),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!("{n} files"))
                                                                .size(10.4)
                                                                .color(pal.text_dim),
                                                        );
                                                        if grp_t < 0.25 {
                                                            let names: Vec<String> = msg
                                                                .tool_calls
                                                                .iter()
                                                                .filter_map(|tc| {
                                                                    tc.target_path
                                                                        .as_ref()
                                                                        .and_then(|p| p.file_name())
                                                                        .and_then(|s| s.to_str())
                                                                        .map(String::from)
                                                                })
                                                                .take(4)
                                                                .collect();
                                                            if !names.is_empty() {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(format!("- {}", names.join(", ")))
                                                                            .size(10.0)
                                                                            .monospace()
                                                                            .color(blend_alpha(pal.text_dim, 1.0 - grp_t * 4.0)),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            }
                                                        }
                                                    } else {
                                                        if is_grp_active {
                                                            let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                            draw_spinner(ui, sr.center(), 4.1, pal.text_muted, t);
                                                        }
                                                        let noun = if n == 1 { "action" } else { "actions" };
                                                        let label = format!("{verb} {n} {noun}");
                                                        if is_grp_active {
                                                            draw_shimmer_label(ui, &label, 10.8, pal.text_muted, pal.text_bright, t);
                                                        } else {
                                                            ui.label(
                                                                RichText::new(label)
                                                                    .size(10.8)
                                                                    .strong()
                                                                    .color(pal.text_muted),
                                                            );
                                                        }
                                                    }
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if g_hdr.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if g_hdr.clicked() {
                                                msg.group_open = !msg.group_open;
                                            }
                                            if grp_t > 0.015 {
                                                ui.add_space(3.0);
                                                let prev_alpha = ui.opacity();
                                                ui.set_opacity(prev_alpha * grp_t);
                                                for tc in &mut msg.tool_calls {
                                                    draw_tool_call_card(
                                                        ui,
                                                        ctx,
                                                        tc,
                                                        msg.id,
                                                        t,
                                                        dt,
                                                        &pal,
                                                        accent,
                                                        root,
                                                        &mut self.anim_expand,
                                                        &mut self.last_copied,
                                                        &mut action_approve,
                                                        &mut action_reject,
                                                        &mut action_undo,
                                                        &mut self.pending_actions,
                                                    );
                                                }
                                                ui.set_opacity(prev_alpha);
                                            }
                                        }

                                        // MAX_AGENT_STEPS banner with one-click Continue
                                        if msg.hit_step_limit {
                                            ui.add_space(5.0);
                                            Frame::none()
                                                .fill(blend_alpha(theme::ACCENT_YELLOW, 0.12))
                                                .stroke(Stroke::new(0.8_f32, blend_alpha(theme::ACCENT_YELLOW, 0.6)))
                                                .rounding(Rounding::same(5.0))
                                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        let (wr, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                                        icons::draw_warning_icon(ui, wr.center(), theme::ACCENT_YELLOW);
                                                        ui.label(
                                                            RichText::new(format!("Reached {MAX_AGENT_STEPS}-step limit for this turn."))
                                                                .size(10.6)
                                                                .color(pal.text_bright),
                                                        );
                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                            if !has_running
                                                                && small_pill_btn(
                                                                    ui,
                                                                    "Continue",
                                                                    theme::ACCENT_YELLOW,
                                                                    theme::contrast_fg(theme::ACCENT_YELLOW),
                                                                )
                                                                .clicked()
                                                            {
                                                                action_continue_steps = Some(msg.id);
                                                            }
                                                        });
                                                    });
                                                });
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

                                        // ResponseActions bar (Copy w/ check, Regen, Fork, guarded Delete, Continue)
                                        let show_actions = !is_active_streaming
                                            && (!msg.content.is_empty() || msg.error_text.is_some());
                                        if show_actions {
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                                        let is_copied = self
                                                            .last_copied
                                                            .as_ref()
                                                            .is_some_and(|(ct, _)| *ct == CopyTarget::Msg(msg.id));
                                                        if can_delete
                                                            && icon_btn_state(
                                                                ui,
                                                                AgentIcon::Trash,
                                                                "Delete message",
                                                                pal.text_dim,
                                                                pal.bg_hover,
                                                                false,
                                                                theme::ACCENT_RED,
                                                            )
                                                            .clicked()
                                                        {
                                                            action_delete_msg = Some(msg.id);
                                                        }
                                                        if !has_running
                                                            && icon_btn_state(
                                                                ui,
                                                                AgentIcon::Fork,
                                                                "Fork conversation from here",
                                                                pal.text_dim,
                                                                pal.bg_hover,
                                                                false,
                                                                accent,
                                                            )
                                                            .clicked()
                                                        {
                                                            action_fork_msg = Some(msg.id);
                                                        }
                                                        if can_regen_here
                                                            && icon_btn_state(
                                                                ui,
                                                                AgentIcon::Regen,
                                                                "Regenerate response",
                                                                pal.text_dim,
                                                                pal.bg_hover,
                                                                false,
                                                                accent,
                                                            )
                                                            .clicked()
                                                        {
                                                            action_regen_msg = Some(msg.id);
                                                        }
                                                        if icon_btn_state(
                                                            ui,
                                                            if is_copied { AgentIcon::Check } else { AgentIcon::Copy },
                                                            if is_copied { "Copied" } else { "Copy message" },
                                                            if is_copied { theme::ACCENT_GREEN } else { pal.text_dim },
                                                            pal.bg_hover,
                                                            false,
                                                            accent,
                                                        )
                                                        .clicked()
                                                        {
                                                            ui.ctx().copy_text(msg.content.clone());
                                                            self.last_copied = Some((CopyTarget::Msg(msg.id), Instant::now()));
                                                        }
                                                        if is_last && !has_running && is_likely_truncated(&msg.content) {
                                                            if icon_btn_state(
                                                                ui,
                                                                AgentIcon::Continue,
                                                                "Continue generation",
                                                                pal.text_dim,
                                                                pal.bg_hover,
                                                                false,
                                                                accent,
                                                            )
                                                            .clicked()
                                                            {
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
                let (end_r, _) = ui.allocate_exact_size(Vec2::new(1.0, 10.0), Sense::hover());
                if force_bottom {
                    ui.scroll_to_rect(end_r, Some(Align::BOTTOM));
                }
            });
            dist_from_bottom =
                (sa_out.content_size.y - sa_out.inner_rect.height() - sa_out.state.offset.y)
                    .max(0.0);
            if !force_bottom {
                self.feed_pinned_to_bottom = dist_from_bottom <= 28.0;
            }
        });

        // Floating Jump-to-Latest pill when scrolled up
        if !self.messages.is_empty() && !self.feed_pinned_to_bottom && dist_from_bottom > 44.0 {
            let lbl = if self.is_streaming { "New output" } else { "Latest" };
            let pill_w = if self.is_streaming { 96.0 } else { 68.0 };
            let pill_r = Rect::from_center_size(
                Pos2::new(feed_rect.center().x, feed_rect.bottom() - 20.0),
                Vec2::new(pill_w, 24.0),
            );
            let area = egui::Area::new(Id::new("agent_jump_latest"))
                .order(egui::Order::Foreground)
                .fixed_pos(pill_r.min)
                .show(ctx, |ui| {
                    let (r, resp) = ui.allocate_exact_size(pill_r.size(), Sense::click());
                    ui.painter().rect_filled(
                        r,
                        Rounding::same(12.0),
                        pal.bg_popup,
                    );
                    ui.painter().rect_stroke(
                        r,
                        Rounding::same(12.0),
                        Stroke::new(1.0_f32, if resp.hovered() { ac.accent } else { pal.border_strong }),
                    );
                    icons::draw_jump_down_icon(
                        ui,
                        Pos2::new(r.left() + 14.0, r.center().y),
                        if resp.hovered() || self.is_streaming { ac.accent } else { pal.text_primary },
                    );
                    ui.painter().text(
                        Pos2::new(r.left() + 26.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        lbl,
                        FontId::proportional(10.5),
                        pal.text_bright,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    resp.clicked()
                });
            if area.inner {
                self.scroll_to_bottom = true;
                self.feed_pinned_to_bottom = true;
            }
        }

        // Handle deferred feed actions
        if let Some(id) = action_delete_msg {
            let tool_active_on = self.running_tool.as_ref().is_some_and(|j| j.msg_id == id);
            if !tool_active_on {
                self.messages.retain(|m| m.id != id);
                self.anim_expand.remove(&(id.wrapping_mul(31) ^ 7));
                if self.editing_msg.as_ref().is_some_and(|(eid, _)| *eid == id) {
                    self.editing_msg = None;
                }
                if self.active_msg_id == Some(id) {
                    self.active_msg_id = None;
                }
            }
        }
        if let Some((eid, new_text)) = action_edit_save {
            if !has_running {
                let trimmed = new_text.trim().to_string();
                if !trimmed.is_empty() {
                    if let Some(model) = ac.ai_config.active_model().cloned() {
                        if let Some(pos) = self.messages.iter().position(|m| m.id == eid) {
                            let old_msg = self.messages[pos].clone();
                            let prefix = old_msg
                                .raw_for_api
                                .strip_suffix(&old_msg.content)
                                .unwrap_or("");
                            let new_api = format!("{prefix}{trimmed}");
                            for rm in &self.messages[pos..] {
                                self.anim_expand.remove(&(rm.id.wrapping_mul(31) ^ 7));
                            }
                            self.messages.truncate(pos);
                            let uid = self.alloc_id();
                            self.messages.push(AgentMessage::user(
                                uid,
                                trimmed,
                                new_api,
                                old_msg.attached_labels,
                            ));
                            self.editing_msg = None;
                            self.steps_in_turn = 0;
                            self.reasoning_retry_used = false;
                            self.tool_repair_attempts = 0;
                            self.followup_hint = None;
                            self.scroll_to_bottom = true;
                            self.feed_pinned_to_bottom = true;
                            self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                        }
                    } else {
                        self.pending_actions.push(AgentAction::Notify(
                            "No AI model configured - add one in Settings -> AI Providers".to_string(),
                        ));
                    }
                }
            }
        }
        if let Some(rid) = action_regen_msg {
            if !has_running {
                if let Some(model) = ac.ai_config.active_model().cloned() {
                    if let Some(pos) = self.messages.iter().position(|m| m.id == rid) {
                        if self.messages[..pos]
                            .iter()
                            .any(|m| m.role == MsgRole::User && !m.is_summary)
                        {
                            for rm in &self.messages[pos..] {
                                self.anim_expand.remove(&(rm.id.wrapping_mul(31) ^ 7));
                            }
                            self.messages.truncate(pos);
                            self.steps_in_turn = 0;
                            self.reasoning_retry_used = false;
                            self.tool_repair_attempts = 0;
                            self.followup_hint = None;
                            self.scroll_to_bottom = true;
                            self.feed_pinned_to_bottom = true;
                            self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                        }
                    }
                }
            }
        }
        if let Some(fid) = action_fork_msg {
            if !has_running {
                if let Some(pos) = self.messages.iter().position(|m| m.id == fid) {
                    self.snapshot_current_session();
                    for rm in &self.messages[pos + 1..] {
                        self.anim_expand.remove(&(rm.id.wrapping_mul(31) ^ 7));
                    }
                    self.messages.truncate(pos + 1);
                    self.session_id = make_session_id();
                    self.session_title = format!("{} (fork)", clip_chars(&self.session_title, 28));
                    self.session_title_custom = true;
                    self.session_created_at_unix = now_unix();
                    self.active_msg_id = None;
                    self.truncated_turn = false;
                    self.needs_followup = false;
                    self.followup_hint = None;
                    self.save_sessions();
                    self.pending_actions.push(AgentAction::Notify(format!(
                        "Forked conversation at message {}",
                        pos + 1
                    )));
                }
            }
        }
        if let Some(smid) = action_continue_steps {
            if !has_running {
                if let Some(model) = ac.ai_config.active_model().cloned() {
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == smid) {
                        m.hit_step_limit = false;
                    }
                    self.steps_in_turn = 0;
                    self.tool_repair_attempts = 0;
                    self.followup_hint = Some(
                        "Continue from where you stopped using the tool results above.".to_string(),
                    );
                    self.scroll_to_bottom = true;
                    self.feed_pinned_to_bottom = true;
                    self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                }
            }
        }
        if let Some(mid) = action_approve_all {
            self.approve_all_pending(mid, ac);
        }
        if let Some(mid) = action_reject_all {
            self.reject_all_pending(mid, ac);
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

        // 4. Scrolling Context Chips Row (Active file toggle always stays visible!)
        if chips_h > 0.0 {
            let chips_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.left() + 10.0, cur_y + 2.0),
                Vec2::new((total_w - 20.0).max(80.0), chips_h - 2.0),
            );
            let mut remove_attached: Option<usize> = None;
            let mut open_chip: Option<PathBuf> = None;
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(chips_rect), |ui| {
                ScrollArea::horizontal()
                    .id_salt("agent_chips_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                            if let Some(ap) = ac.active_file {
                                let name = ap.file_name().and_then(|n| n.to_str()).unwrap_or("active");
                                let on = self.use_active_file;
                                let fr = Frame::none()
                                    .fill(if on { blend_alpha(ac.accent, 0.14) } else { pal.bg_input })
                                    .stroke(Stroke::new(
                                        0.85_f32,
                                        if on { ac.accent } else { pal.border },
                                    ))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(7.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                            let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                            icons::draw_file_type_icon(ui, ir.center(), ap);
                                            ui.label(
                                                RichText::new(name)
                                                    .size(9.8)
                                                    .color(if on { pal.text_bright } else { pal.text_dim }),
                                            );
                                        });
                                    });
                                let chip_resp = fr
                                    .response
                                    .interact(Sense::click())
                                    .on_hover_text(if on {
                                        "Active file included (click to exclude)"
                                    } else {
                                        "Active file excluded (click to include)"
                                    });
                                if chip_resp.clicked() {
                                    self.use_active_file = !self.use_active_file;
                                }
                                chip_resp.context_menu(|ui| {
                                    if ui.button("Open file").clicked() {
                                        open_chip = Some(ap.to_path_buf());
                                        ui.close_menu();
                                    }
                                    if ui.button(if on { "Exclude" } else { "Include" }).clicked() {
                                        self.use_active_file = !self.use_active_file;
                                        ui.close_menu();
                                    }
                                });
                            }
                            for (i, fp) in self.attached_files.iter().enumerate() {
                                let name = fp.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                                Frame::none()
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(0.8_f32, pal.border_strong))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(6.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                            let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                            icons::draw_file_type_icon(ui, ir.center(), fp);
                                            let lbl_r = ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(format!("@{name}"))
                                                            .size(9.8)
                                                            .color(pal.text_primary),
                                                    )
                                                    .sense(Sense::click()),
                                                )
                                                .on_hover_text(format!("Click to open {}", make_rel(fp, ac.root)));
                                            if lbl_r.clicked() {
                                                open_chip = Some(fp.clone());
                                            }
                                            let (xr, xresp) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::click());
                                            icons::draw_close_x(
                                                ui,
                                                xr.center(),
                                                2.6,
                                                if xresp.hovered() {
                                                    theme::ACCENT_RED
                                                } else {
                                                    pal.text_dim
                                                },
                                            );
                                            if xresp.on_hover_text("Remove").clicked() {
                                                remove_attached = Some(i);
                                            }
                                        });
                                    });
                            }
                        });
                    });
            });
            if let Some(p) = open_chip {
                self.pending_actions.push(AgentAction::OpenFile(p));
            }
            if let Some(i) = remove_attached {
                let removed = self.attached_files.remove(i);
                self.attached_token_cache.remove(&removed);
            }
            cur_y += chips_h;
        }

        // Compute Main Input Box & To Do anchor rects cleanly
        let todo_top_y = cur_y + 2.0;
        let box_top_y = cur_y + 2.0 + todo_h;
        let box_rect = Rect::from_min_max(
            Pos2::new(hdr_rect.left() + 10.0, box_top_y),
            Pos2::new(
                hdr_rect.right() - 10.0,
                box_top_y + input_box_h,
            ),
        );
        let popup_anchor_y = if !self.todo_items.is_empty() {
            todo_top_y
        } else {
            box_rect.top()
        } - 4.0;

        // Pre-compute composer focus & slash / @ picker keyboard navigation BEFORE TextEdit runs
        let input_id = Id::new("agent_chat_input");
        let input_focused = ctx.memory(|m| m.has_focus(input_id));
        if self.draft != self.last_draft_for_slash {
            self.last_draft_for_slash = self.draft.clone();
            self.slash_sel = 0;
            self.slash_dismissed = false;
        }
        let slash_open = !self.show_context_picker
            && !self.slash_dismissed
            && self.draft.starts_with('/')
            && !self.draft.contains('\n');
        let (slash_view, slash_items) = if slash_open {
            slash_candidates(&self.draft, ac.ai_config)
        } else {
            (SlashView::Commands, Vec::new())
        };
        if !slash_items.is_empty() {
            self.slash_sel = self.slash_sel.min(slash_items.len() - 1);
        } else {
            self.slash_sel = 0;
        }

        let mut slash_accept: Option<(usize, bool)> = None;
        let mut ctx_accept: Option<PathBuf> = None;
        let mut send_now = false;
        let mut history_navigated = false;

        // Prepare fuzzy-matched files for `@` picker
        let ctx_matches: Vec<PathBuf> = if self.show_context_picker {
            self.ensure_context_files(ac.root, ac.show_hidden);
            let q = self.context_query.trim();
            let mut scored: Vec<(i32, PathBuf)> = self
                .context_files_cache
                .iter()
                .filter_map(|p| {
                    let rel = make_rel(p, ac.root);
                    let mut sc = fuzzy_score(&rel, q)?;
                    if let Some(fn_s) = p.file_name().and_then(|n| n.to_str()) {
                        if let Some(fs) = fuzzy_score(fn_s, q) {
                            sc += fs + 8;
                        }
                    }
                    Some((sc, p.clone()))
                })
                .collect();
            if !q.is_empty() {
                scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            }
            scored.into_iter().take(40).map(|(_, p)| p).collect()
        } else {
            Vec::new()
        };
        if self.show_context_picker {
            if !ctx_matches.is_empty() {
                self.context_sel = self.context_sel.min(ctx_matches.len() - 1);
            } else {
                self.context_sel = 0;
            }
        }

        // Intercept keyboard navigation BEFORE TextEdit consumes Up/Down/Tab/Enter/Esc
        if self.show_context_picker {
            ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                    self.context_sel = self.context_sel.saturating_sub(1);
                } else if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                    if !ctx_matches.is_empty() {
                        self.context_sel = (self.context_sel + 1).min(ctx_matches.len() - 1);
                    }
                } else if i.consume_key(egui::Modifiers::NONE, Key::Tab)
                    || i.consume_key(egui::Modifiers::NONE, Key::Enter)
                {
                    if let Some(fp) = ctx_matches.get(self.context_sel) {
                        ctx_accept = Some(fp.clone());
                    }
                } else if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                    self.show_context_picker = false;
                    self.context_query.clear();
                    self.context_trigger_range = None;
                }
            });
        } else if slash_open && input_focused {
            ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                    self.slash_sel = self.slash_sel.saturating_sub(1);
                } else if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                    if !slash_items.is_empty() {
                        self.slash_sel = (self.slash_sel + 1).min(slash_items.len() - 1);
                    }
                } else if i.consume_key(egui::Modifiers::NONE, Key::Tab) {
                    if !slash_items.is_empty() {
                        slash_accept = Some((self.slash_sel, false));
                    }
                } else if i.consume_key(egui::Modifiers::NONE, Key::Enter) {
                    if !slash_items.is_empty() {
                        slash_accept = Some((self.slash_sel, true));
                    } else {
                        send_now = true;
                    }
                } else if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                    self.slash_dismissed = true;
                }
            });
        } else if input_focused {
            // Prompt history (Up/Down) when single-line or empty
            if !self.prompt_history.is_empty() && !self.draft.contains('\n') {
                let mut move_cursor_end = false;
                ctx.input_mut(|i| {
                    if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                        let next_i = match self.history_idx {
                            None => {
                                self.history_draft_stash = self.draft.clone();
                                self.prompt_history.len() - 1
                            }
                            Some(cur) => cur.saturating_sub(1),
                        };
                        self.history_idx = Some(next_i);
                        self.draft = self.prompt_history[next_i].clone();
                        self.last_draft_for_slash = self.draft.clone();
                        move_cursor_end = true;
                        history_navigated = true;
                    } else if self.history_idx.is_some()
                        && i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)
                    {
                        if let Some(cur) = self.history_idx {
                            if cur + 1 < self.prompt_history.len() {
                                self.history_idx = Some(cur + 1);
                                self.draft = self.prompt_history[cur + 1].clone();
                            } else {
                                self.history_idx = None;
                                self.draft = std::mem::take(&mut self.history_draft_stash);
                            }
                            self.last_draft_for_slash = self.draft.clone();
                            move_cursor_end = true;
                            history_navigated = true;
                        }
                    }
                });
                if move_cursor_end {
                    let end = self.draft.chars().count();
                    if let Some(mut st) = egui::TextEdit::load_state(ctx, input_id) {
                        st.cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(end),
                            )));
                        st.store(ctx, input_id);
                    }
                }
            }
            // Fix mid-line Enter bug: consume plain Enter BEFORE TextEdit inserts '\n'
            if !has_running {
                ctx.input_mut(|i| {
                    if i.consume_key(egui::Modifiers::NONE, Key::Enter) {
                        send_now = true;
                    }
                });
            }
        }

        // 5. `@` File Context Picker popup (Area Foreground, fuzzy sorted, keyboard nav)
        if self.show_context_picker {
            let avail_h = (popup_anchor_y - hdr_rect.bottom() - 4.0).max(52.0);
            let ph = (ctx_matches.len().max(1) as f32 * 22.0 + 42.0)
                .min(240.0)
                .min(avail_h);
            let pop_rect = Rect::from_min_size(
                Pos2::new(
                    hdr_rect.left() + 8.0,
                    (popup_anchor_y - ph).max(hdr_rect.bottom() + 2.0),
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
                        .rounding(Rounding::same(7.0))
                        .inner_margin(Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.set_width(pop_rect.width() - 12.0);
                            ui.horizontal(|ui| {
                                let te = ui.add(
                                    TextEdit::singleline(&mut self.context_query)
                                        .hint_text("Filter workspace files...")
                                        .desired_width((ui.available_width() - 24.0).max(80.0)),
                                );
                                if self.context_focus_pending {
                                    te.request_focus();
                                    self.context_focus_pending = false;
                                }
                                if te.changed() {
                                    self.context_sel = 0;
                                }
                                let (xr, xresp) =
                                    ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                                icons::draw_close_x(
                                    ui,
                                    xr.center(),
                                    3.2,
                                    if xresp.hovered() {
                                        pal.text_bright
                                    } else {
                                        pal.text_dim
                                    },
                                );
                                if xresp.on_hover_text("Close (Esc)").clicked() {
                                    self.show_context_picker = false;
                                    self.context_query.clear();
                                    self.context_trigger_range = None;
                                }
                            });
                            ui.add_space(4.0);
                            if ctx_matches.is_empty() {
                                ui.label(
                                    RichText::new("No matching files found")
                                        .size(10.5)
                                        .color(pal.text_dim),
                                );
                            } else {
                                ScrollArea::vertical()
                                    .id_salt("agent_ctx_matches_scroll")
                                    .max_height((ph - 42.0).max(24.0))
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        for (idx, fp) in ctx_matches.iter().enumerate() {
                                            let is_sel = idx == self.context_sel;
                                            let rel = make_rel(fp, ac.root);
                                            let (rr, rresp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 20.0),
                                                Sense::click(),
                                            );
                                            if is_sel || rresp.hovered() {
                                                ui.painter().rect_filled(
                                                    rr,
                                                    Rounding::same(4.0),
                                                    if is_sel {
                                                        pal.bg_selected
                                                    } else {
                                                        pal.bg_hover
                                                    },
                                                );
                                            }
                                            if is_sel {
                                                rresp.scroll_to_me(Some(Align::Center));
                                            }
                                            icons::draw_file_type_icon(
                                                ui,
                                                Pos2::new(rr.left() + 9.0, rr.center().y),
                                                fp,
                                            );
                                            ui.painter().text(
                                                Pos2::new(rr.left() + 22.0, rr.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                &rel,
                                                FontId::proportional(10.8),
                                                if is_sel {
                                                    pal.text_bright
                                                } else {
                                                    pal.text_primary
                                                },
                                            );
                                            if rresp.clicked() {
                                                ctx_accept = Some(fp.clone());
                                            }
                                        }
                                    });
                            }
                        });
                });
        }
        if let Some(fp) = ctx_accept {
            if !self.attached_files.contains(&fp) {
                if let Ok(m) = fs::metadata(&fp) {
                    self.attached_token_cache
                        .insert(fp.clone(), (m.len() as usize).min(8_000) / 4);
                }
                self.attached_files.push(fp);
            }
            if let Some((start_c, end_c)) = self.context_trigger_range.take() {
                let chars: Vec<char> = self.draft.chars().collect();
                if start_c <= end_c && end_c <= chars.len() {
                    let mut rebuilt: String = chars[..start_c].iter().collect();
                    rebuilt.extend(chars[end_c..].iter());
                    self.draft = rebuilt;
                    self.last_draft_for_slash = self.draft.clone();
                }
            }
            self.show_context_picker = false;
            self.context_query.clear();
            ctx.memory_mut(|m| m.request_focus(input_id));
        }

        // 5b. `/` Slash-command popup (Order::Foreground, anchored above todo_top_y!)
        if slash_open {
            let hdr_lbl = match slash_view {
                SlashView::Commands => "Commands (Tab/Enter)",
                SlashView::Modes => "Select Mode",
                SlashView::Models => "Select Model",
            };
            let avail_h = (popup_anchor_y - hdr_rect.bottom() - 4.0).max(48.0);
            let ph = (28.0 + slash_items.len().max(1) as f32 * 22.0)
                .min(240.0)
                .min(avail_h);
            let pop_min = Pos2::new(
                box_rect.left(),
                (popup_anchor_y - ph).max(hdr_rect.bottom() + 2.0),
            );
            egui::Area::new(Id::new("agent_slash_popup"))
                .order(egui::Order::Foreground)
                .fixed_pos(pop_min)
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(1.0_f32, pal.border_strong))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::same(6.0))
                        .show(ui, |ui| {
                            ui.set_width((box_rect.width() - 12.0).max(120.0));
                            ui.label(
                                RichText::new(hdr_lbl)
                                    .size(9.8)
                                    .strong()
                                    .color(pal.text_dim),
                            );
                            ui.add_space(3.0);
                            if slash_items.is_empty() {
                                let empty_txt = match slash_view {
                                    SlashView::Models if ac.ai_config.models.is_empty() => {
                                        "Add models in Settings -> AI Providers"
                                    }
                                    _ => "No matching commands",
                                };
                                ui.label(
                                    RichText::new(empty_txt)
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                            } else {
                                ScrollArea::vertical()
                                    .id_salt("slash_cmds_scroll")
                                    .max_height((ph - 28.0).max(22.0))
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        for (idx, item) in slash_items.iter().enumerate() {
                                            let is_sel = idx == self.slash_sel;
                                            let (rr, rresp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 21.0),
                                                Sense::click(),
                                            );
                                            if is_sel || rresp.hovered() {
                                                ui.painter().rect_filled(
                                                    rr,
                                                    Rounding::same(4.0),
                                                    if is_sel {
                                                        pal.bg_selected
                                                    } else {
                                                        pal.bg_hover
                                                    },
                                                );
                                            }
                                            if is_sel {
                                                rresp.scroll_to_me(Some(Align::Center));
                                            }
                                            let mut tx = rr.left() + 8.0;
                                            if item.is_active {
                                                icons::draw_check_icon(
                                                    ui,
                                                    Pos2::new(rr.left() + 10.0, rr.center().y),
                                                    ac.accent,
                                                );
                                                tx = rr.left() + 22.0;
                                            }
                                            let g = ui.painter().layout_no_wrap(
                                                item.title.clone(),
                                                FontId::proportional(10.8),
                                                if is_sel {
                                                    pal.text_bright
                                                } else {
                                                    pal.text_primary
                                                },
                                            );
                                            let tw = g.size().x;
                                            ui.painter().galley(
                                                Pos2::new(tx, rr.center().y - g.size().y * 0.5),
                                                g,
                                                pal.text_primary,
                                            );
                                            if !item.desc.is_empty() && rr.right() > tx + tw + 30.0 {
                                                let desc_clip = Rect::from_min_max(
                                                    Pos2::new(tx + tw + 10.0, rr.top()),
                                                    Pos2::new(rr.right() - 6.0, rr.bottom()),
                                                )
                                                .intersect(ui.clip_rect());
                                                ui.painter().with_clip_rect(desc_clip).text(
                                                    Pos2::new(tx + tw + 10.0, rr.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    &item.desc,
                                                    FontId::proportional(9.8),
                                                    pal.text_dim,
                                                );
                                            }
                                            if rresp.clicked() {
                                                slash_accept = Some((idx, true));
                                            }
                                        }
                                    });
                            }
                        });
                });
        }
        if let Some((idx, execute)) = slash_accept {
            if let Some(item) = slash_items.get(idx) {
                match item.action {
                    SlashAction::SetMode(m) => {
                        self.mode = m;
                        self.draft.clear();
                        self.last_draft_for_slash.clear();
                    }
                    SlashAction::SetModel(mi) => {
                        ac.ai_config.active_idx = Some(mi);
                        ac.ai_config.save();
                        self.draft.clear();
                        self.last_draft_for_slash.clear();
                    }
                    SlashAction::Fill(ref s) => {
                        self.draft = s.clone();
                        self.last_draft_for_slash = self.draft.clone();
                        self.slash_sel = 0;
                        self.slash_dismissed = false;
                        if execute && !s.ends_with(' ') && s.starts_with('/') {
                            send_now = true;
                        } else if let Some(mut st) = egui::TextEdit::load_state(ctx, input_id) {
                            let end = self.draft.chars().count();
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(end),
                            )));
                            st.store(ctx, input_id);
                        }
                    }
                }
                ctx.memory_mut(|m| m.request_focus(input_id));
            }
        }

        // To Do panel directly above the composer (scrollable, bordered, done/total badge)
        if !self.todo_items.is_empty() {
            let target = if self.todo_collapsed { 0.0 } else { 1.0 };
            let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
            self.todo_anim += (target - self.todo_anim) * (1.0 - (-16.0 * dt).exp());
            if (target - self.todo_anim).abs() > 0.01 {
                ctx.request_repaint();
            } else {
                self.todo_anim = target;
            }
            let content_h = (self.todo_items.len() as f32 * 22.0).min(120.0);
            let todo_rect = Rect::from_min_max(
                Pos2::new(hdr_rect.left() + 10.0, todo_top_y),
                Pos2::new(
                    hdr_rect.right() - 10.0,
                    (todo_top_y + 25.0 + content_h * self.todo_anim)
                        .min(box_rect.top() - 4.0)
                        .max(todo_top_y + 25.0),
                ),
            );
            let header_rect =
                Rect::from_min_size(todo_rect.min, Vec2::new(todo_rect.width(), 25.0));
            ui.painter().rect(
                todo_rect,
                Rounding::same(6.0),
                pal.bg_popup,
                Stroke::new(0.8_f32, pal.border),
            );
            let done_cnt = self.todo_items.iter().filter(|(_, d)| *d).count();
            let tot_cnt = self.todo_items.len();
            let h_resp = ui.interact(header_rect, Id::new("agent_todo_hdr"), Sense::click());
            draw_chevron(
                ui,
                Pos2::new(header_rect.left() + 12.0, header_rect.center().y),
                self.todo_anim > 0.5,
                pal.text_dim,
            );
            ui.painter().text(
                Pos2::new(header_rect.left() + 22.0, header_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "To Do",
                FontId::proportional(10.5),
                pal.text_muted,
            );
            ui.painter().text(
                Pos2::new(header_rect.right() - 10.0, header_rect.center().y),
                egui::Align2::RIGHT_CENTER,
                format!("{done_cnt}/{tot_cnt}"),
                FontId::monospace(9.5),
                if done_cnt == tot_cnt {
                    theme::ACCENT_GREEN
                } else {
                    pal.text_dim
                },
            );
            if h_resp.clicked() {
                self.todo_collapsed = !self.todo_collapsed;
            }
            if todo_rect.height() > 28.0 {
                let list_rect = Rect::from_min_max(
                    Pos2::new(todo_rect.left() + 6.0, todo_rect.top() + 25.0),
                    Pos2::new(todo_rect.right() - 4.0, todo_rect.bottom() - 2.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                    ui.set_clip_rect(list_rect);
                    ScrollArea::vertical()
                        .id_salt("agent_todo_scroll")
                        .max_height(120.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for (task, done) in &mut self.todo_items {
                                ui.horizontal(|ui| {
                                    ui.checkbox(done, "");
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(task.as_str()).size(10.4).color(if *done {
                                                pal.text_dim
                                            } else {
                                                pal.text_primary
                                            }),
                                        )
                                        .truncate(),
                                    );
                                });
                            }
                        });
                });
            }
        }

        // 6. Auto-Growing Input Box & Quick Action Toolbar
        ui.painter().rect(
            box_rect,
            Rounding::same(10.0),
            pal.bg_input,
            Stroke::new(
                1.0_f32,
                if input_focused {
                    blend_alpha(ac.accent, 0.7)
                } else {
                    pal.border_strong
                },
            ),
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
            let te_h = text_area_rect.height().max(22.0);
            let te_out = ScrollArea::vertical()
                .id_salt("agent_input_scroll")
                .max_height(te_h)
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    TextEdit::multiline(&mut self.draft)
                        .id(input_id)
                        .hint_text("Ask anything, @ for context, / for commands...")
                        .desired_width(f32::INFINITY)
                        .desired_rows(1)
                        .frame(false)
                        .font(FontId::new(12.2, FontFamily::Proportional))
                        .show(ui)
                })
                .inner;
            let gh = te_out.galley.size().y.max(22.0);
            if (gh - self.composer_text_h).abs() > 1.0 {
                self.composer_text_h = gh;
                ctx.request_repaint();
            }
            if te_out.response.changed() && !history_navigated {
                self.history_idx = None;
                // Detect inline '@' trigger at start of draft or after whitespace
                if let Some(cur_c) = te_out.cursor_range.map(|cr| cr.primary.ccursor.index) {
                    let chars: Vec<char> = self.draft.chars().collect();
                    let cur_c = cur_c.min(chars.len());
                    let mut scan = cur_c;
                    let mut found_at = None;
                    while scan > 0 {
                        let ch = chars[scan - 1];
                        if ch == '@' {
                            if scan == 1 || chars[scan - 2].is_whitespace() {
                                found_at = Some(scan - 1);
                            }
                            break;
                        }
                        if ch.is_whitespace() {
                            break;
                        }
                        scan -= 1;
                    }
                    if let Some(at_idx) = found_at {
                        self.show_context_picker = true;
                        self.context_trigger_range = Some((at_idx, cur_c));
                        self.context_query = chars[at_idx + 1..cur_c].iter().collect();
                        self.context_sel = 0;
                    } else if self.context_trigger_range.is_some() {
                        self.show_context_picker = false;
                        self.context_trigger_range = None;
                        self.context_query.clear();
                    }
                }
            }
        });
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(toolbar_rect), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

                if icon_btn_state(
                    ui,
                    AgentIcon::Paperclip,
                    "Attach files",
                    pal.text_muted,
                    pal.bg_hover,
                    false,
                    ac.accent,
                )
                .clicked()
                {
                    let mut dialog = rfd::FileDialog::new().set_title("Attach files");
                    if let Some(r) = ac.root {
                        dialog = dialog.set_directory(r);
                    }
                    if let Some(paths) = dialog.pick_files() {
                        for p in paths {
                            if !self.attached_files.contains(&p) {
                                if let Ok(m) = fs::metadata(&p) {
                                    self.attached_token_cache
                                        .insert(p.clone(), (m.len() as usize).min(8_000) / 4);
                                }
                                self.attached_files.push(p);
                            }
                        }
                    }
                }

                if icon_btn_state(
                    ui,
                    AgentIcon::At,
                    "Mention workspace file (@)",
                    if self.show_context_picker {
                        ac.accent
                    } else {
                        pal.text_muted
                    },
                    pal.bg_hover,
                    self.show_context_picker,
                    ac.accent,
                )
                .clicked()
                {
                    self.show_context_picker = !self.show_context_picker;
                    self.context_trigger_range = None;
                    if self.show_context_picker {
                        self.context_focus_pending = true;
                        self.context_files_dirty = true;
                        self.context_sel = 0;
                    } else {
                        self.context_query.clear();
                    }
                }

                // Right side: live token badge + Send/Stop button
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                    let can_send = !self.draft.trim().is_empty();
                    if has_running {
                        if send_stop_btn(ui, true, true, ac.accent, pal.text_bright)
                            .on_hover_text("Stop (Ctrl+Backspace)")
                            .clicked()
                        {
                            self.stop_generation();
                        }
                    } else if send_stop_btn(ui, false, can_send, ac.accent, pal.text_bright)
                        .on_hover_text("Send (Enter) | Shift+Enter for newline")
                        .clicked()
                        && can_send
                    {
                        send_now = true;
                    }

                    if toolbar_rect.width() >= 190.0 {
                        let draft_tok = self.draft.chars().count().div_ceil(4);
                        let ctx_tok = if self.use_active_file {
                            ac.active_content
                                .map(|s| s.len().min(10_000) / 4)
                                .unwrap_or(0)
                        } else {
                            0
                        } + self.attached_token_cache.values().sum::<usize>();
                        let total_est = draft_tok + ctx_tok;
                        if total_est > 0 {
                            ui.label(
                                RichText::new(format!("~{total_est}"))
                                    .size(9.5)
                                    .monospace()
                                    .color(if pct >= 0.70 {
                                        theme::ACCENT_YELLOW
                                    } else {
                                        pal.text_dim
                                    }),
                            )
                            .on_hover_text(format!(
                                "Draft: ~{draft_tok} tok | Attached context: ~{ctx_tok} tok | Window: {:.0}%",
                                pct * 100.0
                            ));
                        }
                    }
                });
            });
        });

        if send_now && !has_running {
            let raw_trim = self.draft.trim().to_string();
            let trimmed = raw_trim.to_lowercase();
            if let Some(expanded) = expand_slash_prompt(&trimmed) {
                self.submit_prompt(expanded.to_string(), ac);
            } else if trimmed == "/model" || trimmed == "/agent" {
                self.draft = format!("{trimmed} ");
                self.last_draft_for_slash = self.draft.clone();
                self.slash_dismissed = false;
            } else if trimmed == "/new" || trimmed == "/clear" {
                self.new_session();
            } else if trimmed == "/compress" {
                self.compact_conversation();
                self.draft.clear();
            } else if trimmed == "/help" {
                let id = self.alloc_id();
                let mut msg = AgentMessage::assistant(id);
                msg.content = "**Slash commands**\n- `/new` / `/clear` - Start a new chat\n- `/compress` - Compact chat history\n- `/agent [chat|plan|agent]` - Switch mode\n- `/model [name]` - Choose AI model\n- `/fix`, `/explain`, `/refactor`, `/test`, `/review` - Quick prompts for active file\n- `/enable allow mode` - Turn auto-approve ON\n- `/disable allow mode` - Turn auto-approve OFF\n- `/help` - Show this help".to_string();
                self.messages.push(msg);
                self.draft.clear();
                self.scroll_to_bottom = true;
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
                    _ => { self.draft = "/agent ".to_string(); self.slash_dismissed = false; }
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
                    self.draft = "/model ".to_string();
                    self.slash_dismissed = false;
                }
            } else if !raw_trim.is_empty() {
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
    let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("editor-{nanos:x}-{seq:x}")
}

fn estimated_model_context_tokens(model_name: &str) -> usize {
    let m = model_name.to_lowercase();
    if m.contains("gemini") || m.contains("1m") {
        200_000
    } else if m.contains("claude") || m.contains("sonnet") || m.contains("opus") || m.contains("haiku") {
        200_000
    } else if m.contains("gpt-4o") || m.contains("gpt-4.1") || m.contains("gpt-5") || m.contains("o3") || m.contains("o4") || m.contains("o1") {
        128_000
    } else if m.contains("deepseek") || m.contains("qwen") || m.contains("llama-3.3") || m.contains("llama-3.1") || m.contains("mistral") {
        64_000
    } else {
        EST_CONTEXT_TOKENS
    }
}

fn classify_tool_approval(
    name: &str,
    args: &HashMap<String, String>,
    target_path: Option<&Path>,
    ac: &AgentContext<'_>,
    auto_approve_edits: bool,
) -> bool {
    if name == "run_terminal_command" && ac.confirm_shell_cmds {
        return true;
    }
    if name == "delete_folder" && ac.confirm_recursive_delete {
        return true;
    }
    if ac.workspace_sandbox {
        if let Some(r) = ac.root {
            if let Some(tp) = target_path {
                if !is_within_workspace(tp, r) {
                    return true;
                }
            }
            if name == "rename_path" {
                for key in ["old_path", "new_path"] {
                    if let Some(raw) = args.get(key) {
                        if !is_within_workspace(&resolve_path(raw, Some(r)), r) {
                            return true;
                        }
                    }
                }
            }
        }
    }
    if is_readonly_tool(name) {
        false
    } else {
        !auto_approve_edits
    }
}

fn inspect_tool_target(name: &str, target_path: Option<&Path>) -> (bool, bool) {
    if matches!(name, "create_folder" | "delete_folder" | "ls") {
        return (true, target_path.is_some_and(|p| p.exists()));
    }
    match target_path {
        Some(p) => match fs::metadata(p) {
            Ok(md) => (md.is_dir(), true),
            Err(_) => (false, false),
        },
        None => (false, false),
    }
}

struct PendingRiskSummary {
    total: usize,
    shell_cmds: usize,
    folder_deletes: usize,
    file_edits: usize,
    outside_ws: usize,
}

impl PendingRiskSummary {
    fn summary_text(&self) -> String {
        let mut parts = Vec::new();
        if self.shell_cmds > 0 {
            parts.push(format!(
                "{} shell cmd{}",
                self.shell_cmds,
                if self.shell_cmds == 1 { "" } else { "s" }
            ));
        }
        if self.folder_deletes > 0 {
            parts.push(format!(
                "{} folder del{}",
                self.folder_deletes,
                if self.folder_deletes == 1 { "" } else { "s" }
            ));
        }
        if self.file_edits > 0 {
            parts.push(format!(
                "{} file edit{}",
                self.file_edits,
                if self.file_edits == 1 { "" } else { "s" }
            ));
        }
        if self.outside_ws > 0 {
            parts.push(format!("{} outside ws", self.outside_ws));
        }
        if parts.is_empty() {
            format!("{} awaiting approval", self.total)
        } else {
            format!("{} awaiting: {}", self.total, parts.join(", "))
        }
    }
}

fn summarize_pending_risks(tools: &[ToolCallItem], root: Option<&Path>) -> PendingRiskSummary {
    let mut s = PendingRiskSummary {
        total: 0,
        shell_cmds: 0,
        folder_deletes: 0,
        file_edits: 0,
        outside_ws: 0,
    };
    for tc in tools {
        if tc.status != ToolStatus::PendingApproval {
            continue;
        }
        s.total += 1;
        match tc.name.as_str() {
            "run_terminal_command" => s.shell_cmds += 1,
            "delete_folder" => s.folder_deletes += 1,
            n if !is_readonly_tool(n) => s.file_edits += 1,
            _ => {}
        }
        if let Some(r) = root {
            let mut out = false;
            if let Some(tp) = &tc.target_path {
                out |= !is_within_workspace(tp, r);
            }
            if tc.name == "rename_path" {
                for key in ["old_path", "new_path"] {
                    if let Some(raw) = tc.args.get(key) {
                        out |= !is_within_workspace(&resolve_path(raw, Some(r)), r);
                    }
                }
            }
            if out {
                s.outside_ws += 1;
            }
        }
    }
    s
}

enum SlashView {
    Commands,
    Modes,
    Models,
}

enum SlashAction {
    Fill(String),
    SetMode(AgentMode),
    SetModel(usize),
}

struct SlashItem {
    title: String,
    desc: String,
    is_active: bool,
    action: SlashAction,
}

fn expand_slash_prompt(cmd: &str) -> Option<&'static str> {
    match cmd {
        "/fix" => Some("Fix all errors and issues in the currently open file."),
        "/explain" => Some("Explain what the currently open file does step by step."),
        "/refactor" => Some(
            "Refactor the currently open file for clarity and maintainability without changing behavior.",
        ),
        "/test" => Some(
            "Write unit tests covering the main functions and edge cases in the currently open file.",
        ),
        "/review" => Some(
            "Review the currently open file for bugs, edge cases, and potential improvements.",
        ),
        _ => None,
    }
}

fn slash_candidates(draft: &str, ai_config: &AiConfig) -> (SlashView, Vec<SlashItem>) {
    let trimmed = draft.trim_start();
    let low = trimmed.to_lowercase();
    if let Some(rest) = low.strip_prefix("/agent ") {
        let f = rest.trim().to_string();
        let mut items = Vec::new();
        for m in [AgentMode::Chat, AgentMode::Plan, AgentMode::Agent] {
            if f.is_empty() || m.label().to_lowercase().contains(&f) {
                items.push(SlashItem {
                    title: m.label().to_string(),
                    desc: m.description().to_string(),
                    is_active: false,
                    action: SlashAction::SetMode(m),
                });
            }
        }
        return (SlashView::Modes, items);
    }
    if let Some(rest) = low.strip_prefix("/model ") {
        let f = rest.trim().to_string();
        let mut items = Vec::new();
        for (idx, m) in ai_config.models.iter().enumerate() {
            let short = short_model_name(&m.model);
            if f.is_empty()
                || m.model.to_lowercase().contains(&f)
                || m.provider.to_lowercase().contains(&f)
            {
                items.push(SlashItem {
                    title: short,
                    desc: m.provider.clone(),
                    is_active: ai_config.active_idx == Some(idx),
                    action: SlashAction::SetModel(idx),
                });
            }
        }
        return (SlashView::Models, items);
    }
    let query = low.trim();
    let all = [
        ("/agent", "Switch mode (Chat / Plan / Agent)", "/agent "),
        ("/model", "Choose AI model", "/model "),
        ("/new", "Start a new chat", "/new"),
        ("/compress", "Compact chat history", "/compress"),
        ("/clear", "Clear chat history", "/clear"),
        ("/help", "Show available commands", "/help"),
        ("/fix", "Fix errors in active file", "/fix"),
        ("/explain", "Explain active file", "/explain"),
        ("/refactor", "Refactor active file", "/refactor"),
        ("/test", "Write unit tests for active file", "/test"),
        ("/review", "Review code for bugs", "/review"),
        ("/enable allow mode", "Auto-approve edits", "/enable allow mode"),
        ("/disable allow mode", "Ask before edits", "/disable allow mode"),
    ];
    let q_no_slash = query.strip_prefix('/').unwrap_or(query);
    let mut scored = Vec::new();
    for (cmd, desc, fill) in all {
        if q_no_slash.is_empty() {
            scored.push((1000, SlashItem {
                title: cmd.to_string(),
                desc: desc.to_string(),
                is_active: false,
                action: SlashAction::Fill(fill.to_string()),
            }));
        } else if let Some(mut sc) = fuzzy_score(cmd, query) {
            if cmd.starts_with(query) {
                sc += 100;
            }
            scored.push((sc, SlashItem {
                title: cmd.to_string(),
                desc: desc.to_string(),
                is_active: false,
                action: SlashAction::Fill(fill.to_string()),
            }));
        }
    }
    if !q_no_slash.is_empty() {
        scored.sort_by(|a, b| b.0.cmp(&a.0));
    }
    (
        SlashView::Commands,
        scored.into_iter().map(|(_, it)| it).collect(),
    )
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
                if is_dir { "[dir]" } else { "[file]" },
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
    if !is_known_tool(name) {
        return Some(format!("Unknown tool `{name}`. No changes were made."));
    }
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
                    | "grep_search"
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
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !out.status.success() {
                        let msg = if stderr.to_lowercase().contains("not a git repository") {
                            "Not a git repository (no .git directory found in workspace)."
                                .to_string()
                        } else if !stderr.trim().is_empty() {
                            format!("git diff failed: {}", stderr.trim())
                        } else {
                            format!("git diff exited with status {}.", out.status)
                        };
                        (false, msg, None, None)
                    } else {
                        (
                            true,
                            if stdout.trim().is_empty() {
                                "No unstaged git diff.".to_string()
                            } else {
                                clip_chars(&stdout, MAX_TOOL_OUTPUT_CHARS)
                            },
                            None,
                            None,
                        )
                    }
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

fn format_elapsed(secs: f32) -> String {
    if secs < 60.0 {
        format!("{secs:.1}s")
    } else {
        let s = secs.round() as u32;
        format!("{}m {}s", s / 60, s % 60)
    }
}

fn parse_grep_hit(line: &str) -> Option<(&str, usize, &str)> {
    let start_scan = if line.as_bytes().get(1) == Some(&b':') { 2 } else { 0 };
    let first_colon = line[start_scan..].find(':')? + start_scan;
    let rest = &line[first_colon + 1..];
    let second_colon = rest.find(':')?;
    let line_no: usize = rest[..second_colon].trim().parse().ok()?;
    let snippet = rest[second_colon + 1..].trim_start();
    Some((&line[..first_colon], line_no, snippet))
}

fn draw_diff_lines(ui: &mut egui::Ui, text: &str, pal: &theme::Palette) {
    let add_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(34, 197, 94, 28)
    } else {
        Color32::from_rgba_unmultiplied(34, 197, 94, 34)
    };
    let del_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(239, 68, 68, 28)
    } else {
        Color32::from_rgba_unmultiplied(239, 68, 68, 34)
    };
    for line in text.lines().take(250) {
        let (fg, bg) = if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff --git") || line.starts_with("index ") {
            (pal.text_muted, Color32::TRANSPARENT)
        } else if line.starts_with("@@") {
            (theme::ACCENT_BLUE, Color32::TRANSPARENT)
        } else if line.starts_with('+') {
            (theme::ACCENT_GREEN, add_bg)
        } else if line.starts_with('-') {
            (theme::ACCENT_RED, del_bg)
        } else {
            (pal.text_primary, Color32::TRANSPARENT)
        };
        Frame::none()
            .fill(bg)
            .inner_margin(Margin::symmetric(3.0, 0.5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(line).monospace().size(10.0).color(fg));
            });
    }
}

fn tool_display_label(name: &str) -> &str {
    match name {
        "create_new_file" => "Write file",
        "edit_existing_file" | "single_find_and_replace" => "Edit file",
        "create_folder" => "Create directory",
        "delete_file" => "Delete file",
        "delete_folder" => "Delete folder",
        "rename_path" => "Rename path",
        "grep_search" => "Search files",
        "file_glob_search" => "Find files",
        "ls" => "List directory",
        "read_file" | "read_file_range" | "read_currently_open_file" => "Read file",
        "run_terminal_command" => "Run shell command",
        "view_diff" => "View diff",
        "todo_update" => "Update task list",
        other => other,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tool_call_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tc: &mut ToolCallItem,
    msg_id: u64,
    t: f32,
    dt: f32,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    anim_expand: &mut HashMap<u64, f32>,
    last_copied: &mut Option<(CopyTarget, Instant)>,
    action_approve: &mut Option<(u64, u64)>,
    action_reject: &mut Option<(u64, u64)>,
    action_undo: &mut Option<(u64, u64)>,
    pending_actions: &mut Vec<AgentAction>,
) {
    let live_secs = if tc.status == ToolStatus::Running {
        tc.started_at.map(|s| s.elapsed().as_secs_f32())
    } else {
        tc.elapsed_secs
    };
    let (state_lbl, state_col) = match tc.status {
        ToolStatus::Generating => ("Preparing".to_string(), pal.text_muted),
        ToolStatus::PendingApproval => ("Approval requested".to_string(), theme::ACCENT_YELLOW),
        ToolStatus::Running => (
            live_secs
                .map(|s| format!("Running {}", format_elapsed(s)))
                .unwrap_or_else(|| "Running".to_string()),
            pal.text_muted,
        ),
        ToolStatus::Done => (
            live_secs
                .filter(|s| *s >= 0.2)
                .map(|s| format!("Completed · {}", format_elapsed(s)))
                .unwrap_or_else(|| "Completed".to_string()),
            pal.text_dim,
        ),
        ToolStatus::Errored => ("Failed".to_string(), theme::ACCENT_RED),
        ToolStatus::Canceled => ("Denied".to_string(), pal.text_dim),
    };
    let card_border = match tc.status {
        ToolStatus::PendingApproval => blend_alpha(theme::ACCENT_YELLOW, 0.55),
        ToolStatus::Errored => blend_alpha(theme::ACCENT_RED, 0.48),
        _ => blend_alpha(pal.border, 0.55),
    };
    let can_expand = !tc.output.is_empty() || tc.status == ToolStatus::PendingApproval;
    let expand_key = tc.id.wrapping_mul(43) ^ 19;
    let open_t = animate_terax_reveal(ctx, anim_expand, expand_key, tc.expanded && can_expand, dt);
    let icon_col = if tc.status == ToolStatus::Errored
        || (tc.status == ToolStatus::PendingApproval
            && matches!(tc.name.as_str(), "delete_folder" | "delete_file"))
    {
        theme::ACCENT_RED
    } else {
        pal.text_muted
    };

    let _fr = Frame::none()
        .fill(blend_alpha(pal.bg_input, 0.62))
        .stroke(Stroke::new(0.8_f32, card_border))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .outer_margin(Margin::symmetric(0.0, 2.0))
        .show(ui, |ui| {
            let full_w = ui.available_width();
            ui.set_width(full_w);
            // Strictly split header into non-overlapping left & right rects so long
            // commands/paths NEVER collide with Reject/Accept or Running status text.
            let right_w = if tc.status == ToolStatus::PendingApproval {
                108.0_f32
            } else if matches!(tc.status, ToolStatus::Generating | ToolStatus::Running) {
                104.0_f32
            } else if tc.undo.is_some() {
                114.0_f32
            } else {
                84.0_f32
            }
            .min((full_w * 0.48).max(76.0));
            let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, 20.0), Sense::hover());
            let left_max_x = (hdr_rect.right() - right_w - 6.0).max(hdr_rect.left() + 40.0);
            let left_rect = Rect::from_min_max(hdr_rect.min, Pos2::new(left_max_x, hdr_rect.bottom()));
            let right_rect = Rect::from_min_max(Pos2::new(left_max_x + 6.0, hdr_rect.top()), hdr_rect.max);

            // Register row toggle BEFORE nested widgets so child buttons (file chip, command pill)
            // receive click hit-test priority instead of being swallowed by the row overlay.
            let row = ui.interact(
                left_rect,
                Id::new(("tool_row_toggle", msg_id, tc.id)),
                Sense::click(),
            );
            let mut child_clicked = false;

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                    if can_expand {
                        let (cr, _) = ui.allocate_exact_size(Vec2::new(10.0, 12.0), Sense::hover());
                        draw_rotating_chevron(ui, cr.center(), open_t, pal.text_dim);
                    } else if matches!(tc.status, ToolStatus::Generating | ToolStatus::Running) {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 12.0), Sense::hover());
                        draw_spinner(ui, sr.center(), 4.0, pal.text_muted, t);
                    }

                    let (tr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                    draw_tool_kind_icon(ui, tr.center(), &tc.name, icon_col);

                    ui.label(
                        RichText::new(tool_display_label(&tc.name))
                            .size(10.5)
                            .color(pal.text_primary),
                    );

                    // Target chip (clamped cleanly inside left_rect)
                    let rem_w = (left_rect.right() - ui.cursor().left() - 4.0).max(0.0);
                    if rem_w > 24.0 {
                        if tc.name == "rename_path" {
                            let o = tc.args.get("old_path").map(|s| s.as_str()).unwrap_or("");
                            let n = tc.args.get("new_path").map(|s| s.as_str()).unwrap_or("");
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("{o} -> {n}"))
                                        .size(9.8)
                                        .monospace()
                                        .color(accent),
                                )
                                .truncate(),
                            );
                        } else if let Some(tp) = tc.target_path.clone() {
                            let label_s = make_rel(&tp, root);
                            let clickable = !tc.target_is_dir && tc.target_exists;
                            let chip = ui
                                .horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    let (fr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                    if tc.target_is_dir {
                                        icons::draw_folder_icon(ui, fr.center(), accent);
                                    } else {
                                        icons::draw_file_type_icon(ui, fr.center(), &tp);
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&label_s).size(10.0).color(
                                                if clickable || tc.target_is_dir {
                                                    accent
                                                } else {
                                                    pal.text_dim
                                                },
                                            ),
                                        )
                                        .truncate(),
                                    );
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_text(if tc.target_is_dir {
                                    "Folder path (click to copy)"
                                } else if !tc.target_exists {
                                    "File not on disk"
                                } else {
                                    "Open file"
                                });
                            if chip.clicked() {
                                child_clicked = true;
                                if clickable {
                                    pending_actions.push(AgentAction::OpenFile(tp));
                                } else if tc.target_is_dir {
                                    ui.ctx().copy_text(tp.to_string_lossy().to_string());
                                }
                            }
                        } else if tc.name == "ls" {
                            ui.label(RichText::new(".").size(10.0).monospace().color(accent));
                        }

                        if tc.name == "grep_search" {
                            if let Some(q) = tc.args.get("query") {
                                let max_q = ((rem_w - 16.0) / 6.0).floor().max(4.0) as usize;
                                Frame::none()
                                    .fill(pal.bg_hover)
                                    .rounding(Rounding::same(3.5))
                                    .inner_margin(Margin::symmetric(4.0, 0.5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!("\"{}\"", clip_chars(q, max_q)))
                                                    .size(9.5)
                                                    .monospace()
                                                    .color(pal.text_primary),
                                            )
                                            .truncate(),
                                        );
                                    });
                            }
                        }

                        if tc.name == "run_terminal_command" {
                            let full_cmd = tc
                                .args
                                .get("command")
                                .map(String::as_str)
                                .unwrap_or(&tc.summary);
                            let avail_cmd_w = (left_rect.right() - ui.cursor().left() - 6.0).max(0.0);
                            if avail_cmd_w > 28.0 {
                                let max_chars = ((avail_cmd_w - 10.0) / 5.7).floor().max(4.0) as usize;
                                let shown = clip_chars(full_cmd, max_chars);
                                let popup_id = ui.make_persistent_id(("tool_cmd_popup", msg_id, tc.id));
                                let resp = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(shown)
                                                .size(9.5)
                                                .monospace()
                                                .color(pal.text_muted),
                                        )
                                        .fill(pal.bg_hover)
                                        .rounding(Rounding::same(3.5))
                                        .stroke(Stroke::NONE)
                                        .min_size(Vec2::new(0.0, 16.0))
                                        .truncate(),
                                    )
                                    .on_hover_text("Click to view full command");
                                if resp.clicked() {
                                    child_clicked = true;
                                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                                }
                                egui::popup_below_widget(
                                    ui,
                                    popup_id,
                                    &resp,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        ui.set_max_width(380.0);
                                        ui.label(
                                            RichText::new(full_cmd)
                                                .size(10.6)
                                                .monospace()
                                                .color(pal.text_primary),
                                        );
                                        ui.add_space(4.0);
                                        if small_pill_btn(ui, "Copy command", pal.bg_hover, accent).clicked() {
                                            ui.ctx().copy_text(full_cmd.to_string());
                                        }
                                    },
                                );
                            }
                        }
                    }
                });
            });

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect), |ui| {
                ui.set_clip_rect(right_rect.intersect(ui.clip_rect()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                    if tc.status == ToolStatus::PendingApproval {
                        if small_pill_btn(ui, "Accept", accent, theme::contrast_fg(accent)).clicked() {
                            *action_approve = Some((msg_id, tc.id));
                        }
                        if small_pill_btn(ui, "Reject", pal.bg_hover, pal.text_primary).clicked() {
                            *action_reject = Some((msg_id, tc.id));
                        }
                    } else {
                        if matches!(tc.status, ToolStatus::Generating | ToolStatus::Running) {
                            let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                            draw_spinner(ui, sr.center(), 3.8, pal.text_muted, t);
                            draw_shimmer_label(ui, &state_lbl, 9.6, pal.text_muted, pal.text_bright, t);
                        } else {
                            ui.label(RichText::new(&state_lbl).size(9.6).color(state_col));
                        }
                        if let Some(u) = &tc.undo {
                            if !u.undone
                                && small_pill_btn(ui, "Undo", pal.bg_hover, pal.text_primary)
                                    .clicked()
                            {
                                *action_undo = Some((msg_id, tc.id));
                            } else if u.undone {
                                ui.label(RichText::new("Undone").size(9.2).color(pal.text_dim));
                            }
                        }
                    }
                });
            });

            if can_expand && row.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if row.clicked() && can_expand && !child_clicked {
                tc.expanded = !tc.expanded;
            }
            if open_t > 0.015 && can_expand {
                ui.add_space(4.0);
                // Clean hairline divider matching terax-ai ToolRow
                let dw = ui.available_width();
                let (dl, _) = ui.allocate_exact_size(Vec2::new(dw, 1.0), Sense::hover());
                ui.painter().line_segment(
                    [dl.left_center(), dl.right_center()],
                    Stroke::new(0.7_f32, blend_alpha(pal.border, 0.5 * open_t)),
                );
                ui.add_space(3.0);
                let prev_alpha = ui.opacity();
                ui.set_opacity(prev_alpha * open_t);
                // Show pending args preview before approval
                if tc.output.is_empty() && tc.status == ToolStatus::PendingApproval {
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(0.7_f32, pal.border))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 5.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let preview = if let Some(cmd) = tc.args.get("command") {
                                format!("Command:\n{cmd}")
                            } else if let (Some(o), Some(n)) = (tc.args.get("old_string"), tc.args.get("new_string")) {
                                format!("- {}\n+ {}", clip_chars(o, 600), clip_chars(n, 600))
                            } else if let Some(c) = tc.args.get("contents").or_else(|| tc.args.get("content")) {
                                clip_chars(c, 1200)
                            } else {
                                clip_chars(&tc.args_json, 800)
                            };
                            ui.label(
                                RichText::new(preview)
                                    .monospace()
                                    .size(10.0)
                                    .color(pal.text_primary),
                            );
                        });
                } else if tc.status == ToolStatus::Errored {
                    Frame::none()
                        .fill(if pal.is_light {
                            Color32::from_rgb(254, 242, 242)
                        } else {
                            Color32::from_rgb(56, 32, 30)
                        })
                        .stroke(Stroke::new(0.8_f32, theme::ACCENT_RED))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (er, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                icons::draw_error_icon(ui, er.center(), theme::ACCENT_RED);
                                ui.label(
                                    RichText::new(clip_chars(&tc.output, 2000))
                                        .monospace()
                                        .size(10.0)
                                        .color(theme::ACCENT_RED),
                                );
                            });
                        });
                } else {
                    let out_lines = tc.output.lines().count();
                    let out_chars = tc.output.len();
                    let is_copied = last_copied
                        .as_ref()
                        .is_some_and(|(ct, _)| *ct == CopyTarget::ToolOut(msg_id, tc.id));
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(0.7_f32, pal.border))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{out_lines} ln | {out_chars} ch"))
                                        .size(9.0)
                                        .monospace()
                                        .color(pal.text_dim),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_btn_state(
                                        ui,
                                        if is_copied { AgentIcon::Check } else { AgentIcon::Copy },
                                        if is_copied { "Copied" } else { "Copy output" },
                                        if is_copied { theme::ACCENT_GREEN } else { pal.text_dim },
                                        pal.bg_hover,
                                        false,
                                        accent,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().copy_text(tc.output.clone());
                                        *last_copied = Some((CopyTarget::ToolOut(msg_id, tc.id), Instant::now()));
                                    }
                                });
                            });
                            ScrollArea::vertical()
                                .id_salt(("tool_out_scroll", msg_id, tc.id))
                                .max_height(240.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| match tc.name.as_str() {
                                    "view_diff" => draw_diff_lines(ui, &tc.output, pal),
                                    "grep_search" => {
                                        for line in tc.output.lines().take(100) {
                                            if let Some((rel, ln, snip)) = parse_grep_hit(line) {
                                                let abs = resolve_path(rel, root);
                                                let r = ui
                                                    .horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                                        let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                        icons::draw_file_type_icon(ui, ir.center(), &abs);
                                                        ui.label(RichText::new(rel).monospace().size(9.8).color(accent));
                                                        ui.label(RichText::new(format!(":{ln}")).monospace().size(9.8).color(theme::ACCENT_YELLOW));
                                                        ui.add(egui::Label::new(RichText::new(snip).monospace().size(9.6).color(pal.text_primary)).truncate());
                                                    })
                                                    .response
                                                    .interact(Sense::click())
                                                    .on_hover_text(format!("Jump to {rel}:{ln}"));
                                                if r.clicked() {
                                                    pending_actions.push(AgentAction::OpenFileAtLine(abs, ln));
                                                }
                                            } else {
                                                ui.label(RichText::new(line).monospace().size(10.0).color(pal.text_muted));
                                            }
                                        }
                                    }
                                    "ls" => {
                                        let base = tc.target_path.as_deref().or(root);
                                        for line in tc.output.lines().take(120) {
                                            let is_dir = line.ends_with('/');
                                            let clean = line.trim_end_matches('/');
                                            let abs = resolve_path(clean, base);
                                            let r = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                                    let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    if is_dir {
                                                        icons::draw_folder_icon(ui, ir.center(), accent);
                                                    } else {
                                                        icons::draw_file_type_icon(ui, ir.center(), &abs);
                                                    }
                                                    ui.label(RichText::new(line).monospace().size(9.9).color(if is_dir { pal.text_primary } else { accent }));
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if r.clicked() && !is_dir {
                                                pending_actions.push(AgentAction::OpenFile(abs));
                                            }
                                        }
                                    }
                                    "file_glob_search" => {
                                        for line in tc.output.lines().take(120) {
                                            if line == "No matching files found." {
                                                ui.label(RichText::new(line).size(10.0).color(pal.text_dim));
                                                continue;
                                            }
                                            let abs = resolve_path(line, root);
                                            let r = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                                    let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    icons::draw_file_type_icon(ui, ir.center(), &abs);
                                                    ui.label(RichText::new(line).monospace().size(9.9).color(accent));
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if r.clicked() {
                                                pending_actions.push(AgentAction::OpenFile(abs));
                                            }
                                        }
                                    }
                                    "read_file" | "read_file_range" | "read_currently_open_file" => {
                                        let code_path = tc
                                            .target_path
                                            .clone()
                                            .unwrap_or_else(|| PathBuf::from("file.txt"));
                                        let job = syntax::highlight_code_for(
                                            &code_path,
                                            &clip_chars(&tc.output, 3500),
                                            10.0,
                                            f32::INFINITY,
                                        );
                                        ScrollArea::horizontal()
                                            .id_salt(("tool_hl_h", msg_id, tc.id))
                                            .auto_shrink([false, true])
                                            .show(ui, |ui| {
                                                ui.label(job);
                                            });
                                    }
                                    _ => {
                                        let warn_prefix = tc.output.starts_with("Command timed out")
                                            || tc.output.starts_with("Blocked by Strict Workspace Sandbox");
                                        ui.label(
                                            RichText::new(clip_chars(&tc.output, 2500))
                                                .monospace()
                                                .size(10.0)
                                                .color(if warn_prefix {
                                                    theme::ACCENT_YELLOW
                                                } else {
                                                    pal.text_primary
                                                }),
                                        );
                                    }
                                });
                        });
                }
                ui.set_opacity(prev_alpha);
            }
        });
}

fn draw_tool_kind_icon(ui: &egui::Ui, c: Pos2, name: &str, color: Color32) {
    match name {
        "run_terminal_command" => icons::draw_terax_terminal_icon(ui, c, color),
        "grep_search" | "file_glob_search" => icons::draw_terax_filter_icon(ui, c, color),
        "ls" | "create_folder" => icons::draw_terax_folder_add_icon(ui, c, color),
        "delete_folder" | "delete_file" => icons::draw_toolbar_delete(ui, c, color),
        "create_new_file" => icons::draw_terax_file_plus_icon(ui, c, color),
        "edit_existing_file" | "single_find_and_replace" | "read_file" | "read_file_range"
        | "read_currently_open_file" => icons::draw_terax_file_edit_icon(ui, c, color),
        "rename_path" => icons::draw_arrow_right_small(ui, c, color),
        _ => icons::draw_terax_tools_icon(ui, c, color),
    }
}

fn draw_live_tool_pill(
    ui: &mut egui::Ui,
    label: &str,
    t: f32,
    pal: &theme::Palette,
    _accent: Color32,
) {
    Frame::none()
        .fill(blend_alpha(pal.bg_input, 0.62))
        .stroke(Stroke::new(0.8_f32, blend_alpha(pal.border, 0.55)))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .outer_margin(Margin::symmetric(0.0, 2.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                draw_spinner(ui, sr.center(), 4.0, pal.text_muted, t);
                draw_shimmer_label(ui, label, 10.6, pal.text_muted, pal.text_bright, t);
            });
        });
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

fn resolve_md_file_target_cached(
    raw: &str,
    root: Option<&Path>,
    cache: &mut HashMap<String, Option<PathBuf>>,
) -> Option<PathBuf> {
    if let Some(hit) = cache.get(raw) {
        return hit.clone();
    }
    let resolved = resolve_md_file_target(raw, root);
    if cache.len() > 256 {
        cache.clear();
    }
    cache.insert(raw.to_string(), resolved.clone());
    resolved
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
    file_cache: &mut HashMap<String, Option<PathBuf>>,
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

    let resolved_targets: Vec<Option<PathBuf>> = spans
        .iter()
        .map(|sp| match sp {
            MdSpan::Code(c) => resolve_md_file_target_cached(c, root, file_cache),
            MdSpan::Link { target, .. } => resolve_md_file_target_cached(target, root, file_cache),
            _ => None,
        })
        .collect();
    let has_interactive = spans
        .iter()
        .enumerate()
        .any(|(i, sp)| matches!(sp, MdSpan::Link { .. }) || resolved_targets[i].is_some());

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
        for (i, sp) in spans.into_iter().enumerate() {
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
                    if let Some(fp) = resolved_targets[i].clone() {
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
                    if let Some(fp) = resolved_targets[i].clone() {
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
    let mut count = 0usize;
    let mut kind = 0u8;
    for b in trimmed.bytes() {
        if b == b' ' {
            continue;
        }
        if !matches!(b, b'-' | b'*' | b'_') || (kind != 0 && kind != b) {
            return false;
        }
        kind = b;
        count += 1;
    }
    count >= 3
}

fn is_table_sep(line: &str) -> bool {
    let t = line.trim();
    if !t.contains('|') || !t.contains('-') {
        return false;
    }
    let inner = t.trim_matches('|').trim();
    !inner.is_empty()
        && inner.split('|').all(|cell| {
            let c = cell.trim().trim_matches(':');
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
}

fn split_table_row(line: &str) -> Vec<&str> {
    let t = line.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').map(|c| c.trim()).collect()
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
    is_streaming_msg: bool,
    last_copied: &mut Option<(CopyTarget, Instant)>,
    collapsed_blocks: &mut HashMap<u64, bool>,
    file_cache: &mut HashMap<String, Option<PathBuf>>,
    code_hl_cache: &mut HashMap<(u64, u32, bool), egui::text::LayoutJob>,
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
                code_lang = rest
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("txt")
                    .to_string();
                code_buf.clear();
            } else {
                let code = code_buf.join("\n");
                if code_lang.eq_ignore_ascii_case("tool") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                } else {
                    let bid = super::review::stable_block_id(msg_id, &code);
                    let copied = last_copied
                        .as_ref()
                        .is_some_and(|(ct, _)| *ct == CopyTarget::CodeBlock(bid));
                    let egui_ctx = ui.ctx().clone();
                    let badge = block_badges.get(&bid);
                    draw_code_block_card(
                        ui,
                        &code,
                        &code_lang,
                        size - 0.8,
                        pal,
                        accent,
                        copied,
                        false,
                        bid,
                        block_idx,
                        active_file,
                        badge,
                        collapsed_blocks,
                        code_hl_cache,
                        || {
                            egui_ctx.copy_text(code.clone());
                            *last_copied = Some((CopyTarget::CodeBlock(bid), Instant::now()));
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

        // Markdown table (stable Grid ID captured BEFORE loop, padded to header len)
        if trimmed.contains('|') && idx + 1 < lines.len() && is_table_sep(lines[idx + 1]) {
            let tbl_start = idx;
            let header = split_table_row(trimmed);
            let col_count = header.len();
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
                    ScrollArea::horizontal()
                        .id_salt(("agent_md_tbl_h", msg_id, tbl_start))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            egui::Grid::new(("agent_md_tbl", msg_id, tbl_start))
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
                                                    file_cache,
                                                    &mut actions,
                                                );
                                            });
                                    }
                                    ui.end_row();
                                    for row in &rows {
                                        for c in 0..col_count {
                                            let cell = row.get(c).copied().unwrap_or("");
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
                                                        file_cache,
                                                        &mut actions,
                                                    );
                                                });
                                        }
                                        ui.end_row();
                                    }
                                });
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
                file_cache,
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
                file_cache,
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
                file_cache,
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
                file_cache,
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
                            file_cache,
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
                        file_cache,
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
                        file_cache,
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
                file_cache,
                &mut actions,
            );
        }

        idx += 1;
    }

    // Unclosed streaming code fence or XML tool call (unified card header prevents flicker!)
    if in_xml_tool {
        draw_live_tool_pill(ui, "Preparing tool call", t, pal, accent);
    }
    if in_code {
        if code_lang.eq_ignore_ascii_case("tool") {
            draw_live_tool_pill(ui, "Preparing tool call", t, pal, accent);
        } else if !code_buf.is_empty() {
            let code = code_buf.join("\n");
            let bid = super::review::stable_block_id(msg_id, &code);
            let egui_ctx = ui.ctx().clone();
            let copied = last_copied
                .as_ref()
                .is_some_and(|(ct, _)| *ct == CopyTarget::CodeBlock(bid));
            draw_code_block_card(
                ui,
                &code,
                &code_lang,
                size - 0.8,
                pal,
                accent,
                copied,
                is_streaming_msg,
                bid,
                block_idx,
                active_file,
                None,
                collapsed_blocks,
                code_hl_cache,
                || {
                    egui_ctx.copy_text(code.clone());
                    *last_copied = Some((CopyTarget::CodeBlock(bid), Instant::now()));
                },
                &mut actions,
            );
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
    is_streaming_block: bool,
    block_id: u64,
    block_idx: usize,
    active_file: Option<&Path>,
    badge: Option<&super::review::BlockBadgeInfo>,
    collapsed_blocks: &mut HashMap<u64, bool>,
    code_hl_cache: &mut HashMap<(u64, u32, bool), egui::text::LayoutJob>,
    on_copy: impl FnOnce(),
    actions: &mut Vec<AgentAction>,
) {
    let dummy = lang_to_path(lang);
    let line_count = code.lines().count().max(1);
    let is_tall = line_count > CODE_COLLAPSE_LINES && !is_streaming_block;
    let collapsed = is_tall
        && *collapsed_blocks
            .get(&block_id)
            .unwrap_or(&true);
    let fsize = font_size.max(10.0);
    let code_bg = if pal.is_light {
        Color32::from_rgb(243, 244, 246)
    } else {
        Color32::from_rgb(26, 26, 22)
    };
    let lang_disp = lang.to_ascii_uppercase();

    Frame::none()
        .fill(code_bg)
        .stroke(Stroke::new(0.8_f32, pal.border))
        .rounding(Rounding::same(6.0))
        .outer_margin(Margin::symmetric(0.0, 3.5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Frame::none()
                .fill(pal.bg_input)
                .rounding(Rounding {
                    nw: 6.0,
                    ne: 6.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(Margin::symmetric(8.0, 3.5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                        if is_tall {
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::click());
                            draw_chevron(ui, cr.center(), !collapsed, pal.text_dim);
                            if cresp.clicked() {
                                collapsed_blocks.insert(block_id, !collapsed);
                            }
                        }
                        Frame::none()
                            .fill(pal.bg_hover)
                            .rounding(Rounding::same(3.5))
                            .inner_margin(Margin::symmetric(5.0, 1.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&lang_disp).size(9.0).strong().color(pal.text_muted));
                            });
                        ui.label(
                            RichText::new(format!("{line_count} ln"))
                                .size(9.3)
                                .monospace()
                                .color(pal.text_dim),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                            if !is_streaming_block {
                                if let Some(b) = badge {
                                    let st_col = match b.status {
                                        super::review::BlockApplyStatus::Accepted => theme::ACCENT_GREEN,
                                        super::review::BlockApplyStatus::Rejected => theme::ACCENT_RED,
                                        super::review::BlockApplyStatus::PartlyAccepted => theme::ACCENT_YELLOW,
                                        _ => accent,
                                    };
                                    let lbl = format!(
                                        "{} | {} (+{}/-{})",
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
                                } else {
                                    let (ar, aresp) = ui.allocate_exact_size(Vec2::new(54.0, 18.0), Sense::click());
                                    ui.painter().rect_filled(ar, Rounding::same(4.0), pal.bg_hover);
                                    icons::draw_edit_pencil_icon(ui, Pos2::new(ar.left() + 10.0, ar.center().y), accent);
                                    ui.painter().text(
                                        Pos2::new(ar.left() + 19.0, ar.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        "Apply",
                                        FontId::proportional(9.8),
                                        accent,
                                    );
                                    if aresp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if aresp.on_hover_text("Apply snippet to active file").clicked() {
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
                                }
                            }
                            let c_col = if copied {
                                theme::ACCENT_GREEN
                            } else {
                                pal.text_primary
                            };
                            let cw = if copied { 60.0 } else { 50.0 };
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(cw, 18.0), Sense::click());
                            ui.painter().rect_filled(cr, Rounding::same(4.0), pal.bg_hover);
                            if copied {
                                icons::draw_check_icon(ui, Pos2::new(cr.left() + 10.0, cr.center().y), c_col);
                            } else {
                                icons::draw_copy_icon(ui, Pos2::new(cr.left() + 10.0, cr.center().y), c_col);
                            }
                            ui.painter().text(
                                Pos2::new(cr.left() + 19.0, cr.center().y),
                                egui::Align2::LEFT_CENTER,
                                if copied { "Copied" } else { "Copy" },
                                FontId::proportional(9.8),
                                c_col,
                            );
                            if cresp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if cresp.clicked() {
                                on_copy();
                            }
                        });
                    });
                });
            let preview_code: String;
            let shown_code = if collapsed {
                preview_code = code
                    .lines()
                    .take(CODE_COLLAPSE_LINES)
                    .collect::<Vec<_>>()
                    .join("\n");
                preview_code.as_str()
            } else {
                code
            };
            let job = if !is_streaming_block && !collapsed {
                let cache_key = (block_id, fsize.to_bits(), pal.is_light);
                if let Some(cached) = code_hl_cache.get(&cache_key) {
                    cached.clone()
                } else {
                    let built = syntax::highlight_code_for(&dummy, shown_code, fsize, f32::INFINITY);
                    if code_hl_cache.len() >= MAX_CODE_HL_CACHE {
                        code_hl_cache.clear();
                    }
                    code_hl_cache.insert(cache_key, built.clone());
                    built
                }
            } else {
                syntax::highlight_code_for(&dummy, shown_code, fsize, f32::INFINITY)
            };
            Frame::none()
                .inner_margin(Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ScrollArea::horizontal()
                        .id_salt(("cb_h", block_id, block_idx))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.label(job);
                        });
                });
            if is_tall {
                let bar_lbl = if collapsed {
                    format!("Show all {line_count} lines (+{} more)", line_count - CODE_COLLAPSE_LINES)
                } else {
                    "Collapse code".to_string()
                };
                let bar_resp = Frame::none()
                    .fill(pal.bg_input)
                    .rounding(Rounding {
                        nw: 0.0,
                        ne: 0.0,
                        sw: 6.0,
                        se: 6.0,
                    })
                    .inner_margin(Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(bar_lbl).size(9.5).color(accent));
                        });
                    })
                    .response
                    .interact(Sense::click());
                if bar_resp.clicked() {
                    collapsed_blocks.insert(block_id, !collapsed);
                }
            }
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
        || t.ends_with(';')
        || t.ends_with('}')
        || t.ends_with(')')
        || t.ends_with('"')
        || t.ends_with("```"))
}

/// Smooth collapsible reveal matching terax-ai: `--dur-base: 240ms`,
/// `--ease-premium: cubic-bezier(0.16, 1, 0.3, 1)` approximated cleanly with 1 - (1 - u)^4.
fn animate_terax_reveal(
    ctx: &egui::Context,
    anim_map: &mut HashMap<u64, f32>,
    key: u64,
    open: bool,
    dt: f32,
) -> f32 {
    let target = if open { 1.0_f32 } else { 0.0_f32 };
    let u = anim_map.entry(key).or_insert(target);
    let step = (dt / 0.24_f32).clamp(0.0, 1.0);
    if open && *u < 1.0 {
        *u = (*u + step).min(1.0);
        ctx.request_repaint();
    } else if !open && *u > 0.0 {
        *u = (*u - step).max(0.0);
        ctx.request_repaint();
    }
    let inv = 1.0 - *u;
    1.0 - inv * inv * inv * inv
}

/// Smoothly rotating chevron (closed '>' -> open 'v') matching terax-ai's ArrowDown01Icon animation.
fn draw_rotating_chevron(ui: &egui::Ui, center: Pos2, open_t: f32, color: Color32) {
    let angle = -std::f32::consts::FRAC_PI_2 * (1.0 - open_t.clamp(0.0, 1.0));
    let (sa, ca) = angle.sin_cos();
    let rot = |v: Vec2| Pos2::new(center.x + v.x * ca - v.y * sa, center.y + v.x * sa + v.y * ca);
    let s = Stroke::new(1.3_f32, color);
    let p = ui.painter();
    p.line_segment([rot(Vec2::new(-3.0, -1.6)), rot(Vec2::new(0.0, 1.9))], s);
    p.line_segment([rot(Vec2::new(0.0, 1.9)), rot(Vec2::new(3.0, -1.6))], s);
}

fn draw_chevron(ui: &egui::Ui, center: Pos2, open: bool, color: Color32) {
    draw_rotating_chevron(ui, center, if open { 1.0 } else { 0.0 }, color);
}

/// Crisp 12-step spinner matching terax-ai's `Loading03Icon` (`spin 1s steps(12, end) infinite`).
fn draw_spinner(ui: &egui::Ui, center: Pos2, radius: f32, color: Color32, time_s: f32) {
    let p = ui.painter();
    p.circle_stroke(center, radius, Stroke::new(1.2_f32, blend_alpha(color, 0.22)));
    let step = ((time_s * 12.0).floor() as i32).rem_euclid(12);
    let start = (step as f32 / 12.0) * std::f32::consts::TAU;
    let span = std::f32::consts::TAU * 0.62;
    let segs = 10;
    let pts: Vec<Pos2> = (0..=segs)
        .map(|i| {
            let a = start + span * (i as f32 / segs as f32);
            Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.5_f32, color)));
}

/// Smooth horizontal highlight wave matching terax-ai's `terax-shimmer`.
fn draw_shimmer_label(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    base_col: Color32,
    bright_col: Color32,
    time_s: f32,
) {
    let mut job = egui::text::LayoutJob::default();
    let len = text.chars().count().max(1) as f32;
    let phase = (time_s * 0.9).fract();
    let wave_pos = phase * (len + 6.0) - 3.0;
    for (i, ch) in text.chars().enumerate() {
        let dist = ((i as f32) - wave_pos).abs();
        let boost = (1.0 - dist / 3.2).clamp(0.0, 1.0);
        let boost = boost * boost;
        let col = theme::mix_color(base_col, bright_col, boost);
        let mut s = [0u8; 4];
        job.append(
            ch.encode_utf8(&mut s),
            0.0,
            egui::TextFormat {
                font_id: FontId::proportional(size),
                color: col,
                ..Default::default()
            },
        );
    }
    ui.label(job);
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
    enabled: bool,
    accent: Color32,
    _fg: Color32,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), sense);
    let bg = if is_stop {
        theme::ACCENT_RED
    } else if !enabled {
        blend_alpha(accent, 0.25)
    } else if resp.hovered() {
        accent
    } else {
        blend_alpha(accent, 0.9)
    };
    ui.painter().rect_filled(r, Rounding::same(5.0), bg);
    let c = r.center();
    let fg = if is_stop {
        Color32::WHITE
    } else if enabled {
        theme::contrast_fg(accent)
    } else {
        Color32::from_white_alpha(120)
    };
    if is_stop {
        ui.painter().rect_filled(
            Rect::from_center_size(c, Vec2::new(7.5, 7.5)),
            Rounding::same(1.2),
            fg,
        );
    } else {
        let s = Stroke::new(1.7_f32, fg);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, 4.5), c + Vec2::new(0.0, -4.2)], s);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(-3.6, -0.6)], s);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(3.6, -0.6)], s);
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn icon_btn_state(
    ui: &mut egui::Ui,
    kind: AgentIcon,
    tooltip: &str,
    color: Color32,
    hover_bg: Color32,
    active: bool,
    active_accent: Color32,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
    if active {
        ui.painter().rect_filled(
            r,
            Rounding::same(4.5),
            blend_alpha(active_accent, 0.16),
        );
        ui.painter().rect_stroke(
            r,
            Rounding::same(4.5),
            Stroke::new(0.75_f32, blend_alpha(active_accent, 0.55)),
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(r, Rounding::same(4.5), hover_bg);
    }
    let c = r.center();
    let p = ui.painter();
    match kind {
        AgentIcon::NewChat => icons::draw_mini_plus_icon(ui, c, color),
        AgentIcon::Shield => icons::draw_mini_shield_icon(ui, c, color),
        AgentIcon::At => {
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                "@",
                FontId::proportional(12.2),
                color,
            );
        }
        AgentIcon::Paperclip => icons::draw_paperclip_icon(ui, c, color),
        AgentIcon::Copy => icons::draw_copy_icon(ui, c, color),
        AgentIcon::Check => icons::draw_check_icon(ui, c, color),
        AgentIcon::Edit => icons::draw_edit_pencil_icon(ui, c, color),
        AgentIcon::Regen => icons::draw_toolbar_refresh(ui, c, color),
        AgentIcon::Fork => icons::draw_fork_icon(ui, c, color),
        AgentIcon::Trash => icons::draw_toolbar_delete(ui, c, color),
        AgentIcon::Continue => icons::draw_jump_down_icon(ui, c, color),
        AgentIcon::Settings => icons::draw_mini_settings_icon(ui, c, color),
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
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
