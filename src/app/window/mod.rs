mod actions;
mod app_impl;
mod chrome;
mod editor_area;
mod helpers;
mod overlays;
mod panels;
mod runners;
mod sidebar;
mod state;

pub(crate) use helpers::fuzzy_score;
pub(in crate::app::window) use helpers::*;
pub(in crate::app::window) use state::*;

use crate::app::editor::diagnostics::DiagnosticsState;
use crate::app::editor::diff::DiffView;
use crate::app::editor::python::PythonManager;
use crate::app::settings::EditorSettings;
use crate::app::terminal::TerminalState;
use crate::app::ui::theme;
use eframe::egui::{
    self, Rect,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

#[derive(PartialEq, Clone, Copy)]
pub(in crate::app::window) enum ActivityTab {
    Explorer,
    Search,
    SourceControl,
    Python,
}

#[derive(Clone)]
pub(in crate::app::window) enum ClipboardOp {
    Copy(PathBuf),
    Cut(PathBuf),
}

#[derive(Clone)]
pub(in crate::app::window) enum PendingAction {
    NewFile(PathBuf),
    NewFolder(PathBuf),
    Rename(PathBuf),
}

#[derive(Clone)]
pub(in crate::app::window) struct DirEntryInfo {
    pub(in crate::app::window) path: PathBuf,
    pub(in crate::app::window) name: String,
    pub(in crate::app::window) is_dir: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app::window) enum DockTab {
    Console,
    Problems,
    Terminal,
    Agent,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app::window) enum DockSide {
    Right,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app::window) enum QuickOpenMode {
    None,
    Files,
    Symbols,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app::window) enum LineDiffKind {
    Added,
    Modified,
    Deleted,
}

pub(in crate::app::window) struct OpenTab {
    pub(in crate::app::window) path: PathBuf,
    pub(in crate::app::window) content: String,
    pub(in crate::app::window) dirty: bool,
    pub(in crate::app::window) last_edit: Option<Instant>,
    pub(in crate::app::window) diag_pending: bool,
    pub(in crate::app::window) cursor_line: usize,
    pub(in crate::app::window) cursor_col: usize,
    pub(in crate::app::window) cached_line_count: usize,
    pub(in crate::app::window) disk_mtime: Option<std::time::SystemTime>,
    pub(in crate::app::window) disk_conflict: bool,
    pub(in crate::app::window) folded_lines: std::collections::BTreeSet<usize>,
    pub(in crate::app::window) git_base: Option<String>,
    pub(in crate::app::window) git_line_diffs: Vec<(usize, LineDiffKind)>,
    pub(in crate::app::window) last_backup: Option<Instant>,
    pub(in crate::app::window) md_mode: crate::app::preview::markdown::MdViewMode,
    pub(in crate::app::window) notebook: Option<crate::app::editor::python::notebook::NotebookState>,
    pub(in crate::app::window) media: Option<crate::app::preview::media::MediaPreviewState>,
    pub(in crate::app::window) large: Option<crate::app::editor::large_file::LargeFileState>,
    // High-speed per-tab caches (turns O(N) per-frame work into O(1))
    pub(in crate::app::window) line_starts: (u64, Vec<usize>),
    pub(in crate::app::window) cached_galley: Option<(u64, u32, u32, bool, std::sync::Arc<egui::Galley>)>,
    pub(in crate::app::window) cached_mm_galley: Option<(u64, usize, usize, bool, std::sync::Arc<egui::Galley>)>,
    pub(in crate::app::window) cached_folds: (u64, HashMap<usize, usize>),
    pub(in crate::app::window) cached_symbols: (u64, Vec<crate::app::editor::languages::syntax::SymbolInfo>),
    pub(in crate::app::window) cached_find: (u64, String, bool, bool, bool, Vec<(usize, usize, usize)>),
}

/// Fast O(1) content signature (length + FNV-1a over first, middle, and last 64 bytes).
pub(in crate::app::window) fn content_sig(text: &str) -> u64 {
    let b = text.as_bytes();
    let len = b.len();
    let mut h: u64 = 14695981039346656037 ^ (len as u64);
    let mix = |h: &mut u64, slice: &[u8]| {
        for &byte in slice {
            *h ^= byte as u64;
            *h = h.wrapping_mul(1099511628211);
        }
    };
    if len <= 192 {
        mix(&mut h, b);
    } else {
        mix(&mut h, &b[..64]);
        let mid = len / 2;
        mix(&mut h, &b[mid - 32..mid + 32]);
        mix(&mut h, &b[len - 64..]);
    }
    h
}

fn build_line_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::with_capacity((text.len() / 36).clamp(16, 262_144));
    starts.push(0);
    for (i, &b) in text.as_bytes().iter().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

impl OpenTab {
    fn new(path: PathBuf, content: String) -> Self {
        let line_count = content.split('\n').count().max(1);
        let disk_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let is_ipynb = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ipynb"));
        let notebook = if is_ipynb {
            Some(crate::app::editor::python::notebook::NotebookState::from_ipynb_json(&content))
        } else {
            None
        };
        Self {
            path,
            content,
            dirty: false,
            last_edit: None,
            diag_pending: false,
            cursor_line: 1,
            cursor_col: 1,
            cached_line_count: line_count,
            disk_mtime,
            disk_conflict: false,
            folded_lines: std::collections::BTreeSet::new(),
            git_base: None,
            git_line_diffs: Vec::new(),
            last_backup: None,
            md_mode: crate::app::preview::markdown::MdViewMode::Edit,
            notebook,
            media: None,
            large: None,
            line_starts: (content_sig(&""), vec![0]),
            cached_galley: None,
            cached_mm_galley: None,
            cached_folds: (u64::MAX, HashMap::new()),
            cached_symbols: (u64::MAX, Vec::new()),
            cached_find: (u64::MAX, String::new(), false, false, false, Vec::new()),
        }
    }

    pub(in crate::app::window) fn new_media(path: PathBuf) -> Self {
        let disk_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let media = crate::app::preview::media::MediaPreviewState::new(path.clone());
        Self {
            path,
            content: String::new(),
            dirty: false,
            last_edit: None,
            diag_pending: false,
            cursor_line: 1,
            cursor_col: 1,
            cached_line_count: 1,
            disk_mtime,
            disk_conflict: false,
            folded_lines: std::collections::BTreeSet::new(),
            git_base: None,
            git_line_diffs: Vec::new(),
            last_backup: None,
            md_mode: crate::app::preview::markdown::MdViewMode::Edit,
            notebook: None,
            media: Some(media),
            large: None,
            line_starts: (0, vec![0]),
            cached_galley: None,
            cached_mm_galley: None,
            cached_folds: (u64::MAX, HashMap::new()),
            cached_symbols: (u64::MAX, Vec::new()),
            cached_find: (u64::MAX, String::new(), false, false, false, Vec::new()),
        }
    }

    pub(in crate::app::window) fn new_large(path: PathBuf) -> Self {
        let disk_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let large = crate::app::editor::large_file::LargeFileState::open(path.clone());
        Self {
            path,
            content: String::new(),
            dirty: false,
            last_edit: None,
            diag_pending: false,
            cursor_line: 1,
            cursor_col: 1,
            cached_line_count: 1,
            disk_mtime,
            disk_conflict: false,
            folded_lines: std::collections::BTreeSet::new(),
            git_base: None,
            git_line_diffs: Vec::new(),
            last_backup: None,
            md_mode: crate::app::preview::markdown::MdViewMode::Edit,
            notebook: None,
            media: None,
            large: Some(large),
            line_starts: (0, vec![0]),
            cached_galley: None,
            cached_mm_galley: None,
            cached_folds: (u64::MAX, HashMap::new()),
            cached_symbols: (u64::MAX, Vec::new()),
            cached_find: (u64::MAX, String::new(), false, false, false, Vec::new()),
        }
    }

    pub(in crate::app::window) fn ensure_line_index(&mut self) -> u64 {
        let sig = content_sig(&self.content);
        if self.line_starts.0 != sig {
            let starts = build_line_starts(&self.content);
            self.cached_line_count = starts.len().max(1);
            self.line_starts = (sig, starts);
        }
        sig
    }

    pub(in crate::app::window) fn line_slice(&self, line_0: usize) -> &str {
        let starts = &self.line_starts.1;
        if starts.is_empty() || line_0 >= starts.len() {
            return "";
        }
        let s = starts[line_0].min(self.content.len());
        let e = if line_0 + 1 < starts.len() {
            starts[line_0 + 1].saturating_sub(1).min(self.content.len())
        } else {
            self.content.len()
        };
        if s >= e || !self.content.is_char_boundary(s) || !self.content.is_char_boundary(e) {
            return "";
        }
        &self.content[s..e]
    }

    fn recompute_git_diffs(&mut self) {
        if let Some(base) = &self.git_base {
            self.git_line_diffs = compute_line_diffs(base, &self.content);
        } else {
            self.git_line_diffs.clear();
        }
    }
}

pub(in crate::app::window) struct SearchMatch {
    pub(in crate::app::window) path: PathBuf,
    pub(in crate::app::window) line: usize,
    pub(in crate::app::window) snippet: String,
}

pub(in crate::app::window) struct GitStatusEntry {
    pub(in crate::app::window) code: String,
    pub(in crate::app::window) file: String,
    pub(in crate::app::window) staged: bool,
}

pub(in crate::app::window) struct GitCommit {
    pub(in crate::app::window) hash: String,
    pub(in crate::app::window) author: String,
    pub(in crate::app::window) rel_time: String,
    pub(in crate::app::window) full_date: String,
    pub(in crate::app::window) refs: Vec<String>,
    pub(in crate::app::window) message: String,
    pub(in crate::app::window) files: Vec<(String, String)>,
    pub(in crate::app::window) stat: String,
}

pub(in crate::app::window) struct GitRefreshResult {
    pub(in crate::app::window) has_repo: bool,
    pub(in crate::app::window) branch: Option<String>,
    pub(in crate::app::window) entries: Vec<GitStatusEntry>,
    pub(in crate::app::window) commits: Vec<GitCommit>,
}

pub(in crate::app::window) struct GitState {
    pub(in crate::app::window) has_repo: bool,
    pub(in crate::app::window) branch: Option<String>,
    pub(in crate::app::window) entries: Vec<GitStatusEntry>,
    pub(in crate::app::window) commits: Vec<GitCommit>,
    pub(in crate::app::window) expanded_commits: HashSet<String>,
    pub(in crate::app::window) commit_msg: String,
    pub(in crate::app::window) changes_open: bool,
    pub(in crate::app::window) staged_open: bool,
    pub(in crate::app::window) nested_changes_open: bool,
    pub(in crate::app::window) graph_open: bool,
    pub(in crate::app::window) graph_height: f32,
    pub(in crate::app::window) busy: bool,
    pub(in crate::app::window) ai_generating: bool,
    pub(in crate::app::window) rx: Option<Receiver<GitRefreshResult>>,
    pub(in crate::app::window) action_rx: Option<Receiver<(String, bool)>>,
    pub(in crate::app::window) ai_gen_rx: Option<Receiver<Result<String, String>>>,
}

impl Default for GitState {
    fn default() -> Self {
        Self {
            has_repo: false,
            branch: None,
            entries: Vec::new(),
            commits: Vec::new(),
            expanded_commits: HashSet::new(),
            commit_msg: String::new(),
            changes_open: true,
            staged_open: true,
            nested_changes_open: true,
            graph_open: true,
            graph_height: 180.0,
            busy: false,
            ai_generating: false,
            rx: None,
            action_rx: None,
            ai_gen_rx: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::app::window) struct EditAnimFrame {
    pub(in crate::app::window) active_line: usize,
    pub(in crate::app::window) delay_ms: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app::window) enum EditAnimPhase {
    StartBeat,
    Sweeping,
    EndBeat,
}

pub(in crate::app::window) struct EditPreviewAnim {
    pub(in crate::app::window) tab_path: PathBuf,
    pub(in crate::app::window) frames: Vec<EditAnimFrame>,
    pub(in crate::app::window) frame_idx: usize,
    pub(in crate::app::window) phase: EditAnimPhase,
    pub(in crate::app::window) timer: Instant,
    pub(in crate::app::window) active_line: usize,
    pub(in crate::app::window) first_changed_line: usize,
}

pub(in crate::app::window) fn build_edit_preview_animation(old: &str, new: &str) -> (Vec<EditAnimFrame>, usize) {
    let old_lines: Vec<&str> = old.split('\n').collect();
    let new_lines: Vec<&str> = new.split('\n').collect();
    let total = new_lines.len();
    if total == 0 || total > 3_000 {
        let first = old_lines
            .iter()
            .zip(new_lines.iter())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| old_lines.len().min(new_lines.len()));
        return (Vec::new(), first);
    }

    let mut first_changed = None;
    let mut changed = vec![false; total];
    for i in 0..total {
        let is_diff = old_lines.get(i).copied() != Some(new_lines[i]);
        changed[i] = is_diff;
        if is_diff && first_changed.is_none() {
            first_changed = Some(i);
        }
    }
    let first_changed_line = first_changed.unwrap_or_else(|| total.saturating_sub(1));
    if first_changed.is_none() && old_lines.len() == new_lines.len() {
        return (Vec::new(), 0);
    }

    let mut frames = Vec::new();
    let mut i = 0;
    while i < total {
        if changed[i] {
            frames.push(EditAnimFrame {
                active_line: i,
                delay_ms: 28,
            });
            i += 1;
        } else {
            // Zip through unchanged spans
            let start = i;
            while i < total && !changed[i] {
                i += 1;
            }
            let mut pos = start;
            while pos < i {
                frames.push(EditAnimFrame {
                    active_line: pos,
                    delay_ms: 16,
                });
                pos += 8;
            }
        }
    }
    (frames, first_changed_line)
}

pub struct EditorApp {
    pub(in crate::app::window) sidebar_open: bool,
    pub(in crate::app::window) active_tab: ActivityTab,
    pub(in crate::app::window) root_folder: Option<PathBuf>,
    pub(in crate::app::window) expanded_dirs: HashSet<PathBuf>,
    pub(in crate::app::window) dir_cache: HashMap<PathBuf, Vec<DirEntryInfo>>,
    pub(in crate::app::window) selected_path: Option<PathBuf>,
    pub(in crate::app::window) open_tabs: Vec<OpenTab>,
    pub(in crate::app::window) active_tab_idx: Option<usize>,
    pub(in crate::app::window) clipboard: Option<ClipboardOp>,
    pub(in crate::app::window) pending_action: Option<PendingAction>,
    pub(in crate::app::window) pending_focus: bool,
    pub(in crate::app::window) input_name: String,
    pub(in crate::app::window) auto_save: bool,
    pub(in crate::app::window) python_mgr: PythonManager,
    pub(in crate::app::window) terminal: TerminalState,
    pub(in crate::app::window) ac_index: usize,
    pub(in crate::app::window) palette_open: bool,
    pub(in crate::app::window) palette_query: String,
    pub(in crate::app::window) settings_open: bool,
    pub(in crate::app::window) agent_settings_open: bool,
    pub(in crate::app::window) explorer_zoom: f32,
    pub(in crate::app::window) ui_zoom: f32,
    pub(in crate::app::window) agent_settings_active: bool,
    pub(in crate::app::window) settings: EditorSettings,
    pub(in crate::app::window) diff_view: Option<DiffView>,
    pub(in crate::app::window) diff_rx: Option<Receiver<DiffView>>,
    pub(in crate::app::window) find_open: bool,
    pub(in crate::app::window) find_query: String,
    pub(in crate::app::window) find_match_idx: usize,
    pub(in crate::app::window) find_case_sensitive: bool,
    pub(in crate::app::window) find_whole_word: bool,
    pub(in crate::app::window) find_regex: bool,
    pub(in crate::app::window) find_show_replace: bool,
    pub(in crate::app::window) find_replace_query: String,
    pub(in crate::app::window) quick_open_mode: QuickOpenMode,
    pub(in crate::app::window) quick_open_query: String,
    pub(in crate::app::window) quick_open_idx: usize,
    pub(in crate::app::window) project_files_cache: Vec<PathBuf>,
    pub(in crate::app::window) project_files_root: Option<PathBuf>,
    pub(in crate::app::window) project_files_rx: Option<Receiver<(PathBuf, Vec<PathBuf>, bool)>>,
    pub(in crate::app::window) project_files_scanning: bool,
    pub(in crate::app::window) split_tab_idx: Option<usize>,
    pub(in crate::app::window) split_ratio: f32,
    pub(in crate::app::window) web_preview_open: bool,
    pub(in crate::app::window) web_preview_state: crate::app::preview::web::WebPreviewState,
    pub(in crate::app::window) last_disk_check: Instant,
    pub(in crate::app::window) git_base_rx: Option<Receiver<(PathBuf, Option<String>)>>,
    pub(in crate::app::window) prev_window_focused: bool,
    pub(in crate::app::window) font_size: f32,
    pub(in crate::app::window) search_query: String,
    pub(in crate::app::window) search_replace: String,
    pub(in crate::app::window) search_show_replace: bool,
    pub(in crate::app::window) search_show_filters: bool,
    pub(in crate::app::window) search_include: String,
    pub(in crate::app::window) search_exclude: String,
    pub(in crate::app::window) search_case_sensitive: bool,
    pub(in crate::app::window) search_whole_word: bool,
    pub(in crate::app::window) search_preserve_case: bool,
    pub(in crate::app::window) search_collapsed_files: HashSet<PathBuf>,
    pub(in crate::app::window) search_results: Vec<SearchMatch>,
    pub(in crate::app::window) search_busy: bool,
    pub(in crate::app::window) search_rx: Option<Receiver<Vec<SearchMatch>>>,
    pub(in crate::app::window) git: GitState,
    pub(in crate::app::window) toast_msg: Option<(String, Instant)>,
    pub(in crate::app::window) corners_applied: bool,
    pub(in crate::app::window) sidebar_width: f32,
    pub(in crate::app::window) terminal_width: f32,
    pub(in crate::app::window) problems_panel_open: bool,
    pub(in crate::app::window) problems_panel_height: f32,
    pub(in crate::app::window) problems_filter: String,
    pub(in crate::app::window) right_tabs: Vec<DockTab>,
    pub(in crate::app::window) right_active_tab: DockTab,
    pub(in crate::app::window) bottom_tabs: Vec<DockTab>,
    pub(in crate::app::window) bottom_active_tab: DockTab,
    pub(in crate::app::window) dragging_dock_tab: Option<DockTab>,
    pub(in crate::app::window) right_panel_rect: Rect,
    pub(in crate::app::window) bottom_panel_rect: Rect,
    pub(in crate::app::window) diagnostics: DiagnosticsState,
    pub(in crate::app::window) pending_jump_line: Option<usize>,
    pub(in crate::app::window) pending_scroll_y: Option<f32>,
    pub(in crate::app::window) breakpoints: std::collections::HashMap<PathBuf, std::collections::BTreeSet<usize>>,
    pub(in crate::app::window) ai_inline_open: bool,
    pub(in crate::app::window) ai_inline_prompt: String,
    pub(in crate::app::window) ai_inline_range: Option<(usize, usize)>,
    pub(in crate::app::window) ai_inline_selected: String,
    pub(in crate::app::window) ai_inline_loading: bool,
    pub(in crate::app::window) ai_inline_rx: Option<Receiver<Result<String, String>>>,
    pub(in crate::app::window) ai_inline_pending_text: Option<String>,
    pub(in crate::app::window) ai_inline_shown_chars: usize,
    pub(in crate::app::window) ai_inline_review: bool,
    pub(in crate::app::window) ai_inline_orig_content: String,
    pub(in crate::app::window) coder_pty: crate::app::terminal::coder_pty::CoderPty,
    pub(in crate::app::window) agent: crate::app::agent::AgentPanelState,
    pub(in crate::app::window) edit_anim: Option<EditPreviewAnim>,
    pub(in crate::app::window) review_mgr: crate::app::editor::review::ReviewManager,
    pub(in crate::app::window) last_ai_undo_tab: Option<PathBuf>,
}

impl Default for EditorApp {
    fn default() -> Self {
        Self {
            sidebar_open: true,
            active_tab: ActivityTab::Explorer,
            root_folder: None,
            expanded_dirs: HashSet::new(),
            dir_cache: HashMap::new(),
            selected_path: None,
            open_tabs: Vec::new(),
            active_tab_idx: None,
            clipboard: None,
            pending_action: None,
            pending_focus: false,
            input_name: String::new(),
            auto_save: true,
            python_mgr: PythonManager::default(),
            terminal: TerminalState::default(),
            ac_index: 0,
            palette_open: false,
            palette_query: String::new(),
            settings_open: false,
            agent_settings_open: false,
            explorer_zoom: 1.0,
            ui_zoom: 1.0,
            agent_settings_active: false,
            settings: EditorSettings::load(),
            diff_view: None,
            diff_rx: None,
            find_open: false,
            find_query: String::new(),
            find_match_idx: 0,
            find_case_sensitive: false,
            find_whole_word: false,
            find_regex: false,
            find_show_replace: false,
            find_replace_query: String::new(),
            quick_open_mode: QuickOpenMode::None,
            quick_open_query: String::new(),
            quick_open_idx: 0,
            project_files_cache: Vec::new(),
            project_files_root: None,
            project_files_rx: None,
            project_files_scanning: false,
            split_tab_idx: None,
            split_ratio: 0.5,
            web_preview_open: false,
            web_preview_state: crate::app::preview::web::WebPreviewState::default(),
            last_disk_check: Instant::now(),
            git_base_rx: None,
            prev_window_focused: true,
            font_size: 13.5,
            search_query: String::new(),
            search_replace: String::new(),
            search_show_replace: false,
            search_show_filters: false,
            search_include: String::new(),
            search_exclude: String::new(),
            search_case_sensitive: false,
            search_whole_word: false,
            search_preserve_case: false,
            search_collapsed_files: HashSet::new(),
            search_results: Vec::new(),
            search_busy: false,
            search_rx: None,
            git: GitState::default(),
            toast_msg: None,
            corners_applied: false,
            sidebar_width: 250.0,
            terminal_width: 380.0,
            problems_panel_open: false,
            problems_panel_height: 190.0,
            problems_filter: String::new(),
            right_tabs: vec![DockTab::Console, DockTab::Terminal, DockTab::Agent],
            right_active_tab: DockTab::Console,
            bottom_tabs: vec![DockTab::Problems],
            bottom_active_tab: DockTab::Problems,
            dragging_dock_tab: None,
            right_panel_rect: Rect::NOTHING,
            bottom_panel_rect: Rect::NOTHING,
            diagnostics: DiagnosticsState::default(),
            pending_jump_line: None,
            pending_scroll_y: None,
            breakpoints: std::collections::HashMap::new(),
            ai_inline_open: false,
            ai_inline_prompt: String::new(),
            ai_inline_range: None,
            ai_inline_selected: String::new(),
            ai_inline_loading: false,
            ai_inline_rx: None,
            ai_inline_pending_text: None,
            ai_inline_shown_chars: 0,
            ai_inline_review: false,
            ai_inline_orig_content: String::new(),
            coder_pty: crate::app::terminal::coder_pty::CoderPty::default(),
            agent: crate::app::agent::AgentPanelState::default(),
            edit_anim: None,
            review_mgr: crate::app::editor::review::ReviewManager::default(),
            last_ai_undo_tab: None,
        }
    }
}


pub fn run() {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Rusty Coder")
        .with_decorations(false)
        .with_icon(theme::build_app_icon())
        .with_inner_size([1150.0, 680.0])
        .with_min_inner_size([820.0, 480.0]);

    if let Some((x, y, w, h)) = load_window_state() {
        viewport = viewport.with_inner_size([w, h]).with_position([x, y]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Rusty Coder",
        options,
        Box::new(|cc| {
            theme::apply_theme(&cc.egui_ctx);
            let mut app = EditorApp::default();
            app.load_session();
            Ok(Box::new(app))
        }),
    )
    .expect("Failed to run Rusty Coder");
}
