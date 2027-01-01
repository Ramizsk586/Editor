use super::{
    ai,
    diagnostics::{DiagnosticsState, Severity},
    diff::DiffView,
    icons,
    local_ai::ServerStatus,
    python::{silent_command, EnvKind, PythonEnv, PythonManager},
    settings::{EditorSettings, SettingsCategory},
    syntax,
    terminal::{self, TerminalState},
    theme,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    ResizeDirection, RichText, Rounding, Sense, Stroke, Vec2, ViewportCommand,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

#[derive(PartialEq, Clone, Copy)]
enum ActivityTab {
    Explorer,
    Search,
    SourceControl,
    Python,
}

#[derive(Clone)]
enum ClipboardOp {
    Copy(PathBuf),
    Cut(PathBuf),
}

#[derive(Clone)]
enum PendingAction {
    NewFile(PathBuf),
    NewFolder(PathBuf),
    Rename(PathBuf),
}

#[derive(Clone)]
struct DirEntryInfo {
    path: PathBuf,
    name: String,
    is_dir: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DockTab {
    Console,
    Problems,
    Terminal,
    Agent,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DockSide {
    Right,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuickOpenMode {
    None,
    Files,
    Symbols,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineDiffKind {
    Added,
    Modified,
    Deleted,
}

struct OpenTab {
    path: PathBuf,
    content: String,
    dirty: bool,
    last_edit: Option<Instant>,
    diag_pending: bool,
    cursor_line: usize,
    cursor_col: usize,
    cached_line_count: usize,
    disk_mtime: Option<std::time::SystemTime>,
    disk_conflict: bool,
    folded_lines: std::collections::BTreeSet<usize>,
    git_base: Option<String>,
    git_line_diffs: Vec<(usize, LineDiffKind)>,
    last_backup: Option<Instant>,
    md_mode: super::markdown::MdViewMode,
    notebook: Option<super::notebook::NotebookState>,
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
            Some(super::notebook::NotebookState::from_ipynb_json(&content))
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
            md_mode: super::markdown::MdViewMode::Edit,
            notebook,
        }
    }

    fn recompute_git_diffs(&mut self) {
        if let Some(base) = &self.git_base {
            self.git_line_diffs = compute_line_diffs(base, &self.content);
        } else {
            self.git_line_diffs.clear();
        }
    }
}

struct SearchMatch {
    path: PathBuf,
    line: usize,
    snippet: String,
}

struct GitStatusEntry {
    code: String,
    file: String,
}

struct GitCommit {
    hash: String,
    author: String,
    rel_time: String,
    full_date: String,
    refs: Vec<String>,
    message: String,
    files: Vec<(String, String)>,
    stat: String,
}

struct GitRefreshResult {
    has_repo: bool,
    branch: Option<String>,
    entries: Vec<GitStatusEntry>,
    commits: Vec<GitCommit>,
}

struct GitState {
    has_repo: bool,
    branch: Option<String>,
    entries: Vec<GitStatusEntry>,
    commits: Vec<GitCommit>,
    expanded_commits: HashSet<String>,
    commit_msg: String,
    changes_open: bool,
    nested_changes_open: bool,
    graph_open: bool,
    graph_height: f32,
    busy: bool,
    ai_generating: bool,
    rx: Option<Receiver<GitRefreshResult>>,
    action_rx: Option<Receiver<(String, bool)>>,
    ai_gen_rx: Option<Receiver<Result<String, String>>>,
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
struct EditAnimFrame {
    active_line: usize,
    delay_ms: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditAnimPhase {
    StartBeat,
    Sweeping,
    EndBeat,
}

struct EditPreviewAnim {
    tab_path: PathBuf,
    frames: Vec<EditAnimFrame>,
    frame_idx: usize,
    phase: EditAnimPhase,
    timer: Instant,
    active_line: usize,
    first_changed_line: usize,
}

fn build_edit_preview_animation(old: &str, new: &str) -> (Vec<EditAnimFrame>, usize) {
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
    sidebar_open: bool,
    active_tab: ActivityTab,
    root_folder: Option<PathBuf>,
    expanded_dirs: HashSet<PathBuf>,
    dir_cache: HashMap<PathBuf, Vec<DirEntryInfo>>,
    selected_path: Option<PathBuf>,
    open_tabs: Vec<OpenTab>,
    active_tab_idx: Option<usize>,
    clipboard: Option<ClipboardOp>,
    pending_action: Option<PendingAction>,
    pending_focus: bool,
    input_name: String,
    auto_save: bool,
    python_mgr: PythonManager,
    terminal: TerminalState,
    ac_index: usize,
    palette_open: bool,
    palette_query: String,
    settings_open: bool,
    agent_settings_open: bool,
    agent_settings_active: bool,
    settings: EditorSettings,
    diff_view: Option<DiffView>,
    diff_rx: Option<Receiver<DiffView>>,
    find_open: bool,
    find_query: String,
    find_match_idx: usize,
    find_case_sensitive: bool,
    find_whole_word: bool,
    find_regex: bool,
    find_show_replace: bool,
    find_replace_query: String,
    quick_open_mode: QuickOpenMode,
    quick_open_query: String,
    quick_open_idx: usize,
    project_files_cache: Vec<PathBuf>,
    project_files_root: Option<PathBuf>,
    project_files_rx: Option<Receiver<(PathBuf, Vec<PathBuf>, bool)>>,
    project_files_scanning: bool,
    split_tab_idx: Option<usize>,
    split_ratio: f32,
    web_preview_open: bool,
    web_preview_state: super::web_preview::WebPreviewState,
    last_disk_check: Instant,
    git_base_rx: Option<Receiver<(PathBuf, Option<String>)>>,
    prev_window_focused: bool,
    font_size: f32,
    search_query: String,
    search_replace: String,
    search_show_replace: bool,
    search_show_filters: bool,
    search_include: String,
    search_exclude: String,
    search_case_sensitive: bool,
    search_whole_word: bool,
    search_preserve_case: bool,
    search_collapsed_files: HashSet<PathBuf>,
    search_results: Vec<SearchMatch>,
    search_busy: bool,
    search_rx: Option<Receiver<Vec<SearchMatch>>>,
    git: GitState,
    toast_msg: Option<(String, Instant)>,
    corners_applied: bool,
    sidebar_width: f32,
    terminal_width: f32,
    problems_panel_open: bool,
    problems_panel_height: f32,
    problems_filter: String,
    right_tabs: Vec<DockTab>,
    right_active_tab: DockTab,
    bottom_tabs: Vec<DockTab>,
    bottom_active_tab: DockTab,
    dragging_dock_tab: Option<DockTab>,
    right_panel_rect: Rect,
    bottom_panel_rect: Rect,
    diagnostics: DiagnosticsState,
    pending_jump_line: Option<usize>,
    pending_scroll_y: Option<f32>,
    breakpoints: std::collections::HashMap<PathBuf, std::collections::BTreeSet<usize>>,
    ai_inline_open: bool,
    ai_inline_prompt: String,
    ai_inline_range: Option<(usize, usize)>,
    ai_inline_selected: String,
    ai_inline_loading: bool,
    ai_inline_rx: Option<Receiver<Result<String, String>>>,
    ai_inline_pending_text: Option<String>,
    ai_inline_shown_chars: usize,
    ai_inline_review: bool,
    ai_inline_orig_content: String,
    coder_pty: super::coder_pty::CoderPty,
    agent: super::agent::AgentPanelState,
    edit_anim: Option<EditPreviewAnim>,
    review_mgr: super::review::ReviewManager,
    last_ai_undo_tab: Option<PathBuf>,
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
            web_preview_state: super::web_preview::WebPreviewState::default(),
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
            coder_pty: super::coder_pty::CoderPty::default(),
            agent: super::agent::AgentPanelState::default(),
            edit_anim: None,
            review_mgr: super::review::ReviewManager::default(),
            last_ai_undo_tab: None,
        }
    }
}

fn read_dir_sorted(dir: &Path) -> Vec<DirEntryInfo> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<DirEntryInfo> = entries
        .filter_map(|e| e.ok())
        .map(|e| {
            let path = e.path();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let name = e.file_name().to_string_lossy().to_string();
            DirEntryInfo { path, name, is_dir }
        })
        .collect();
    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items
}

fn match_glob_simple(name_low: &str, pattern_low: &str) -> bool {
    let p = pattern_low.trim();
    if p.is_empty() {
        return false;
    }
    if let Some(ext) = p.strip_prefix('*') {
        name_low.ends_with(ext)
    } else if let Some(prefix) = p.strip_suffix('*') {
        name_low.starts_with(prefix)
    } else {
        name_low.contains(p)
    }
}

fn line_matches_search(line: &str, query: &str, case_sensitive: bool, whole_word: bool) -> bool {
    if query.is_empty() {
        return false;
    }
    let hay = if case_sensitive {
        line.to_string()
    } else {
        line.to_lowercase()
    };
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    if !whole_word {
        return hay.contains(&needle);
    }
    let mut start = 0;
    while let Some(pos) = hay[start..].find(&needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        let left_ok = hay[..abs]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric() && c != '_')
            .unwrap_or(true);
        let right_ok = hay[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric() && c != '_')
            .unwrap_or(true);
        if left_ok && right_ok {
            return true;
        }
        start = abs + needle.len().max(1);
    }
    false
}

fn collect_search_matches(
    root: &Path,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    includes: &[String],
    excludes: &[String],
    out: &mut Vec<SearchMatch>,
) {
    if out.len() >= 250 {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= 250 {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let name_low = name.to_lowercase();
        if path.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | ".venv" | "venv" | "__pycache__" | "node_modules" | "target"
            ) {
                continue;
            }
            if excludes.iter().any(|e| match_glob_simple(&name_low, e)) {
                continue;
            }
            collect_search_matches(
                &path,
                query,
                case_sensitive,
                whole_word,
                includes,
                excludes,
                out,
            );
        } else {
            if !includes.is_empty() && !includes.iter().any(|inc| match_glob_simple(&name_low, inc))
            {
                continue;
            }
            if excludes.iter().any(|e| match_glob_simple(&name_low, e)) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path) {
                for (idx, line) in content.lines().enumerate() {
                    if line_matches_search(line, query, case_sensitive, whole_word) {
                        let snippet = line.trim();
                        let snippet = if snippet.len() > 80 {
                            format!("{}...", &snippet[..snippet.floor_char_boundary(80)])
                        } else {
                            snippet.to_string()
                        };
                        out.push(SearchMatch {
                            path: path.clone(),
                            line: idx + 1,
                            snippet,
                        });
                        if out.len() >= 250 {
                            break;
                        }
                    }
                }
            }
        }
    }
}

fn find_matching_bracket(text: &str, cursor_char: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let check_pos = [cursor_char, cursor_char.saturating_sub(1)];
    for pos in check_pos {
        let Some(&ch) = chars.get(pos) else {
            continue;
        };
        let (target, dir): (char, i32) = match ch {
            '(' => (')', 1),
            '[' => (']', 1),
            '{' => ('}', 1),
            ')' => ('(', -1),
            ']' => ('[', -1),
            '}' => ('{', -1),
            _ => continue,
        };
        let mut depth = 0i32;
        let mut i = pos as i32;
        while i >= 0 && (i as usize) < chars.len() {
            let c = chars[i as usize];
            if c == ch {
                depth += 1;
            } else if c == target {
                depth -= 1;
                if depth == 0 {
                    return Some((pos, i as usize));
                }
            }
            i += dir;
        }
    }
    None
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    copy_dir_all_inner(src, dst, 0)
}

fn copy_dir_all_inner(src: &Path, dst: &Path, depth: usize) -> std::io::Result<()> {
    if depth > 64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Directory nesting too deep (possible cycle)",
        ));
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            copy_dir_all_inner(&entry.path(), &dst.join(entry.file_name()), depth + 1)?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn blend_srgb(bg: Color32, fg: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (bg.r() as f32 + (fg.r() as f32 - bg.r() as f32) * t).round() as u8;
    let g = (bg.g() as f32 + (fg.g() as f32 - bg.g() as f32) * t).round() as u8;
    let b = (bg.b() as f32 + (fg.b() as f32 - bg.b() as f32) * t).round() as u8;
    Color32::from_rgb(r, g, b)
}

/// Fast prefix/suffix + hash-anchored line diff returning 1-indexed `(line, kind)` markers.
fn compute_line_diffs(base: &str, current: &str) -> Vec<(usize, LineDiffKind)> {
    let a: Vec<&str> = base.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let b: Vec<&str> = current
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    if a == b {
        return Vec::new();
    }
    let mut prefix = 0usize;
    let min_len = a.len().min(b.len());
    while prefix < min_len && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix + prefix < min_len && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix] {
        suffix += 1;
    }
    let a_mid = &a[prefix..a.len() - suffix];
    let b_mid = &b[prefix..b.len() - suffix];
    let mut out = Vec::new();
    if a_mid.is_empty() && !b_mid.is_empty() {
        for j in 0..b_mid.len() {
            out.push((prefix + j + 1, LineDiffKind::Added));
        }
        return out;
    }
    if b_mid.is_empty() && !a_mid.is_empty() {
        out.push(((prefix + 1).min(b.len().max(1)), LineDiffKind::Deleted));
        return out;
    }
    // Use exact LCS when middle slice is modest, otherwise fast positional fallback.
    if a_mid.len() * b_mid.len() <= 200_000 {
        let m = a_mid.len();
        let n = b_mid.len();
        let mut dp = vec![0u32; (m + 1) * (n + 1)];
        let w = n + 1;
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                dp[i * w + j] = if a_mid[i] == b_mid[j] {
                    dp[(i + 1) * w + (j + 1)] + 1
                } else {
                    dp[(i + 1) * w + j].max(dp[i * w + (j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        let mut pending_del = 0usize;
        while i < m || j < n {
            if i < m && j < n && a_mid[i] == b_mid[j] {
                pending_del = 0;
                i += 1;
                j += 1;
            } else if i < m && j < n && dp[(i + 1) * w + j] == dp[i * w + (j + 1)] {
                out.push((prefix + j + 1, LineDiffKind::Modified));
                pending_del = 0;
                i += 1;
                j += 1;
            } else if j < n && (i == m || dp[i * w + (j + 1)] >= dp[(i + 1) * w + j]) {
                let kind = if pending_del > 0 {
                    pending_del -= 1;
                    LineDiffKind::Modified
                } else {
                    LineDiffKind::Added
                };
                out.push((prefix + j + 1, kind));
                j += 1;
            } else {
                pending_del += 1;
                i += 1;
                if i == m && j == n {
                    out.push(((prefix + j + 1).min(b.len().max(1)), LineDiffKind::Deleted));
                }
            }
        }
        if pending_del > 0 {
            out.push((
                (prefix + j).max(1).min(b.len().max(1)),
                LineDiffKind::Deleted,
            ));
        }
    } else {
        let base_set: HashSet<&str> = a_mid.iter().copied().collect();
        for (j, line) in b_mid.iter().enumerate() {
            if !base_set.contains(line) {
                let kind = if j < a_mid.len() {
                    LineDiffKind::Modified
                } else {
                    LineDiffKind::Added
                };
                out.push((prefix + j + 1, kind));
            }
        }
    }
    out
}

pub(super) fn fuzzy_score(haystack: &str, needle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let h: Vec<char> = haystack.to_lowercase().chars().collect();
    let n: Vec<char> = needle.to_lowercase().chars().collect();
    let mut hi = 0usize;
    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;
    for &nc in &n {
        let mut found = None;
        while hi < h.len() {
            if h[hi] == nc {
                found = Some(hi);
                hi += 1;
                break;
            }
            hi += 1;
        }
        let pos = found?;
        score += 10;
        if let Some(p) = prev_match {
            if pos == p + 1 {
                score += 14;
            }
        }
        if pos == 0 || matches!(h[pos - 1], '/' | '\\' | '_' | '-' | '.' | ' ') {
            score += 12;
        }
        prev_match = Some(pos);
    }
    score -= (h.len() as i32) / 6;
    Some(score)
}

#[derive(Clone)]
enum RxTok {
    Lit(char),
    Any,
    Digit,
    Word,
    Space,
    Class(Vec<(char, char)>, bool),
}

fn parse_simple_regex(pattern: &str, case_sensitive: bool) -> (bool, bool, Vec<(RxTok, u8)>) {
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    let anchor_start = chars.first() == Some(&'^');
    if anchor_start {
        i = 1;
    }
    let anchor_end = chars.len() > i && chars.last() == Some(&'$') && {
        let mut bs = 0;
        let mut k = chars.len() - 1;
        while k > 0 && chars[k - 1] == '\\' {
            bs += 1;
            k -= 1;
        }
        bs % 2 == 0
    };
    let end = if anchor_end {
        chars.len() - 1
    } else {
        chars.len()
    };
    let mut out = Vec::new();
    let norm = |c: char| {
        if case_sensitive {
            c
        } else {
            c.to_ascii_lowercase()
        }
    };
    while i < end {
        let tok = match chars[i] {
            '\\' if i + 1 < end => {
                i += 1;
                match chars[i] {
                    'd' => RxTok::Digit,
                    'w' => RxTok::Word,
                    's' => RxTok::Space,
                    c => RxTok::Lit(norm(c)),
                }
            }
            '.' => RxTok::Any,
            '[' => {
                i += 1;
                let neg = i < end && chars[i] == '^';
                if neg {
                    i += 1;
                }
                let mut ranges = Vec::new();
                while i < end && chars[i] != ']' {
                    let c1 = norm(chars[i]);
                    if i + 2 < end && chars[i + 1] == '-' && chars[i + 2] != ']' {
                        let c2 = norm(chars[i + 2]);
                        ranges.push((c1, c2));
                        i += 3;
                    } else {
                        ranges.push((c1, c1));
                        i += 1;
                    }
                }
                RxTok::Class(ranges, neg)
            }
            c => RxTok::Lit(norm(c)),
        };
        i += 1;
        let q = if i < end {
            match chars[i] {
                '*' => {
                    i += 1;
                    b'*'
                }
                '+' => {
                    i += 1;
                    b'+'
                }
                '?' => {
                    i += 1;
                    b'?'
                }
                _ => 0,
            }
        } else {
            0
        };
        out.push((tok, q));
    }
    (anchor_start, anchor_end, out)
}

fn rx_tok_matches(tok: &RxTok, ch: char, case_sensitive: bool) -> bool {
    let c = if case_sensitive {
        ch
    } else {
        ch.to_ascii_lowercase()
    };
    match tok {
        RxTok::Lit(t) => c == *t,
        RxTok::Any => ch != '\n',
        RxTok::Digit => ch.is_ascii_digit(),
        RxTok::Word => ch.is_ascii_alphanumeric() || ch == '_',
        RxTok::Space => ch.is_ascii_whitespace(),
        RxTok::Class(ranges, neg) => {
            let hit = ranges.iter().any(|(a, b)| c >= *a && c <= *b);
            if *neg {
                !hit
            } else {
                hit
            }
        }
    }
}

fn rx_match_here(
    toks: &[(RxTok, u8)],
    chars: &[char],
    ci: usize,
    anchor_end: bool,
    case_sensitive: bool,
    steps: &mut usize,
) -> Option<usize> {
    if *steps == 0 {
        return None;
    }
    *steps -= 1;
    if toks.is_empty() {
        return if !anchor_end || ci == chars.len() || chars[ci] == '\n' {
            Some(ci)
        } else {
            None
        };
    }
    let (ref tok, q) = toks[0];
    let rest = &toks[1..];
    match q {
        b'*' | b'+' => {
            let min = if q == b'+' { 1 } else { 0 };
            let mut k = 0;
            while ci + k < chars.len() && rx_tok_matches(tok, chars[ci + k], case_sensitive) {
                k += 1;
            }
            for step in (min..=k).rev() {
                if *steps == 0 {
                    return None;
                }
                if let Some(end) =
                    rx_match_here(rest, chars, ci + step, anchor_end, case_sensitive, steps)
                {
                    return Some(end);
                }
            }
            None
        }
        b'?' => {
            if ci < chars.len() && rx_tok_matches(tok, chars[ci], case_sensitive) {
                if let Some(end) =
                    rx_match_here(rest, chars, ci + 1, anchor_end, case_sensitive, steps)
                {
                    return Some(end);
                }
            }
            rx_match_here(rest, chars, ci, anchor_end, case_sensitive, steps)
        }
        _ => {
            if ci < chars.len() && rx_tok_matches(tok, chars[ci], case_sensitive) {
                rx_match_here(rest, chars, ci + 1, anchor_end, case_sensitive, steps)
            } else {
                None
            }
        }
    }
}

/// Returns up to 500 `(char_start, char_end, line_1idx)` matches in `text`.
fn find_matches_in_text(
    text: &str,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    use_regex: bool,
) -> Vec<(usize, usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut line = 1usize;

    if use_regex {
        let (anchor_start, anchor_end, toks) = parse_simple_regex(query, case_sensitive);
        if toks.is_empty() {
            return Vec::new();
        }
        let mut budget: usize = 200_000;
        let mut i = 0;
        while i < chars.len() && budget > 0 {
            let at_line_start = i == 0 || chars[i - 1] == '\n';
            if !anchor_start || at_line_start {
                if let Some(end) =
                    rx_match_here(&toks, &chars, i, anchor_end, case_sensitive, &mut budget)
                {
                    if end > i {
                        let word_ok = !whole_word
                            || ((i == 0 || !is_word(chars[i - 1]))
                                && (end == chars.len() || !is_word(chars[end])));
                        if word_ok {
                            out.push((i, end, line));
                            if out.len() >= 500 {
                                break;
                            }
                            for &c in &chars[i..end] {
                                if c == '\n' {
                                    line += 1;
                                }
                            }
                            i = end;
                            continue;
                        }
                    }
                }
            }
            if chars[i] == '\n' {
                line += 1;
            }
            i += 1;
        }
        return out;
    }

    let needle: Vec<char> = if case_sensitive {
        query.chars().collect()
    } else {
        query.to_lowercase().chars().collect()
    };
    let nlen = needle.len();
    if nlen == 0 || nlen > chars.len() {
        return Vec::new();
    }
    let mut i = 0;
    while i + nlen <= chars.len() {
        let hit = chars[i..i + nlen].iter().zip(&needle).all(|(&a, &b)| {
            if case_sensitive {
                a == b
            } else {
                a.to_lowercase().next().unwrap_or(a) == b
            }
        });
        if hit {
            let end = i + nlen;
            let word_ok = !whole_word
                || ((i == 0 || !is_word(chars[i - 1]))
                    && (end == chars.len() || !is_word(chars[end])));
            if word_ok {
                out.push((i, end, line));
                if out.len() >= 500 {
                    break;
                }
                for &c in &chars[i..end] {
                    if c == '\n' {
                        line += 1;
                    }
                }
                i = end;
                continue;
            }
        }
        if chars[i] == '\n' {
            line += 1;
        }
        i += 1;
    }
    out
}

fn backup_path_for(path: &Path) -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    let dir = PathBuf::from(appdata).join("Editor").join("backups");
    let _ = fs::create_dir_all(&dir);
    let mut hash: u64 = 14695981039346656037;
    for b in path.to_string_lossy().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    Some(dir.join(format!("{hash:016x}.bak")))
}

fn spawn_project_files_scan(
    ctx: &egui::Context,
    root: PathBuf,
    show_hidden: bool,
) -> Receiver<(PathBuf, Vec<PathBuf>, bool)> {
    let (tx, rx) = mpsc::channel();
    let ctx_bg = ctx.clone();
    std::thread::spawn(move || {
        let mut batch = Vec::with_capacity(256);
        let mut total = 0usize;
        let max_files = 10_000usize;
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            if total >= max_files {
                break;
            }
            let Ok(rd) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let ft = match entry.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let name_os = entry.file_name();
                let name = name_os.to_string_lossy();
                if !show_hidden && name.starts_with('.') {
                    continue;
                }
                if ft.is_dir() {
                    if matches!(
                        name.as_ref(),
                        ".git"
                            | "target"
                            | "node_modules"
                            | "__pycache__"
                            | ".venv"
                            | "venv"
                            | "dist"
                            | ".next"
                            | "build"
                    ) {
                        continue;
                    }
                    stack.push(entry.path());
                } else if ft.is_file() {
                    batch.push(entry.path());
                    total += 1;
                    if batch.len() >= 250 {
                        let send_batch = std::mem::take(&mut batch);
                        if tx.send((root.clone(), send_batch, false)).is_err() {
                            return;
                        }
                        ctx_bg.request_repaint();
                    }
                    if total >= max_files {
                        break;
                    }
                }
            }
        }
        let _ = tx.send((root, batch, true));
        ctx_bg.request_repaint();
    });
    rx
}

fn draw_single_border_line(painter: &egui::Painter, p1: Pos2, p2: Pos2, color: Color32) {
    painter.line_segment([p1, p2], Stroke::new(1.0_f32, color));
}

#[cfg(windows)]
fn apply_win11_rounded_corners() -> bool {
    use std::ffi::c_void;
    type Hwnd = *mut c_void;
    type Hmodule = *mut c_void;
    type DwmSetAttrFn = unsafe extern "system" fn(Hwnd, u32, *const c_void, u32) -> i32;

    extern "system" {
        fn GetActiveWindow() -> Hwnd;
        fn LoadLibraryA(name: *const u8) -> Hmodule;
        fn GetProcAddress(module: Hmodule, name: *const u8) -> *const c_void;
    }

    unsafe {
        let hwnd = GetActiveWindow();
        if hwnd.is_null() {
            return false;
        }
        let lib = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
        if lib.is_null() {
            return true;
        }
        let proc = GetProcAddress(lib, b"DwmSetWindowAttribute\0".as_ptr());
        if proc.is_null() {
            return true;
        }
        let dwm_set: DwmSetAttrFn = std::mem::transmute(proc);
        // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2
        let round_pref: u32 = 2;
        dwm_set(
            hwnd,
            33,
            (&round_pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        // DWMWA_BORDER_COLOR = 34 (COLORREF BGR for #3A3A32 subtle outer border)
        let border_bgr: u32 = 0x0032_3A3A;
        dwm_set(
            hwnd,
            34,
            (&border_bgr as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        true
    }
}

#[cfg(not(windows))]
fn apply_win11_rounded_corners() -> bool {
    true
}

impl EditorApp {
    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = Some((msg.into(), Instant::now()));
    }

    /// Close every side panel (sidebar, right dock/terminal panel, bottom problems panel).
    fn close_sidepanels(&mut self) {
        self.sidebar_open = false;
        self.terminal.open = false;
        self.problems_panel_open = false;
        self.coder_pty.active = false;
    }

    fn ensure_dir_loaded(&mut self, dir: &Path) {
        if !self.dir_cache.contains_key(dir) {
            self.dir_cache
                .insert(dir.to_path_buf(), read_dir_sorted(dir));
        }
    }

    fn invalidate_dir(&mut self, dir: &Path) {
        self.dir_cache
            .insert(dir.to_path_buf(), read_dir_sorted(dir));
        self.terminal.invalidate_cache();
    }

    fn refresh_explorer(&mut self) {
        let dirs: Vec<PathBuf> = self.expanded_dirs.iter().cloned().collect();
        self.dir_cache.clear();
        for d in dirs {
            if d.is_dir() {
                self.dir_cache.insert(d.clone(), read_dir_sorted(&d));
            }
        }
    }

    fn refresh_git(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root_folder.clone() else {
            self.git.has_repo = false;
            self.git.branch = None;
            self.git.entries.clear();
            self.git.commits.clear();
            return;
        };
        if self.git.busy {
            return;
        }
        self.git.busy = true;
        let (tx, rx) = mpsc::channel();
        self.git.rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let has_repo = silent_command("git")
                .args(["rev-parse", "--is-inside-work-tree"])
                .current_dir(&root)
                .output()
                .ok()
                .map(|o| o.status.success())
                .unwrap_or(false);

            let mut branch = None;
            let mut entries = Vec::new();
            let mut commits = Vec::new();

            if has_repo {
                branch = silent_command("git")
                    .args(["rev-parse", "--abbrev-ref", "HEAD"])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .filter(|s| !s.is_empty());

                if let Ok(out) = silent_command("git")
                    .args(["status", "--short", "-uall"])
                    .current_dir(&root)
                    .output()
                {
                    if out.status.success() {
                        for line in String::from_utf8_lossy(&out.stdout).lines() {
                            if line.len() >= 4 && line.is_char_boundary(2) && line.is_char_boundary(3) {
                                let raw_code = line[..2].trim();
                                let code = if raw_code == "??" {
                                    "U".to_string()
                                } else {
                                    raw_code.to_string()
                                };
                                entries.push(GitStatusEntry {
                                    code,
                                    file: line[3..].trim().trim_matches('"').to_string(),
                                });
                            }
                        }
                    }
                }

                if let Ok(out) = silent_command("git")
                    .args([
                        "log",
                        "-n",
                        "20",
                        "--pretty=format:%h%x1f%an%x1f%ar%x1f%ad%x1f%D%x1f%s",
                        "--date=format:%B %d, %Y at %I:%M %p",
                    ])
                    .current_dir(&root)
                    .output()
                {
                    if out.status.success() {
                        for line in String::from_utf8_lossy(&out.stdout).lines() {
                            let parts: Vec<&str> = line.split('\x1f').collect();
                            if parts.len() >= 6 {
                                let hash = parts[0].trim().to_string();
                                let author = parts[1].trim().to_string();
                                let rel_time = parts[2].trim().to_string();
                                let full_date = parts[3].trim().to_string();
                                let raw_refs = parts[4].trim();
                                let refs: Vec<String> = raw_refs
                                    .split(',')
                                    .map(|r| r.trim())
                                    .filter(|r| !r.is_empty() && *r != "HEAD")
                                    .map(|r| {
                                        r.strip_prefix("HEAD -> ")
                                            .or_else(|| r.strip_prefix("tag: "))
                                            .unwrap_or(r)
                                            .to_string()
                                    })
                                    .collect();
                                let message = parts[5..].join(" ").trim().to_string();

                                let mut files = Vec::new();
                                if let Ok(fout) = silent_command("git")
                                    .args([
                                        "show",
                                        "--root",
                                        "--name-status",
                                        "--pretty=format:",
                                        &hash,
                                    ])
                                    .current_dir(&root)
                                    .output()
                                {
                                    if fout.status.success() {
                                        for fline in String::from_utf8_lossy(&fout.stdout).lines() {
                                            let fl = fline.trim();
                                            if fl.is_empty() {
                                                continue;
                                            }
                                            let cols: Vec<&str> = fl.split('\t').collect();
                                            if cols.len() >= 2 {
                                                let st = cols[0]
                                                    .chars()
                                                    .next()
                                                    .map(|c| c.to_string())
                                                    .unwrap_or_else(|| "M".to_string());
                                                let fpath = if cols.len() >= 3 && st == "R" {
                                                    cols[2]
                                                } else {
                                                    cols[1]
                                                };
                                                files.push((
                                                    st,
                                                    fpath.trim_matches('"').to_string(),
                                                ));
                                            }
                                        }
                                    }
                                }

                                let stat = silent_command("git")
                                    .args([
                                        "show",
                                        "--root",
                                        "--shortstat",
                                        "--pretty=format:",
                                        &hash,
                                    ])
                                    .current_dir(&root)
                                    .output()
                                    .ok()
                                    .filter(|o| o.status.success())
                                    .map(|o| {
                                        String::from_utf8_lossy(&o.stdout)
                                            .lines()
                                            .map(|l| l.trim())
                                            .find(|l| !l.is_empty())
                                            .unwrap_or("")
                                            .to_string()
                                    })
                                    .unwrap_or_default();

                                commits.push(GitCommit {
                                    hash,
                                    author,
                                    rel_time,
                                    full_date,
                                    refs,
                                    message,
                                    files,
                                    stat,
                                });
                            }
                        }
                    }
                }
            }

            let _ = tx.send(GitRefreshResult {
                has_repo,
                branch,
                entries,
                commits,
            });
            ctx.request_repaint();
        });
    }

    fn open_working_diff(&mut self, ctx: &egui::Context, rel_file: String, status: String) {
        let Some(root) = self.root_folder.clone() else {
            return;
        };
        let full_path = root.join(&rel_file);
        let open_buf = self
            .open_tabs
            .iter()
            .find(|t| t.path == full_path)
            .map(|t| t.content.clone());
        let (tx, rx) = mpsc::channel();
        self.diff_rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let git_rel = rel_file.replace('\\', "/");
            let old_content = if matches!(status.as_str(), "U" | "??" | "A") {
                String::new()
            } else {
                silent_command("git")
                    .args(["show", &format!("HEAD:{git_rel}")])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .unwrap_or_default()
            };
            let new_content = if status == "D" {
                String::new()
            } else {
                open_buf
                    .or_else(|| fs::read_to_string(&full_path).ok())
                    .unwrap_or_default()
            };
            let fname = full_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| rel_file.clone());
            let dv = DiffView::compute(
                full_path,
                format!("{fname} (Working Tree)"),
                status,
                &old_content,
                &new_content,
            );
            let _ = tx.send(dv);
            ctx.request_repaint();
        });
    }

    fn open_commit_file_diff(
        &mut self,
        ctx: &egui::Context,
        hash: String,
        rel_file: String,
        status: String,
    ) {
        let Some(root) = self.root_folder.clone() else {
            return;
        };
        let full_path = root.join(&rel_file);
        let (tx, rx) = mpsc::channel();
        self.diff_rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let git_rel = rel_file.replace('\\', "/");
            let old_content = if status == "A" {
                String::new()
            } else {
                silent_command("git")
                    .args(["show", &format!("{hash}^:{git_rel}")])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .unwrap_or_default()
            };
            let new_content = if status == "D" {
                String::new()
            } else {
                silent_command("git")
                    .args(["show", &format!("{hash}:{git_rel}")])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .unwrap_or_default()
            };
            let fname = full_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| rel_file.clone());
            let dv = DiffView::compute(
                full_path,
                format!("{fname} ({hash})"),
                status,
                &old_content,
                &new_content,
            );
            let _ = tx.send(dv);
            ctx.request_repaint();
        });
    }

    fn generate_commit_msg(&mut self, ctx: &egui::Context) {
        if self.git.ai_generating {
            return;
        }
        let Some(model) = self.settings.ai_config.active_model().cloned() else {
            self.show_toast("Add an AI model in Settings -> AI Providers");
            self.settings_open = true;
            self.diff_view = None;
            self.settings.category = SettingsCategory::AIProviders;
            return;
        };
        let Some(root) = self.root_folder.clone() else {
            self.show_toast("Open a Git folder first");
            return;
        };

        self.git.ai_generating = true;
        let (tx, rx) = mpsc::channel();
        self.git.ai_gen_rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let res = ai::collect_git_diff_summary(&root)
                .and_then(|summary| ai::generate_commit_message(&model, &summary));
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    fn run_git_action(&mut self, ctx: &egui::Context, args: Vec<Vec<String>>, ok_msg: String) {
        let Some(root) = self.root_folder.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.git.action_rx = Some(rx);
        self.git.busy = true;
        let ctx = ctx.clone();

        thread::spawn(move || {
            let mut last_err = String::new();
            let mut all_ok = true;
            for cmd_args in args {
                match silent_command("git")
                    .args(&cmd_args)
                    .current_dir(&root)
                    .output()
                {
                    Ok(o) if o.status.success() => {}
                    Ok(o) => {
                        all_ok = false;
                        last_err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                        if last_err.is_empty() {
                            last_err = String::from_utf8_lossy(&o.stdout).trim().to_string();
                        }
                        break;
                    }
                    Err(e) => {
                        all_ok = false;
                        last_err = format!("Git error: {e}");
                        break;
                    }
                }
            }
            let msg = if all_ok { ok_msg } else { last_err };
            let _ = tx.send((msg, all_ok));
            ctx.request_repaint();
        });
    }

    fn start_search(&mut self, ctx: &egui::Context) {
        let Some(root) = self.root_folder.clone() else {
            self.search_results.clear();
            return;
        };
        let query = self.search_query.clone();
        if query.is_empty() {
            self.search_results.clear();
            return;
        }
        let case_sensitive = self.search_case_sensitive;
        let whole_word = self.search_whole_word;
        let includes: Vec<String> = self
            .search_include
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let excludes: Vec<String> = self
            .search_exclude
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        self.search_busy = true;
        self.search_collapsed_files.clear();
        let (tx, rx) = mpsc::channel();
        self.search_rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let mut results = Vec::new();
            collect_search_matches(
                &root,
                &query,
                case_sensitive,
                whole_word,
                &includes,
                &excludes,
                &mut results,
            );
            let _ = tx.send(results);
            ctx.request_repaint();
        });
    }

    fn replace_all_in_files(&mut self, ctx: &egui::Context) {
        if self.search_query.is_empty() || self.search_results.is_empty() {
            return;
        }
        let unique_paths: Vec<PathBuf> = {
            let mut seen = HashSet::new();
            let mut v = Vec::new();
            for m in &self.search_results {
                if seen.insert(m.path.clone()) {
                    v.push(m.path.clone());
                }
            }
            v
        };
        let mut count = 0usize;
        for p in unique_paths {
            if let Ok(content) = fs::read_to_string(&p) {
                let updated = content.replace(&self.search_query, &self.search_replace);
                if updated != content && fs::write(&p, &updated).is_ok() {
                    count += 1;
                    if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == p) {
                        tab.content = updated;
                        tab.dirty = false;
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                        tab.diag_pending = true;
                    }
                }
            }
        }
        self.show_toast(format!("Replaced in {count} file(s)"));
        self.start_search(ctx);
    }

    fn request_git_base(&mut self, ctx: &egui::Context, path: PathBuf) {
        let Some(root) = self.root_folder.clone() else {
            return;
        };
        let Ok(rel) = path.strip_prefix(&root) else {
            return;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let (tx, rx) = mpsc::channel();
        self.git_base_rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let base = silent_command("git")
                .args(["show", &format!("HEAD:{rel_str}")])
                .current_dir(&root)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.replace("\r\n", "\n"));
            let _ = tx.send((path, base));
            ctx.request_repaint();
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        self.python_mgr
            .ensure_initial_scan(ctx, self.root_folder.as_deref());
        self.python_mgr.poll(ctx);
        self.terminal.poll();
        self.diagnostics.poll();
        self.settings.local_ai.poll();
        if matches!(
            self.settings.local_ai.status,
            ServerStatus::Starting | ServerStatus::Installing
        ) || self.settings.local_ai.scanning
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }

        // Debounced Python AST syntax check (400ms after edit)
        if self.settings.diagnostics_enabled {
            let py_exe = self
                .python_mgr
                .active_env
                .as_ref()
                .map(|e| self.python_mgr.python_exe_for(e))
                .unwrap_or_else(|| "python".to_string());
            for tab in &mut self.open_tabs {
                if tab.diag_pending {
                    let ready = tab
                        .last_edit
                        .map(|t| t.elapsed().as_millis() >= 300)
                        .unwrap_or(true);
                    if ready {
                        tab.diag_pending = false;
                        let is_py = tab
                            .path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.eq_ignore_ascii_case("py"))
                            .unwrap_or(false);
                        if is_py {
                            self.diagnostics.check_python(
                                ctx,
                                tab.path.clone(),
                                tab.content.clone(),
                                py_exe.clone(),
                            );
                        }
                    }
                }
            }
        } else {
            self.diagnostics.items.clear();
        }

        if let Some(rx) = &self.search_rx {
            match rx.try_recv() {
                Ok(results) => {
                    self.search_results = results;
                    self.search_busy = false;
                    self.search_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.search_busy = false;
                    self.search_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.git.rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.git.has_repo = res.has_repo;
                    self.git.branch = res.branch;
                    self.git.entries = res.entries;
                    self.git.commits = res.commits;
                    self.git.busy = false;
                    self.git.rx = None;
                    // Re-query HEAD baseline for open tabs after git refresh (e.g. commit/pull/reset)
                    ctx.data_mut(|d| d.remove::<HashSet<PathBuf>>(Id::new("git_base_queried_paths")));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.git.busy = false;
                    self.git.rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.diff_rx {
            match rx.try_recv() {
                Ok(dv) => {
                    self.settings_open = false;
                    self.diff_view = Some(dv);
                    self.diff_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.diff_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let mut git_refresh_after = false;
        if let Some(rx) = &self.git.action_rx {
            match rx.try_recv() {
                Ok((msg, _ok)) => {
                    self.git.busy = false;
                    self.git.action_rx = None;
                    self.show_toast(msg);
                    git_refresh_after = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.git.busy = false;
                    self.git.action_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if git_refresh_after {
            self.refresh_git(ctx);
        }
        if let Some(rx) = &self.git.ai_gen_rx {
            match rx.try_recv() {
                Ok(res) => {
                    match res {
                        Ok(msg) => {
                            self.git.commit_msg = msg;
                            // Force immediate cursor/scroll reset and repaint so the generated
                            // message appears in the commit box on the very same frame.
                            let commit_box_id = Id::new("git_commit_msg_box");
                            let mut st =
                                egui::TextEdit::load_state(ctx, commit_box_id).unwrap_or_default();
                            let end_c = self.git.commit_msg.chars().count();
                            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(end_c),
                            )));
                            st.store(ctx, commit_box_id);
                            ctx.request_repaint();
                        }
                        Err(err) => {
                            self.show_toast(err);
                            ctx.request_repaint();
                        }
                    }
                    self.git.ai_generating = false;
                    self.git.ai_gen_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.git.ai_generating = false;
                    self.git.ai_gen_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((_, t)) = &self.toast_msg {
            if t.elapsed().as_secs_f32() > 2.4 {
                self.toast_msg = None;
            }
        }

        if let Some(rx) = &self.project_files_rx {
            let mut finished = false;
            let mut got_any = false;
            loop {
                match rx.try_recv() {
                    Ok((scan_root, mut batch, is_done)) => {
                        if self.root_folder.as_ref() == Some(&scan_root) {
                            if !batch.is_empty() {
                                self.project_files_cache.append(&mut batch);
                                got_any = true;
                            }
                            self.project_files_root = Some(scan_root);
                        }
                        if is_done {
                            finished = true;
                            break;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
            if finished {
                self.project_files_rx = None;
                self.project_files_scanning = false;
                self.project_files_cache.sort();
            } else if got_any {
                ctx.request_repaint();
            }
        }
        if let Some(rx) = &self.git_base_rx {
            match rx.try_recv() {
                Ok((p, base)) => {
                    if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == p) {
                        tab.git_base = base;
                        tab.recompute_git_diffs();
                    }
                    self.git_base_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.git_base_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }

        // Auto-fetch Git HEAD baseline once per open tab for gutter diff indicators
        if self.git_base_rx.is_none() && self.root_folder.is_some() {
            let queried_id = Id::new("git_base_queried_paths");
            let mut queried: HashSet<PathBuf> = ctx
                .data(|d| d.get_temp::<HashSet<PathBuf>>(queried_id))
                .unwrap_or_default();
            let next_path = self
                .open_tabs
                .iter()
                .map(|t| &t.path)
                .find(|p| !queried.contains(*p))
                .cloned();
            if let Some(p) = next_path {
                queried.insert(p.clone());
                ctx.data_mut(|d| d.insert_temp(queried_id, queried));
                self.request_git_base(ctx, p);
            }
        }

        // Auto-save dirty tabs on window focus loss + periodic session-safe backups
        let win_focused = ctx.input(|i| i.focused);
        if self.prev_window_focused && !win_focused && self.settings.auto_save_on_focus_loss {
            self.save_all_tabs();
        }
        self.prev_window_focused = win_focused;

        // Debounced auto-save using configurable delay from Settings page
        self.auto_save = self.settings.auto_save;
        for tab in &mut self.open_tabs {
            if tab.dirty {
                if self.settings.auto_save {
                    if let Some(last) = tab.last_edit {
                        if last.elapsed().as_millis() as u64 >= self.settings.auto_save_delay_ms
                            && !self.review_mgr.has_active_review(&tab.path)
                            && fs::write(&tab.path, &tab.content).is_ok()
                        {
                            tab.dirty = false;
                            tab.last_edit = None;
                            tab.disk_conflict = false;
                            tab.disk_mtime =
                                fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                            if let Some(bp) = backup_path_for(&tab.path) {
                                let _ = fs::remove_file(bp);
                            }
                            tab.recompute_git_diffs();
                        }
                    }
                }
                // Write a dirty backup every 2 seconds in case auto-save is off
                if tab.dirty
                    && tab
                        .last_backup
                        .map(|t| t.elapsed().as_secs() >= 2)
                        .unwrap_or(true)
                {
                    if let Some(bp) = backup_path_for(&tab.path) {
                        let _ = fs::write(bp, &tab.content);
                        tab.last_backup = Some(Instant::now());
                    }
                }
            }
        }

        // Auto-refresh the visible sidebar (Explorer or Source Control) while focused
        // so external changes show up without spawning dozens of git processes while idle.
        if self.root_folder.is_some()
            && win_focused
            && self.sidebar_open
            && matches!(
                self.active_tab,
                ActivityTab::Explorer | ActivityTab::SourceControl
            )
        {
            let sr_id = Id::new("last_sidebar_auto_refresh");
            let interval_ms = if self.active_tab == ActivityTab::SourceControl {
                2500
            } else {
                1500
            };
            let due = ctx
                .data(|d| d.get_temp::<Instant>(sr_id))
                .map(|t| t.elapsed().as_millis() >= interval_ms)
                .unwrap_or(true);
            if due {
                ctx.data_mut(|d| d.insert_temp(sr_id, Instant::now()));
                if self.active_tab == ActivityTab::Explorer {
                    self.refresh_explorer();
                } else {
                    self.refresh_git(ctx);
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(interval_ms as u64));
        }

        // External file change detection (live reload when modified by CLI / git)
        if self.last_disk_check.elapsed().as_millis() >= 300 {
            self.last_disk_check = Instant::now();
            let mut reloaded_name: Option<String> = None;
            for tab in &mut self.open_tabs {
                let Ok(meta) = fs::metadata(&tab.path) else {
                    continue;
                };
                let Ok(mtime) = meta.modified() else {
                    continue;
                };
                if tab.disk_mtime.is_some_and(|prev| prev != mtime) {
                    if !tab.dirty {
                        if let Ok(disk_txt) = fs::read_to_string(&tab.path) {
                            let norm = disk_txt.replace("\r\n", "\n");
                            if norm != tab.content {
                                tab.content = norm;
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                                tab.diag_pending = true;
                                tab.recompute_git_diffs();
                                reloaded_name = tab
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string());
                            }
                        }
                        tab.disk_mtime = Some(mtime);
                        tab.disk_conflict = false;
                    } else {
                        tab.disk_conflict = true;
                    }
                } else if tab.disk_mtime.is_none() {
                    tab.disk_mtime = Some(mtime);
                }
            }
            if let Some(name) = reloaded_name {
                self.show_toast(format!("Reloaded {name} (modified on disk)"));
            }
        }
    }

    fn format_active_tab(&mut self) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let Some(tab) = self.open_tabs.get_mut(idx) else {
            return;
        };
        let is_py = tab
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("py"));
        if !is_py {
            return;
        }
        let mut formatted: Option<String> = None;
        for (bin, args) in [
            ("ruff", vec!["format", "--stdin-filename", "file.py", "-"]),
            ("black", vec!["-q", "-"]),
        ] {
            if let Ok(mut child) = super::python::silent_command(bin)
                .args(&args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let bytes = tab.content.as_bytes().to_vec();
                    std::thread::spawn(move || {
                        use std::io::Write;
                        let _ = stdin.write_all(&bytes);
                    });
                }
                if let Ok(out) = child.wait_with_output() {
                    if out.status.success() {
                        if let Ok(s) = String::from_utf8(out.stdout) {
                            formatted = Some(s.replace("\r\n", "\n"));
                            break;
                        }
                    }
                }
            }
        }
        let next = formatted.unwrap_or_else(|| {
            let mut lines: Vec<String> = tab
                .content
                .lines()
                .map(|l| l.trim_end().to_string())
                .collect();
            while lines.last().is_some_and(|l| l.is_empty()) {
                lines.pop();
            }
            if lines.is_empty() {
                String::new()
            } else {
                format!("{}\n", lines.join("\n"))
            }
        });
        if next != tab.content {
            tab.content = next;
            tab.cached_line_count = tab.content.split('\n').count().max(1);
            tab.dirty = true;
        }
    }

    fn save_active_tab(&mut self) -> bool {
        if self.settings.format_on_save {
            let skip_fmt = self
                .active_tab_idx
                .and_then(|i| self.open_tabs.get(i))
                .is_some_and(|t| self.review_mgr.has_active_review(&t.path));
            if !skip_fmt {
                self.format_active_tab();
            }
        }
        if let Some(idx) = self.active_tab_idx {
            if let Some(tab) = self.open_tabs.get_mut(idx) {
                let to_write = if let Some(r) = self.review_mgr.get(&tab.path) {
                    r.materialized_disk_content()
                } else {
                    let mut txt = tab.content.clone();
                    if self.settings.trim_trailing_whitespace {
                        let had_nl = txt.ends_with('\n');
                        let trimmed: Vec<&str> = txt
                            .split('\n')
                            .map(|l| l.trim_end_matches(|c: char| c == ' ' || c == '\t'))
                            .collect();
                        txt = trimmed.join("\n");
                        if had_nl && !txt.ends_with('\n') {
                            txt.push('\n');
                        }
                    }
                    if self.settings.insert_final_newline && !txt.is_empty() && !txt.ends_with('\n') {
                        txt.push('\n');
                    }
                    if txt != tab.content {
                        tab.content = txt.clone();
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                    }
                    txt
                };
                if fs::write(&tab.path, &to_write).is_ok() {
                    tab.dirty = false;
                    tab.last_edit = None;
                    tab.disk_conflict = false;
                    tab.disk_mtime = fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                    if let Some(bp) = backup_path_for(&tab.path) {
                        let _ = fs::remove_file(bp);
                    }
                    tab.recompute_git_diffs();
                    return true;
                }
                return false;
            }
        }
        false
    }

    fn save_all_tabs(&mut self) {
        for tab in &mut self.open_tabs {
            let to_write = if let Some(r) = self.review_mgr.get(&tab.path) {
                r.materialized_disk_content()
            } else {
                tab.content.clone()
            };
            if tab.dirty && fs::write(&tab.path, &to_write).is_ok() {
                tab.dirty = false;
                tab.last_edit = None;
                tab.disk_conflict = false;
                tab.disk_mtime = fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                if let Some(bp) = backup_path_for(&tab.path) {
                    let _ = fs::remove_file(bp);
                }
                tab.recompute_git_diffs();
            }
        }
    }

    fn open_folder_dialog(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.expanded_dirs.clear();
            self.dir_cache.clear();
            self.project_files_cache.clear();
            self.project_files_root = Some(folder.clone());
            self.project_files_scanning = true;
            self.project_files_rx = Some(spawn_project_files_scan(
                ctx,
                folder.clone(),
                self.settings.show_hidden_files,
            ));
            self.expanded_dirs.insert(folder.clone());
            self.invalidate_dir(&folder);
            self.selected_path = Some(folder.clone());
            self.root_folder = Some(folder.clone());
            self.terminal.set_cwd(&folder);
            self.python_mgr.refresh(ctx, Some(&folder));
            self.refresh_git(ctx);
            self.sidebar_open = true;
            self.active_tab = ActivityTab::Explorer;
        }
    }

    fn open_file_dialog(&mut self) {
        if let Some(file) = rfd::FileDialog::new().pick_file() {
            self.load_file(&file);
        }
    }

    fn load_file(&mut self, path: &Path) {
        self.diff_view = None;
        self.settings_open = false;
        if let Some(idx) = self.open_tabs.iter().position(|t| t.path == path) {
            self.active_tab_idx = Some(idx);
            self.agent_settings_active = false;
            self.ai_inline_open = false;
            self.ai_inline_rx = None;
            self.ai_inline_loading = false;
            return;
        }
        if let Ok(content) = fs::read_to_string(path) {
            let norm = content.replace("\r\n", "\n");
            let mut tab = OpenTab::new(path.to_path_buf(), norm);
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("py"))
                .unwrap_or(false)
            {
                tab.diag_pending = true;
            }
            self.open_tabs.push(tab);
            self.active_tab_idx = Some(self.open_tabs.len() - 1);
            self.agent_settings_active = false;
            self.ai_inline_open = false;
            self.ai_inline_rx = None;
            self.ai_inline_loading = false;
        } else {
            self.show_toast("Cannot open binary or unreadable file");
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.open_tabs.len() {
            return;
        }
        if self.auto_save && self.open_tabs[idx].dirty && !self.review_mgr.has_active_review(&self.open_tabs[idx].path) {
            let _ = fs::write(&self.open_tabs[idx].path, &self.open_tabs[idx].content);
        }
        let removed_path = self.open_tabs[idx].path.clone();
        if let Some(bp) = backup_path_for(&removed_path) {
            let _ = fs::remove_file(bp);
        }
        self.diagnostics.clear_path(&removed_path);
        self.open_tabs.remove(idx);
        if let Some(sp) = self.split_tab_idx {
            if sp == idx {
                self.split_tab_idx = None;
            } else if idx < sp {
                self.split_tab_idx = Some(sp - 1);
            }
        }
        if self.open_tabs.is_empty() {
            self.active_tab_idx = None;
            self.split_tab_idx = None;
            if self.agent_settings_open {
                self.agent_settings_active = true;
            }
        } else if let Some(active) = self.active_tab_idx {
            if active >= self.open_tabs.len() {
                self.active_tab_idx = Some(self.open_tabs.len() - 1);
                self.ai_inline_open = false;
            } else if idx < active {
                self.active_tab_idx = Some(active - 1);
            }
        }
    }

    fn resolve_python_exe(&self, _file_path: Option<&Path>) -> String {
        // Only use a virtual environment when it is explicitly activated in the Terminal.
        if let Some(env_dir) = &self.terminal.activated_env {
            let venv_py = env_dir.join("Scripts").join("python.exe");
            if venv_py.is_file() {
                return venv_py.to_string_lossy().to_string();
            }
            let conda_py = env_dir.join("python.exe");
            if conda_py.is_file() {
                return conda_py.to_string_lossy().to_string();
            }
        }
        "python".to_string()
    }

    fn dock_tab_label(&self, tab: DockTab) -> String {
        match tab {
            DockTab::Console => "Console".to_string(),
            DockTab::Terminal => "Terminal".to_string(),
            DockTab::Agent => "Agent".to_string(),
            DockTab::Problems => {
                let (e, w) = self.diagnostics.counts_for(None);
                let total = e + w;
                if total > 0 {
                    format!("Problems ({total})")
                } else {
                    "Problems".to_string()
                }
            }
        }
    }

    fn move_dock_tab(&mut self, tab: DockTab, to: DockSide) {
        match to {
            DockSide::Bottom => {
                if let Some(pos) = self.right_tabs.iter().position(|&t| t == tab) {
                    self.right_tabs.remove(pos);
                    if self.right_active_tab == tab {
                        if let Some(&first) = self.right_tabs.first() {
                            self.right_active_tab = first;
                        }
                    }
                    if self.right_tabs.is_empty() {
                        self.terminal.open = false;
                    }
                }
                if !self.bottom_tabs.contains(&tab) {
                    self.bottom_tabs.push(tab);
                }
                self.bottom_active_tab = tab;
                self.problems_panel_open = true;
            }
            DockSide::Right => {
                if let Some(pos) = self.bottom_tabs.iter().position(|&t| t == tab) {
                    self.bottom_tabs.remove(pos);
                    if self.bottom_active_tab == tab {
                        if let Some(&first) = self.bottom_tabs.first() {
                            self.bottom_active_tab = first;
                        }
                    }
                    if self.bottom_tabs.is_empty() {
                        self.problems_panel_open = false;
                    }
                }
                if !self.right_tabs.contains(&tab) {
                    self.right_tabs.push(tab);
                }
                self.right_active_tab = tab;
                self.terminal.open = true;
            }
        }
        self.coder_pty.active = (self.terminal.open && self.right_active_tab == DockTab::Terminal)
            || (self.problems_panel_open && self.bottom_active_tab == DockTab::Terminal);
    }

    fn focus_dock_tab(&mut self, tab: DockTab) {
        if self.bottom_tabs.contains(&tab) {
            self.bottom_active_tab = tab;
            self.problems_panel_open = true;
        } else if self.right_tabs.contains(&tab) {
            self.right_active_tab = tab;
            self.terminal.open = true;
        } else {
            self.right_tabs.push(tab);
            self.right_active_tab = tab;
            self.terminal.open = true;
        }
        self.coder_pty.active = (self.terminal.open && self.right_active_tab == DockTab::Terminal)
            || (self.problems_panel_open && self.bottom_active_tab == DockTab::Terminal);
    }

    fn run_active_python_file(&mut self, ctx: &egui::Context) {
        self.save_active_tab();
        let Some(idx) = self.active_tab_idx else {
            self.show_toast("No file open to run");
            return;
        };
        let path = self.open_tabs[idx].path.clone();
        let py_exe = self.resolve_python_exe(Some(&path));
        if self.settings.term_clear_on_run {
            self.terminal.output.clear();
        }
        self.focus_dock_tab(DockTab::Console);
        self.terminal.run_python_file(ctx, &py_exe, &path);
    }

    fn run_active_bat_file(&mut self, ctx: &egui::Context) {
        self.save_active_tab();
        let Some(idx) = self.active_tab_idx else {
            self.show_toast("No file open to run");
            return;
        };
        let path = self.open_tabs[idx].path.clone();
        let cwd = path
            .parent()
            .map(Path::to_path_buf)
            .or_else(|| self.root_folder.clone())
            .unwrap_or_else(|| PathBuf::from("."));
        let shell = self.settings.term_shell.clone();
        if cwd.is_dir() {
            self.terminal.set_cwd(&cwd);
        }
        self.terminal.show_problems = false;
        self.focus_dock_tab(DockTab::Terminal);

        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        // Use `\r` only (never `\r\n`) so PowerShell/PSReadLine doesn't receive a stray
        // second newline that prints `>>` after the batch file finishes.
        let cmd = if shell.eq_ignore_ascii_case("cmd") {
            let safe = file_name.replace('"', "\"\"");
            format!("\"{safe}\"\r")
        } else {
            let safe = file_name.replace('\'', "''");
            format!("& './{safe}'\r")
        };
        // Queue command + focus so ConPTY spawns cleanly on the rendered Terminal panel
        // instead of crashing on a synchronous write/focus before the widget exists.
        self.coder_pty.queue_command(cmd);
        ctx.request_repaint();
    }

    fn target_dir_for_create(&self) -> Option<PathBuf> {
        if let Some(sel) = &self.selected_path {
            if sel.exists() {
                if sel.is_dir() {
                    return Some(sel.clone());
                }
                if let Some(parent) = sel.parent() {
                    if parent.is_dir() {
                        return Some(parent.to_path_buf());
                    }
                }
            }
        }
        self.root_folder.clone()
    }

    fn delete_path(&mut self, path: &Path) {
        let parent = path.parent().map(|p| p.to_path_buf());
        let res = if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        if res.is_ok() {
            self.dir_cache.remove(path);
            self.expanded_dirs.remove(path);
            if let Some(p) = parent {
                self.invalidate_dir(&p);
            }
            if self.selected_path.as_deref() == Some(path) {
                self.selected_path = None;
            }
            if let Some(idx) = self.open_tabs.iter().position(|t| t.path == path) {
                self.close_tab(idx);
            }
        }
    }

    fn paste_into(&mut self, target_dir: &Path) {
        let Some(op) = self.clipboard.clone() else {
            return;
        };
        let src = match &op {
            ClipboardOp::Copy(p) | ClipboardOp::Cut(p) => p.clone(),
        };
        let Some(name) = src.file_name() else {
            return;
        };
        let dest = target_dir.join(name);
        if dest == src {
            return;
        }
        if src.is_dir() {
            let canon_src = fs::canonicalize(&src).unwrap_or_else(|_| src.clone());
            let canon_target = fs::canonicalize(target_dir).unwrap_or_else(|_| target_dir.to_path_buf());
            if canon_target.starts_with(&canon_src) {
                self.show_toast("Cannot copy or move a folder into itself.");
                return;
            }
        }
        match op {
            ClipboardOp::Cut(_) => {
                if fs::rename(&src, &dest).is_ok() {
                    if let Some(p) = src.parent() {
                        self.invalidate_dir(p);
                    }
                    self.invalidate_dir(target_dir);
                    self.clipboard = None;
                }
            }
            ClipboardOp::Copy(_) => {
                let ok = if src.is_file() {
                    fs::copy(&src, &dest).is_ok()
                } else {
                    copy_dir_all(&src, &dest).is_ok()
                };
                if ok {
                    self.invalidate_dir(target_dir);
                }
            }
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if self.coder_pty.active && ctx.memory(|m| m.has_focus(Id::new("coder_pty_focus"))) {
            // Let the real ConPTY Terminal receive Ctrl+S, Ctrl+D, Ctrl+F, Enter, etc.
            return;
        }
        let (
            ctrl_s,
            ctrl_o,
            ctrl_alt_o,
            ctrl_w,
            ctrl_b,
            ctrl_shift_p,
            ctrl_shift_e,
            ctrl_grave,
            ctrl_shift_f,
            ctrl_f_local,
            ctrl_comma,
            ctrl_slash,
            ctrl_d,
            alt_up,
            alt_down,
            ctrl_plus,
            ctrl_minus,
            ctrl_zero,
        ) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;
            (
                ctrl && !shift && i.key_pressed(Key::S),
                ctrl && !shift && !alt && i.key_pressed(Key::O),
                ctrl && alt && i.key_pressed(Key::O),
                ctrl && !shift && i.key_pressed(Key::W),
                ctrl && i.key_pressed(Key::B),
                ctrl && shift && i.key_pressed(Key::P),
                ctrl && shift && i.key_pressed(Key::E),
                ctrl && i.key_pressed(Key::Backtick),
                ctrl && shift && i.key_pressed(Key::F),
                ctrl && !shift && i.key_pressed(Key::F),
                ctrl && i.key_pressed(Key::Comma),
                ctrl && i.key_pressed(Key::Slash),
                ctrl && !shift && i.key_pressed(Key::D),
                alt && i.key_pressed(Key::ArrowUp),
                alt && i.key_pressed(Key::ArrowDown),
                ctrl && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                ctrl && i.key_pressed(Key::Minus),
                ctrl && i.key_pressed(Key::Num0),
            )
        });

        if ctrl_s {
            if self.save_active_tab() {
                self.show_toast("Saved");
            } else {
                self.show_toast("Failed to save file");
            }
        }
        if ctrl_o {
            self.open_folder_dialog(ctx);
        }
        if ctrl_alt_o {
            self.open_file_dialog();
        }
        if ctrl_w {
            if self.settings_open {
                self.settings_open = false;
            } else if self.diff_view.is_some() {
                self.diff_view = None;
            } else if let Some(idx) = self.active_tab_idx {
                self.close_tab(idx);
            }
        }
        if ctrl_b {
            if !self.settings_open {
                self.sidebar_open = !self.sidebar_open;
            }
        }
        if ctrl_shift_p {
            self.palette_open = !self.palette_open;
            self.quick_open_mode = QuickOpenMode::None;
            self.palette_query.clear();
        }
        let (ctrl_p, ctrl_shift_o, ctrl_backslash, ctrl_h, ctrl_shift_w) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            (
                ctrl && !shift && i.key_pressed(Key::P),
                ctrl && shift && i.key_pressed(Key::O),
                ctrl && i.key_pressed(Key::Backslash),
                ctrl && !shift && i.key_pressed(Key::H),
                ctrl && shift && i.key_pressed(Key::W),
            )
        });
        if ctrl_shift_w && self.active_tab_idx.is_some() {
            self.web_preview_open = !self.web_preview_open;
            if self.web_preview_open {
                self.split_tab_idx = None;
            }
        }
        if ctrl_p {
            self.quick_open_mode = if self.quick_open_mode == QuickOpenMode::Files {
                QuickOpenMode::None
            } else {
                QuickOpenMode::Files
            };
            self.palette_open = false;
            self.quick_open_query.clear();
            self.quick_open_idx = 0;
        }
        if ctrl_shift_o && self.active_tab_idx.is_some() {
            self.quick_open_mode = if self.quick_open_mode == QuickOpenMode::Symbols {
                QuickOpenMode::None
            } else {
                QuickOpenMode::Symbols
            };
            self.palette_open = false;
            self.quick_open_query.clear();
            self.quick_open_idx = 0;
        }
        if ctrl_backslash && !self.open_tabs.is_empty() {
            if self.split_tab_idx.is_some() {
                self.split_tab_idx = None;
            } else if let Some(a) = self.active_tab_idx {
                let pick = if self.open_tabs.len() > 1 {
                    (a + 1) % self.open_tabs.len()
                } else {
                    a
                };
                self.split_tab_idx = Some(pick);
            }
        }
        if ctrl_h
            && self.active_tab_idx.is_some()
            && !self.settings_open
            && self.diff_view.is_none()
        {
            self.find_open = true;
            self.find_show_replace = true;
        }
        if ctrl_shift_e {
            self.sidebar_open = true;
            self.active_tab = ActivityTab::Python;
            self.python_mgr.show_create_modal = true;
        }
        if ctrl_grave {
            if !self.settings_open {
                self.terminal.open = !self.terminal.open;
            }
        }
        if ctrl_shift_f {
            self.sidebar_open = true;
            self.active_tab = ActivityTab::Search;
        }
        if ctrl_f_local
            && self.active_tab_idx.is_some()
            && !self.settings_open
            && self.diff_view.is_none()
        {
            self.find_open = !self.find_open;
        }
        if ctrl_comma {
            self.settings_open = !self.settings_open;
            if self.settings_open {
                self.diff_view = None;
                self.close_sidepanels();
            }
        }
        if ctrl_plus {
            self.settings.font_size = (self.settings.font_size + 1.0).min(24.0);
        }
        if ctrl_minus {
            self.settings.font_size = (self.settings.font_size - 1.0).max(10.0);
        }
        if ctrl_zero {
            self.settings.font_size = 13.5;
        }
        if ctrl_slash {
            self.toggle_comment_line();
        }
        if ctrl_d {
            self.duplicate_current_line();
        }
        let shift_alt_f =
            ctx.input(|i| i.modifiers.shift && i.modifiers.alt && i.key_pressed(Key::F));
        if shift_alt_f {
            self.format_active_tab();
            self.show_toast("Formatted");
        }
        if alt_up {
            self.move_current_line(true);
        }
        if alt_down {
            self.move_current_line(false);
        }
        if self.settings_open
            && !self.settings.model_modal_open
            && !self.palette_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.settings_open = false;
        }
        self.font_size = self.settings.font_size;
    }

    fn toggle_comment_line(&mut self) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let tab = &mut self.open_tabs[idx];
        let mut lines: Vec<String> = tab.content.split('\n').map(|s| s.to_string()).collect();
        let li = tab.cursor_line.saturating_sub(1);
        if let Some(line) = lines.get_mut(li) {
            let lead: String = line
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let rest = &line[lead.len()..];
            if let Some(un) = rest.strip_prefix("# ") {
                *line = format!("{lead}{un}");
            } else if let Some(un) = rest.strip_prefix('#') {
                *line = format!("{lead}{un}");
            } else {
                *line = format!("{lead}# {rest}");
            }
            tab.content = lines.join("\n");
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
        }
    }

    fn duplicate_current_line(&mut self) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let tab = &mut self.open_tabs[idx];
        let mut lines: Vec<String> = tab.content.split('\n').map(|s| s.to_string()).collect();
        let li = tab.cursor_line.saturating_sub(1);
        if let Some(copy) = lines.get(li).cloned() {
            lines.insert(li + 1, copy);
            tab.content = lines.join("\n");
            tab.cached_line_count = lines.len().max(1);
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
        }
    }

    fn move_current_line(&mut self, up: bool) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let tab = &mut self.open_tabs[idx];
        let mut lines: Vec<String> = tab.content.split('\n').map(|s| s.to_string()).collect();
        let li = tab.cursor_line.saturating_sub(1);
        if up && li > 0 && li < lines.len() {
            lines.swap(li, li - 1);
            tab.cursor_line -= 1;
            tab.content = lines.join("\n");
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
            self.pending_jump_line = Some(tab.cursor_line);
        } else if !up && li + 1 < lines.len() {
            lines.swap(li, li + 1);
            tab.cursor_line += 1;
            tab.content = lines.join("\n");
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
            self.pending_jump_line = Some(tab.cursor_line);
        }
    }

    fn handle_window_resize_edges(&self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if is_max {
            return;
        }
        let rect = ctx.screen_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let edge = 5.0;
        let near_l = pos.x <= rect.left() + edge;
        let near_r = pos.x >= rect.right() - edge;
        let near_t = pos.y <= rect.top() + edge;
        let near_b = pos.y >= rect.bottom() - edge;

        let dir = match (near_l, near_r, near_t, near_b) {
            (true, _, true, _) => Some((ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
            (_, true, true, _) => Some((ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
            (true, _, _, true) => Some((ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
            (_, true, _, true) => Some((ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
            (true, _, _, _) => Some((ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
            (_, true, _, _) => Some((ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
            (_, _, true, _) => Some((ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
            (_, _, _, true) => Some((ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
            _ => None,
        };
        if let Some((resize_dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
            }
        }
    }

    fn draw_title_bar(&mut self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let panel_resp = egui::TopBottomPanel::top("title_bar")
            .exact_height(34.0)
            .show_separator_line(false)
            .frame(Frame::none().fill(theme::palette().bg_title_bar))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();

                // Drag area for window movement (underneath widgets)
                let drag_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 260.0, full_rect.top()),
                    Pos2::new(full_rect.right() - 210.0, full_rect.bottom()),
                );
                let drag_resp =
                    ui.interact(drag_rect, Id::new("title_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                }

                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    icons::draw_app_badge(ui, icon_rect.center(), 18.0);
                    ui.add_space(10.0);

                    // Top Menu Bar
                    egui::menu::bar(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                        ui.spacing_mut().button_padding = Vec2::new(7.0, 3.0);
                        ui.menu_button(
                            RichText::new("File").size(12.5).color(theme::TEXT_PRIMARY),
                            |ui| {
                                ui.set_min_width(190.0);
                                if ui.button("New File").clicked() {
                                    if let Some(dir) = self.target_dir_for_create() {
                                        self.start_pending(
                                            PendingAction::NewFile(dir),
                                            String::new(),
                                        );
                                    } else {
                                        self.open_folder_dialog(ctx);
                                    }
                                    ui.close_menu();
                                }
                                if ui.button("Open File...      Ctrl+Alt+O").clicked() {
                                    self.open_file_dialog();
                                    ui.close_menu();
                                }
                                if ui.button("Open Folder...        Ctrl+O").clicked() {
                                    self.open_folder_dialog(ctx);
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Save                  Ctrl+S").clicked() {
                                    self.save_active_tab();
                                    ui.close_menu();
                                }
                                if ui.button("Save All").clicked() {
                                    self.save_all_tabs();
                                    ui.close_menu();
                                }
                                let auto_lbl = if self.auto_save {
                                    "✓ Auto Save"
                                } else {
                                    "   Auto Save"
                                };
                                if ui.button(auto_lbl).clicked() {
                                    self.settings.auto_save = !self.settings.auto_save;
                                    self.auto_save = self.settings.auto_save;
                                    self.settings.save();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Close Tab             Ctrl+W").clicked() {
                                    if let Some(idx) = self.active_tab_idx {
                                        self.close_tab(idx);
                                    }
                                    ui.close_menu();
                                }
                                if ui.button("Exit").clicked() {
                                    self.save_all_tabs();
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }
                            },
                        );
                        ui.menu_button(
                            RichText::new("Edit").size(12.5).color(theme::TEXT_PRIMARY),
                            |ui| {
                                ui.set_min_width(170.0);
                                if ui.button("Find in Files  Ctrl+Shift+F").clicked() {
                                    self.sidebar_open = true;
                                    self.active_tab = ActivityTab::Search;
                                    ui.close_menu();
                                }
                                if ui.button("Settings").clicked() {
                                    self.settings_open = true;
                                    self.diff_view = None;
                                    ui.close_menu();
                                }
                            },
                        );
                        ui.menu_button(
                            RichText::new("Selection")
                                .size(12.5)
                                .color(theme::TEXT_PRIMARY),
                            |ui| {
                                ui.set_min_width(160.0);
                                if ui.button("Run Python File").clicked() {
                                    self.run_active_python_file(ctx);
                                    ui.close_menu();
                                }
                            },
                        );
                        ui.menu_button(
                            RichText::new("View").size(12.5).color(theme::TEXT_PRIMARY),
                            |ui| {
                                ui.set_min_width(200.0);
                                if ui.button("Command Palette  Ctrl+Shift+P").clicked() {
                                    self.palette_open = true;
                                    self.palette_query.clear();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Toggle Sidebar         Ctrl+B").clicked() {
                                    self.sidebar_open = !self.sidebar_open;
                                    ui.close_menu();
                                }
                                if ui.button("Toggle Terminal        Ctrl+`").clicked() {
                                    self.terminal.open = !self.terminal.open;
                                    ui.close_menu();
                                }
                                if ui.button("Python Environments").clicked() {
                                    self.sidebar_open = true;
                                    self.active_tab = ActivityTab::Python;
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Zoom In").clicked() {
                                    self.settings.font_size =
                                        (self.settings.font_size + 1.0).min(24.0);
                                    self.font_size = self.settings.font_size;
                                    ui.close_menu();
                                }
                                if ui.button("Zoom Out").clicked() {
                                    self.settings.font_size =
                                        (self.settings.font_size - 1.0).max(10.0);
                                    self.font_size = self.settings.font_size;
                                    ui.close_menu();
                                }
                            },
                        );
                    });

                    // Centered VS Code Command Bar Pill
                    let title_text = self
                        .root_folder
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Rusty Coder".to_string());
                    let pill_w = (full_rect.width() * 0.36).clamp(180.0, 440.0);
                    let pill_rect = Rect::from_center_size(
                        Pos2::new(full_rect.center().x, full_rect.center().y),
                        Vec2::new(pill_w, 22.0),
                    );
                    let pill_resp =
                        ui.interact(pill_rect, Id::new("title_cmd_pill"), Sense::click());
                    let pill_bg = if pill_resp.hovered() {
                        theme::BG_SELECTED_INACTIVE
                    } else {
                        theme::BG_INPUT
                    };
                    ui.painter()
                        .rect_filled(pill_rect, Rounding::same(5.0), pill_bg);
                    ui.painter().rect_stroke(
                        pill_rect,
                        Rounding::same(5.0),
                        Stroke::new(1.0_f32, theme::BORDER_STRONG),
                    );
                    ui.painter().text(
                        pill_rect.center(),
                        Align2::CENTER_CENTER,
                        &title_text,
                        FontId::proportional(12.0),
                        theme::TEXT_MUTED,
                    );
                    if pill_resp.clicked() {
                        self.palette_open = true;
                        self.palette_query.clear();
                    }
                    pill_resp.on_hover_text("Command Palette (Ctrl+Shift+P)");

                    // Right-side layout toggles + VS Code / Win11 caption buttons
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                        // Close
                        let (c_rect, c_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 34.0), Sense::click());
                        if c_resp.hovered() {
                            let close_round = if is_max {
                                Rounding::ZERO
                            } else {
                                Rounding {
                                    nw: 0.0,
                                    ne: 7.0,
                                    sw: 0.0,
                                    se: 0.0,
                                }
                            };
                            ui.painter().rect_filled(
                                c_rect,
                                close_round,
                                theme::ACCENT_CLOSE_HOVER,
                            );
                        }
                        icons::draw_close_x(
                            ui,
                            c_rect.center(),
                            4.8,
                            if c_resp.hovered() {
                                Color32::WHITE
                            } else {
                                theme::TEXT_PRIMARY
                            },
                        );
                        if c_resp.clicked() {
                            self.save_all_tabs();
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }

                        // Maximize / Restore
                        let (m_rect, m_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 34.0), Sense::click());
                        if m_resp.hovered() {
                            ui.painter()
                                .rect_filled(m_rect, Rounding::ZERO, theme::BG_HOVER);
                        }
                        icons::draw_maximize(ui, m_rect.center(), is_max, theme::TEXT_PRIMARY);
                        if m_resp.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                        }

                        // Minimize
                        let (n_rect, n_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 34.0), Sense::click());
                        if n_resp.hovered() {
                            ui.painter()
                                .rect_filled(n_rect, Rounding::ZERO, theme::BG_HOVER);
                        }
                        icons::draw_minimize(ui, n_rect.center(), theme::TEXT_PRIMARY);
                        if n_resp.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        // Generous separation between window controls and layout toggles
                        ui.add_space(16.0);

                        // Toggle Terminal Panel
                        let (tp_rect, tp_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                        if tp_resp.hovered() {
                            ui.painter()
                                .rect_filled(tp_rect, Rounding::same(4.0), theme::BG_HOVER);
                        }
                        icons::draw_panel_toggle_icon(
                            ui,
                            tp_rect.center(),
                            self.terminal.open,
                            if tp_resp.hovered() || self.terminal.open {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            },
                        );
                        if tp_resp.on_hover_text("Toggle Terminal (Ctrl+`)").clicked() {
                            self.terminal.open = !self.terminal.open;
                        }

                        ui.add_space(6.0);

                        // Toggle Bottom Problems Panel (middle VS Code layout icon)
                        let (bp_rect, bp_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                        if bp_resp.hovered() {
                            ui.painter()
                                .rect_filled(bp_rect, Rounding::same(4.0), theme::BG_HOVER);
                        }
                        {
                            let p = ui.painter();
                            let col = if bp_resp.hovered() || self.problems_panel_open {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            };
                            let box_r =
                                Rect::from_center_size(bp_rect.center(), Vec2::new(14.0, 12.0));
                            p.rect_stroke(box_r, Rounding::same(2.0), Stroke::new(1.2_f32, col));
                            let split_y = box_r.bottom() - 4.2;
                            if self.problems_panel_open {
                                p.rect_filled(
                                    Rect::from_min_max(
                                        Pos2::new(box_r.left() + 0.5, split_y),
                                        box_r.right_bottom() - Vec2::new(0.5, 0.5),
                                    ),
                                    Rounding {
                                        nw: 0.0,
                                        ne: 0.0,
                                        sw: 1.5,
                                        se: 1.5,
                                    },
                                    col,
                                );
                            } else {
                                p.line_segment(
                                    [
                                        Pos2::new(box_r.left(), split_y),
                                        Pos2::new(box_r.right(), split_y),
                                    ],
                                    Stroke::new(1.2_f32, col),
                                );
                            }
                        }
                        if bp_resp.on_hover_text("Toggle Problems Panel").clicked() {
                            if !self.settings_open {
                                self.problems_panel_open = !self.problems_panel_open;
                            }
                        }

                        ui.add_space(6.0);

                        // Toggle Sidebar
                        let (sb_rect, sb_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                        if sb_resp.hovered() {
                            ui.painter()
                                .rect_filled(sb_rect, Rounding::same(4.0), theme::BG_HOVER);
                        }
                        icons::draw_sidebar_toggle_icon(
                            ui,
                            sb_rect.center(),
                            self.sidebar_open,
                            if sb_resp.hovered() || self.sidebar_open {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            },
                        );
                        if sb_resp.on_hover_text("Toggle Sidebar (Ctrl+B)").clicked() {
                            if !self.settings_open {
                                self.sidebar_open = !self.sidebar_open;
                            }
                        }
                    });
                });
            });
        let _ = panel_resp;
    }

    fn draw_activity_bar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("activity_bar")
            .exact_width(48.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::none().fill(theme::palette().bg_title_bar))
            .show(ctx, |ui| {
                ui.add_space(2.0);
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);

                    let tabs = [
                        (ActivityTab::Explorer, "Explorer"),
                        (ActivityTab::Search, "Search (Ctrl+Shift+F)"),
                        (ActivityTab::SourceControl, "Source Control"),
                        (ActivityTab::Python, "Python Environments"),
                    ];

                    for (tab, tooltip) in tabs {
                        let is_active = self.sidebar_open && self.active_tab == tab;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(48.0, 44.0), Sense::click());
                        if is_active {
                            ui.painter().rect_filled(
                                Rect::from_center_size(rect.center(), Vec2::new(36.0, 36.0)),
                                Rounding::same(6.0),
                                Color32::from_rgb(44, 44, 39),
                            );
                            ui.painter().line_segment(
                                [
                                    Pos2::new(rect.left() + 1.0, rect.top() + 8.0),
                                    Pos2::new(rect.left() + 1.0, rect.bottom() - 8.0),
                                ],
                                Stroke::new(2.0_f32, theme::TEXT_BRIGHT),
                            );
                        }
                        let icon_color = if is_active || resp.hovered() {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };

                        match tab {
                            ActivityTab::Explorer => {
                                icons::draw_explorer_icon(ui, rect.center(), icon_color)
                            }
                            ActivityTab::Search => {
                                icons::draw_search_icon(ui, rect.center(), icon_color)
                            }
                            ActivityTab::SourceControl => {
                                icons::draw_git_icon(ui, rect.center(), icon_color);
                                if !self.git.entries.is_empty() {
                                    let badge_c = rect.center() + Vec2::new(7.5, 6.5);
                                    ui.painter().circle_filled(badge_c, 6.0, theme::ACCENT_BLUE);
                                    ui.painter().text(
                                        badge_c,
                                        Align2::CENTER_CENTER,
                                        format!("{}", self.git.entries.len().min(99)),
                                        FontId::proportional(8.5),
                                        Color32::WHITE,
                                    );
                                }
                            }
                            ActivityTab::Python => {
                                icons::draw_python_icon(ui, rect.center(), icon_color)
                            }
                        }

                        if resp.on_hover_text(tooltip).clicked() {
                            if !self.settings_open {
                                if self.active_tab == tab {
                                    self.sidebar_open = !self.sidebar_open;
                                } else {
                                    self.active_tab = tab;
                                    self.sidebar_open = true;
                                    if tab == ActivityTab::SourceControl {
                                        self.refresh_git(ctx);
                                    }
                                }
                            }
                        }
                    }

                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        ui.add_space(6.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(48.0, 44.0), Sense::click());
                        let color = if resp.hovered() || self.settings_open {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        icons::draw_settings_icon(ui, rect.center(), color);
                        if resp.on_hover_text("Settings").clicked() {
                            self.settings_open = !self.settings_open;
                            if self.settings_open {
                                self.diff_view = None;
                                self.close_sidepanels();
                            }
                        }
                    });
                });
            });
    }

    fn expand_with_ancestors(&mut self, dir: &Path) {
        let mut cur = Some(dir);
        while let Some(d) = cur {
            self.expanded_dirs.insert(d.to_path_buf());
            if self.root_folder.as_deref() == Some(d) {
                break;
            }
            cur = d.parent();
        }
    }

    fn start_pending(&mut self, action: PendingAction, initial: String) {
        self.sidebar_open = true;
        self.active_tab = ActivityTab::Explorer;
        match &action {
            PendingAction::NewFile(dir) | PendingAction::NewFolder(dir) => {
                let dir_clone = dir.clone();
                self.expand_with_ancestors(&dir_clone);
            }
            PendingAction::Rename(_) => {}
        }
        self.pending_action = Some(action);
        self.input_name = initial;
        self.pending_focus = true;
    }

    fn draw_inline_explorer_input(
        &mut self,
        ui: &mut egui::Ui,
        depth: usize,
        action: &PendingAction,
    ) {
        let is_folder = match action {
            PendingAction::NewFolder(_) => true,
            PendingAction::NewFile(_) => false,
            PendingAction::Rename(p) => p.is_dir(),
        };
        let row_h = 24.0;
        let (row_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
        for d in 1..depth {
            let gx = row_rect.left() + d as f32 * 12.0 + 4.0;
            ui.painter().line_segment(
                [
                    Pos2::new(gx, row_rect.top()),
                    Pos2::new(gx, row_rect.bottom()),
                ],
                Stroke::new(1.0_f32, theme::TREE_GUIDE),
            );
        }
        let base_x = row_rect.left() + depth as f32 * 12.0 + 4.0;
        let cy = row_rect.center().y;
        let input_x = if is_folder {
            icons::draw_chevron(ui, Pos2::new(base_x, cy), false, theme::TEXT_MUTED);
            base_x + 12.0
        } else {
            let trimmed = self.input_name.trim();
            if trimmed.is_empty() || !trimmed.contains('.') {
                // Subtle generic text lines icon matching VS Code inline New File input
                let p = ui.painter();
                let s = Stroke::new(1.1_f32, theme::TEXT_MUTED);
                let ic = Pos2::new(base_x + 2.0, cy);
                p.line_segment([ic + Vec2::new(-4.0, -4.0), ic + Vec2::new(4.0, -4.0)], s);
                p.line_segment([ic + Vec2::new(-4.0, -1.3), ic + Vec2::new(2.0, -1.3)], s);
                p.line_segment([ic + Vec2::new(-4.0, 1.4), ic + Vec2::new(4.0, 1.4)], s);
                p.line_segment([ic + Vec2::new(-4.0, 4.1), ic + Vec2::new(1.5, 4.1)], s);
            } else {
                icons::draw_file_type_icon(ui, Pos2::new(base_x + 2.0, cy), Path::new(trimmed));
            }
            base_x + 14.0
        };

        let box_rect = Rect::from_min_max(
            Pos2::new(input_x, row_rect.top() + 1.0),
            Pos2::new(
                (row_rect.right() - 6.0).max(input_x + 40.0),
                row_rect.bottom() - 1.0,
            ),
        );
        ui.painter()
            .rect_filled(box_rect, Rounding::same(3.0), Color32::from_rgb(56, 56, 48));
        ui.painter().rect_stroke(
            box_rect,
            Rounding::same(3.0),
            Stroke::new(1.0_f32, Color32::from_rgb(138, 138, 122)),
        );

        let inner = box_rect.shrink2(Vec2::new(6.0, 1.0));
        let edit_id = Id::new("explorer_inline_input");
        let mut sub = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        sub.set_clip_rect(inner);
        let resp = sub.add_sized(
            [inner.width(), 18.0],
            egui::TextEdit::singleline(&mut self.input_name)
                .id(edit_id)
                .desired_width(inner.width())
                .clip_text(true)
                .frame(false),
        );
        let was_just_focused = self.pending_focus;
        if self.pending_focus {
            resp.request_focus();
            resp.scroll_to_me(Some(Align::Center));
            self.pending_focus = false;
        }

        let pressed_enter = ui.input(|i| i.key_pressed(Key::Enter));
        let pressed_esc = ui.input(|i| i.key_pressed(Key::Escape));

        if pressed_enter {
            let name = self.input_name.trim().to_string();
            if !name.is_empty() {
                match action {
                    PendingAction::NewFile(dir) => {
                        let rel = name.replace('\\', "/");
                        let rel = rel.trim_start_matches('/');
                        let bad_rel = rel.is_empty()
                            || Path::new(rel).components().any(|c| {
                                matches!(
                                    c,
                                    std::path::Component::ParentDir
                                        | std::path::Component::Prefix(_)
                                        | std::path::Component::RootDir
                                )
                            });
                        let p = dir.join(rel);
                        if bad_rel {
                            self.show_toast(format!("Invalid file path '{name}'"));
                        } else if p.exists() {
                            self.show_toast(format!("'{name}' already exists"));
                        } else {
                            let parent_ok = match p.parent() {
                                Some(parent) if !parent.exists() => {
                                    fs::create_dir_all(parent).is_ok()
                                }
                                _ => true,
                            };
                            if parent_ok
                                && fs::OpenOptions::new()
                                    .write(true)
                                    .create_new(true)
                                    .open(&p)
                                    .is_ok()
                            {
                                if let Some(parent) = p.parent() {
                                    self.expand_with_ancestors(parent);
                                    self.invalidate_dir(parent);
                                }
                                self.invalidate_dir(dir);
                                self.selected_path = Some(p.clone());
                                self.load_file(&p);
                            } else {
                                self.show_toast(format!("Could not create '{name}'"));
                            }
                        }
                    }
                    PendingAction::NewFolder(dir) => {
                        let rel = name.replace('\\', "/");
                        let rel = rel.trim_start_matches('/');
                        let bad_rel = rel.is_empty()
                            || Path::new(rel).components().any(|c| {
                                matches!(
                                    c,
                                    std::path::Component::ParentDir
                                        | std::path::Component::Prefix(_)
                                        | std::path::Component::RootDir
                                )
                            });
                        let p = dir.join(rel);
                        if bad_rel {
                            self.show_toast(format!("Invalid folder path '{name}'"));
                        } else if p.exists() {
                            self.show_toast(format!("'{name}' already exists"));
                        } else if fs::create_dir_all(&p).is_ok() {
                            self.expand_with_ancestors(dir);
                            self.invalidate_dir(dir);
                            self.selected_path = Some(p);
                        } else {
                            self.show_toast(format!("Could not create folder '{name}'"));
                        }
                    }
                    PendingAction::Rename(old) => {
                        let bad_rename = name.contains('/')
                            || name.contains('\\')
                            || name == "."
                            || name == "..";
                        if bad_rename {
                            self.show_toast(format!("Invalid name '{name}'"));
                        } else if let Some(parent) = old.parent() {
                            let new_path = parent.join(&name);
                            if new_path != *old {
                                let case_only = old
                                    .to_string_lossy()
                                    .eq_ignore_ascii_case(&new_path.to_string_lossy());
                                if new_path.exists() && !case_only {
                                    self.show_toast(format!("'{name}' already exists"));
                                } else if fs::rename(old, &new_path).is_ok() {
                                    self.invalidate_dir(parent);
                                    if old.is_dir() {
                                        self.dir_cache.remove(old);
                                        let was_expanded = self.expanded_dirs.remove(old);
                                        if was_expanded {
                                            self.expanded_dirs.insert(new_path.clone());
                                        }
                                        let updated_exp: Vec<(PathBuf, PathBuf)> = self
                                            .expanded_dirs
                                            .iter()
                                            .filter_map(|p| {
                                                p.strip_prefix(old)
                                                    .ok()
                                                    .map(|rel| (p.clone(), new_path.join(rel)))
                                            })
                                            .collect();
                                        for (old_d, new_d) in updated_exp {
                                            self.expanded_dirs.remove(&old_d);
                                            self.expanded_dirs.insert(new_d);
                                        }
                                        for tab in self.open_tabs.iter_mut() {
                                            if let Ok(rel) = tab.path.strip_prefix(old) {
                                                tab.path = new_path.join(rel);
                                            }
                                        }
                                    } else if let Some(tab) =
                                        self.open_tabs.iter_mut().find(|t| &t.path == old)
                                    {
                                        tab.path = new_path.clone();
                                    }
                                    self.selected_path = Some(new_path);
                                } else {
                                    self.show_toast(format!("Could not rename to '{name}'"));
                                }
                            }
                        }
                    }
                }
            }
            self.pending_action = None;
            self.input_name.clear();
        } else if pressed_esc || (!was_just_focused && resp.lost_focus() && !pressed_enter) {
            self.pending_action = None;
            self.input_name.clear();
        }
    }

    fn draw_tree(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize) {
        self.ensure_dir_loaded(dir);
        let Some(items) = self.dir_cache.get(dir).cloned() else {
            return;
        };

        // VS Code-style inline New File / New Folder box inside the target directory
        if let Some(action) = self.pending_action.clone() {
            let matches_dir = match &action {
                PendingAction::NewFile(d) | PendingAction::NewFolder(d) => d == dir,
                PendingAction::Rename(_) => false,
            };
            if matches_dir {
                self.draw_inline_explorer_input(ui, depth, &action);
            }
        }

        for item in items {
            if !self.settings.show_hidden_files
                && (item.name.starts_with('.')
                    || matches!(item.name.as_str(), "venv" | "env" | "__pycache__"))
            {
                continue;
            }
            // VS Code-style inline Rename input in place of the item row
            if let Some(ref action @ PendingAction::Rename(ref old)) = self.pending_action.clone() {
                if *old == item.path {
                    self.draw_inline_explorer_input(ui, depth, action);
                    if item.is_dir && self.expanded_dirs.contains(&item.path) {
                        self.draw_tree(ui, &item.path, depth + 1);
                    }
                    continue;
                }
            }

            let is_expanded = item.is_dir && self.expanded_dirs.contains(&item.path);
            let selected = self.selected_path.as_ref() == Some(&item.path);

            let row_h = 22.0;
            let (row_rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());

            if selected {
                ui.painter()
                    .rect_filled(row_rect, Rounding::same(3.0), theme::BG_SELECTED);
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(row_rect, Rounding::same(3.0), theme::BG_HOVER);
            }

            // Subtle vertical guide lines
            for d in 1..depth {
                let gx = row_rect.left() + d as f32 * 12.0 + 4.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(gx, row_rect.top()),
                        Pos2::new(gx, row_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, theme::TREE_GUIDE),
                );
            }

            let base_x = row_rect.left() + depth as f32 * 12.0 + 4.0;
            let cy = row_rect.center().y;
            let text_x = if item.is_dir {
                icons::draw_chevron(ui, Pos2::new(base_x, cy), is_expanded, theme::TEXT_MUTED);
                base_x + 12.0
            } else {
                icons::draw_file_type_icon(ui, Pos2::new(base_x + 2.0, cy), &item.path);
                base_x + 14.0
            };

            let is_dim = item.name.starts_with('.');
            let text_col = if selected {
                theme::TEXT_BRIGHT
            } else if is_dim {
                theme::TEXT_MUTED
            } else {
                theme::TEXT_PRIMARY
            };
            ui.painter().text(
                Pos2::new(text_x, cy),
                Align2::LEFT_CENTER,
                &item.name,
                FontId::proportional(12.8),
                text_col,
            );

            if resp.clicked() {
                self.selected_path = Some(item.path.clone());
                if item.is_dir {
                    if is_expanded {
                        self.expanded_dirs.remove(&item.path);
                    } else {
                        self.expanded_dirs.insert(item.path.clone());
                        self.invalidate_dir(&item.path);
                    }
                } else {
                    self.load_file(&item.path);
                }
            }

            let path_clone = item.path.clone();
            let name_clone = item.name.clone();
            let is_dir = item.is_dir;
            let dir_owned = dir.to_path_buf();

            resp.context_menu(|ui| {
                ui.set_min_width(160.0);
                let target_dir = if is_dir {
                    path_clone.clone()
                } else {
                    path_clone.parent().unwrap_or(&dir_owned).to_path_buf()
                };

                if ui.button("New File").clicked() {
                    self.start_pending(PendingAction::NewFile(target_dir.clone()), String::new());
                    ui.close_menu();
                }
                if ui.button("New Folder").clicked() {
                    self.start_pending(PendingAction::NewFolder(target_dir.clone()), String::new());
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Cut").clicked() {
                    self.clipboard = Some(ClipboardOp::Cut(path_clone.clone()));
                    self.show_toast(format!("Cut {name_clone}"));
                    ui.close_menu();
                }
                if ui.button("Copy").clicked() {
                    self.clipboard = Some(ClipboardOp::Copy(path_clone.clone()));
                    self.show_toast(format!("Copied {name_clone}"));
                    ui.close_menu();
                }
                if ui
                    .add_enabled(self.clipboard.is_some(), egui::Button::new("Paste"))
                    .clicked()
                {
                    self.paste_into(&target_dir);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Copy Path").clicked() {
                    ui.output_mut(|o| o.copied_text = path_clone.display().to_string());
                    self.show_toast("Copied path");
                    ui.close_menu();
                }
                if ui.button("Open in Terminal").clicked() {
                    self.terminal.set_cwd(&target_dir);
                    self.terminal.open = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Rename").clicked() {
                    self.start_pending(
                        PendingAction::Rename(path_clone.clone()),
                        name_clone.clone(),
                    );
                    ui.close_menu();
                }
                if ui
                    .button(RichText::new("Delete").color(theme::ACCENT_RED))
                    .clicked()
                {
                    self.delete_path(&path_clone);
                    ui.close_menu();
                }
            });

            if is_expanded {
                self.draw_tree(ui, &item.path, depth + 1);
            }
        }
    }

    fn toolbar_icon_btn(
        ui: &mut egui::Ui,
        tooltip: &str,
        active: bool,
        draw: impl FnOnce(&egui::Ui, Pos2, Color32),
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        if active {
            ui.painter().rect_filled(
                rect,
                Rounding::same(4.0),
                blend_srgb(theme::palette().bg_editor, theme::ACCENT_BLUE, 0.25),
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, Rounding::same(4.0), theme::BG_HOVER);
        }
        let col = if active {
            theme::ACCENT_BLUE
        } else if resp.hovered() {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_MUTED
        };
        draw(ui, rect.center(), col);
        resp.on_hover_text(tooltip)
    }

    fn draw_md_edit_icon(ui: &egui::Ui, c: Pos2, col: Color32) {
        let p = ui.painter();
        let st = Stroke::new(1.2_f32, col);
        // Clean diagonal pencil
        let tip = c + Vec2::new(-4.5, 4.5);
        let top = c + Vec2::new(3.2, -3.2);
        p.line_segment([tip + Vec2::new(1.0, -1.0), top + Vec2::new(-0.8, 0.8)], st);
        p.line_segment([tip, tip + Vec2::new(2.2, -0.5)], st);
        p.line_segment([tip, tip + Vec2::new(0.5, -2.2)], st);
        p.line_segment([top + Vec2::new(-1.2, -1.2), top + Vec2::new(1.2, 1.2)], st);
        p.line_segment(
            [tip + Vec2::new(2.2, -0.5), top + Vec2::new(1.2, 1.2)],
            Stroke::new(0.95_f32, col),
        );
        p.line_segment(
            [tip + Vec2::new(0.5, -2.2), top + Vec2::new(-1.2, -1.2)],
            Stroke::new(0.95_f32, col),
        );
    }

    fn draw_md_split_icon(ui: &egui::Ui, c: Pos2, col: Color32) {
        let p = ui.painter();
        let st = Stroke::new(1.15_f32, col);
        let r = Rect::from_center_size(c, Vec2::new(12.5, 10.0));
        p.rect_stroke(r, Rounding::same(1.5), st);
        p.line_segment([Pos2::new(c.x, r.top()), Pos2::new(c.x, r.bottom())], st);
        // Small horizontal text lines in right preview half
        let ls = Stroke::new(1.0_f32, col);
        for dy in [-2.2_f32, 0.0, 2.2] {
            p.line_segment(
                [
                    Pos2::new(c.x + 1.8, c.y + dy),
                    Pos2::new(r.right() - 1.6, c.y + dy),
                ],
                ls,
            );
        }
    }

    fn draw_md_preview_icon(ui: &egui::Ui, c: Pos2, col: Color32) {
        let p = ui.painter();
        let st = Stroke::new(1.15_f32, col);
        // Smooth eye outline using top & bottom arcs
        let n = 10usize;
        let mut top_pts = Vec::with_capacity(n + 1);
        let mut bot_pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let x = -5.6 + t * 11.2;
            let arch = (t * std::f32::consts::PI).sin() * 3.8;
            top_pts.push(c + Vec2::new(x, -arch));
            bot_pts.push(c + Vec2::new(x, arch));
        }
        p.add(egui::Shape::line(top_pts, st));
        p.add(egui::Shape::line(bot_pts, st));
        p.circle_filled(c, 1.9, col);
    }

    fn small_icon_btn(
        ui: &mut egui::Ui,
        tooltip: &str,
        draw: impl FnOnce(&egui::Ui, Pos2, Color32),
    ) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, Rounding::same(4.0), theme::BG_HOVER);
        }
        let col = if resp.hovered() {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_MUTED
        };
        draw(ui, rect.center(), col);
        resp.on_hover_text(tooltip).clicked()
    }

    fn draw_sidebar(&mut self, ctx: &egui::Context) {
        if !self.sidebar_open {
            return;
        }

        let win_w = ctx.screen_rect().width();
        let max_side = (win_w - 260.0).max(180.0);
        let draw_w = self.sidebar_width.clamp(228.0, max_side);

        egui::SidePanel::left("sidebar")
            .exact_width(draw_w)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: 2.0,
                        right: 3.0,
                        top: 2.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let panel_outer = ui.max_rect();
                let bubble_rect = ui.available_rect_before_wrap();
                ui.painter().rect_filled(
                    bubble_rect,
                    Rounding::same(8.0),
                    theme::palette().bg_sidebar,
                );
                ui.painter().rect_stroke(
                    bubble_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = bubble_rect.shrink(1.0);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);

                    // Header
                    let title = match self.active_tab {
                        ActivityTab::Explorer => "Explorer",
                        ActivityTab::Search => "Search",
                        ActivityTab::SourceControl => "Source Control",
                        ActivityTab::Python => "Python",
                    };
                    Frame::none()
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(title)
                                        .size(12.5)
                                        .color(theme::TEXT_PRIMARY)
                                        .strong(),
                                );
                                if self.active_tab == ActivityTab::Explorer
                                    && self.root_folder.is_some()
                                {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "Delete Selected",
                                            icons::draw_toolbar_delete,
                                        ) {
                                            if let Some(sel) = self.selected_path.clone() {
                                                if self.root_folder.as_ref() != Some(&sel) {
                                                    self.delete_path(&sel);
                                                }
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Collapse Folders",
                                            icons::draw_toolbar_collapse,
                                        ) {
                                            if let Some(root) = self.root_folder.clone() {
                                                self.expanded_dirs.clear();
                                                self.expanded_dirs.insert(root);
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh Explorer",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.refresh_explorer();
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "New Folder",
                                            icons::draw_toolbar_new_folder,
                                        ) {
                                            if let Some(dir) = self.target_dir_for_create() {
                                                self.start_pending(
                                                    PendingAction::NewFolder(dir),
                                                    String::new(),
                                                );
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "New File",
                                            icons::draw_toolbar_new_file,
                                        ) {
                                            if let Some(dir) = self.target_dir_for_create() {
                                                self.start_pending(
                                                    PendingAction::NewFile(dir),
                                                    String::new(),
                                                );
                                            }
                                        }
                                    });
                                } else if self.active_tab == ActivityTab::Search {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "Collapse All",
                                            icons::draw_toolbar_collapse,
                                        ) {
                                            for m in &self.search_results {
                                                self.search_collapsed_files.insert(m.path.clone());
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Clear Search Results",
                                            icons::draw_clear_results_icon,
                                        ) {
                                            self.search_query.clear();
                                            self.search_results.clear();
                                            self.search_collapsed_files.clear();
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.start_search(ctx);
                                        }
                                    });
                                } else if self.active_tab == ActivityTab::SourceControl {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "More Actions",
                                            icons::draw_dots_icon,
                                        ) {
                                            self.refresh_git(ctx);
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh Git Status",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.refresh_git(ctx);
                                        }
                                    });
                                } else if self.active_tab == ActivityTab::Python {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh Environments",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.python_mgr
                                                .refresh(ctx, self.root_folder.as_deref());
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "More Actions",
                                            icons::draw_dots_icon,
                                        ) {
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                }
                            });
                        });

                    match self.active_tab {
                        ActivityTab::Explorer => self.draw_explorer_body(ctx, ui),
                        ActivityTab::Search => self.draw_search_body(ctx, ui),
                        ActivityTab::SourceControl => self.draw_git_body(ctx, ui),
                        ActivityTab::Python => self.draw_python_body(ctx, ui),
                    }
                });

                // Invisible drag handle inside the gap (no separator line!)
                let grip = Rect::from_min_max(
                    Pos2::new(panel_outer.right() - 4.0, panel_outer.top() + 8.0),
                    Pos2::new(panel_outer.right() + 4.0, panel_outer.bottom() - 8.0),
                );
                let grip_resp = ui.interact(grip, Id::new("sidebar_resize_grip"), Sense::drag());
                if grip_resp.hovered() || grip_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if grip_resp.dragged() {
                    let dx = grip_resp.drag_delta().x;
                    self.sidebar_width = (self.sidebar_width + dx).clamp(228.0, max_side);
                }
            });
    }

    fn draw_explorer_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let tree_h = ui.available_height().max(60.0);

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), tree_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                Frame::none()
                    .inner_margin(Margin::symmetric(8.0, 0.0))
                    .show(ui, |ui| {
                        if let Some(root) = self.root_folder.clone() {
                            let root_name = root
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "Folder".to_string());
                            let root_exp = self.expanded_dirs.contains(&root);
                            let (h_rect, h_resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 22.0),
                                Sense::click(),
                            );
                            if h_resp.hovered() {
                                ui.painter().rect_filled(
                                    h_rect,
                                    Rounding::same(3.0),
                                    theme::BG_HOVER,
                                );
                            }
                            icons::draw_chevron(
                                ui,
                                Pos2::new(h_rect.left() + 8.0, h_rect.center().y),
                                root_exp,
                                theme::TEXT_PRIMARY,
                            );
                            ui.painter().text(
                                Pos2::new(h_rect.left() + 20.0, h_rect.center().y),
                                Align2::LEFT_CENTER,
                                &root_name,
                                FontId::proportional(12.8),
                                theme::TEXT_BRIGHT,
                            );
                            if h_resp.clicked() {
                                self.selected_path = Some(root.clone());
                                if root_exp {
                                    self.expanded_dirs.remove(&root);
                                } else {
                                    self.expanded_dirs.insert(root.clone());
                                }
                            }
                            let root_ctx_path = root.clone();
                            h_resp.context_menu(|ui| {
                                ui.set_min_width(160.0);
                                if ui.button("New File").clicked() {
                                    self.start_pending(
                                        PendingAction::NewFile(root_ctx_path.clone()),
                                        String::new(),
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("New Folder").clicked() {
                                    self.start_pending(
                                        PendingAction::NewFolder(root_ctx_path.clone()),
                                        String::new(),
                                    );
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        self.clipboard.is_some(),
                                        egui::Button::new("Paste"),
                                    )
                                    .clicked()
                                {
                                    self.paste_into(&root_ctx_path);
                                    ui.close_menu();
                                }
                                if ui.button("Open in Terminal").clicked() {
                                    self.terminal.set_cwd(&root_ctx_path);
                                    self.terminal.open = true;
                                    ui.close_menu();
                                }
                            });
                            if root_exp {
                                egui::ScrollArea::vertical()
                                    .id_salt("explorer_tree")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        self.draw_tree(ui, &root, 1);
                                        let rem = ui.available_size();
                                        if rem.y > 0.0 {
                                            let (_, empty_resp) = ui.allocate_exact_size(
                                                Vec2::new(rem.x.max(10.0), rem.y),
                                                Sense::click(),
                                            );
                                            if empty_resp.clicked() {
                                                self.selected_path = None;
                                            }
                                            let root_empty = root.clone();
                                            empty_resp.context_menu(|ui| {
                                                ui.set_min_width(160.0);
                                                if ui.button("New File").clicked() {
                                                    self.start_pending(
                                                        PendingAction::NewFile(root_empty.clone()),
                                                        String::new(),
                                                    );
                                                    ui.close_menu();
                                                }
                                                if ui.button("New Folder").clicked() {
                                                    self.start_pending(
                                                        PendingAction::NewFolder(
                                                            root_empty.clone(),
                                                        ),
                                                        String::new(),
                                                    );
                                                    ui.close_menu();
                                                }
                                                ui.separator();
                                                if ui
                                                    .add_enabled(
                                                        self.clipboard.is_some(),
                                                        egui::Button::new("Paste"),
                                                    )
                                                    .clicked()
                                                {
                                                    self.paste_into(&root_empty);
                                                    ui.close_menu();
                                                }
                                            });
                                        }
                                    });
                            }
                        } else {
                            ui.add_space(6.0);
                            Frame::none()
                                .inner_margin(Margin::symmetric(6.0, 0.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("You have not yet opened a folder.")
                                            .size(12.5)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(12.0);
                                    let open_folder_btn = egui::Button::new(
                                        RichText::new("Open Folder")
                                            .size(12.5)
                                            .color(Color32::WHITE),
                                    )
                                    .fill(theme::ACCENT_BLUE)
                                    .rounding(Rounding::same(3.0));
                                    if ui
                                        .add_sized([ui.available_width(), 28.0], open_folder_btn)
                                        .clicked()
                                    {
                                        self.open_folder_dialog(ctx);
                                    }
                                    ui.add_space(6.0);
                                    let open_file_btn = egui::Button::new(
                                        RichText::new("Open File")
                                            .size(12.5)
                                            .color(theme::TEXT_PRIMARY),
                                    )
                                    .fill(theme::BG_HOVER)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                                    .rounding(Rounding::same(3.0));
                                    if ui
                                        .add_sized([ui.available_width(), 28.0], open_file_btn)
                                        .clicked()
                                    {
                                        self.open_file_dialog();
                                    }
                                });
                        }
                    });
            },
        );
    }

    fn draw_search_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        Frame::none()
            .inner_margin(Margin::symmetric(8.0, 2.0))
            .show(ui, |ui| {
                let mut trigger_search = false;

                // Search + Replace toggle chevron + inline toggle buttons (exact VS Code layout)
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    let (ch_rect, ch_resp) =
                        ui.allocate_exact_size(Vec2::new(16.0, 26.0), Sense::click());
                    if ch_resp.hovered() {
                        ui.painter()
                            .rect_filled(ch_rect, Rounding::same(3.0), theme::BG_HOVER);
                    }
                    icons::draw_chevron(
                        ui,
                        ch_rect.center(),
                        self.search_show_replace,
                        theme::TEXT_MUTED,
                    );
                    if ch_resp.on_hover_text("Toggle Replace").clicked() {
                        self.search_show_replace = !self.search_show_replace;
                    }

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 5.0);
                        let box_w = ui.available_width();

                        // Search box with inline Aa / ab / .* toggles
                        let s_rect =
                            Rect::from_min_size(ui.cursor().left_top(), Vec2::new(box_w, 26.0));
                        ui.painter()
                            .rect_filled(s_rect, Rounding::same(3.0), theme::BG_INPUT);
                        ui.painter().rect_stroke(
                            s_rect,
                            Rounding::same(3.0),
                            Stroke::new(1.0_f32, theme::BORDER_STRONG),
                        );
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(s_rect.shrink2(Vec2::new(6.0, 2.0))),
                            |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    let input_w = (ui.available_width() - 62.0).max(40.0);
                                    let resp = ui.add_sized(
                                        [input_w, 20.0],
                                        egui::TextEdit::singleline(&mut self.search_query)
                                            .hint_text("Search")
                                            .frame(false),
                                    );
                                    if resp.changed() && self.search_query.is_empty() {
                                        self.search_results.clear();
                                    }
                                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        trigger_search = true;
                                    }

                                    // Inline Aa / ab toggles
                                    let toggle_pill = |ui: &mut egui::Ui,
                                                       label: &str,
                                                       active: bool,
                                                       tip: &str|
                                     -> bool {
                                        let (r, br) = ui.allocate_exact_size(
                                            Vec2::new(20.0, 18.0),
                                            Sense::click(),
                                        );
                                        if active {
                                            ui.painter().rect_filled(
                                                r,
                                                Rounding::same(2.0),
                                                Color32::from_rgba_unmultiplied(56, 152, 218, 90),
                                            );
                                            ui.painter().rect_stroke(
                                                r,
                                                Rounding::same(2.0),
                                                Stroke::new(1.0_f32, theme::ACCENT_BLUE),
                                            );
                                        } else if br.hovered() {
                                            ui.painter().rect_filled(
                                                r,
                                                Rounding::same(2.0),
                                                theme::BG_HOVER,
                                            );
                                        }
                                        ui.painter().text(
                                            r.center(),
                                            Align2::CENTER_CENTER,
                                            label,
                                            FontId::proportional(10.5),
                                            if active {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            },
                                        );
                                        br.on_hover_text(tip).clicked()
                                    };
                                    if toggle_pill(
                                        ui,
                                        "Aa",
                                        self.search_case_sensitive,
                                        "Match Case",
                                    ) {
                                        self.search_case_sensitive = !self.search_case_sensitive;
                                        trigger_search = true;
                                    }
                                    if toggle_pill(
                                        ui,
                                        "ab",
                                        self.search_whole_word,
                                        "Match Whole Word",
                                    ) {
                                        self.search_whole_word = !self.search_whole_word;
                                        trigger_search = true;
                                    }
                                    let _ = toggle_pill(ui, ".*", false, "Substring search");
                                });
                            },
                        );

                        // Replace box (collapsible)
                        if self.search_show_replace {
                            let r_row =
                                Rect::from_min_size(ui.cursor().left_top(), Vec2::new(box_w, 26.0));
                            let r_box_w = (box_w - 26.0).max(60.0);
                            let r_rect =
                                Rect::from_min_size(r_row.left_top(), Vec2::new(r_box_w, 26.0));
                            ui.painter()
                                .rect_filled(r_rect, Rounding::same(3.0), theme::BG_INPUT);
                            ui.painter().rect_stroke(
                                r_rect,
                                Rounding::same(3.0),
                                Stroke::new(1.0_f32, theme::BORDER_STRONG),
                            );
                            ui.allocate_new_ui(
                                egui::UiBuilder::new()
                                    .max_rect(r_rect.shrink2(Vec2::new(6.0, 2.0))),
                                |ui| {
                                    ui.horizontal_centered(|ui| {
                                        let input_w = (ui.available_width() - 24.0).max(30.0);
                                        ui.add_sized(
                                            [input_w, 20.0],
                                            egui::TextEdit::singleline(&mut self.search_replace)
                                                .hint_text("Replace")
                                                .frame(false),
                                        );
                                        let (ab_r, ab_resp) = ui.allocate_exact_size(
                                            Vec2::new(20.0, 18.0),
                                            Sense::click(),
                                        );
                                        if self.search_preserve_case {
                                            ui.painter().rect_filled(
                                                ab_r,
                                                Rounding::same(2.0),
                                                theme::BG_SELECTED,
                                            );
                                        }
                                        ui.painter().text(
                                            ab_r.center(),
                                            Align2::CENTER_CENTER,
                                            "AB",
                                            FontId::proportional(10.0),
                                            if self.search_preserve_case {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            },
                                        );
                                        if ab_resp.on_hover_text("Preserve Case").clicked() {
                                            self.search_preserve_case = !self.search_preserve_case;
                                        }
                                    });
                                },
                            );

                            let ra_rect = Rect::from_min_size(
                                Pos2::new(r_rect.right() + 4.0, r_row.top() + 2.0),
                                Vec2::splat(22.0),
                            );
                            let ra_resp =
                                ui.interact(ra_rect, Id::new("search_replace_all"), Sense::click());
                            if ra_resp.hovered() {
                                ui.painter().rect_filled(
                                    ra_rect,
                                    Rounding::same(3.0),
                                    theme::BG_HOVER,
                                );
                            }
                            icons::draw_check_icon(
                                ui,
                                ra_rect.center(),
                                if ra_resp.hovered() {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_MUTED
                                },
                            );
                            if ra_resp.on_hover_text("Replace All in Results").clicked() {
                                self.replace_all_in_files(ctx);
                            }
                            ui.allocate_exact_size(Vec2::new(box_w, 26.0), Sense::hover());
                        }

                        // '...' Toggle Search Details (files to include / exclude)
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if Self::small_icon_btn(
                                    ui,
                                    "Toggle Search Details",
                                    icons::draw_dots_icon,
                                ) {
                                    self.search_show_filters = !self.search_show_filters;
                                }
                            });
                        });

                        if self.search_show_filters {
                            ui.label(
                                RichText::new("files to include")
                                    .size(10.5)
                                    .color(theme::TEXT_MUTED),
                            );
                            let ir = ui.add_sized(
                                [box_w, 22.0],
                                egui::TextEdit::singleline(&mut self.search_include)
                                    .hint_text("e.g. *.py"),
                            );
                            if ir.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                trigger_search = true;
                            }
                            ui.label(
                                RichText::new("files to exclude")
                                    .size(10.5)
                                    .color(theme::TEXT_MUTED),
                            );
                            let er = ui.add_sized(
                                [box_w, 22.0],
                                egui::TextEdit::singleline(&mut self.search_exclude)
                                    .hint_text("e.g. *.pyc, dist"),
                            );
                            if er.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                trigger_search = true;
                            }
                        }
                    });
                });

                if trigger_search {
                    self.start_search(ctx);
                }

                ui.add_space(4.0);
                if self.root_folder.is_none() {
                    ui.label(
                        RichText::new("Open a folder to search across files.")
                            .size(11.8)
                            .color(theme::TEXT_DIM),
                    );
                    return;
                }

                if self.search_busy {
                    ui.label(
                        RichText::new("Searching...")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    );
                    return;
                }

                if self.search_results.is_empty() {
                    if !self.search_query.is_empty() {
                        ui.label(
                            RichText::new("No results found.")
                                .size(11.8)
                                .color(theme::TEXT_DIM),
                        );
                    }
                    return;
                }

                // Group results by file (exact VS Code tree)
                let mut grouped: Vec<(PathBuf, Vec<(usize, String)>)> = Vec::new();
                for m in &self.search_results {
                    if let Some((_, list)) = grouped.iter_mut().find(|(p, _)| p == &m.path) {
                        list.push((m.line, m.snippet.clone()));
                    } else {
                        grouped.push((m.path.clone(), vec![(m.line, m.snippet.clone())]));
                    }
                }
                ui.label(
                    RichText::new(format!(
                        "{} results in {} files",
                        self.search_results.len(),
                        grouped.len()
                    ))
                    .size(11.2)
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);

                let mut jump: Option<(PathBuf, usize)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("search_results_grouped")
                    .show(ui, |ui| {
                        for (path, hits) in grouped {
                            let collapsed = self.search_collapsed_files.contains(&path);
                            let fname = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let parent_rel = self
                                .root_folder
                                .as_ref()
                                .and_then(|r| path.parent().and_then(|p| p.strip_prefix(r).ok()))
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_default();

                            let (fr, fresp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 22.0),
                                Sense::click(),
                            );
                            if fresp.hovered() {
                                ui.painter()
                                    .rect_filled(fr, Rounding::same(3.0), theme::BG_HOVER);
                            }
                            icons::draw_chevron(
                                ui,
                                Pos2::new(fr.left() + 8.0, fr.center().y),
                                !collapsed,
                                theme::TEXT_MUTED,
                            );
                            icons::draw_file_type_icon(
                                ui,
                                Pos2::new(fr.left() + 21.0, fr.center().y),
                                &path,
                            );
                            ui.painter().text(
                                Pos2::new(fr.left() + 33.0, fr.center().y),
                                Align2::LEFT_CENTER,
                                &fname,
                                FontId::proportional(12.2),
                                theme::TEXT_PRIMARY,
                            );
                            if !parent_rel.is_empty() {
                                let name_w = fname.len() as f32 * 6.8 + 40.0;
                                ui.painter().text(
                                    Pos2::new(fr.left() + name_w, fr.center().y),
                                    Align2::LEFT_CENTER,
                                    &parent_rel,
                                    FontId::proportional(10.5),
                                    theme::TEXT_DIM,
                                );
                            }
                            // Count pill badge
                            let badge_r = Rect::from_center_size(
                                Pos2::new(fr.right() - 12.0, fr.center().y),
                                Vec2::new(20.0, 15.0),
                            );
                            ui.painter().rect_filled(
                                badge_r,
                                Rounding::same(7.5),
                                Color32::from_rgb(60, 60, 52),
                            );
                            ui.painter().text(
                                badge_r.center(),
                                Align2::CENTER_CENTER,
                                hits.len().to_string(),
                                FontId::proportional(10.0),
                                theme::TEXT_BRIGHT,
                            );
                            if fresp.clicked() {
                                if collapsed {
                                    self.search_collapsed_files.remove(&path);
                                } else {
                                    self.search_collapsed_files.insert(path.clone());
                                }
                            }

                            if !collapsed {
                                for (ln, snip) in hits {
                                    let (lr, lresp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 20.0),
                                        Sense::click(),
                                    );
                                    if lresp.hovered() {
                                        ui.painter().rect_filled(
                                            lr,
                                            Rounding::same(3.0),
                                            theme::BG_HOVER,
                                        );
                                    }
                                    ui.painter().text(
                                        Pos2::new(lr.left() + 30.0, lr.center().y),
                                        Align2::LEFT_CENTER,
                                        snip,
                                        FontId::monospace(11.0),
                                        theme::TEXT_MUTED,
                                    );
                                    if lresp.on_hover_text(format!("Line {ln}")).clicked() {
                                        jump = Some((path.clone(), ln));
                                    }
                                }
                            }
                        }
                    });
                if let Some((p, ln)) = jump {
                    self.load_file(&p);
                    self.pending_jump_line = Some(ln);
                }
            });
    }

    fn draw_git_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let warm_btn_bg = Color32::from_rgb(93, 91, 78);
        let warm_btn_text = Color32::from_rgb(240, 240, 234);

        let Some(root) = self.root_folder.clone() else {
            Frame::none()
                .inner_margin(Margin::symmetric(14.0, 6.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Open a folder to use Source Control.")
                            .size(12.2)
                            .color(theme::TEXT_MUTED),
                    );
                });
            return;
        };

        // No Git repository state (exact Image 2 clone!)
        if !self.git.has_repo {
            Frame::none()
                .inner_margin(Margin::symmetric(14.0, 4.0))
                .show(ui, |ui| {
                    if self.git.busy {
                        ui.label(
                            RichText::new("Checking repository...")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                        return;
                    }
                    ui.label(
                        RichText::new(
                            "The folder currently open doesn't have a Git repository. You can initialize a repository which will enable source control features powered by Git.",
                        )
                        .size(12.2)
                        .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(12.0);
                    let init_btn = egui::Button::new(
                        RichText::new("Initialize Repository")
                            .size(12.5)
                            .color(warm_btn_text),
                    )
                    .fill(warm_btn_bg)
                    .rounding(Rounding::same(3.0));
                    if ui
                        .add_sized([ui.available_width(), 28.0], init_btn)
                        .clicked()
                    {
                        self.run_git_action(
                            ctx,
                            vec![vec!["init".to_string()]],
                            "Initialized Git repository".to_string(),
                        );
                    }
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(
                            "To learn more about how to use Git and source control, check the official Git docs.",
                        )
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "You can directly publish this folder to a GitHub repository. Once published, you'll have access to source control features powered by Git and GitHub.",
                        )
                        .size(12.0)
                        .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(12.0);
                    let (pb_rect, pb_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 28.0),
                        Sense::click(),
                    );
                    ui.painter().rect_filled(
                        pb_rect,
                        Rounding::same(3.0),
                        if pb_resp.hovered() {
                            Color32::from_rgb(108, 106, 92)
                        } else {
                            warm_btn_bg
                        },
                    );
                    icons::draw_github_icon(
                        ui,
                        Pos2::new(pb_rect.center().x - 56.0, pb_rect.center().y),
                        warm_btn_text,
                    );
                    ui.painter().text(
                        Pos2::new(pb_rect.center().x + 8.0, pb_rect.center().y),
                        Align2::CENTER_CENTER,
                        "Publish to GitHub",
                        FontId::proportional(12.3),
                        warm_btn_text,
                    );
                    if pb_resp.clicked() {
                        self.show_toast("Initialize a repo first or run `gh repo create` in Terminal");
                    }
                });
            return;
        }

        // Active Git Repository state — strictly disjoint clipped rects + resizable Graph!
        let avail_rect = ui.available_rect_before_wrap();
        let min_changes_h = 185.0_f32;
        let max_graph_h = (avail_rect.height() - min_changes_h).max(24.0);
        let graph_h = if self.git.graph_open {
            self.git
                .graph_height
                .clamp(80.0, max_graph_h)
                .min(avail_rect.height() - 24.0)
        } else {
            24.0
        };
        let split_y = (avail_rect.bottom() - graph_h).max(avail_rect.top() + 24.0);
        let top_rect = Rect::from_min_max(
            avail_rect.left_top(),
            Pos2::new(avail_rect.right(), split_y),
        );
        let graph_rect = Rect::from_min_max(
            Pos2::new(avail_rect.left(), split_y),
            avail_rect.right_bottom(),
        );

        // Top disjoint region: Changes + empty commit input + Commit + nested Changes (N)
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(top_rect), |ui| {
            ui.set_clip_rect(top_rect);
            // 'v Changes' outer section
            let (ch_r, ch_resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
            if ch_resp.hovered() {
                ui.painter()
                    .rect_filled(ch_r, Rounding::ZERO, theme::BG_HOVER);
            }
            icons::draw_chevron(
                ui,
                Pos2::new(ch_r.left() + 12.0, ch_r.center().y),
                self.git.changes_open,
                theme::TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(ch_r.left() + 24.0, ch_r.center().y),
                Align2::LEFT_CENTER,
                "Changes",
                FontId::proportional(12.2),
                theme::TEXT_BRIGHT,
            );
            if ch_resp.clicked() {
                self.git.changes_open = !self.git.changes_open;
            }

            if self.git.changes_open {
                let box_w = (top_rect.width() - 20.0).max(60.0);
                Frame::none()
                    .inner_margin(Margin::symmetric(10.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_max_width(box_w);
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 6.0);

                        // Clean vertically-centered empty commit message box (fixed width, clipped text!)
                        let commit_box_id = Id::new("git_commit_msg_box");
                        let c_has_focus = ui.memory(|m| m.has_focus(commit_box_id));
                        let (c_rect, _) =
                            ui.allocate_exact_size(Vec2::new(box_w, 28.0), Sense::hover());
                        ui.painter()
                            .rect_filled(c_rect, Rounding::same(4.0), theme::BG_INPUT);
                        ui.painter().rect_stroke(
                            c_rect,
                            Rounding::same(4.0),
                            Stroke::new(
                                1.0_f32,
                                if c_has_focus {
                                    theme::ACCENT_BLUE
                                } else {
                                    theme::BORDER_STRONG
                                },
                            ),
                        );
                        let inner_c = Rect::from_min_max(
                            Pos2::new(c_rect.left() + 8.0, c_rect.top() + 2.0),
                            Pos2::new(c_rect.right() - 30.0, c_rect.bottom() - 2.0),
                        );
                        let mut sub_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(inner_c)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        sub_ui.set_clip_rect(inner_c);
                        let msg_resp = sub_ui.add_sized(
                            [inner_c.width().max(20.0), 18.0],
                            egui::TextEdit::singleline(&mut self.git.commit_msg)
                                .id(commit_box_id)
                                .desired_width(inner_c.width().max(20.0))
                                .clip_text(true)
                                .frame(false),
                        );
                        let ctrl_enter = msg_resp.has_focus()
                            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Enter));

                        // AI Generate Commit button (or rotating circular loader while generating)
                        let ai_r = Rect::from_center_size(
                            Pos2::new(c_rect.right() - 14.0, c_rect.center().y),
                            Vec2::splat(22.0),
                        );
                        if self.git.ai_generating {
                            let t = ctx.input(|i| i.time) as f32;
                            ui.painter().rect_filled(
                                ai_r,
                                Rounding::same(4.0),
                                Color32::from_rgb(60, 60, 52),
                            );
                            icons::draw_spinner(
                                ui,
                                ai_r.center(),
                                6.0,
                                t * 5.2,
                                self.settings.accent_color(),
                            );
                            ctx.request_repaint();
                        } else {
                            let ai_resp = ui.interact(
                                ai_r,
                                Id::new("git_ai_generate_commit"),
                                Sense::click(),
                            );
                            ui.painter().rect_filled(
                                ai_r,
                                Rounding::same(4.0),
                                if ai_resp.hovered() {
                                    Color32::from_rgb(88, 88, 76)
                                } else {
                                    Color32::from_rgb(66, 66, 57)
                                },
                            );
                            icons::draw_sparkle_icon(
                                ui,
                                ai_r.center(),
                                if ai_resp.hovered() {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_PRIMARY
                                },
                            );
                            if ai_resp
                                .on_hover_text("Generate Commit Message with AI")
                                .clicked()
                            {
                                self.generate_commit_msg(ctx);
                            }
                        }

                        let (cb_rect, cb_resp) =
                            ui.allocate_exact_size(Vec2::new(box_w, 28.0), Sense::click());
                        ui.painter().rect_filled(
                            cb_rect,
                            Rounding::same(3.0),
                            if cb_resp.hovered() {
                                Color32::from_rgb(108, 106, 92)
                            } else {
                                warm_btn_bg
                            },
                        );
                        icons::draw_check_icon(
                            ui,
                            Pos2::new(cb_rect.center().x - 28.0, cb_rect.center().y),
                            warm_btn_text,
                        );
                        ui.painter().text(
                            Pos2::new(cb_rect.center().x + 6.0, cb_rect.center().y),
                            Align2::CENTER_CENTER,
                            "Commit",
                            FontId::proportional(12.5),
                            warm_btn_text,
                        );
                        if (cb_resp.clicked() || ctrl_enter)
                            && !self.git.commit_msg.trim().is_empty()
                        {
                            let msg = self.git.commit_msg.trim().to_string();
                            self.git.commit_msg.clear();
                            self.run_git_action(
                                ctx,
                                vec![
                                    vec!["add".to_string(), "-A".to_string()],
                                    vec!["commit".to_string(), "-m".to_string(), msg],
                                ],
                                "Committed changes".to_string(),
                            );
                        }
                        ui.add_space(6.0);

                        // Nested 'v Changes (N)' row
                        let (nc_r, nc_resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 22.0),
                            Sense::click(),
                        );
                        if nc_resp.hovered() {
                            ui.painter()
                                .rect_filled(nc_r, Rounding::same(3.0), theme::BG_HOVER);
                        }
                        icons::draw_chevron(
                            ui,
                            Pos2::new(nc_r.left() + 8.0, nc_r.center().y),
                            self.git.nested_changes_open,
                            theme::TEXT_MUTED,
                        );
                        ui.painter().text(
                            Pos2::new(nc_r.left() + 20.0, nc_r.center().y),
                            Align2::LEFT_CENTER,
                            "Changes",
                            FontId::proportional(12.0),
                            theme::TEXT_PRIMARY,
                        );
                        let badge_r = Rect::from_center_size(
                            Pos2::new(nc_r.right() - 12.0, nc_r.center().y),
                            Vec2::new(20.0, 16.0),
                        );
                        ui.painter().rect_filled(
                            badge_r,
                            Rounding::same(8.0),
                            Color32::from_rgb(66, 66, 56),
                        );
                        ui.painter().text(
                            badge_r.center(),
                            Align2::CENTER_CENTER,
                            self.git.entries.len().to_string(),
                            FontId::proportional(10.0),
                            theme::TEXT_BRIGHT,
                        );
                        if nc_resp.clicked() {
                            self.git.nested_changes_open = !self.git.nested_changes_open;
                        }

                        if self.git.nested_changes_open {
                            let files: Vec<(String, String)> = self
                                .git
                                .entries
                                .iter()
                                .map(|e| (e.code.clone(), e.file.clone()))
                                .collect();
                            let mut stage_file: Option<String> = None;
                            let mut discard_file: Option<String> = None;
                            let mut diff_file: Option<(String, String)> = None;
                            let mut open_editor_file: Option<PathBuf> = None;
                            egui::ScrollArea::vertical()
                                .id_salt("git_entries")
                                .show(ui, |ui| {
                                    for (code, file) in files {
                                        let badge_col = match code.as_str() {
                                            "M" => theme::ACCENT_YELLOW,
                                            "A" | "U" | "??" => theme::ACCENT_GREEN,
                                            "D" => theme::ACCENT_RED,
                                            _ => theme::TEXT_MUTED,
                                        };
                                        let p = root.join(&file);
                                        let fname = p
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| file.clone());
                                        let parent = p
                                            .parent()
                                            .and_then(|pr| pr.strip_prefix(&root).ok())
                                            .map(|pr| pr.to_string_lossy().to_string())
                                            .unwrap_or_default();

                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 22.0),
                                            Sense::click(),
                                        );
                                        let row_hovered =
                                            resp.hovered() || ui.rect_contains_pointer(r);
                                        if row_hovered {
                                            ui.painter().rect_filled(
                                                r,
                                                Rounding::same(3.0),
                                                theme::BG_HOVER,
                                            );
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let text_right = if row_hovered {
                                            r.right() - 62.0
                                        } else {
                                            r.right() - 24.0
                                        };
                                        let text_clip = Rect::from_min_max(
                                            r.left_top(),
                                            Pos2::new(text_right.max(r.left() + 40.0), r.bottom()),
                                        )
                                        .intersect(ui.clip_rect());

                                        icons::draw_file_type_icon(
                                            ui,
                                            Pos2::new(r.left() + 18.0, r.center().y),
                                            &p,
                                        );
                                        let name_galley = ui.painter().layout_no_wrap(
                                            fname.clone(),
                                            FontId::proportional(12.2),
                                            theme::TEXT_PRIMARY,
                                        );
                                        let name_w = name_galley.size().x;
                                        ui.painter().with_clip_rect(text_clip).galley(
                                            Pos2::new(
                                                r.left() + 31.0,
                                                r.center().y - name_galley.size().y * 0.5,
                                            ),
                                            name_galley,
                                            theme::TEXT_PRIMARY,
                                        );
                                        if !parent.is_empty() {
                                            let off = 37.0 + name_w;
                                            ui.painter().with_clip_rect(text_clip).text(
                                                Pos2::new(r.left() + off, r.center().y),
                                                Align2::LEFT_CENTER,
                                                &parent,
                                                FontId::proportional(10.8),
                                                theme::TEXT_DIM,
                                            );
                                        }
                                        ui.painter().text(
                                            Pos2::new(r.right() - 10.0, r.center().y),
                                            Align2::CENTER_CENTER,
                                            &code,
                                            FontId::proportional(11.0),
                                            badge_col,
                                        );
                                        let mut action_clicked = false;
                                        if row_hovered {
                                            let st_r = Rect::from_center_size(
                                                Pos2::new(r.right() - 28.0, r.center().y),
                                                Vec2::splat(16.0),
                                            );
                                            let st_resp = ui.interact(
                                                st_r,
                                                Id::new(("git_stage", &file)),
                                                Sense::click(),
                                            );
                                            icons::draw_plus_icon(
                                                ui,
                                                st_r.center(),
                                                if st_resp.hovered() {
                                                    theme::TEXT_BRIGHT
                                                } else {
                                                    theme::TEXT_MUTED
                                                },
                                            );
                                            if st_resp.on_hover_text("Stage Changes").clicked() {
                                                stage_file = Some(file.clone());
                                                action_clicked = true;
                                            }
                                            let dc_r = Rect::from_center_size(
                                                Pos2::new(r.right() - 48.0, r.center().y),
                                                Vec2::splat(16.0),
                                            );
                                            let dc_resp = ui.interact(
                                                dc_r,
                                                Id::new(("git_disc", &file)),
                                                Sense::click(),
                                            );
                                            icons::draw_undo_icon(
                                                ui,
                                                dc_r.center(),
                                                if dc_resp.hovered() {
                                                    theme::ACCENT_RED
                                                } else {
                                                    theme::TEXT_MUTED
                                                },
                                            );
                                            if dc_resp.on_hover_text("Discard Changes").clicked() {
                                                discard_file = Some(file.clone());
                                                action_clicked = true;
                                            }
                                        }
                                        let row_clicked = resp.clicked();
                                        resp.context_menu(|ui| {
                                            ui.set_min_width(145.0);
                                            if ui.button("Open Changes").clicked() {
                                                diff_file = Some((file.clone(), code.clone()));
                                                ui.close_menu();
                                            }
                                            if p.is_file() && ui.button("Open File").clicked() {
                                                open_editor_file = Some(p.clone());
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            if ui.button("Stage Changes").clicked() {
                                                stage_file = Some(file.clone());
                                                ui.close_menu();
                                            }
                                            if ui.button("Discard Changes").clicked() {
                                                discard_file = Some(file.clone());
                                                ui.close_menu();
                                            }
                                        });
                                        if row_clicked && !action_clicked {
                                            diff_file = Some((file.clone(), code.clone()));
                                        }
                                    }
                                });
                            if let Some((f, st)) = diff_file {
                                self.open_working_diff(ctx, f, st);
                            }
                            if let Some(p) = open_editor_file {
                                self.load_file(&p);
                            }
                            if let Some(f) = stage_file {
                                self.run_git_action(
                                    ctx,
                                    vec![vec!["add".to_string(), f]],
                                    "Staged file".to_string(),
                                );
                            }
                            if let Some(f) = discard_file {
                                self.run_git_action(
                                    ctx,
                                    vec![vec!["restore".to_string(), f]],
                                    "Discarded changes".to_string(),
                                );
                            }
                        }
                    });
            }
        });

        // Bottom disjoint region: resizable Graph section (cannot overlap Commit or Changes!)
        if self.git.graph_open {
            let drag_bar = Rect::from_min_max(
                Pos2::new(graph_rect.left(), graph_rect.top() - 3.0),
                Pos2::new(graph_rect.right(), graph_rect.top() + 3.0),
            );
            let drag_resp = ui.interact(drag_bar, Id::new("git_graph_resize"), Sense::drag());
            if drag_resp.hovered() || drag_resp.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if drag_resp.dragged() {
                let dy = drag_resp.drag_delta().y;
                self.git.graph_height = (self.git.graph_height - dy).clamp(80.0, max_graph_h);
            }
        }

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(graph_rect), |ui| {
            ui.set_clip_rect(graph_rect);
            let (gr, gresp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 26.0),
                Sense::click(),
            );
            draw_single_border_line(ui.painter(), gr.left_top(), gr.right_top(), theme::BORDER);
            if gresp.hovered() {
                ui.painter().rect_filled(
                    gr,
                    if self.git.graph_open {
                        Rounding::ZERO
                    } else {
                        Rounding {
                            nw: 0.0,
                            ne: 0.0,
                            sw: 7.0,
                            se: 7.0,
                        }
                    },
                    theme::BG_HOVER,
                );
            }
            icons::draw_chevron(
                ui,
                Pos2::new(gr.left() + 12.0, gr.center().y),
                self.git.graph_open,
                theme::TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(gr.left() + 24.0, gr.center().y),
                Align2::LEFT_CENTER,
                "Graph",
                FontId::proportional(12.2),
                theme::TEXT_BRIGHT,
            );
            let ref_r = Rect::from_center_size(
                Pos2::new(gr.right() - 16.0, gr.center().y),
                Vec2::splat(18.0),
            );
            let ref_resp = ui.interact(ref_r, Id::new("git_graph_refresh"), Sense::click());
            if ref_resp.hovered() {
                ui.painter()
                    .rect_filled(ref_r, Rounding::same(3.0), theme::BG_SELECTED);
            }
            icons::draw_toolbar_refresh(
                ui,
                ref_r.center(),
                if ref_resp.hovered() {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_MUTED
                },
            );
            let mut do_refresh = false;
            if ref_resp.on_hover_text("Refresh Graph").clicked() {
                do_refresh = true;
            }
            if let Some(br) = &self.git.branch {
                let br_x = gr.right() - 32.0;
                let br_gal = ui.painter().layout_no_wrap(
                    br.clone(),
                    FontId::proportional(11.0),
                    theme::TEXT_DIM,
                );
                let br_w = br_gal.size().x;
                ui.painter().galley(
                    Pos2::new(br_x - br_w, gr.center().y - br_gal.size().y * 0.5),
                    br_gal,
                    theme::TEXT_DIM,
                );
                icons::draw_branch_target_icon(
                    ui,
                    Pos2::new(br_x - br_w - 9.0, gr.center().y),
                    theme::TEXT_DIM,
                );
            }
            if do_refresh {
                self.refresh_git(ctx);
            } else if gresp.clicked() {
                self.git.graph_open = !self.git.graph_open;
            }

            if self.git.graph_open {
                let mut toggle_commit: Option<String> = None;
                let mut copy_hash: Option<String> = None;
                let mut open_commit_diff: Option<(String, String, String)> = None;
                let commit_count = self.git.commits.len();
                let lane_x_offset = 14.0_f32;
                let branch_pill_bg = Color32::from_rgb(76, 154, 240);
                let branch_pill_fg = Color32::from_rgb(20, 26, 36);
                let graph_blue = Color32::from_rgb(92, 168, 250);

                Frame::none()
                    .inner_margin(Margin {
                        left: 4.0,
                        right: 6.0,
                        top: 4.0,
                        bottom: 6.0,
                    })
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("git_graph_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if commit_count == 0 {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(
                                                "The selected source control provider does not have any source control history items.",
                                            )
                                            .size(11.6)
                                            .color(theme::TEXT_MUTED),
                                        );
                                    });
                                } else {
                                    for (idx, c) in self.git.commits.iter().enumerate() {
                                        let is_expanded =
                                            self.git.expanded_commits.contains(&c.hash);
                                        let has_prev = idx > 0;
                                        let has_next = idx + 1 < commit_count;
                                        let row_w = ui.available_width();
                                        let (rr, resp) = ui.allocate_exact_size(
                                            Vec2::new(row_w, 24.0),
                                            Sense::click(),
                                        );
                                        let row_hovered =
                                            resp.hovered() || ui.rect_contains_pointer(rr);
                                        if row_hovered {
                                            ui.painter().rect_filled(
                                                rr,
                                                Rounding::same(3.0),
                                                Color32::from_rgb(72, 71, 56),
                                            );
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        } else if is_expanded {
                                            ui.painter().rect_filled(
                                                rr,
                                                Rounding::same(3.0),
                                                Color32::from_rgba_unmultiplied(92, 168, 250, 22),
                                            );
                                        }

                                        // Graph vertical line + ring node
                                        let nx = rr.left() + lane_x_offset;
                                        let ny = rr.center().y;
                                        if has_prev {
                                            ui.painter().line_segment(
                                                [Pos2::new(nx, rr.top()), Pos2::new(nx, ny - 5.0)],
                                                Stroke::new(1.5_f32, graph_blue),
                                            );
                                        }
                                        if has_next || is_expanded {
                                            ui.painter().line_segment(
                                                [
                                                    Pos2::new(nx, ny + 5.0),
                                                    Pos2::new(nx, rr.bottom()),
                                                ],
                                                Stroke::new(1.5_f32, graph_blue),
                                            );
                                        }
                                        if idx == 0 {
                                            ui.painter().circle_filled(
                                                Pos2::new(nx, ny),
                                                4.8,
                                                graph_blue,
                                            );
                                            ui.painter().circle_filled(
                                                Pos2::new(nx, ny),
                                                2.2,
                                                Color32::from_rgb(200, 228, 255),
                                            );
                                        } else {
                                            ui.painter().circle_filled(
                                                Pos2::new(nx, ny),
                                                4.0,
                                                theme::BG_SIDEBAR,
                                            );
                                            ui.painter().circle_stroke(
                                                Pos2::new(nx, ny),
                                                4.0,
                                                Stroke::new(1.6_f32, graph_blue),
                                            );
                                        }

                                        // Right-aligned copy icon (on hover) + branch pill
                                        let mut right_edge = rr.right() - 4.0;
                                        let mut copy_clicked = false;
                                        if row_hovered {
                                            let cp_r = Rect::from_center_size(
                                                Pos2::new(right_edge - 9.0, ny),
                                                Vec2::splat(16.0),
                                            );
                                            let cp_resp = ui.interact(
                                                cp_r,
                                                Id::new(("git_cp_hash", &c.hash)),
                                                Sense::click(),
                                            );
                                            if cp_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    cp_r,
                                                    Rounding::same(3.0),
                                                    theme::BG_SELECTED,
                                                );
                                            }
                                            icons::draw_copy_icon(
                                                ui,
                                                cp_r.center(),
                                                if cp_resp.hovered() {
                                                    theme::TEXT_BRIGHT
                                                } else {
                                                    theme::TEXT_PRIMARY
                                                },
                                            );
                                            if cp_resp.on_hover_text("Copy Commit Hash").clicked() {
                                                copy_hash = Some(c.hash.clone());
                                                copy_clicked = true;
                                            }
                                            right_edge -= 22.0;
                                        }
                                        if let Some(first_ref) = c.refs.first() {
                                            let ref_gal = ui.painter().layout_no_wrap(
                                                first_ref.clone(),
                                                FontId::proportional(10.6),
                                                branch_pill_fg,
                                            );
                                            let pill_w = (ref_gal.size().x + 22.0).max(40.0);
                                            let pill_r = Rect::from_min_max(
                                                Pos2::new(right_edge - pill_w, ny - 8.5),
                                                Pos2::new(right_edge, ny + 8.5),
                                            );
                                            ui.painter().rect_filled(
                                                pill_r,
                                                Rounding::same(8.5),
                                                branch_pill_bg,
                                            );
                                            icons::draw_branch_target_icon(
                                                ui,
                                                Pos2::new(pill_r.left() + 9.0, pill_r.center().y),
                                                branch_pill_fg,
                                            );
                                            ui.painter().galley(
                                                Pos2::new(
                                                    pill_r.left() + 17.0,
                                                    pill_r.center().y - ref_gal.size().y * 0.5,
                                                ),
                                                ref_gal,
                                                branch_pill_fg,
                                            );
                                            right_edge = pill_r.left() - 6.0;
                                        }

                                        // Commit message + muted author clipped before branch pill
                                        let text_clip = Rect::from_min_max(
                                            Pos2::new(nx + 10.0, rr.top()),
                                            Pos2::new(right_edge.max(nx + 20.0), rr.bottom()),
                                        )
                                        .intersect(ui.clip_rect());
                                        let msg_gal = ui.painter().layout_no_wrap(
                                            c.message.clone(),
                                            FontId::proportional(11.8),
                                            theme::TEXT_BRIGHT,
                                        );
                                        let msg_w = msg_gal.size().x;
                                        ui.painter().with_clip_rect(text_clip).galley(
                                            Pos2::new(
                                                nx + 11.0,
                                                ny - msg_gal.size().y * 0.5,
                                            ),
                                            msg_gal,
                                            theme::TEXT_BRIGHT,
                                        );
                                        if !c.author.is_empty() {
                                            ui.painter().with_clip_rect(text_clip).text(
                                                Pos2::new(nx + 18.0 + msg_w, ny),
                                                Align2::LEFT_CENTER,
                                                &c.author,
                                                FontId::proportional(11.2),
                                                if row_hovered {
                                                    theme::TEXT_PRIMARY
                                                } else {
                                                    theme::TEXT_MUTED
                                                },
                                            );
                                        }

                                        let row_clicked = resp.clicked();

                                        // Rich VS Code-style commit hover tooltip card
                                        let tip_author = c.author.clone();
                                        let tip_rel = c.rel_time.clone();
                                        let tip_date = c.full_date.clone();
                                        let tip_msg = c.message.clone();
                                        let tip_stat = c.stat.clone();
                                        let tip_refs = c.refs.clone();
                                        let tip_hash = c.hash.clone();
                                        let resp = resp.on_hover_ui(|ui| {
                                            ui.set_min_width(250.0);
                                            ui.set_max_width(360.0);
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

                                            ui.horizontal_wrapped(|ui| {
                                                let (ir, _) = ui.allocate_exact_size(
                                                    Vec2::splat(13.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_user_icon(
                                                    ui,
                                                    ir.center(),
                                                    theme::TEXT_MUTED,
                                                );
                                                ui.label(
                                                    RichText::new(format!("{tip_author},"))
                                                        .size(11.6)
                                                        .strong()
                                                        .color(graph_blue),
                                                );
                                                let (cr, _) = ui.allocate_exact_size(
                                                    Vec2::splat(12.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_clock_icon(
                                                    ui,
                                                    cr.center(),
                                                    theme::TEXT_MUTED,
                                                );
                                                let when = if tip_date.is_empty() {
                                                    tip_rel.clone()
                                                } else {
                                                    format!("{tip_rel} ({tip_date})")
                                                };
                                                ui.label(
                                                    RichText::new(when)
                                                        .size(11.2)
                                                        .color(theme::TEXT_PRIMARY),
                                                );
                                            });
                                            ui.label(
                                                RichText::new(&tip_msg)
                                                    .size(11.8)
                                                    .color(theme::TEXT_BRIGHT),
                                            );
                                            if !tip_stat.is_empty() {
                                                ui.separator();
                                                ui.horizontal_wrapped(|ui| {
                                                    for (si, seg) in
                                                        tip_stat.split(", ").enumerate()
                                                    {
                                                        if si > 0 {
                                                            ui.label(
                                                                RichText::new(",")
                                                                    .size(11.2)
                                                                    .color(theme::TEXT_MUTED),
                                                            );
                                                        }
                                                        let col = if seg.contains("insertion") {
                                                            theme::ACCENT_GREEN
                                                        } else if seg.contains("deletion") {
                                                            theme::ACCENT_RED
                                                        } else {
                                                            theme::TEXT_PRIMARY
                                                        };
                                                        ui.label(
                                                            RichText::new(seg)
                                                                .size(11.2)
                                                                .color(col),
                                                        );
                                                    }
                                                });
                                            }
                                            if !tip_refs.is_empty() {
                                                ui.separator();
                                                ui.horizontal_wrapped(|ui| {
                                                    for rf in &tip_refs {
                                                        let g = ui.painter().layout_no_wrap(
                                                            rf.clone(),
                                                            FontId::proportional(10.6),
                                                            branch_pill_fg,
                                                        );
                                                        let pw = (g.size().x + 22.0).max(40.0);
                                                        let (pr, _) = ui.allocate_exact_size(
                                                            Vec2::new(pw, 17.5),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().rect_filled(
                                                            pr,
                                                            Rounding::same(8.5),
                                                            branch_pill_bg,
                                                        );
                                                        icons::draw_branch_target_icon(
                                                            ui,
                                                            Pos2::new(pr.left() + 9.0, pr.center().y),
                                                            branch_pill_fg,
                                                        );
                                                        ui.painter().galley(
                                                            Pos2::new(
                                                                pr.left() + 17.0,
                                                                pr.center().y - g.size().y * 0.5,
                                                            ),
                                                            g,
                                                            branch_pill_fg,
                                                        );
                                                    }
                                                });
                                            }
                                            ui.separator();
                                            ui.horizontal(|ui| {
                                                let (cm_r, _) = ui.allocate_exact_size(
                                                    Vec2::splat(13.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_commit_icon(
                                                    ui,
                                                    cm_r.center(),
                                                    graph_blue,
                                                );
                                                ui.label(
                                                    RichText::new(&tip_hash)
                                                        .size(11.4)
                                                        .monospace()
                                                        .color(graph_blue),
                                                );
                                                let (cpr, _) = ui.allocate_exact_size(
                                                    Vec2::splat(12.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_copy_icon(
                                                    ui,
                                                    cpr.center(),
                                                    theme::TEXT_MUTED,
                                                );
                                            });
                                        });
                                        resp.context_menu(|ui| {
                                            ui.set_min_width(140.0);
                                            if ui
                                                .button(if is_expanded {
                                                    "Collapse Files"
                                                } else {
                                                    "Show Changed Files"
                                                })
                                                .clicked()
                                            {
                                                toggle_commit = Some(c.hash.clone());
                                                ui.close_menu();
                                            }
                                            if ui.button("Copy Commit Hash").clicked() {
                                                copy_hash = Some(c.hash.clone());
                                                ui.close_menu();
                                            }
                                        });

                                        if row_clicked && !copy_clicked {
                                            toggle_commit = Some(c.hash.clone());
                                        }

                                        // Expanded changed files underneath commit (with vertical guide line)
                                        if is_expanded {
                                            for (fstat, fpath) in &c.files {
                                                let fp = root.join(fpath);
                                                let fname = fp
                                                    .file_name()
                                                    .map(|n| n.to_string_lossy().to_string())
                                                    .unwrap_or_else(|| fpath.clone());
                                                let parent = fp
                                                    .parent()
                                                    .and_then(|pr| pr.strip_prefix(&root).ok())
                                                    .map(|pr| pr.to_string_lossy().to_string())
                                                    .unwrap_or_default();
                                                let (fr, fresp) = ui.allocate_exact_size(
                                                    Vec2::new(row_w, 21.0),
                                                    Sense::click(),
                                                );
                                                let fx_line = fr.left() + lane_x_offset;
                                                if has_next {
                                                    ui.painter().line_segment(
                                                        [
                                                            Pos2::new(fx_line, fr.top()),
                                                            Pos2::new(fx_line, fr.bottom()),
                                                        ],
                                                        Stroke::new(1.5_f32, graph_blue),
                                                    );
                                                } else {
                                                    ui.painter().line_segment(
                                                        [
                                                            Pos2::new(fx_line, fr.top()),
                                                            Pos2::new(fx_line, fr.bottom()),
                                                        ],
                                                        Stroke::new(1.0_f32, theme::BORDER_STRONG),
                                                    );
                                                }
                                                if fresp.hovered() {
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_max(
                                                            Pos2::new(fx_line + 4.0, fr.top()),
                                                            fr.right_bottom(),
                                                        ),
                                                        Rounding::same(3.0),
                                                        theme::BG_HOVER,
                                                    );
                                                    ctx.set_cursor_icon(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                }
                                                icons::draw_file_type_icon(
                                                    ui,
                                                    Pos2::new(fx_line + 14.0, fr.center().y),
                                                    &fp,
                                                );
                                                let f_clip = Rect::from_min_max(
                                                    Pos2::new(fx_line + 23.0, fr.top()),
                                                    Pos2::new(
                                                        (fr.right() - 22.0).max(fx_line + 30.0),
                                                        fr.bottom(),
                                                    ),
                                                )
                                                .intersect(ui.clip_rect());
                                                let ng = ui.painter().layout_no_wrap(
                                                    fname.clone(),
                                                    FontId::proportional(11.8),
                                                    theme::TEXT_PRIMARY,
                                                );
                                                let nw = ng.size().x;
                                                ui.painter().with_clip_rect(f_clip).galley(
                                                    Pos2::new(
                                                        fx_line + 25.0,
                                                        fr.center().y - ng.size().y * 0.5,
                                                    ),
                                                    ng,
                                                    theme::TEXT_PRIMARY,
                                                );
                                                if !parent.is_empty() {
                                                    ui.painter().with_clip_rect(f_clip).text(
                                                        Pos2::new(fx_line + 31.0 + nw, fr.center().y),
                                                        Align2::LEFT_CENTER,
                                                        &parent,
                                                        FontId::proportional(10.6),
                                                        theme::TEXT_DIM,
                                                    );
                                                }
                                                let scol = match fstat.as_str() {
                                                    "A" => theme::ACCENT_GREEN,
                                                    "M" => theme::ACCENT_YELLOW,
                                                    "D" => theme::ACCENT_RED,
                                                    "R" => theme::ACCENT_BLUE,
                                                    _ => theme::TEXT_MUTED,
                                                };
                                                ui.painter().text(
                                                    Pos2::new(fr.right() - 8.0, fr.center().y),
                                                    Align2::CENTER_CENTER,
                                                    fstat,
                                                    FontId::proportional(10.8),
                                                    scol,
                                                );
                                                if fresp.clicked() {
                                                    open_commit_diff = Some((
                                                        c.hash.clone(),
                                                        fpath.clone(),
                                                        fstat.clone(),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                }
                            });
                    });

                if let Some(h) = toggle_commit {
                    if !self.git.expanded_commits.remove(&h) {
                        self.git.expanded_commits.insert(h);
                    }
                }
                if let Some(h) = copy_hash {
                    ctx.copy_text(h.clone());
                    self.show_toast(format!("Copied commit {h}"));
                }
                if let Some((h, f, st)) = open_commit_diff {
                    self.open_commit_file_diff(ctx, h, f, st);
                }
            }
        });
    }

    fn draw_py_section_header(
        ui: &mut egui::Ui,
        label: &str,
        expanded: &mut bool,
        icon_kind: &str,
    ) {
        let (r, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_HOVER);
        }
        icons::draw_chevron(
            ui,
            Pos2::new(r.left() + 10.0, r.center().y),
            *expanded,
            theme::TEXT_MUTED,
        );
        let text_x = if icon_kind == "globe" {
            icons::draw_globe_icon(
                ui,
                Pos2::new(r.left() + 25.0, r.center().y),
                theme::TEXT_MUTED,
            );
            r.left() + 38.0
        } else if icon_kind == "py" {
            icons::draw_python_icon(
                ui,
                Pos2::new(r.left() + 25.0, r.center().y),
                theme::TEXT_MUTED,
            );
            r.left() + 38.0
        } else {
            r.left() + 24.0
        };
        ui.painter().text(
            Pos2::new(text_x, r.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.3),
            theme::TEXT_PRIMARY,
        );
        if resp.clicked() {
            *expanded = !*expanded;
        }
    }

    fn draw_py_env_row(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        env: &PythonEnv,
        allow_delete: bool,
    ) {
        let is_active = self
            .python_mgr
            .active_env
            .as_ref()
            .map(|a| a.path == env.path)
            .unwrap_or(false);
        let (r, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        if is_active {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_SELECTED);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_HOVER);
        }
        // Tree guide line matching Image 4
        ui.painter().line_segment(
            [
                Pos2::new(r.left() + 14.0, r.top()),
                Pos2::new(r.left() + 14.0, r.bottom()),
            ],
            Stroke::new(1.0_f32, theme::TREE_GUIDE),
        );
        let icon_col = if is_active {
            theme::ACCENT_BLUE
        } else {
            theme::TEXT_MUTED
        };
        icons::draw_python_icon(ui, Pos2::new(r.left() + 32.0, r.center().y), icon_col);
        let display =
            if env.kind == EnvKind::Venv && !env.version.is_empty() && env.version != "venv" {
                format!("{} ({})", env.name, env.version)
            } else {
                env.name.clone()
            };
        ui.painter().text(
            Pos2::new(r.left() + 46.0, r.center().y),
            Align2::LEFT_CENTER,
            &display,
            FontId::proportional(12.2),
            if is_active {
                theme::TEXT_BRIGHT
            } else {
                theme::TEXT_PRIMARY
            },
        );
        let is_hovered = resp.hovered();
        if resp.on_hover_text(&env.path).clicked() {
            self.python_mgr.active_env = Some(env.clone());
            self.show_toast(format!("Selected {}", env.name));
        }
        if allow_delete && (is_hovered || is_active) {
            let del_rect = Rect::from_center_size(
                Pos2::new(r.right() - 12.0, r.center().y),
                Vec2::splat(18.0),
            );
            let del_resp = ui.interact(del_rect, Id::new(("py_del", &env.path)), Sense::click());
            if del_resp.hovered() {
                ui.painter()
                    .rect_filled(del_rect, Rounding::same(3.0), theme::BG_HOVER);
            }
            icons::draw_toolbar_delete(
                ui,
                del_rect.center(),
                if del_resp.hovered() {
                    theme::ACCENT_RED
                } else {
                    theme::TEXT_MUTED
                },
            );
            if del_resp.on_hover_text("Delete Environment").clicked() {
                self.python_mgr
                    .delete_env(ctx, env, self.root_folder.as_deref());
            }
        }
    }

    fn draw_python_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        // Upper section: Python Projects (exact Image 4 split layout!)
        let managers_est_h = 26.0
            + if self.python_mgr.sec_env_mgrs {
                23.0 * 6.0
                    + 18.0
                    + if self.python_mgr.sec_global {
                        44.0
                    } else {
                        0.0
                    }
                    + if self.python_mgr.sec_venv { 44.0 } else { 0.0 }
                    + if self.python_mgr.sec_conda { 30.0 } else { 0.0 }
                    + if self.python_mgr.sec_pyenv { 26.0 } else { 0.0 }
                    + if self.python_mgr.sec_pipenv {
                        26.0
                    } else {
                        0.0
                    }
                    + if self.python_mgr.sec_poetry {
                        26.0
                    } else {
                        0.0
                    }
            } else {
                0.0
            };
        let top_h = (ui.available_height() - managers_est_h).max(110.0);

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), top_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                // 'v Python Projects' header with right-aligned create folder button
                let (pr, presp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                if presp.hovered() {
                    ui.painter()
                        .rect_filled(pr, Rounding::ZERO, theme::BG_HOVER);
                }
                icons::draw_chevron(
                    ui,
                    Pos2::new(pr.left() + 10.0, pr.center().y),
                    self.python_mgr.sec_projects,
                    theme::TEXT_MUTED,
                );
                ui.painter().text(
                    Pos2::new(pr.left() + 22.0, pr.center().y),
                    Align2::LEFT_CENTER,
                    "Python Projects",
                    FontId::proportional(12.2),
                    theme::TEXT_BRIGHT,
                );
                let add_r = Rect::from_center_size(
                    Pos2::new(pr.right() - 14.0, pr.center().y),
                    Vec2::splat(20.0),
                );
                let add_resp = ui.interact(add_r, Id::new("py_proj_create"), Sense::click());
                if add_resp.hovered() {
                    ui.painter()
                        .rect_filled(add_r, Rounding::same(3.0), theme::BG_SELECTED);
                }
                icons::draw_toolbar_new_folder(
                    ui,
                    add_r.center(),
                    if add_resp.hovered() {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_MUTED
                    },
                );
                if add_resp
                    .on_hover_text("Create Python Environment")
                    .clicked()
                {
                    self.python_mgr.show_create_modal = true;
                } else if presp.clicked() {
                    self.python_mgr.sec_projects = !self.python_mgr.sec_projects;
                }

                if self.python_mgr.sec_projects {
                    Frame::none()
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            if !self.python_mgr.status_msg.is_empty() {
                                ui.label(
                                    RichText::new(&self.python_mgr.status_msg).size(11.0).color(
                                        if self.python_mgr.status_is_error {
                                            theme::ACCENT_RED
                                        } else {
                                            theme::ACCENT_GREEN
                                        },
                                    ),
                                );
                            }
                            if let Some(root) = self.root_folder.clone() {
                                let name = root
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let (rr, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0),
                                    Sense::hover(),
                                );
                                icons::draw_chevron(
                                    ui,
                                    Pos2::new(rr.left() + 10.0, rr.center().y),
                                    true,
                                    theme::TEXT_MUTED,
                                );
                                ui.painter().text(
                                    Pos2::new(rr.left() + 22.0, rr.center().y),
                                    Align2::LEFT_CENTER,
                                    &name,
                                    FontId::proportional(12.2),
                                    theme::TEXT_PRIMARY,
                                );
                                let path_off = 29.0 + name.len() as f32 * 7.0;
                                ui.painter().text(
                                    Pos2::new(rr.left() + path_off, rr.center().y),
                                    Align2::LEFT_CENTER,
                                    root.display().to_string(),
                                    FontId::proportional(10.8),
                                    theme::TEXT_DIM,
                                );
                                let venvs = self.python_mgr.venv_envs.clone();
                                if venvs.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(22.0);
                                        if ui
                                            .link(
                                                RichText::new("No .venv found — click to create")
                                                    .size(11.5)
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .clicked()
                                        {
                                            self.python_mgr.create_kind = EnvKind::Venv;
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                } else {
                                    for env in &venvs {
                                        self.draw_py_env_row(ctx, ui, env, true);
                                    }
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    ui.add_space(16.0);
                                    ui.label(
                                        RichText::new("No folder opened.")
                                            .size(11.5)
                                            .color(theme::TEXT_DIM),
                                    );
                                });
                            }
                        });
                }
            },
        );

        // Lower section: Environment Managers (exact Image 4 layout!)
        let em_top = ui.cursor().top();
        draw_single_border_line(
            ui.painter(),
            Pos2::new(ui.max_rect().left(), em_top),
            Pos2::new(ui.max_rect().right(), em_top),
            theme::BORDER,
        );
        let (em_r, em_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        if em_resp.hovered() {
            ui.painter()
                .rect_filled(em_r, Rounding::ZERO, theme::BG_HOVER);
        }
        icons::draw_chevron(
            ui,
            Pos2::new(em_r.left() + 10.0, em_r.center().y),
            self.python_mgr.sec_env_mgrs,
            theme::TEXT_MUTED,
        );
        ui.painter().text(
            Pos2::new(em_r.left() + 22.0, em_r.center().y),
            Align2::LEFT_CENTER,
            "Environment Managers",
            FontId::proportional(12.2),
            theme::TEXT_BRIGHT,
        );
        if em_resp.clicked() {
            self.python_mgr.sec_env_mgrs = !self.python_mgr.sec_env_mgrs;
        }

        if self.python_mgr.sec_env_mgrs {
            egui::ScrollArea::vertical()
                .id_salt("py_env_mgrs_scroll")
                .show(ui, |ui| {
                    Frame::none()
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            // Global
                            let mut g_exp = self.python_mgr.sec_global;
                            Self::draw_py_section_header(ui, "Global", &mut g_exp, "globe");
                            self.python_mgr.sec_global = g_exp;
                            if g_exp {
                                let globals = self.python_mgr.global_envs.clone();
                                if globals.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &globals {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }

                            // venv
                            let mut v_exp = self.python_mgr.sec_venv;
                            Self::draw_py_section_header(ui, "venv", &mut v_exp, "py");
                            self.python_mgr.sec_venv = v_exp;
                            if v_exp {
                                let venvs = self.python_mgr.venv_envs.clone();
                                if venvs.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        if ui
                                            .link(
                                                RichText::new(
                                                    "No environment found, click to create",
                                                )
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                            )
                                            .clicked()
                                        {
                                            self.python_mgr.create_kind = EnvKind::Venv;
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                } else {
                                    for env in &venvs {
                                        self.draw_py_env_row(ctx, ui, env, true);
                                    }
                                }
                            }

                            // Conda
                            let mut c_exp = self.python_mgr.sec_conda;
                            Self::draw_py_section_header(ui, "Conda", &mut c_exp, "");
                            self.python_mgr.sec_conda = c_exp;
                            if c_exp {
                                let condas = self.python_mgr.conda_envs.clone();
                                if condas.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        if ui
                                            .link(
                                                RichText::new(
                                                    "No environment found, click to create",
                                                )
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                            )
                                            .clicked()
                                        {
                                            self.python_mgr.create_kind = EnvKind::Conda;
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                } else {
                                    for env in &condas {
                                        self.draw_py_env_row(ctx, ui, env, true);
                                    }
                                }
                            }

                            // PyEnv
                            let mut pe_exp = self.python_mgr.sec_pyenv;
                            Self::draw_py_section_header(ui, "PyEnv", &mut pe_exp, "");
                            self.python_mgr.sec_pyenv = pe_exp;
                            if pe_exp {
                                let items = self.python_mgr.pyenv_envs.clone();
                                if items.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &items {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }

                            // Pipenv
                            let mut pp_exp = self.python_mgr.sec_pipenv;
                            Self::draw_py_section_header(ui, "Pipenv", &mut pp_exp, "");
                            self.python_mgr.sec_pipenv = pp_exp;
                            if pp_exp {
                                let items = self.python_mgr.pipenv_envs.clone();
                                if items.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &items {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }

                            // Poetry
                            let mut po_exp = self.python_mgr.sec_poetry;
                            Self::draw_py_section_header(ui, "Poetry", &mut po_exp, "");
                            self.python_mgr.sec_poetry = po_exp;
                            if po_exp {
                                let items = self.python_mgr.poetry_envs.clone();
                                if items.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &items {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }
                        });
                });
        }
    }

    fn draw_terminal_panel(&mut self, ctx: &egui::Context) {
        if !self.terminal.open {
            return;
        }
        let win_w = ctx.screen_rect().width();
        let max_term = (win_w - 260.0).max(200.0);
        let draw_w = self.terminal_width.clamp(200.0, max_term);

        egui::SidePanel::right("terminal_panel")
            .exact_width(draw_w)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: 3.0,
                        right: 6.0,
                        top: 2.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let panel_outer = ui.max_rect();
                let full_rect = ui.available_rect_before_wrap();
                ui.painter()
                    .rect_filled(full_rect, Rounding::same(8.0), theme::palette().bg_terminal);
                ui.painter().rect_stroke(
                    full_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = full_rect.shrink(1.0);
                self.right_panel_rect = full_rect;
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);

                // Header matching either Modern (blended tab bar, no blue line) or Classic (underline)
                let term_modern = self.settings.term_tab_style != "classic";
                let term_bar_h = if term_modern { 34.0 } else { 28.0 };
                let bar_rect = Rect::from_min_size(
                    ui.cursor().left_top(),
                    Vec2::new(ui.available_width(), term_bar_h),
                );
                if term_modern {
                    let top_round = Rounding {
                        nw: 7.0,
                        ne: 7.0,
                        sw: 0.0,
                        se: 0.0,
                    };
                    ui.painter()
                        .rect_filled(bar_rect, top_round, theme::palette().bg_tab_bar);
                    draw_single_border_line(
                        ui.painter(),
                        bar_rect.left_bottom(),
                        bar_rect.right_bottom(),
                        theme::BORDER,
                    );
                }
                let margin_x = if term_modern { 0.0 } else { 12.0 };
                let margin_y = if term_modern { 0.0 } else { 6.0 };
                let right_tabs_snap = self.right_tabs.clone();
                if !right_tabs_snap.contains(&self.right_active_tab) {
                    if let Some(&first) = right_tabs_snap.first() {
                        self.right_active_tab = first;
                    }
                }
                let right_active = self.right_active_tab;
                let (e_cnt, w_cnt) = self.diagnostics.counts_for(None);
                let mut clicked_tab: Option<DockTab> = None;
                let mut started_drag: Option<DockTab> = None;
                Frame::none()
                    .inner_margin(Margin::symmetric(margin_x, margin_y))
                    .show(ui, |ui| {
                        ui.set_height(term_bar_h - margin_y * 2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = if term_modern {
                                Vec2::ZERO
                            } else {
                                Vec2::new(12.0, 0.0)
                            };

                            for (ti, &dtab) in right_tabs_snap.iter().enumerate() {
                                let label = self.dock_tab_label(dtab);
                                let active = dtab == right_active;
                                let text_col = if dtab == DockTab::Problems && !active {
                                    if e_cnt > 0 {
                                        theme::ACCENT_RED
                                    } else if w_cnt > 0 {
                                        theme::ACCENT_YELLOW
                                    } else {
                                        theme::TEXT_MUTED
                                    }
                                } else if active {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_MUTED
                                };
                                let resp = if term_modern {
                                    let w = (label.len() as f32 * 7.2 + 26.0).max(66.0);
                                    let (tr, r) = ui.allocate_exact_size(
                                        Vec2::new(w, term_bar_h),
                                        Sense::click_and_drag(),
                                    );
                                    let bg = if active {
                                        theme::palette().bg_terminal
                                    } else if r.hovered() {
                                        theme::BG_HOVER
                                    } else {
                                        theme::BG_TAB_INACTIVE
                                    };
                                    let tab_round = if ti == 0 {
                                        Rounding { nw: 7.0, ne: 0.0, sw: 0.0, se: 0.0 }
                                    } else {
                                        Rounding::ZERO
                                    };
                                    ui.painter().rect_filled(tr, tab_round, bg);
                                    if active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(tr.left(), tr.bottom() - 1.0),
                                                Pos2::new(tr.right(), tr.bottom() + 1.0),
                                            ),
                                            Rounding::ZERO,
                                            theme::palette().bg_terminal,
                                        );
                                    }
                                    draw_single_border_line(
                                        ui.painter(),
                                        tr.right_top(),
                                        tr.right_bottom(),
                                        theme::BORDER,
                                    );
                                    ui.painter().text(
                                        tr.center(),
                                        Align2::CENTER_CENTER,
                                        &label,
                                        FontId::proportional(12.0),
                                        text_col,
                                    );
                                    r
                                } else {
                                    let (tr, r) = ui.allocate_exact_size(
                                        Vec2::new((label.len() as f32 * 7.2 + 8.0).max(48.0), 18.0),
                                        Sense::click_and_drag(),
                                    );
                                    ui.painter().text(
                                        tr.center(),
                                        Align2::CENTER_CENTER,
                                        &label,
                                        FontId::proportional(12.5),
                                        text_col,
                                    );
                                    if active {
                                        ui.painter().line_segment(
                                            [
                                                tr.left_bottom() + Vec2::new(0.0, 4.0),
                                                tr.right_bottom() + Vec2::new(0.0, 4.0),
                                            ],
                                            Stroke::new(1.5_f32, theme::ACCENT_BLUE),
                                        );
                                    }
                                    r
                                };
                                let resp = resp.on_hover_text("Click to switch · Drag to move between panels");
                                if resp.drag_started() {
                                    started_drag = Some(dtab);
                                }
                                if resp.clicked() {
                                    clicked_tab = Some(dtab);
                                }
                            }
                            if let Some(t) = started_drag {
                                self.dragging_dock_tab = Some(t);
                            }
                            if let Some(t) = clicked_tab {
                                self.right_active_tab = t;
                                self.terminal.show_problems = t == DockTab::Problems;
                                self.coder_pty.active = (self.terminal.open && self.right_active_tab == DockTab::Terminal)
                                    || (self.problems_panel_open && self.bottom_active_tab == DockTab::Terminal);
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.terminal.running && !self.terminal.show_problems {
                                    let draw_dbg_icon_btn = |ui: &mut egui::Ui, tip: &str, col: Color32, draw: fn(&egui::Painter, Pos2, Color32)| -> bool {
                                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                        if resp.hovered() {
                                            ui.painter().rect_filled(r, Rounding::same(4.0), theme::BG_HOVER);
                                        }
                                        draw(ui.painter(), r.center(), col);
                                        resp.on_hover_text(tip).clicked()
                                    };
                                    if draw_dbg_icon_btn(ui, "Stop (Ctrl+C)", theme::ACCENT_RED, |p, c, col| {
                                        p.rect_filled(Rect::from_center_size(c, Vec2::splat(8.5)), Rounding::same(1.5), col);
                                    }) {
                                        self.terminal.kill_running();
                                    }
                                    if self.terminal.debugging {
                                        if draw_dbg_icon_btn(ui, "Local Variables", theme::ACCENT_BLUE, |p, c, col| {
                                            p.text(c, Align2::CENTER_CENTER, "{}", FontId::monospace(11.5), col);
                                        }) {
                                            let cmd = "p {k: v for k, v in locals().items() if not k.startswith('__')}";
                                            self.terminal.output.push_str(&format!("[pdb] {cmd}\n"));
                                            self.terminal.send_stdin_line(cmd);
                                        }
                                        if draw_dbg_icon_btn(ui, "Step Into (s)", theme::TEXT_PRIMARY, |p, c, col| {
                                            let s = Stroke::new(1.5_f32, col);
                                            p.line_segment([Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x, c.y + 3.0)], s);
                                            p.line_segment([Pos2::new(c.x - 3.5, c.y - 0.5), Pos2::new(c.x, c.y + 3.0)], s);
                                            p.line_segment([Pos2::new(c.x + 3.5, c.y - 0.5), Pos2::new(c.x, c.y + 3.0)], s);
                                            p.circle_filled(Pos2::new(c.x, c.y + 5.5), 1.4, col);
                                        }) {
                                            self.terminal.output.push_str("[pdb] s\n");
                                            self.terminal.send_stdin_line("s");
                                        }
                                        if draw_dbg_icon_btn(ui, "Step Over (n)", theme::TEXT_PRIMARY, |p, c, col| {
                                            let s = Stroke::new(1.5_f32, col);
                                            p.line_segment([Pos2::new(c.x - 4.5, c.y + 1.0), Pos2::new(c.x - 1.5, c.y - 3.5)], s);
                                            p.line_segment([Pos2::new(c.x - 1.5, c.y - 3.5), Pos2::new(c.x + 2.5, c.y - 3.5)], s);
                                            p.line_segment([Pos2::new(c.x + 2.5, c.y - 3.5), Pos2::new(c.x + 4.5, c.y + 1.0)], s);
                                            p.line_segment([Pos2::new(c.x + 1.5, c.y + 0.5), Pos2::new(c.x + 4.5, c.y + 1.0)], s);
                                            p.circle_filled(Pos2::new(c.x, c.y + 4.5), 1.4, col);
                                        }) {
                                            self.terminal.output.push_str("[pdb] n\n");
                                            self.terminal.send_stdin_line("n");
                                        }
                                        if draw_dbg_icon_btn(ui, "Continue (c)", theme::ACCENT_GREEN, |p, c, col| {
                                            let pts = vec![
                                                Pos2::new(c.x - 3.5, c.y - 5.0),
                                                Pos2::new(c.x + 5.0, c.y),
                                                Pos2::new(c.x - 3.5, c.y + 5.0),
                                            ];
                                            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
                                        }) {
                                            self.terminal.output.push_str("[pdb] c\n");
                                            self.terminal.send_stdin_line("c");
                                        }
                                    }
                                    ui.add_space(6.0);
                                    let (sp_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    let angle = (ui.input(|i| i.time) as f32 * 5.2)
                                        % std::f32::consts::TAU;
                                    icons::draw_spinner(
                                        ui,
                                        sp_rect.center(),
                                        5.8,
                                        angle,
                                        theme::ACCENT_BLUE,
                                    );
                                    ctx.request_repaint();
                                    return;
                                }

                                if self.terminal.activating && !self.terminal.show_problems {
                                    let btn = egui::Button::new(
                                        RichText::new("Activating...")
                                            .size(11.0)
                                            .color(theme::TEXT_MUTED),
                                    )
                                    .fill(theme::BG_HOVER)
                                    .rounding(Rounding::same(3.0));
                                    ui.add_enabled(false, btn);
                                    ui.add_space(6.0);
                                    let (sp_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    let angle = (ui.input(|i| i.time) as f32 * 5.2)
                                        % std::f32::consts::TAU;
                                    icons::draw_spinner(
                                        ui,
                                        sp_rect.center(),
                                        5.8,
                                        angle,
                                        theme::ACCENT_BLUE,
                                    );
                                    ctx.request_repaint();
                                    return;
                                }

                                let env_to_activate = self
                                    .python_mgr
                                    .venv_envs
                                    .first()
                                    .map(|e| PathBuf::from(&e.path))
                                    .or_else(|| {
                                        self.python_mgr
                                            .active_env
                                            .as_ref()
                                            .filter(|e| e.kind == EnvKind::Venv)
                                            .map(|e| PathBuf::from(&e.path))
                                    });
                                let env_active = self.terminal.activated_env.is_some();
                                if env_active || env_to_activate.is_some() {
                                    let (ar, aresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                    if aresp.hovered() {
                                        ui.painter().rect_filled(ar, Rounding::same(4.0), theme::BG_HOVER);
                                    }
                                    let acol = if env_active {
                                        theme::ACCENT_GREEN
                                    } else if aresp.hovered() {
                                        theme::TEXT_BRIGHT
                                    } else {
                                        theme::TEXT_MUTED
                                    };
                                    icons::draw_python_icon(ui, ar.center(), acol);
                                    let tip = if env_active {
                                        "Deactivate venv in terminal"
                                    } else {
                                        "Activate project venv in terminal"
                                    };
                                    if aresp.on_hover_text(tip).clicked() {
                                        if env_active {
                                            self.terminal.deactivate_env();
                                        } else if let Some(env_path) = env_to_activate {
                                            self.terminal.activate_env(ctx, &env_path);
                                            if let Some(found) = self
                                                .python_mgr
                                                .venv_envs
                                                .iter()
                                                .find(|e| Path::new(&e.path) == env_path.as_path())
                                                .cloned()
                                            {
                                                self.python_mgr.active_env = Some(found);
                                            }
                                        }
                                    }
                                }
                            });
                        });
                    });

                if !term_modern {
                    let sep_y = ui.cursor().top();
                    draw_single_border_line(
                        ui.painter(),
                        Pos2::new(inner_rect.left(), sep_y),
                        Pos2::new(inner_rect.right(), sep_y),
                        theme::BORDER,
                    );
                }

                // Dispatch active right-dock tab body
                match self.right_active_tab {
                    DockTab::Terminal => {
                        let cwd = self.terminal.cwd.clone();
                        let shell = self.settings.term_shell.clone();
                        let t_fs = self.settings.term_font_size;
                        self.coder_pty.draw(ctx, ui, &cwd, &shell, t_fs);
                        return;
                    }
                    DockTab::Problems => {
                        self.draw_problems_body(ui);
                        return;
                    }
                    DockTab::Agent => {
                        self.draw_agent_body(ctx, ui);
                        return;
                    }
                    DockTab::Console => {}
                }

                // Output + prompt (Console)
                self.draw_console_body(ctx, ui);
                });

                // Invisible drag handle inside the gap (no separator line!)
                let grip = Rect::from_min_max(
                    Pos2::new(panel_outer.left() - 4.0, panel_outer.top() + 8.0),
                    Pos2::new(panel_outer.left() + 4.0, panel_outer.bottom() - 8.0),
                );
                let grip_resp = ui.interact(grip, Id::new("terminal_resize_grip"), Sense::drag());
                if grip_resp.hovered() || grip_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if grip_resp.dragged() {
                    let dx = grip_resp.drag_delta().x;
                    self.terminal_width = (self.terminal_width - dx).clamp(200.0, max_term);
                }
            });
    }

    fn draw_agent_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let active_file_path = self
            .active_tab_idx
            .and_then(|i| self.open_tabs.get(i))
            .map(|t| t.path.clone());
        let active_file_content = self
            .active_tab_idx
            .and_then(|i| self.open_tabs.get(i))
            .map(|t| t.content.clone());
        let show_hidden = self.settings.show_hidden_files;
        let font_size = self.settings.font_size;
        let accent = self.settings.accent_color();
        let root_ref = self.root_folder.as_deref();

        {
            let mut ac = super::agent::AgentContext {
                root: root_ref,
                active_file: active_file_path.as_deref(),
                active_content: active_file_content.as_deref(),
                show_hidden,
                font_size,
                accent,
                ai_config: &mut self.settings.ai_config,
                block_badges: &self.review_mgr.block_badges,
                workspace_sandbox: self.settings.sec_workspace_sandbox,
                confirm_shell_cmds: self.settings.sec_confirm_shell_cmds,
                confirm_recursive_delete: self.settings.sec_confirm_recursive_delete,
            };
            self.agent.draw(ctx, ui, &mut ac);
        }

        let actions = self.agent.take_actions();
        for act in actions {
            match act {
                super::agent::AgentAction::OpenFile(p) => {
                    self.load_file(&p);
                }
                super::agent::AgentAction::OpenFileAtLine(p, line) => {
                    self.load_file(&p);
                    self.pending_jump_line = Some(line.max(1));
                }
                super::agent::AgentAction::ReloadFile(p) => {
                    if let Ok(content) = fs::read_to_string(&p) {
                        let norm = content.replace("\r\n", "\n");
                        let old_content = self
                            .open_tabs
                            .iter()
                            .find(|t| t.path == p)
                            .map(|t| t.content.clone())
                            .unwrap_or_default();
                        if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == p) {
                            tab.content = norm.clone();
                            tab.dirty = false;
                            tab.cached_line_count = tab.content.split('\n').count().max(1);
                            tab.disk_mtime = fs::metadata(&p).and_then(|m| m.modified()).ok();
                            tab.disk_conflict = false;
                            tab.recompute_git_diffs();
                        }
                        let (frames, first_changed_line) =
                            build_edit_preview_animation(&old_content, &norm);
                        if !frames.is_empty() {
                            self.edit_anim = Some(EditPreviewAnim {
                                tab_path: p.clone(),
                                frames,
                                frame_idx: 0,
                                phase: EditAnimPhase::StartBeat,
                                timer: Instant::now(),
                                active_line: 0,
                                first_changed_line,
                            });
                            ctx.request_repaint();
                        }
                    } else if let Some(pos) = self.open_tabs.iter().position(|t| t.path == p) {
                        self.open_tabs[pos].dirty = false;
                        self.close_tab(pos);
                    }
                    self.dir_cache.clear();
                }
                super::agent::AgentAction::ProposeEdit {
                    path,
                    proposed,
                    is_full_file,
                    block_id,
                    label,
                    snapshot_mtime,
                } => {
                    self.propose_ai_edit(
                        ctx,
                        path,
                        proposed,
                        is_full_file,
                        block_id,
                        label,
                        snapshot_mtime,
                    );
                }
                super::agent::AgentAction::JumpToReview(path) => {
                    self.load_file(&path);
                    if let Some(r) = self.review_mgr.get_mut(&path) {
                        if let Some(first) = r.chunks.iter().position(|c| !c.is_resolved()) {
                            r.active_chunk_idx = first;
                            r.anim_scroll_target_line = Some(r.chunks[first].anchor_line);
                        }
                    }
                }
                super::agent::AgentAction::Notify(msg) => {
                    self.show_toast(msg);
                }
                super::agent::AgentAction::OpenAgentSettings => {
                    self.agent_settings_open = true;
                    self.agent_settings_active = true;
                    self.settings_open = false;
                    self.diff_view = None;
                }
            }
        }
    }

    fn draw_console_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let full_rect = ui.max_rect();
        // Output + prompt
        let input_h = 34.0;
        let avail_h = (ui.available_height() - input_h).max(60.0);
        Frame::none()
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                let out_w = ui.available_width();
                egui::ScrollArea::vertical()
                    .id_salt("terminal_out")
                    .max_height(avail_h - 12.0)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let t_fs = self.settings.term_font_size;
                        let job = terminal::highlight_output(&self.terminal.output, t_fs, out_w);
                        ui.add(egui::Label::new(job).wrap());
                    });
            });

        // Intercept Tab / Up / Down / Esc before TextEdit when terminal suggestions are active
        let term_input_id = Id::new("term_cmd_input");
        let term_ac_id = Id::new("term_ac_active");
        let term_ac_rect_id = Id::new("term_ac_rect");
        let term_ac_open = ctx.data(|d| d.get_temp::<bool>(term_ac_id).unwrap_or(false));
        let prev_ac_rect = ctx.data(|d| d.get_temp::<Rect>(term_ac_rect_id));
        let pointer_on_ac = prev_ac_rect.is_some_and(|r| {
            ctx.input(|i| {
                i.pointer
                    .hover_pos()
                    .or_else(|| i.pointer.interact_pos())
                    .is_some_and(|p| r.contains(p))
            })
        });
        let mut term_tab = false;
        let mut term_esc = false;
        if term_ac_open {
            ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, Key::Tab) {
                    term_tab = true;
                }
                if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                    term_esc = true;
                }
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                    self.terminal.ac_index = self.terminal.ac_index.saturating_add(1);
                }
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                    self.terminal.ac_index = self.terminal.ac_index.saturating_sub(1);
                }
            });
        }
        if term_esc {
            self.terminal.ac_dismissed = true;
        }

        let mut term_ac_now_open = false;
        let mut term_ac_new_rect: Option<Rect> = None;
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            let input_bar_top = ui.cursor().bottom() - 32.0;
            Frame::none()
                .fill(Color32::from_rgb(26, 26, 22))
                .rounding(Rounding {
                    nw: 0.0,
                    ne: 0.0,
                    sw: 7.0,
                    se: 7.0,
                })
                .inner_margin(Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let prompt = if self.terminal.running {
                            "Input >".to_string()
                        } else if let Some(env) = &self.terminal.activated_env {
                            let name = env
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "venv".to_string());
                            format!("({name}) >")
                        } else {
                            let cwd_name = self
                                .terminal
                                .cwd
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| self.terminal.cwd.display().to_string());
                            format!("PS {cwd_name}>")
                        };
                        let t_fs = self.settings.term_font_size;
                        ui.label(RichText::new(prompt).font(FontId::monospace(t_fs)).color(
                            if self.terminal.running {
                                theme::ACCENT_YELLOW
                            } else {
                                theme::ACCENT_GREEN
                            },
                        ));

                        let mut term_layouter = |ui: &egui::Ui, s: &str, _wrap_width: f32| {
                            let job = terminal::highlight_input(s, t_fs);
                            ui.fonts(|f| f.layout_job(job))
                        };

                        let mut output = egui::TextEdit::singleline(&mut self.terminal.input)
                            .id(term_input_id)
                            .lock_focus(true)
                            .font(FontId::monospace(t_fs))
                            .desired_width(ui.available_width())
                            .frame(false)
                            .hint_text(if self.terminal.running {
                                "Enter input..."
                            } else {
                                "Type command..."
                            })
                            .layouter(&mut term_layouter)
                            .show(ui);

                        if output.response.changed() {
                            self.terminal.ac_dismissed = false;
                            self.terminal.ac_index = 0;
                        }

                        let show_term_ac = self.settings.term_autocomplete
                            && (output.response.has_focus()
                                || term_tab
                                || (term_ac_open && pointer_on_ac))
                            && !self.terminal.ac_dismissed;

                        if show_term_ac {
                            let (tok_start, suggestions) = self.terminal.get_suggestions();
                            if !suggestions.is_empty() {
                                term_ac_now_open = true;
                                if self.terminal.ac_index >= suggestions.len() {
                                    self.terminal.ac_index = suggestions.len() - 1;
                                }
                                let mut chosen: Option<String> = None;
                                if term_tab {
                                    chosen =
                                        Some(suggestions[self.terminal.ac_index].insert.clone());
                                }

                                let row_h = 22.0;
                                let popup_h = suggestions.len() as f32 * (row_h + 1.0) + 8.0;
                                let popup_w = (full_rect.width() - 24.0).clamp(210.0, 320.0);
                                let popup_pos = Pos2::new(
                                    full_rect.left() + 12.0,
                                    (input_bar_top - popup_h - 4.0).max(40.0),
                                );

                                let area_resp = egui::Area::new(Id::new("terminal_autocomplete"))
                                    .order(Order::Foreground)
                                    .fixed_pos(popup_pos)
                                    .show(ctx, |ui| {
                                        Frame::none()
                                            .fill(theme::BG_POPUP)
                                            .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                                            .rounding(Rounding::same(5.0))
                                            .shadow(egui::Shadow {
                                                offset: Vec2::new(0.0, 4.0),
                                                blur: 14.0,
                                                spread: 0.0,
                                                color: Color32::from_black_alpha(120),
                                            })
                                            .inner_margin(Margin::same(3.0))
                                            .show(ui, |ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                                for (idx, s) in suggestions.iter().enumerate() {
                                                    let sel = idx == self.terminal.ac_index;
                                                    let (rr, rr_resp) = ui.allocate_exact_size(
                                                        Vec2::new(popup_w, row_h),
                                                        Sense::click(),
                                                    );
                                                    if sel {
                                                        ui.painter().rect_filled(
                                                            rr,
                                                            Rounding::same(3.0),
                                                            theme::BG_SELECTED,
                                                        );
                                                    } else if rr_resp.hovered() {
                                                        ui.painter().rect_filled(
                                                            rr,
                                                            Rounding::same(3.0),
                                                            theme::BG_HOVER,
                                                        );
                                                    }
                                                    icons::draw_autocomplete_kind_icon(
                                                        ui,
                                                        Pos2::new(rr.left() + 12.0, rr.center().y),
                                                        s.kind,
                                                    );
                                                    let txt_col = if s.kind == "var" {
                                                        Color32::from_rgb(78, 201, 176)
                                                    } else if s.display.starts_with('-') {
                                                        Color32::from_rgb(156, 220, 254)
                                                    } else if sel {
                                                        theme::TEXT_BRIGHT
                                                    } else {
                                                        theme::TEXT_PRIMARY
                                                    };
                                                    ui.painter().text(
                                                        Pos2::new(rr.left() + 26.0, rr.center().y),
                                                        Align2::LEFT_CENTER,
                                                        &s.display,
                                                        FontId::monospace(12.0),
                                                        txt_col,
                                                    );
                                                    if sel {
                                                        ui.painter().text(
                                                            Pos2::new(
                                                                rr.right() - 8.0,
                                                                rr.center().y,
                                                            ),
                                                            Align2::RIGHT_CENTER,
                                                            "Tab",
                                                            FontId::proportional(10.0),
                                                            theme::TEXT_DIM,
                                                        );
                                                    }
                                                    if rr_resp.clicked()
                                                        || (rr_resp.hovered()
                                                            && ctx.input(|i| {
                                                                i.pointer.primary_pressed()
                                                            }))
                                                    {
                                                        chosen = Some(s.insert.clone());
                                                    }
                                                }
                                            });
                                    });
                                term_ac_new_rect = Some(area_resp.response.rect);

                                if let Some(ins) = chosen {
                                    let mut next = String::with_capacity(tok_start + ins.len() + 1);
                                    next.push_str(&self.terminal.input[..tok_start]);
                                    next.push_str(&ins);
                                    self.terminal.input = next;
                                    let new_idx = self.terminal.input.chars().count();
                                    let c = egui::text::CCursor::new(new_idx);
                                    output
                                        .state
                                        .cursor
                                        .set_char_range(Some(egui::text::CCursorRange::one(c)));
                                    output.state.store(ctx, term_input_id);
                                    ctx.memory_mut(|m| m.request_focus(term_input_id));
                                    self.terminal.ac_index = 0;
                                    self.terminal.ac_dismissed = true;
                                    term_ac_now_open = false;
                                    term_ac_new_rect = None;
                                }
                            }
                        } else if output.response.has_focus() && !term_ac_open {
                            if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                                self.terminal.history_up();
                            }
                            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                                self.terminal.history_down();
                            }
                        }

                        if term_ac_now_open {
                            ctx.memory_mut(|m| {
                                m.set_focus_lock_filter(
                                    term_input_id,
                                    egui::EventFilter {
                                        tab: true,
                                        vertical_arrows: true,
                                        horizontal_arrows: true,
                                        escape: true,
                                    },
                                );
                            });
                        }

                        if output.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            self.terminal.submit_input(ctx);
                            output.response.request_focus();
                        }
                    });
                });
        });
        ctx.data_mut(|d| {
            d.insert_temp(term_ac_id, term_ac_now_open);
            if let Some(r) = term_ac_new_rect {
                d.insert_temp(term_ac_rect_id, r);
            } else {
                d.remove::<Rect>(term_ac_rect_id);
            }
        });
    }

    fn draw_problems_body(&mut self, ui: &mut egui::Ui) {
        let q = self.problems_filter.trim().to_lowercase();
        let mut jump_target: Option<(PathBuf, usize)> = None;
        let mut solve_target: Option<super::diagnostics::Diagnostic> = None;
        let diags = self.diagnostics.items.clone();
        Frame::none()
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("bottom_problems_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let filtered: Vec<_> = diags
                            .iter()
                            .filter(|d| {
                                if q.is_empty() {
                                    return true;
                                }
                                let fname = d
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_lowercase())
                                    .unwrap_or_default();
                                d.message.to_lowercase().contains(&q) || fname.contains(&q)
                            })
                            .collect();
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new(if diags.is_empty() {
                                    "No problems have been detected in the workspace."
                                } else {
                                    "No problems match the current filter."
                                })
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                            );
                        } else {
                            for d in filtered {
                                let fname = d
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 24.0),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        Rounding::same(4.0),
                                        theme::BG_HOVER,
                                    );
                                }
                                let ic = Pos2::new(r.left() + 10.0, r.center().y);
                                match d.severity {
                                    Severity::Error => {
                                        icons::draw_error_icon(ui, ic, theme::ACCENT_RED)
                                    }
                                    Severity::Warning => {
                                        icons::draw_warning_icon(ui, ic, theme::ACCENT_YELLOW)
                                    }
                                }
                                ui.painter().text(
                                    Pos2::new(r.left() + 24.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    &d.message,
                                    FontId::proportional(12.0),
                                    theme::TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    Pos2::new(r.right() - 8.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    format!("{fname}  [{}:{}]", d.line, d.col),
                                    FontId::monospace(10.8),
                                    theme::TEXT_DIM,
                                );
                                if resp.clicked() {
                                    jump_target = Some((d.path.clone(), d.line));
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Solve with AI").clicked() {
                                        solve_target = Some(d.clone());
                                        ui.close_menu();
                                    }
                                });
                            }
                        }
                    });
            });
        if let Some((p, ln)) = jump_target {
            self.load_file(&p);
            self.pending_jump_line = Some(ln);
        }
        if let Some(d) = solve_target {
            let kind = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            self.agent.draft = format!(
                "Fix this {kind} in `{}` at line {}: {}",
                d.path.display(),
                d.line,
                d.message
            );
            self.focus_dock_tab(DockTab::Agent);
        }
    }

    fn draw_dock_drag_overlay(&mut self, ctx: &egui::Context) {
        let Some(drag_tab) = self.dragging_dock_tab else {
            return;
        };
        let ptr = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let screen = ctx.screen_rect();
        // Decide target drop side: explicit panel rects first, otherwise edge zones (even if closed!)
        let target_side = ptr.and_then(|pos| {
            if self.problems_panel_open && self.bottom_panel_rect.contains(pos) {
                Some(DockSide::Bottom)
            } else if self.terminal.open && self.right_panel_rect.contains(pos) {
                Some(DockSide::Right)
            } else if pos.y >= screen.bottom() - 130.0 && pos.x < screen.right() - 140.0 {
                Some(DockSide::Bottom)
            } else if pos.x >= screen.right() - 160.0 {
                Some(DockSide::Right)
            } else {
                None
            }
        });

        // Subtle blue drop zone preview border
        if let Some(side) = target_side {
            let preview_rect = match side {
                DockSide::Bottom => {
                    if self.problems_panel_open && self.bottom_panel_rect.is_positive() {
                        self.bottom_panel_rect
                    } else {
                        Rect::from_min_max(
                            Pos2::new(screen.left() + 60.0, screen.bottom() - 140.0),
                            Pos2::new(screen.right() - 16.0, screen.bottom() - 28.0),
                        )
                    }
                }
                DockSide::Right => {
                    if self.terminal.open && self.right_panel_rect.is_positive() {
                        self.right_panel_rect
                    } else {
                        Rect::from_min_max(
                            Pos2::new(screen.right() - 260.0, screen.top() + 40.0),
                            Pos2::new(screen.right() - 8.0, screen.bottom() - 28.0),
                        )
                    }
                }
            };
            ctx.layer_painter(egui::LayerId::new(
                Order::Foreground,
                Id::new("dock_drop_zone"),
            ))
            .rect(
                preview_rect,
                Rounding::same(8.0),
                Color32::from_rgba_unmultiplied(86, 156, 214, 28),
                Stroke::new(2.0_f32, theme::ACCENT_BLUE),
            );
        }

        // Floating ghost pill following cursor
        if let Some(pos) = ptr {
            let lbl = self.dock_tab_label(drag_tab);
            egui::Area::new(Id::new("dock_drag_ghost"))
                .order(Order::Tooltip)
                .fixed_pos(pos + Vec2::new(10.0, 10.0))
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(theme::BG_POPUP)
                        .stroke(Stroke::new(1.2_f32, theme::ACCENT_BLUE))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(lbl).size(12.0).color(theme::TEXT_BRIGHT));
                        });
                });
        }

        if !ctx.input(|i| i.pointer.any_down()) {
            if let Some(side) = target_side {
                self.move_dock_tab(drag_tab, side);
            }
            self.dragging_dock_tab = None;
        } else {
            ctx.request_repaint();
        }
    }

    fn draw_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(24.0)
            .show_separator_line(false)
            .frame(Frame::none().fill(theme::palette().bg_status_bar))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                    // Live Errors & Warnings counts (click to open Problems tab!)
                    let (errs, warns) = self.diagnostics.counts_for(None);
                    let err_col = if errs > 0 {
                        theme::ACCENT_RED
                    } else {
                        theme::TEXT_MUTED
                    };
                    let warn_col = if warns > 0 {
                        theme::ACCENT_YELLOW
                    } else {
                        theme::TEXT_MUTED
                    };
                    let prob_btn_resp = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                            let (er, er_resp) =
                                ui.allocate_exact_size(Vec2::splat(13.0), Sense::click());
                            icons::draw_error_icon(ui, er.center(), err_col);
                            let e_lbl = ui.add(
                                egui::Button::new(
                                    RichText::new(errs.to_string()).size(11.0).color(err_col),
                                )
                                .frame(false),
                            );
                            ui.add_space(4.0);
                            let (wr, wr_resp) =
                                ui.allocate_exact_size(Vec2::splat(13.0), Sense::click());
                            icons::draw_warning_icon(ui, wr.center(), warn_col);
                            let w_lbl = ui.add(
                                egui::Button::new(
                                    RichText::new(warns.to_string()).size(11.0).color(warn_col),
                                )
                                .frame(false),
                            );
                            er_resp.clicked()
                                || e_lbl.clicked()
                                || wr_resp.clicked()
                                || w_lbl.clicked()
                        })
                        .inner;
                    if prob_btn_resp {
                        let is_open_on_probs = (self.problems_panel_open
                            && self.bottom_active_tab == DockTab::Problems)
                            || (self.terminal.open && self.right_active_tab == DockTab::Problems);
                        if is_open_on_probs {
                            if self.bottom_tabs.contains(&DockTab::Problems) {
                                self.problems_panel_open = false;
                            } else {
                                self.terminal.open = false;
                            }
                        } else {
                            self.focus_dock_tab(DockTab::Problems);
                        }
                    }

                    if let Some(branch) = &self.git.branch {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("⎇ {branch}"))
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.sidebar_open = true;
                            self.active_tab = ActivityTab::SourceControl;
                        }
                    }

                    let term_col = if self.terminal.open {
                        theme::ACCENT_BLUE
                    } else {
                        theme::TEXT_MUTED
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Terminal").size(11.0).color(term_col))
                                .frame(false),
                        )
                        .on_hover_text("Toggle Terminal (Ctrl+`)")
                        .clicked()
                    {
                        self.terminal.open = !self.terminal.open;
                    }

                    if self.python_mgr.busy {
                        ui.label(
                            RichText::new("Refreshing Python environments...")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                    } else if let Some((msg, _)) = &self.toast_msg {
                        ui.label(RichText::new(msg).size(11.0).color(theme::ACCENT_BLUE));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.0);
                        ui.spacing_mut().item_spacing = Vec2::new(12.0, 0.0);

                        let py_lbl = if let Some(env) = &self.python_mgr.active_env {
                            if env.kind == EnvKind::Venv {
                                format!("{} ({})", env.version, env.name)
                            } else {
                                env.name.clone()
                            }
                        } else {
                            "Select Python".to_string()
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(py_lbl).size(11.0).color(theme::TEXT_PRIMARY),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Open Python Environments")
                            .clicked()
                        {
                            self.sidebar_open = true;
                            self.active_tab = ActivityTab::Python;
                        }

                        let as_col = if self.auto_save {
                            theme::ACCENT_GREEN
                        } else {
                            theme::TEXT_DIM
                        };
                        let as_txt = if self.auto_save {
                            "Auto Save: On"
                        } else {
                            "Auto Save: Off"
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(as_txt).size(11.0).color(as_col))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            self.settings.auto_save = !self.settings.auto_save;
                            self.auto_save = self.settings.auto_save;
                        }

                        ui.label(RichText::new("UTF-8").size(11.0).color(theme::TEXT_MUTED));
                        ui.label(
                            RichText::new(format!("Spaces: {}", self.settings.tab_size))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );

                        if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                            ui.label(
                                RichText::new(format!(
                                    "Ln {}, Col {}",
                                    tab.cursor_line, tab.cursor_col
                                ))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                });
            });
    }

    fn draw_empty_welcome(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let logo_center = Pos2::new(rect.center().x, rect.center().y - 54.0);
        icons::draw_watermark_logo(ui, logo_center, 168.0, theme::BG_EDITOR, theme::WATERMARK);

        let rows: [(&str, &str, [&str; 2]); 4] = [
            ("Open Folder", "open_folder", ["Ctrl", "O"]),
            ("Open File", "open_file", ["Ctrl+Alt", "O"]),
            ("Show All Commands", "palette", ["Ctrl+Shift", "P"]),
            ("Toggle Terminal", "terminal", ["Ctrl", "`"]),
        ];

        let table_w = 320.0;
        let start_y = logo_center.y + 114.0;
        let table_rect = Rect::from_min_size(
            Pos2::new(rect.center().x - table_w * 0.5, start_y),
            Vec2::new(table_w, 140.0),
        );

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(table_rect), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 8.0);
            for (label, action, keys) in rows {
                let (row_rect, resp) =
                    ui.allocate_exact_size(Vec2::new(table_w, 26.0), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(row_rect, Rounding::same(4.0), theme::BG_HOVER);
                }
                let ic = Pos2::new(row_rect.left() + 14.0, row_rect.center().y);
                let ic_col = if resp.hovered() {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_MUTED
                };
                match action {
                    "open_folder" => icons::draw_folder_icon(ui, ic, ic_col),
                    "open_file" => icons::draw_explorer_icon(ui, ic, ic_col),
                    "palette" => icons::draw_command_icon(ui, ic, ic_col),
                    _ => icons::draw_panel_toggle_icon(ui, ic, false, ic_col),
                }
                ui.painter().text(
                    Pos2::new(row_rect.left() + 34.0, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0),
                    if resp.hovered() {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_MUTED
                    },
                );

                // Keycap badges aligned right
                let mut rx = row_rect.right() - 6.0;
                for (i, k) in keys.iter().rev().enumerate() {
                    let kw = (k.len() as f32 * 6.8 + 12.0).max(22.0);
                    let kr = Rect::from_min_max(
                        Pos2::new(rx - kw, row_rect.center().y - 9.5),
                        Pos2::new(rx, row_rect.center().y + 9.5),
                    );
                    ui.painter()
                        .rect_filled(kr, Rounding::same(3.0), theme::KEYCAP_BG);
                    ui.painter().rect_stroke(
                        kr,
                        Rounding::same(3.0),
                        Stroke::new(1.0_f32, theme::KEYCAP_BORDER),
                    );
                    ui.painter().text(
                        kr.center(),
                        Align2::CENTER_CENTER,
                        k,
                        FontId::proportional(10.5),
                        theme::TEXT_PRIMARY,
                    );
                    rx = kr.left() - 4.0;
                    if i == 0 {
                        ui.painter().text(
                            Pos2::new(rx - 3.0, row_rect.center().y),
                            Align2::CENTER_CENTER,
                            "+",
                            FontId::proportional(10.0),
                            theme::TEXT_DIM,
                        );
                        rx -= 10.0;
                    }
                }

                if resp.clicked() {
                    match action {
                        "open_folder" => self.open_folder_dialog(ctx),
                        "open_file" => self.open_file_dialog(),
                        "palette" => {
                            self.palette_open = true;
                            self.palette_query.clear();
                        }
                        "terminal" => self.terminal.open = !self.terminal.open,
                        _ => {}
                    }
                }
            }
        });
    }

    fn draw_editor_area(&mut self, ctx: &egui::Context) {
        let right_gap = if self.terminal.open { 3.0 } else { 6.0 };
        let left_gap = if self.sidebar_open { 3.0 } else { 2.0 };
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: left_gap,
                        right: right_gap,
                        top: 2.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let bubble_rect = ui.available_rect_before_wrap();
                ui.painter()
                    .rect_filled(bubble_rect, Rounding::same(8.0), theme::palette().bg_editor);
                ui.painter().rect_stroke(
                    bubble_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = bubble_rect.shrink(1.0);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                ui.set_clip_rect(inner_rect);
                if self.settings_open {
                    if self.settings.draw_page(ui) {
                        self.settings_open = false;
                    }
                    if self.settings_open
            && !self.settings.model_modal_open
            && !self.palette_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.settings_open = false;
        }
        self.font_size = self.settings.font_size;
                    self.auto_save = self.settings.auto_save;
                    return;
                }
                if self.diff_view.is_some() {
                    let (close_diff, open_path) = {
                        let dv = self.diff_view.as_ref().unwrap();
                        let (c, o) =
                            dv.draw(ui, self.settings.font_size, self.root_folder.as_deref());
                        (c, if o { Some(dv.path.clone()) } else { None })
                    };
                    if let Some(p) = open_path {
                        self.load_file(&p);
                    } else if close_diff {
                        self.diff_view = None;
                    }
                    return;
                }
                if self.open_tabs.is_empty() && !self.agent_settings_open {
                    self.draw_empty_welcome(ctx, ui);
                    return;
                }

                // 1. Flush VS Code Tab Bar (35px) with right-aligned action buttons
                let mut select_idx: Option<usize> = None;
                let mut close_idx: Option<usize> = None;
                let mut select_agent_settings = false;
                let mut close_agent_settings = false;
                let mut run_clicked = false;
                let mut toggle_split = false;
                let mut toggle_web_preview = false;
                let mut unfold_all = false;
                let mut next_md_mode: Option<super::markdown::MdViewMode> = None;
                let mut btn_changed = false;
                let (mut show_split, mut show_md_edit, mut show_md_split, mut show_md_prev, mut show_run, mut show_debug) = (
                    self.settings.show_btn_split,
                    self.settings.show_btn_md_edit,
                    self.settings.show_btn_md_split,
                    self.settings.show_btn_md_preview,
                    self.settings.show_btn_run,
                    self.settings.show_btn_debug,
                );
                let draw_tb_menu = |ui: &mut egui::Ui,
                                    ss: &mut bool,
                                    me: &mut bool,
                                    ms: &mut bool,
                                    mp: &mut bool,
                                    rn: &mut bool,
                                    db: &mut bool,
                                    changed: &mut bool| {
                    ui.set_min_width(175.0);
                    ui.label(
                        RichText::new("Toolbar Buttons")
                            .size(10.5)
                            .color(theme::TEXT_DIM),
                    );
                    ui.separator();
                    *changed |= ui.checkbox(me, "Markdown Edit").changed();
                    *changed |= ui.checkbox(ms, "Markdown Split").changed();
                    *changed |= ui.checkbox(mp, "Markdown Preview").changed();
                    ui.separator();
                    *changed |= ui.checkbox(ss, "Split Editor").changed();
                    *changed |= ui.checkbox(rn, "Run (Play)").changed();
                    *changed |= ui.checkbox(db, "Debug").changed();
                    ui.separator();
                    if ui.button("Show All Buttons").clicked() {
                        *ss = true;
                        *me = true;
                        *ms = true;
                        *mp = true;
                        *rn = true;
                        *db = true;
                        *changed = true;
                        ui.close_menu();
                    }
                };
                let bar_rect = Rect::from_min_size(
                    ui.cursor().left_top(),
                    Vec2::new(ui.available_width(), 35.0),
                );
                let top_round = Rounding {
                    nw: 7.0,
                    ne: 7.0,
                    sw: 0.0,
                    se: 0.0,
                };
                ui.painter()
                    .rect_filled(bar_rect, top_round, theme::palette().bg_tab_bar);
                draw_single_border_line(
                    ui.painter(),
                    bar_rect.left_bottom(),
                    bar_rect.right_bottom(),
                    theme::BORDER,
                );

                // Reserve VS Code-style action buttons zone on the right of the tab bar
                let show_file_actions = !self.agent_settings_active && self.active_tab_idx.is_some();
                let actions_zone_w = if show_file_actions {
                    self.active_tab_idx
                        .and_then(|i| self.open_tabs.get(i))
                        .map(|tab| {
                            let ext_low = tab
                                .path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            let is_py = ext_low == "py";
                            let is_md = ext_low == "md" || ext_low == "markdown";
                            let is_bat = ext_low == "bat" || ext_low == "cmd";
                            let is_html = ext_low == "html" || ext_low == "htm";
                            let is_buildable = !is_py
                                && !is_bat
                                && matches!(
                                    ext_low.as_str(),
                                    "c" | "cpp" | "cc" | "cxx" | "rs" | "go" | "java" | "js" | "mjs" | "ts"
                                );
                            let has_folds = !tab.folded_lines.is_empty();
                            let has_cells = is_py && tab.content.contains("# %%");
                            let is_test_file = is_py
                                && tab
                                    .path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| {
                                        let l = n.to_lowercase();
                                        (l.starts_with("test_") && l.ends_with(".py"))
                                            || l.ends_with("_test.py")
                                    });
                            let mut w = 0.0_f32;
                            if is_html { w += 25.0; }
                            if show_split { w += 25.0; }
                            if has_folds { w += 25.0; }
                            if is_md {
                                if show_md_prev { w += 25.0; }
                                if show_md_split { w += 25.0; }
                                if show_md_edit { w += 25.0; }
                            }
                            if is_bat && show_run { w += 25.0; }
                            if is_buildable && show_run { w += 25.0; }
                            if is_py {
                                if show_run { w += 25.0; }
                                if show_debug { w += 25.0; }
                                if has_cells { w += 60.0; }
                                if is_test_file { w += 42.0; }
                            }
                            if w > 0.0 { w + 14.0 } else { 0.0 }
                        })
                        .unwrap_or(0.0)
                } else {
                    0.0_f32
                };
                let tabs_rect = Rect::from_min_max(
                    bar_rect.min,
                    Pos2::new((bar_rect.right() - actions_zone_w).max(bar_rect.left() + 80.0), bar_rect.bottom()),
                );
                let actions_rect = Rect::from_min_max(
                    Pos2::new(tabs_rect.right(), bar_rect.top()),
                    bar_rect.max,
                );
                if actions_zone_w > 0.0 {
                    draw_single_border_line(
                        ui.painter(),
                        Pos2::new(actions_rect.left(), actions_rect.top() + 7.0),
                        Pos2::new(actions_rect.left(), actions_rect.bottom() - 7.0),
                        theme::BORDER,
                    );
                }

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(tabs_rect), |ui| {
                    ui.set_clip_rect(tabs_rect);
                    egui::ScrollArea::horizontal()
                        .id_salt("tabs_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (idx, tab) in self.open_tabs.iter().enumerate() {
                                    let is_active = !self.agent_settings_active && self.active_tab_idx == Some(idx);
                                    let name = tab
                                        .path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_default();
                                    let tab_w = (name.len() as f32 * 7.4 + 58.0).clamp(96.0, 220.0);
                                    let (tr, tresp) = ui.allocate_exact_size(
                                        Vec2::new(tab_w, 35.0),
                                        Sense::click(),
                                    );
                                    let bg = if is_active {
                                        theme::palette().bg_editor
                                    } else if tresp.hovered() {
                                        theme::BG_HOVER
                                    } else {
                                        theme::BG_TAB_INACTIVE
                                    };
                                    let tab_round = if idx == 0 {
                                        Rounding {
                                            nw: 7.0,
                                            ne: 0.0,
                                            sw: 0.0,
                                            se: 0.0,
                                        }
                                    } else {
                                        Rounding::ZERO
                                    };
                                    ui.painter().rect_filled(tr, tab_round, bg);
                                    if is_active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(tr.left(), tr.bottom() - 1.0),
                                                Pos2::new(tr.right(), tr.bottom() + 1.0),
                                            ),
                                            Rounding::ZERO,
                                            theme::palette().bg_editor,
                                        );
                                    }
                                    draw_single_border_line(
                                        ui.painter(),
                                        tr.right_top(),
                                        tr.right_bottom(),
                                        theme::BORDER,
                                    );
                                    icons::draw_file_type_icon(
                                        ui,
                                        Pos2::new(tr.left() + 14.0, tr.center().y),
                                        &tab.path,
                                    );
                                    let (tab_errs, tab_warns) =
                                        self.diagnostics.counts_for(Some(&tab.path));
                                    let tab_name_col = if tab_errs > 0 {
                                        theme::ACCENT_RED
                                    } else if tab_warns > 0 {
                                        theme::ACCENT_YELLOW
                                    } else if is_active {
                                        theme::TEXT_BRIGHT
                                    } else {
                                        theme::TEXT_MUTED
                                    };
                                    ui.painter().text(
                                        Pos2::new(tr.left() + 26.0, tr.center().y),
                                        Align2::LEFT_CENTER,
                                        &name,
                                        FontId::proportional(12.5),
                                        tab_name_col,
                                    );

                                    let x_rect = Rect::from_center_size(
                                        Pos2::new(tr.right() - 14.0, tr.center().y),
                                        Vec2::splat(18.0),
                                    );
                                    let x_resp = ui.interact(
                                        x_rect,
                                        Id::new(("tab_x", idx)),
                                        Sense::click(),
                                    );
                                    if tab.dirty && !x_resp.hovered() {
                                        ui.painter().circle_filled(
                                            x_rect.center(),
                                            3.6,
                                            theme::TEXT_PRIMARY,
                                        );
                                    } else if is_active || tresp.hovered() || x_resp.hovered() {
                                        if x_resp.hovered() {
                                            ui.painter().rect_filled(
                                                x_rect,
                                                Rounding::same(3.0),
                                                theme::BG_SELECTED,
                                            );
                                        }
                                        icons::draw_close_x(
                                            ui,
                                            x_rect.center(),
                                            3.8,
                                            if x_resp.hovered() {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            },
                                        );
                                    }
                                    if x_resp.clicked() {
                                        close_idx = Some(idx);
                                    } else if tresp.clicked() {
                                        select_idx = Some(idx);
                                    }
                                }

                                // Standalone Agent Settings tab (opened from Agent panel gear icon)
                                if self.agent_settings_open {
                                    let is_active = self.agent_settings_active;
                                    let (tr, tresp) = ui.allocate_exact_size(
                                        Vec2::new(146.0, 35.0),
                                        Sense::click(),
                                    );
                                    let bg = if is_active {
                                        theme::palette().bg_editor
                                    } else if tresp.hovered() {
                                        theme::BG_HOVER
                                    } else {
                                        theme::BG_TAB_INACTIVE
                                    };
                                    let tab_round = if self.open_tabs.is_empty() {
                                        Rounding { nw: 7.0, ne: 0.0, sw: 0.0, se: 0.0 }
                                    } else {
                                        Rounding::ZERO
                                    };
                                    ui.painter().rect_filled(tr, tab_round, bg);
                                    if is_active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(tr.left(), tr.bottom() - 1.0),
                                                Pos2::new(tr.right(), tr.bottom() + 1.0),
                                            ),
                                            Rounding::ZERO,
                                            theme::palette().bg_editor,
                                        );
                                    }
                                    draw_single_border_line(
                                        ui.painter(),
                                        tr.right_top(),
                                        tr.right_bottom(),
                                        theme::BORDER,
                                    );
                                    icons::draw_agent_mode_icon(
                                        ui,
                                        Pos2::new(tr.left() + 15.0, tr.center().y),
                                        if is_active { self.settings.accent_color() } else { theme::TEXT_MUTED },
                                    );
                                    ui.painter().text(
                                        Pos2::new(tr.left() + 27.0, tr.center().y),
                                        Align2::LEFT_CENTER,
                                        "Agent Settings",
                                        FontId::proportional(12.2),
                                        if is_active { theme::TEXT_BRIGHT } else { theme::TEXT_MUTED },
                                    );
                                    let x_rect = Rect::from_center_size(
                                        Pos2::new(tr.right() - 14.0, tr.center().y),
                                        Vec2::splat(18.0),
                                    );
                                    let x_resp = ui.interact(
                                        x_rect,
                                        Id::new("agent_settings_tab_x"),
                                        Sense::click(),
                                    );
                                    if x_resp.hovered() {
                                        ui.painter().rect_filled(
                                            x_rect,
                                            Rounding::same(3.0),
                                            theme::BG_SELECTED,
                                        );
                                    }
                                    icons::draw_close_x(
                                        ui,
                                        x_rect.center(),
                                        3.8,
                                        if x_resp.hovered() {
                                            theme::TEXT_BRIGHT
                                        } else {
                                            theme::TEXT_MUTED
                                        },
                                    );
                                    if x_resp.clicked() {
                                        close_agent_settings = true;
                                    } else if tresp.clicked() {
                                        select_agent_settings = true;
                                    }
                                }
                            });
                        });
                });

                // VS Code-style Run / Debug / Split / Markdown buttons inside the tab bar right side
                if show_file_actions {
                    if let Some(aidx) = self.active_tab_idx {
                        if let Some(tab) = self.open_tabs.get(aidx) {
                            let has_folds = !tab.folded_lines.is_empty();
                            let ext_low = tab
                                .path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            let is_py = ext_low == "py";
                            let is_md = ext_low == "md" || ext_low == "markdown";
                            let is_bat = ext_low == "bat" || ext_low == "cmd";
                            let is_html = ext_low == "html" || ext_low == "htm";
                            let is_buildable = !is_py
                                && !is_bat
                                && matches!(
                                    ext_low.as_str(),
                                    "c" | "cpp" | "cc" | "cxx" | "rs" | "go" | "java" | "js" | "mjs" | "ts"
                                );
                            let has_cells = is_py && tab.content.contains("# %%");
                            let is_test_file = is_py
                                && tab
                                    .path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| {
                                        let l = n.to_lowercase();
                                        (l.starts_with("test_") && l.ends_with(".py"))
                                            || l.ends_with("_test.py")
                                    });
                            let tab_md_mode = tab.md_mode;
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(actions_rect), |ui| {
                                ui.set_clip_rect(actions_rect);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(8.0);
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    if is_html
                                        && Self::toolbar_icon_btn(
                                            ui,
                                            "Web Preview (Ctrl+Shift+W)",
                                            self.web_preview_open,
                                            Self::draw_md_split_icon,
                                        )
                                        .clicked()
                                    {
                                        toggle_web_preview = true;
                                    }
                                    if show_split {
                                        let r = Self::toolbar_icon_btn(
                                            ui,
                                            "Toggle Split Editor (Ctrl+\\)",
                                            false,
                                            |u, c, col| {
                                                let p = u.painter();
                                                let st = Stroke::new(1.15_f32, col);
                                                let r = Rect::from_center_size(c, Vec2::new(12.0, 10.0));
                                                p.rect_stroke(r, Rounding::same(1.5), st);
                                                p.line_segment(
                                                    [Pos2::new(c.x, r.top()), Pos2::new(c.x, r.bottom())],
                                                    st,
                                                );
                                            },
                                        );
                                        if r.clicked() {
                                            toggle_split = true;
                                        }
                                        r.context_menu(|ui| {
                                            draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed);
                                        });
                                    }
                                    if has_folds
                                        && Self::toolbar_icon_btn(
                                            ui,
                                            "Unfold All",
                                            false,
                                            |u, c, col| {
                                                let p = u.painter();
                                                let st = Stroke::new(1.25_f32, col);
                                                p.line_segment([c + Vec2::new(-3.6, -1.6), c + Vec2::new(0.0, -4.8)], st);
                                                p.line_segment([c + Vec2::new(0.0, -4.8), c + Vec2::new(3.6, -1.6)], st);
                                                p.line_segment([c + Vec2::new(-3.6, 1.6), c + Vec2::new(0.0, 4.8)], st);
                                                p.line_segment([c + Vec2::new(0.0, 4.8), c + Vec2::new(3.6, 1.6)], st);
                                            },
                                        )
                                        .clicked()
                                    {
                                        unfold_all = true;
                                    }
                                    if is_md {
                                        if show_md_prev {
                                            let r = Self::toolbar_icon_btn(ui, "Markdown Preview", tab_md_mode == super::markdown::MdViewMode::Preview, Self::draw_md_preview_icon);
                                            if r.clicked() { next_md_mode = Some(super::markdown::MdViewMode::Preview); }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if show_md_split {
                                            let r = Self::toolbar_icon_btn(ui, "Markdown Split Preview", tab_md_mode == super::markdown::MdViewMode::Split, Self::draw_md_split_icon);
                                            if r.clicked() { next_md_mode = Some(super::markdown::MdViewMode::Split); }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if show_md_edit {
                                            let r = Self::toolbar_icon_btn(ui, "Markdown Edit", tab_md_mode == super::markdown::MdViewMode::Edit, Self::draw_md_edit_icon);
                                            if r.clicked() { next_md_mode = Some(super::markdown::MdViewMode::Edit); }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                    }
                                    if is_bat && show_run {
                                        let r = Self::toolbar_icon_btn(ui, "Run Batch File in Terminal", false, icons::draw_play_icon);
                                        if r.clicked() { ctx.data_mut(|d| d.insert_temp(Id::new("trigger_run_bat"), true)); }
                                        r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                    }
                                    if is_buildable && show_run {
                                        let r = Self::toolbar_icon_btn(ui, "Build & Run File in Terminal", false, icons::draw_play_icon);
                                        if r.clicked() { ctx.data_mut(|d| d.insert_temp(Id::new("trigger_build_run"), true)); }
                                        r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                    }
                                    if is_py {
                                        if show_run {
                                            let r = Self::toolbar_icon_btn(ui, "Run Python File in Terminal", false, icons::draw_play_icon);
                                            if r.clicked() { run_clicked = true; }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if show_debug {
                                            let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                            if dresp.hovered() {
                                                ui.painter().rect_filled(dr, Rounding::same(4.0), theme::BG_HOVER);
                                            }
                                            let dcol = if dresp.hovered() { theme::TEXT_BRIGHT } else { theme::ACCENT_YELLOW };
                                            let c = dr.center();
                                            let p = ui.painter();
                                            let s = Stroke::new(1.15_f32, dcol);
                                            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(6.2, 7.6)), Rounding::same(3.0), s);
                                            p.line_segment([c + Vec2::new(-3.0, -3.0), c + Vec2::new(-4.8, -5.0)], s);
                                            p.line_segment([c + Vec2::new(3.0, -3.0), c + Vec2::new(4.8, -5.0)], s);
                                            p.line_segment([c + Vec2::new(-3.2, 0.5), c + Vec2::new(-5.5, 0.5)], s);
                                            p.line_segment([c + Vec2::new(3.2, 0.5), c + Vec2::new(5.5, 0.5)], s);
                                            p.line_segment([c + Vec2::new(-3.0, 3.2), c + Vec2::new(-5.0, 4.6)], s);
                                            p.line_segment([c + Vec2::new(3.0, 3.2), c + Vec2::new(5.0, 4.6)], s);
                                            let dresp = dresp.on_hover_text("Debug Python File (pdb)");
                                            if dresp.clicked() {
                                                run_clicked = false;
                                                ctx.data_mut(|d| d.insert_temp(Id::new("trigger_debug_py"), true));
                                            }
                                            dresp.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if has_cells
                                            && ui
                                                .add(egui::Button::new(RichText::new("Run Cell").size(10.5).color(theme::ACCENT_GREEN)).fill(theme::BG_HOVER).rounding(Rounding::same(3.0)))
                                                .on_hover_text("Run current # %% cell in Terminal")
                                                .clicked()
                                        {
                                            ctx.data_mut(|d| d.insert_temp(Id::new("trigger_run_cell"), true));
                                        }
                                        if is_test_file
                                            && ui
                                                .add(egui::Button::new(RichText::new("Test").size(10.5).color(theme::ACCENT_BLUE)).fill(theme::BG_HOVER).rounding(Rounding::same(3.0)))
                                                .on_hover_text("Run pytest on this file")
                                                .clicked()
                                        {
                                            ctx.data_mut(|d| d.insert_temp(Id::new("trigger_pytest"), true));
                                        }
                                    }
                                });
                            });
                        }
                    }
                }

                if let Some(idx) = select_idx {
                    self.active_tab_idx = Some(idx);
                    self.agent_settings_active = false;
                    self.ai_inline_open = false;
                    self.ai_inline_rx = None;
                    self.ai_inline_loading = false;
                }
                if let Some(idx) = close_idx {
                    self.close_tab(idx);
                }
                if select_agent_settings {
                    self.agent_settings_active = true;
                }
                if close_agent_settings {
                    self.agent_settings_open = false;
                    self.agent_settings_active = false;
                }
                if self.agent_settings_active && self.agent_settings_open {
                    let accent = self.settings.accent_color();
                    let open_ai = self
                        .agent
                        .draw_settings_tab(ui, &mut self.settings.ai_config, accent);
                    if open_ai {
                        self.settings_open = true;
                        self.settings.category = SettingsCategory::AIProviders;
                    }
                    return;
                }

                let Some(active_idx) = self.active_tab_idx else {
                    return;
                };

                // 2. Clean Breadcrumb Path Bar (25px) + symbol trail + optional quick-fix button
                let mut apply_quick_fix: Option<String> = None;
                let mut jump_sym_line: Option<usize> = None;
                let active_quick_fix: Option<String> = self
                    .diagnostics
                    .items_for(&self.open_tabs[active_idx].path)
                    .find_map(|d| d.quick_fix_import.clone());
                {
                    let tab = &self.open_tabs[active_idx];
                    let bc_rect = Rect::from_min_size(
                        ui.cursor().left_top(),
                        Vec2::new(ui.available_width(), 25.0),
                    );
                    ui.painter()
                        .rect_filled(bc_rect, Rounding::ZERO, theme::palette().bg_editor);
                    let bc_bg_resp = ui.interact(
                        bc_rect,
                        Id::new("breadcrumb_toolbar_bg_ctx"),
                        Sense::click(),
                    );
                    bc_bg_resp.context_menu(|ui| {
                        draw_tb_menu(
                            ui,
                            &mut show_split,
                            &mut show_md_edit,
                            &mut show_md_split,
                            &mut show_md_prev,
                            &mut show_run,
                            &mut show_debug,
                            &mut btn_changed,
                        );
                    });
                    let syms = syntax::extract_symbols_for(&tab.path, &tab.content);
                    let current_sym = syms
                        .iter()
                        .rev()
                        .find(|s| s.line <= tab.cursor_line)
                        .map(|s| s.name.clone());
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bc_rect), |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.add_space(12.0);
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                            let rel_path = if let Some(root) = &self.root_folder {
                                let root_name = root
                                    .file_name()
                                    .map(PathBuf::from)
                                    .unwrap_or_default();
                                match tab.path.strip_prefix(root) {
                                    Ok(r) => root_name.join(r),
                                    Err(_) => tab.path.clone(),
                                }
                            } else {
                                tab.path.clone()
                            };
                            let parts: Vec<String> = rel_path
                                .components()
                                .map(|c| c.as_os_str().to_string_lossy().to_string())
                                .collect();
                            for (i, part) in parts.iter().enumerate() {
                                if i > 0 {
                                    let (cr, _) =
                                        ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                    icons::draw_chevron(ui, cr.center(), false, theme::TEXT_DIM);
                                }
                                if i + 1 == parts.len() {
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    icons::draw_file_type_icon(ui, ir.center(), &tab.path);
                                }
                                ui.label(
                                    RichText::new(part)
                                        .size(11.8)
                                        .color(if i + 1 == parts.len() {
                                            theme::TEXT_PRIMARY
                                        } else {
                                            theme::TEXT_MUTED
                                        }),
                                );
                            }
                            if let Some(sym_label) = current_sym {
                                let (cr, _) =
                                    ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                icons::draw_chevron(ui, cr.center(), false, theme::TEXT_DIM);
                                ui.menu_button(
                                    RichText::new(sym_label)
                                        .size(11.5)
                                        .color(theme::ACCENT_BLUE),
                                    |ui| {
                                        ui.set_min_width(180.0);
                                        for s in &syms {
                                            let lbl = format!("{}  {}  (Ln {})", s.kind, s.name, s.line);
                                            if ui.button(lbl).clicked() {
                                                jump_sym_line = Some(s.line);
                                                ui.close_menu();
                                            }
                                        }
                                    },
                                );
                            }
                            if let Some(ref stmt) = active_quick_fix {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(10.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("Fix: {stmt}"))
                                                    .size(10.8)
                                                    .color(theme::ACCENT_YELLOW),
                                            )
                                            .fill(theme::BG_HOVER)
                                            .rounding(Rounding::same(3.0)),
                                        )
                                        .on_hover_text("Insert missing import at top of file")
                                        .clicked()
                                    {
                                        apply_quick_fix = Some(stmt.clone());
                                    }
                                });
                            }
                        });
                    });
                }
                if btn_changed {
                    self.settings.show_btn_split = show_split;
                    self.settings.show_btn_md_edit = show_md_edit;
                    self.settings.show_btn_md_split = show_md_split;
                    self.settings.show_btn_md_preview = show_md_prev;
                    self.settings.show_btn_run = show_run;
                    self.settings.show_btn_debug = show_debug;
                    self.settings.save();
                }
                if let Some(m) = next_md_mode {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.md_mode = m;
                    }
                }
                if let Some(ln) = jump_sym_line {
                    self.pending_jump_line = Some(ln);
                }
                if toggle_split {
                    if self.split_tab_idx.is_some() {
                        self.split_tab_idx = None;
                    } else if let Some(a) = self.active_tab_idx {
                        self.split_tab_idx = Some(if self.open_tabs.len() > 1 {
                            (a + 1) % self.open_tabs.len()
                        } else {
                            a
                        });
                    }
                }
                if toggle_web_preview {
                    self.web_preview_open = !self.web_preview_open;
                    self.split_tab_idx = None;
                }
                if unfold_all {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.folded_lines.clear();
                    }
                }
                if let Some(stmt) = apply_quick_fix {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.content = syntax::insert_python_import(&tab.content, &stmt);
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                        tab.dirty = true;
                        tab.last_edit = Some(Instant::now());
                        tab.diag_pending = true;
                        tab.recompute_git_diffs();
                        let instant = super::diagnostics::fast_static_check(&tab.path, &tab.content);
                        self.diagnostics.items.retain(|d| d.path != tab.path);
                        self.diagnostics.items.extend(instant);
                        self.show_toast(format!("Added `{stmt}`"));
                    }
                }
                if self.open_tabs[active_idx].disk_conflict {
                    let mut do_reload = false;
                    let mut do_keep = false;
                    Frame::none()
                        .fill(if theme::palette().is_light {
                            Color32::from_rgb(254, 243, 199)
                        } else {
                            Color32::from_rgb(66, 54, 26)
                        })
                        .inner_margin(Margin::symmetric(12.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("This file was modified on disk while you have unsaved edits.")
                                        .size(11.5)
                                        .color(theme::ACCENT_YELLOW),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button(RichText::new("Keep Mine").size(11.0)).clicked() {
                                        do_keep = true;
                                    }
                                    if ui.button(RichText::new("Reload from Disk").size(11.0)).clicked() {
                                        do_reload = true;
                                    }
                                });
                            });
                        });
                    if do_reload {
                        if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                            if let Ok(txt) = fs::read_to_string(&tab.path) {
                                tab.content = txt.replace("\r\n", "\n");
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                                tab.dirty = false;
                                tab.last_edit = None;
                                tab.diag_pending = true;
                                tab.recompute_git_diffs();
                            }
                            tab.disk_mtime = fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                            tab.disk_conflict = false;
                        }
                    } else if do_keep {
                        if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                            tab.disk_mtime = fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                            tab.disk_conflict = false;
                        }
                    }
                }
                if run_clicked {
                    self.run_active_python_file(ctx);
                } else if ctx
                    .data(|d| d.get_temp::<bool>(Id::new("trigger_run_bat")).unwrap_or(false))
                {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_run_bat")));
                    self.run_active_bat_file(ctx);
                } else if ctx
                    .data(|d| d.get_temp::<bool>(Id::new("trigger_build_run")).unwrap_or(false))
                {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_build_run")));
                    self.run_active_compiled_file(ctx);
                } else if ctx.data(|d| d.get_temp::<bool>(Id::new("trigger_debug_py")).unwrap_or(false)) {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_debug_py")));
                    self.terminal_width = self.terminal_width.max(420.0);
                    self.save_active_tab();
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                        let path = tab.path.clone();
                        let bps: Vec<usize> = self
                            .breakpoints
                            .get(&path)
                            .map(|s| s.iter().copied().collect())
                            .unwrap_or_default();
                        let py_exe = self
                            .terminal
                            .activated_env
                            .as_ref()
                            .map(|e| e.join("Scripts").join("python.exe"))
                            .filter(|p| p.is_file())
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| "python".to_string());
                        if self.settings.term_clear_on_run {
                            self.terminal.output.clear();
                        }
                        self.terminal.debug_python_file(ctx, &py_exe, &path, &bps);
                    }
                } else if ctx.data(|d| d.get_temp::<bool>(Id::new("trigger_run_cell")).unwrap_or(false)) {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_run_cell")));
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                        let lines: Vec<&str> = tab.content.split('\n').collect();
                        let cur = tab.cursor_line.saturating_sub(1).min(lines.len().saturating_sub(1));
                        let mut start = 0usize;
                        for i in (0..=cur).rev() {
                            if lines[i].trim_start().starts_with("# %%") {
                                start = i + 1;
                                break;
                            }
                        }
                        let mut end = lines.len();
                        for i in (cur + 1)..lines.len() {
                            if lines[i].trim_start().starts_with("# %%") {
                                end = i;
                                break;
                            }
                        }
                        let cell_code = lines[start..end].join("\n");
                        let tmp_cell = std::env::temp_dir().join("editor_cell_run.py");
                        if fs::write(&tmp_cell, cell_code).is_ok() {
                            let py_exe = self
                                .terminal
                                .activated_env
                                .as_ref()
                                .map(|e| e.join("Scripts").join("python.exe"))
                                .filter(|p| p.is_file())
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_else(|| "python".to_string());
                            if self.settings.term_clear_on_run {
                                self.terminal.output.clear();
                            }
                            self.terminal.run_python_file(ctx, &py_exe, &tmp_cell);
                        }
                    }
                } else if ctx.data(|d| d.get_temp::<bool>(Id::new("trigger_pytest")).unwrap_or(false)) {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_pytest")));
                    self.save_active_tab();
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                        let path = tab.path.clone();
                        let py_exe = self.resolve_python_exe(Some(&path));
                        self.terminal.open = true;
                        self.terminal.show_problems = false;
                        let cmd = if self.settings.term_shell.eq_ignore_ascii_case("cmd") {
                            format!("\"{py_exe}\" -m pytest \"{}\" -v", path.display())
                        } else {
                            let py_q = py_exe.replace('\'', "''");
                            let path_q = path.display().to_string().replace('\'', "''");
                            format!("& '{py_q}' -m pytest '{path_q}' -v")
                        };
                        self.terminal.run_raw(ctx, cmd);
                    }
                }

                // 3. Code Editor Surface (Indent guides + Matching brackets + Line numbers + Find bar)
                let font_size = self.settings.font_size;
                let line_height = font_size * 1.48;
                let show_ln = self.settings.show_line_numbers;
                let show_guides = self.settings.show_indent_guides;
                let tab_size = self.settings.tab_size;
                let auto_pairs_on = self.settings.auto_pairs;
                let match_brackets_on = self.settings.match_brackets;
                let word_wrap_on = self.settings.word_wrap;
                let diag_enabled = self.settings.diagnostics_enabled;
                let hover_docs_on = self.settings.show_hover_docs;
                let tab = &mut self.open_tabs[active_idx];
                let tab_lang = syntax::detect_language(&tab.path);
                let is_html_active = matches!(tab.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str(), "html" | "htm");
                let fold_map: HashMap<usize, usize> = syntax::fold_ranges(&tab.content, tab_lang)
                    .into_iter()
                    .collect();
                let gutter_w = if show_ln {
                    (tab.cached_line_count.to_string().len().max(2) as f32 * 8.5 + 36.0).max(58.0)
                } else {
                    28.0
                };

                // Intercept Tab / Up / Down before TextEdit eats them when autocomplete is likely active
                let popup_id = Id::new("py_ac_active");
                let ac_was_open = ctx.data(|d| d.get_temp::<bool>(popup_id).unwrap_or(false));
                let mut ac_tab_pressed = false;
                let mut ac_esc_pressed = false;
                if ac_was_open {
                    ctx.input_mut(|i| {
                        if i.consume_key(egui::Modifiers::NONE, Key::Tab) {
                            ac_tab_pressed = true;
                        }
                        if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                            ac_esc_pressed = true;
                        }
                        if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                            self.ac_index = self.ac_index.saturating_add(1);
                        }
                        if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                            self.ac_index = self.ac_index.saturating_sub(1);
                        }
                    });
                }

                let mut ac_now_open = false;
                let mut goto_def_target: Option<(PathBuf, usize)> = None;
                let mut mm_scroll_target: Option<f32> = None;
                let mut gutter_quick_fix: Option<String> = None;
                let full_body_rect = Rect::from_min_max(
                    ui.cursor().left_top(),
                    Pos2::new(inner_rect.right(), (inner_rect.bottom() - 6.0).max(ui.cursor().top() + 40.0)),
                );
                let is_md_active = tab_lang == syntax::Language::Markdown;
                let md_mode_active = tab.md_mode;
                if tab.notebook.is_some() {
                    let nb_path = tab.path.clone();
                    let py_exe = self.resolve_python_exe(Some(&nb_path));
                    let nb_cwd = nb_path
                        .parent()
                        .map(Path::to_path_buf)
                        .or_else(|| self.root_folder.clone());
                    let tab = &mut self.open_tabs[active_idx];
                    let mut nb_dirty = false;
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full_body_rect), |ui| {
                        ui.set_clip_rect(full_body_rect);
                        if let Some(nb) = tab.notebook.as_mut() {
                            nb_dirty = super::notebook::draw_notebook_view(
                                ui,
                                nb,
                                &py_exe,
                                nb_cwd.as_deref(),
                                font_size,
                            );
                        }
                    });
                    if nb_dirty {
                        if let Some(nb) = tab.notebook.as_ref() {
                            tab.content = nb.to_ipynb_json();
                            tab.dirty = true;
                            tab.last_edit = Some(Instant::now());
                        }
                    }
                    return;
                }
                if is_md_active && md_mode_active == super::markdown::MdViewMode::Preview {
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full_body_rect), |ui| {
                        ui.set_clip_rect(full_body_rect);
                        super::markdown::draw_markdown_preview(ui, &tab.content, font_size);
                    });
                    return;
                }
                let show_web_preview = self.web_preview_open && is_html_active;
                let md_preview_rect = if (is_md_active && md_mode_active == super::markdown::MdViewMode::Split) || show_web_preview {
                    let ratio = if show_web_preview { self.split_ratio.clamp(0.25, 0.75) } else { 0.5 };
                    let div_x = full_body_rect.left() + full_body_rect.width() * ratio;
                    if show_web_preview {
                        let divider = Rect::from_center_size(Pos2::new(div_x, full_body_rect.center().y), Vec2::new(7.0, full_body_rect.height()));
                        let response = ui.interact(divider, Id::new("web_preview_divider"), Sense::drag());
                        if response.hovered() || response.dragged() { ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
                        if response.dragged() { if let Some(pos) = response.interact_pointer_pos() { self.split_ratio = ((pos.x - full_body_rect.left()) / full_body_rect.width()).clamp(0.25, 0.75); } }
                    }
                    ui.painter().line_segment(
                        [Pos2::new(div_x, full_body_rect.top()), Pos2::new(div_x, full_body_rect.bottom())],
                        Stroke::new(1.0_f32, theme::BORDER),
                    );
                    Some(Rect::from_min_max(
                        Pos2::new(div_x + 1.0, full_body_rect.top()),
                        full_body_rect.right_bottom(),
                    ))
                } else {
                    None
                };
                let split_active = md_preview_rect.is_none() && self.split_tab_idx.is_some();
                let body_rect = if let Some(pr) = md_preview_rect {
                    Rect::from_min_max(full_body_rect.left_top(), Pos2::new(pr.left() - 1.0, full_body_rect.bottom()))
                } else if split_active {
                    let div_x = full_body_rect.left()
                        + (full_body_rect.width() * self.split_ratio.clamp(0.25, 0.75));
                    Rect::from_min_max(full_body_rect.left_top(), Pos2::new(div_x - 2.0, full_body_rect.bottom()))
                } else {
                    full_body_rect
                };
                let right_split_rect = if split_active {
                    let div_x = body_rect.right();
                    let div_rect = Rect::from_min_max(
                        Pos2::new(div_x, full_body_rect.top()),
                        Pos2::new(div_x + 4.0, full_body_rect.bottom()),
                    );
                    let div_resp = ui.interact(div_rect, Id::new("split_editor_divider"), Sense::drag());
                    if div_resp.hovered() || div_resp.dragged() {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if div_resp.dragged() && full_body_rect.width() > 100.0 {
                        self.split_ratio = (self.split_ratio
                            + div_resp.drag_delta().x / full_body_rect.width())
                        .clamp(0.25, 0.75);
                    }
                    ui.painter().line_segment(
                        [Pos2::new(div_x + 2.0, full_body_rect.top()), Pos2::new(div_x + 2.0, full_body_rect.bottom())],
                        Stroke::new(1.0_f32, theme::BORDER),
                    );
                    Some(Rect::from_min_max(
                        Pos2::new(div_x + 4.0, full_body_rect.top()),
                        full_body_rect.right_bottom(),
                    ))
                } else {
                    None
                };
                let show_mm = self.settings.show_minimap && body_rect.width() > 340.0;
                let mm_col_w = if show_mm { 62.0_f32 } else { 0.0_f32 };
                let code_area_rect = Rect::from_min_max(
                    body_rect.left_top(),
                    Pos2::new((body_rect.right() - mm_col_w).max(body_rect.left() + 180.0), body_rect.bottom()),
                );
                let mm_rect = Rect::from_min_max(
                    Pos2::new(code_area_rect.right(), body_rect.top()),
                    Pos2::new((body_rect.right() - 2.0).max(code_area_rect.right()), body_rect.bottom()),
                );

                let mut review_ui_actions = Vec::new();
                let cur_review_path = tab.path.clone();
                let scroll_metrics = if let Some(mut rev_clone) = self
                    .review_mgr
                    .reviews
                    .iter()
                    .find(|r| r.path == cur_review_path && r.phase != super::review::ReviewPhase::Resolved)
                    .cloned()
                {
                    let acts = ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(code_area_rect),
                        |ui| {
                            ui.set_clip_rect(code_area_rect);
                            let a = super::review_ui::draw_editor_review(
                                ui,
                                &mut rev_clone,
                                &self.review_mgr,
                                code_area_rect,
                                gutter_w,
                                line_height,
                                font_size,
                                show_ln,
                                self.settings.diff_highlight_intensity,
                                self.settings.accent_color(),
                            );
                            a
                        },
                    ).inner;
                    if let Some(target) = self.review_mgr.reviews.iter_mut().find(|r| r.path == cur_review_path && r.phase != super::review::ReviewPhase::Resolved) {
                        target.anim_user_scrolled = rev_clone.anim_user_scrolled;
                        target.anim_scroll_target_line = rev_clone.anim_scroll_target_line;
                        target.active_chunk_idx = rev_clone.active_chunk_idx;
                    }
                    review_ui_actions = acts;
                    (0.0_f32, code_area_rect.height(), code_area_rect.height(), false, false, false)
                } else {
                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(code_area_rect),
                    |ui| {
                        ui.set_clip_rect(code_area_rect);
                        let mut scroll = egui::ScrollArea::both()
                            .id_salt("code_scroll")
                            .auto_shrink([false, false]);
                        if let Some(sy) = self.pending_scroll_y.take() {
                            scroll = scroll.vertical_scroll_offset(sy);
                        }
                        let mut ai_accept_inline = false;
                        let mut ai_close_inline = false;
                        let mut ai_submit_inline = false;
                        // When Inline AI is open, spread the space right between two lines and dock
                        // the chat/diff panel strictly inside the code column (never over breadcrumb,
                        // line numbers, minimap, or code lines).
                        let scroll_out = if self.ai_inline_open {
                            let model_name = self
                                .settings
                                .ai_config
                                .active_model()
                                .map(|m| m.model.clone())
                                .unwrap_or_else(|| "No AI model".to_string());
                            let base_src = if self.ai_inline_review {
                                self.ai_inline_orig_content.as_str()
                            } else {
                                tab.content.as_str()
                            };
                            let anchor_line = self
                                .ai_inline_range
                                .map(|(lo, _)| {
                                    base_src.chars().take(lo).filter(|&c| c == '\n').count() + 1
                                })
                                .unwrap_or(tab.cursor_line)
                                .max(1);
                            let lines: Vec<&str> = base_src.split('\n').collect();
                            let split_idx = anchor_line.min(lines.len());
                            let pal = theme::palette();
                            let panel_bg = if pal.is_light {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(38, 38, 34)
                            };
                            let diff_bg = if pal.is_light {
                                Color32::from_rgb(248, 250, 252)
                            } else {
                                Color32::from_rgb(28, 28, 24)
                            };
                            let panel_w = (code_area_rect.width() - gutter_w - 22.0).max(200.0);

                            scroll.show(ui, |ui| {
                                let render_code_line =
                                    |ui: &mut egui::Ui, idx: usize, text: &str| {
                                        let ln = idx + 1;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                                            let (gr, _) = ui.allocate_exact_size(
                                                Vec2::new(gutter_w, line_height),
                                                Sense::hover(),
                                            );
                                            if show_ln {
                                                ui.painter().text(
                                                    Pos2::new(gr.right() - 22.0, gr.center().y),
                                                    Align2::RIGHT_CENTER,
                                                    ln.to_string(),
                                                    FontId::monospace(font_size - 0.8),
                                                    theme::TEXT_DIM,
                                                );
                                            }
                                            if let Some((_, kind)) =
                                                tab.git_line_diffs.iter().find(|(l, _)| *l == ln)
                                            {
                                                let gc = match kind {
                                                    LineDiffKind::Added => theme::ACCENT_GREEN,
                                                    LineDiffKind::Modified => theme::ACCENT_BLUE,
                                                    LineDiffKind::Deleted => theme::ACCENT_RED,
                                                };
                                                ui.painter().rect_filled(
                                                    Rect::from_min_size(
                                                        Pos2::new(gr.right() - 4.0, gr.top()),
                                                        Vec2::new(2.5, line_height),
                                                    ),
                                                    Rounding::same(1.0),
                                                    gc,
                                                );
                                            }
                                            ui.add_space(6.0);
                                            let job = syntax::highlight_code_for(
                                                &tab.path,
                                                text,
                                                font_size,
                                                f32::INFINITY,
                                            );
                                            ui.label(job);
                                        });
                                    };

                                // 1. Lines above the spread gap
                                for (idx, line) in lines[..split_idx].iter().enumerate() {
                                    render_code_line(ui, idx, line);
                                }

                                // 2. Embedded Inline AI panel inside the spread gap
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    ui.allocate_exact_size(
                                        Vec2::new(gutter_w + 6.0, 1.0),
                                        Sense::hover(),
                                    );
                                    let frame_resp = Frame::none()
                                        .fill(panel_bg)
                                        .stroke(Stroke::new(1.0_f32, theme::ACCENT_BLUE))
                                        .rounding(Rounding::same(6.0))
                                        .inner_margin(Margin::symmetric(12.0, 8.0))
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                            ui.set_width((panel_w - 24.0).max(160.0));
                                            if !self.ai_inline_review {
                                                ui.horizontal(|ui| {
                                                    let hint = if self
                                                        .ai_inline_selected
                                                        .trim()
                                                        .is_empty()
                                                    {
                                                        "Generate code..."
                                                    } else {
                                                        "Modify selected code..."
                                                    };
                                                    let input_w = (panel_w - 92.0).max(100.0);
                                                    let resp = ui.add_sized(
                                                        [input_w, 22.0],
                                                        egui::TextEdit::singleline(
                                                            &mut self.ai_inline_prompt,
                                                        )
                                                        .id(Id::new("inline_ai_docked_input"))
                                                        .hint_text(hint)
                                                        .frame(false),
                                                    );
                                                    if !self.ai_inline_loading
                                                        && !resp.has_focus()
                                                        && !ui.ctx().input(|i| i.pointer.any_down())
                                                    {
                                                        resp.request_focus();
                                                    }
                                                    if resp.lost_focus()
                                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                                    {
                                                        ai_submit_inline = true;
                                                    }
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing =
                                                                Vec2::new(6.0, 0.0);
                                                            if Self::toolbar_icon_btn(
                                                                ui,
                                                                "Close (Esc)",
                                                                false,
                                                                |u, c, col| {
                                                                    icons::draw_close_x(
                                                                        u, c, 3.8, col,
                                                                    );
                                                                },
                                                            )
                                                            .clicked()
                                                            {
                                                                ai_close_inline = true;
                                                            }
                                                            if self.ai_inline_loading {
                                                                let (sr, _) = ui
                                                                    .allocate_exact_size(
                                                                        Vec2::splat(22.0),
                                                                        Sense::hover(),
                                                                    );
                                                                ui.allocate_new_ui(
                                                                    egui::UiBuilder::new()
                                                                        .max_rect(sr),
                                                                    |ui| {
                                                                        ui.centered_and_justified(
                                                                            |ui| {
                                                                                ui.add(
                                                                                    egui::Spinner::new()
                                                                                        .size(13.0)
                                                                                        .color(theme::ACCENT_BLUE),
                                                                                );
                                                                            },
                                                                        );
                                                                    },
                                                                );
                                                            } else if Self::toolbar_icon_btn(
                                                                ui,
                                                                "Submit (Enter)",
                                                                false,
                                                                |u, c, col| {
                                                                    let p = u.painter();
                                                                    let st =
                                                                        Stroke::new(1.4_f32, col);
                                                                    p.line_segment(
                                                                        [
                                                                            c + Vec2::new(0.0, 4.5),
                                                                            c + Vec2::new(0.0, -4.5),
                                                                        ],
                                                                        st,
                                                                    );
                                                                    p.line_segment(
                                                                        [
                                                                            c + Vec2::new(-3.6, -1.0),
                                                                            c + Vec2::new(0.0, -4.5),
                                                                        ],
                                                                        st,
                                                                    );
                                                                    p.line_segment(
                                                                        [
                                                                            c + Vec2::new(3.6, -1.0),
                                                                            c + Vec2::new(0.0, -4.5),
                                                                        ],
                                                                        st,
                                                                    );
                                                                },
                                                            )
                                                            .clicked()
                                                            {
                                                                ai_submit_inline = true;
                                                            }
                                                        },
                                                    );
                                                });
                                            } else {
                                                let new_sel = self
                                                    .ai_inline_pending_text
                                                    .as_deref()
                                                    .unwrap_or("");
                                                let total_chars = new_sel.chars().count();
                                                let typing =
                                                    self.ai_inline_shown_chars < total_chars;
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(if typing {
                                                            "Applying AI changes..."
                                                        } else {
                                                            "Keep AI changes?"
                                                        })
                                                        .size(11.8)
                                                        .color(theme::TEXT_BRIGHT),
                                                    );
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing =
                                                                Vec2::new(6.0, 0.0);
                                                            // Undo icon button (vector curved arrow)
                                                            let (ur, uresp) = ui.allocate_exact_size(
                                                                Vec2::splat(22.0),
                                                                Sense::click(),
                                                            );
                                                            ui.painter().rect_filled(
                                                                ur,
                                                                Rounding::same(4.0),
                                                                blend_srgb(
                                                                    panel_bg,
                                                                    theme::ACCENT_RED,
                                                                    if uresp.hovered() { 0.30 } else { 0.16 },
                                                                ),
                                                            );
                                                            icons::draw_undo_icon(
                                                                ui,
                                                                ur.center(),
                                                                theme::ACCENT_RED,
                                                            );
                                                            if uresp.on_hover_text("Undo changes").clicked() {
                                                                ai_close_inline = true;
                                                            }

                                                            // Accept icon button (vector checkmark)
                                                            let (ar, aresp) = ui.allocate_exact_size(
                                                                Vec2::splat(22.0),
                                                                Sense::click(),
                                                            );
                                                            ui.painter().rect_filled(
                                                                ar,
                                                                Rounding::same(4.0),
                                                                blend_srgb(
                                                                    panel_bg,
                                                                    theme::ACCENT_GREEN,
                                                                    if aresp.hovered() { 0.30 } else { 0.16 },
                                                                ),
                                                            );
                                                            let ac = ar.center();
                                                            let cst = Stroke::new(1.6_f32, theme::ACCENT_GREEN);
                                                            ui.painter().line_segment(
                                                                [ac + Vec2::new(-4.0, 0.2), ac + Vec2::new(-1.0, 3.4)],
                                                                cst,
                                                            );
                                                            ui.painter().line_segment(
                                                                [ac + Vec2::new(-1.0, 3.4), ac + Vec2::new(4.4, -3.2)],
                                                                cst,
                                                            );
                                                            if aresp.on_hover_text("Accept changes").clicked() {
                                                                ai_accept_inline = true;
                                                            }
                                                        },
                                                    );
                                                });
                                            }
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                if self.ai_inline_loading {
                                                    ui.label(
                                                        RichText::new("Generating...")
                                                            .size(10.8)
                                                            .color(theme::ACCENT_BLUE),
                                                    );
                                                } else {
                                                    ui.label(
                                                        RichText::new("Inline AI")
                                                            .size(10.5)
                                                            .color(theme::TEXT_DIM),
                                                    );
                                                }
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(model_name)
                                                                .size(10.5)
                                                                .color(theme::TEXT_MUTED),
                                                        );
                                                    },
                                                );
                                            });
                                            });
                                        });
                                    let _ = frame_resp;
                                });
                                ui.add_space(6.0);

                                // 3. When reviewing, write the diff/typewriter code directly in the editor area (not inside the chat box).
                                let after_idx = if self.ai_inline_review {
                                    let orig_sel = &self.ai_inline_selected;
                                    let new_sel = self
                                        .ai_inline_pending_text
                                        .as_deref()
                                        .unwrap_or("");
                                    let sel_line_count = if orig_sel.is_empty() {
                                        0usize
                                    } else {
                                        orig_sel.split('\n').count()
                                    };
                                    let edit_w_bg = (code_area_rect.width() - gutter_w - 16.0).max(160.0);
                                    if !orig_sel.is_empty() {
                                        for (off, line) in orig_sel.split('\n').enumerate() {
                                            let ln = split_idx + off + 1;
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                                let (gr, _) = ui.allocate_exact_size(
                                                    Vec2::new(gutter_w, line_height),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    Rect::from_min_size(Pos2::new(gr.right() + 6.0, gr.top()), Vec2::new(edit_w_bg, line_height)),
                                                    Rounding::ZERO,
                                                    blend_srgb(pal.bg_editor, theme::ACCENT_RED, 0.16),
                                                );
                                                if show_ln {
                                                    ui.painter().text(
                                                        Pos2::new(gr.right() - 22.0, gr.center().y),
                                                        Align2::RIGHT_CENTER,
                                                        ln.to_string(),
                                                        FontId::monospace(font_size - 0.8),
                                                        theme::ACCENT_RED,
                                                    );
                                                }
                                                ui.painter().rect_filled(
                                                    Rect::from_min_size(Pos2::new(gr.right() - 4.0, gr.top()), Vec2::new(2.5, line_height)),
                                                    Rounding::same(1.0),
                                                    theme::ACCENT_RED,
                                                );
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(line)
                                                        .font(FontId::monospace(font_size))
                                                        .color(theme::ACCENT_RED),
                                                );
                                            });
                                        }
                                    }
                                    let partial: String = new_sel
                                        .chars()
                                        .take(self.ai_inline_shown_chars)
                                        .collect();
                                    for line in partial.split('\n') {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                                            let (gr, _) = ui.allocate_exact_size(
                                                Vec2::new(gutter_w, line_height),
                                                Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(Pos2::new(gr.right() + 6.0, gr.top()), Vec2::new(edit_w_bg, line_height)),
                                                Rounding::ZERO,
                                                blend_srgb(pal.bg_editor, theme::ACCENT_GREEN, 0.16),
                                            );
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(Pos2::new(gr.right() - 4.0, gr.top()), Vec2::new(2.5, line_height)),
                                                Rounding::same(1.0),
                                                theme::ACCENT_GREEN,
                                            );
                                            ui.add_space(6.0);
                                            let job = syntax::highlight_code_for(&tab.path, line, font_size, f32::INFINITY);
                                            ui.label(job);
                                        });
                                    }
                                    let _ = diff_bg;
                                    (split_idx + sel_line_count).min(lines.len())
                                } else {
                                    split_idx
                                };

                                // 4. Remaining lines below (pushed down cleanly, never covered)
                                for (off, line) in lines[after_idx..].iter().enumerate() {
                                    render_code_line(ui, after_idx + off, line);
                                }
                                ui.add_space(120.0);
                            })
                        } else if !tab.folded_lines.is_empty() {
                            scroll.show(ui, |ui| {
                                let lines: Vec<&str> = tab.content.split('\n').collect();
                                let mut i = 0usize;
                                let mut unfold_pick: Option<usize> = None;
                                while i < lines.len() {
                                    let ln = i + 1;
                                    let folded_end = if tab.folded_lines.contains(&ln) {
                                        fold_map.get(&ln).copied()
                                    } else {
                                        None
                                    };
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                                        let (gr, gresp) = ui.allocate_exact_size(
                                            Vec2::new(gutter_w, line_height),
                                            Sense::click(),
                                        );
                                        if show_ln {
                                            ui.painter().text(
                                                Pos2::new(gr.right() - 22.0, gr.center().y),
                                                Align2::RIGHT_CENTER,
                                                ln.to_string(),
                                                FontId::monospace(font_size - 0.8),
                                                theme::TEXT_DIM,
                                            );
                                        }
                                        if fold_map.contains_key(&ln) {
                                            let chevron_x = gr.right() - 12.0;
                                            let is_f = folded_end.is_some();
                                            icons::draw_chevron(
                                                ui,
                                                Pos2::new(chevron_x, gr.center().y),
                                                !is_f,
                                                if is_f { theme::ACCENT_BLUE } else { theme::TEXT_DIM },
                                            );
                                            if gresp.clicked() {
                                                if !tab.folded_lines.remove(&ln) {
                                                    tab.folded_lines.insert(ln);
                                                }
                                            }
                                        }
                                        if let Some((_, kind)) = tab.git_line_diffs.iter().find(|(l, _)| *l == ln) {
                                            let gc = match kind {
                                                LineDiffKind::Added => theme::ACCENT_GREEN,
                                                LineDiffKind::Modified => theme::ACCENT_BLUE,
                                                LineDiffKind::Deleted => theme::ACCENT_RED,
                                            };
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(Pos2::new(gr.right() - 4.0, gr.top()), Vec2::new(2.5, line_height)),
                                                Rounding::same(1.0),
                                                gc,
                                            );
                                        }
                                        ui.add_space(6.0);
                                        let job = syntax::highlight_code_for(&tab.path, lines[i], font_size, f32::INFINITY);
                                        let lr = ui.label(job);
                                        if lr.double_clicked() {
                                            tab.folded_lines.clear();
                                        }
                                        if let Some(end_ln) = folded_end {
                                            let hidden = end_ln.saturating_sub(ln);
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!("⋯ {hidden} lines"))
                                                            .size(10.5)
                                                            .color(theme::TEXT_MUTED),
                                                    )
                                                    .fill(theme::BG_HOVER)
                                                    .rounding(Rounding::same(3.0)),
                                                )
                                                .on_hover_text("Click to unfold block")
                                                .clicked()
                                            {
                                                unfold_pick = Some(ln);
                                            }
                                        }
                                    });
                                    if let Some(end_ln) = folded_end {
                                        i = end_ln;
                                    } else {
                                        i += 1;
                                    }
                                }
                                if let Some(ln) = unfold_pick {
                                    tab.folded_lines.remove(&ln);
                                }
                                ui.add_space(120.0);
                            })
                        } else {
                        let scroll_out = scroll.show(ui, |ui| {
                        let start_pos = ui.cursor().left_top();
                        let total_w = ui.available_width();
                        let edit_w = (total_w - gutter_w - 12.0).max(200.0);

                        // Reserve gutter space on the left
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            let total_h =
                                (tab.cached_line_count as f32 * line_height + 240.0).max(400.0);
                            let (gutter_rect, gutter_resp) =
                                ui.allocate_exact_size(Vec2::new(gutter_w, total_h), Sense::click());
                            if gutter_resp.clicked() {
                                if let Some(pos) = gutter_resp.interact_pointer_pos() {
                                    let clicked_ln = (((pos.y - start_pos.y) / line_height).floor() as usize) + 1;
                                    if clicked_ln >= 1 && clicked_ln <= tab.cached_line_count {
                                        // Clicking near the fold chevron toggles fold; otherwise toggles breakpoint
                                        if pos.x >= gutter_rect.right() - 20.0 && fold_map.contains_key(&clicked_ln) {
                                            if !tab.folded_lines.remove(&clicked_ln) {
                                                tab.folded_lines.insert(clicked_ln);
                                            }
                                        } else {
                                            let set = self.breakpoints.entry(tab.path.clone()).or_default();
                                            if !set.remove(&clicked_ln) {
                                                set.insert(clicked_ln);
                                            }
                                        }
                                    }
                                }
                            }

                            // Reserve paint slots BEHIND TextEdit for active line highlight & find match highlights.
                            let edit_id = ui.make_persistent_id(("code_editor", &tab.path));
                            let editor_has_focus = ui.memory(|m| m.has_focus(edit_id));
                            let hl_code_x = gutter_rect.right() + 6.0;
                            let hl_right = (code_area_rect.right() - 8.0).max(hl_code_x + 40.0);
                            let hl_slot = ui.painter().add(egui::Shape::Noop);
                            let find_hl_slot = ui.painter().add(egui::Shape::Noop);
                            let galley_dy_id = edit_id.with("galley_dy");
                            let galley_dy = ctx
                                .data(|d| d.get_temp::<f32>(galley_dy_id))
                                .unwrap_or(0.0);
                            let glyph_h =
                                ui.fonts(|f| f.row_height(&FontId::monospace(font_size)));

                            // Paint ONLY visible line numbers, git diff bars, fold chevrons & diagnostic dots
                            let active_diags: Vec<(usize, usize, Severity, String, Option<String>)> = self
                                .diagnostics
                                .items_for(&tab.path)
                                .map(|d| (d.line, d.col, d.severity, d.message.clone(), d.quick_fix_import.clone()))
                                .collect();
                            let clip = ui.clip_rect();
                            let first_vis =
                                (((clip.top() - start_pos.y) / line_height).floor() as i64).max(0)
                                    as usize;
                            let last_vis = (((clip.bottom() - start_pos.y) / line_height).ceil()
                                as usize)
                                .min(tab.cached_line_count);
                            for ln in first_vis..last_vis {
                                let line_no = ln + 1;
                                // Cline-style activeLine & fadedOverlay sweep decorations
                                if let Some(anim) = &self.edit_anim {
                                    if anim.tab_path == tab.path {
                                        let line_top = start_pos.y + galley_dy + ln as f32 * line_height;
                                        let line_rect = Rect::from_min_size(
                                            Pos2::new(gutter_rect.right(), line_top),
                                            Vec2::new((code_area_rect.right() - gutter_rect.right()).max(100.0), line_height),
                                        );
                                        if ln == anim.active_line {
                                            ui.painter().rect(
                                                line_rect,
                                                Rounding::ZERO,
                                                Color32::from_rgba_unmultiplied(255, 255, 0, 48),
                                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 0, 128)),
                                            );
                                        } else if ln > anim.active_line {
                                            ui.painter().rect_filled(
                                                line_rect,
                                                Rounding::ZERO,
                                                Color32::from_rgba_unmultiplied(255, 255, 0, 18),
                                            );
                                        }
                                    }
                                }
                                // Center line numbers, breakpoint dots, and diagnostic dots on the actual glyph band.
                                let y = start_pos.y
                                    + galley_dy
                                    + ln as f32 * line_height
                                    + glyph_h * 0.5;
                                // Git diff gutter indicator bar (green = added, blue = modified, red = deleted)
                                if let Some((_, kind)) = tab.git_line_diffs.iter().find(|(l, _)| *l == line_no) {
                                    let gc = match kind {
                                        LineDiffKind::Added => theme::ACCENT_GREEN,
                                        LineDiffKind::Modified => theme::ACCENT_BLUE,
                                        LineDiffKind::Deleted => theme::ACCENT_RED,
                                    };
                                    let bar_h = if *kind == LineDiffKind::Deleted { 3.5 } else { line_height };
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(
                                            Pos2::new(gutter_rect.right() - 4.0, y - bar_h * 0.5),
                                            Vec2::new(2.5, bar_h),
                                        ),
                                        Rounding::same(1.0),
                                        gc,
                                    );
                                }
                                if fold_map.contains_key(&line_no) {
                                    icons::draw_chevron(
                                        ui,
                                        Pos2::new(gutter_rect.right() - 12.0, y),
                                        true,
                                        theme::TEXT_DIM,
                                    );
                                }
                                if self
                                    .breakpoints
                                    .get(&tab.path)
                                    .is_some_and(|s| s.contains(&line_no))
                                {
                                    ui.painter().circle_filled(
                                        Pos2::new(gutter_rect.left() + 8.0, y),
                                        4.2,
                                        theme::ACCENT_RED,
                                    );
                                }
                                let line_diag = active_diags.iter().find(|d| d.0 == line_no);
                                if let Some((_, _, sev, msg, qf)) = line_diag {
                                    let dcol = match sev {
                                        Severity::Error => theme::ACCENT_RED,
                                        Severity::Warning => theme::ACCENT_YELLOW,
                                    };
                                    // Inline error/warning underline (squiggle indicator)
                                    let uy = start_pos.y
                                        + galley_dy
                                        + ln as f32 * line_height
                                        + glyph_h;
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(gutter_rect.right() + 6.0, uy),
                                            Pos2::new(gutter_rect.right() + 180.0, uy),
                                        ],
                                        Stroke::new(1.5_f32, dcol),
                                    );
                                    let dot_pos = Pos2::new(gutter_rect.left() + 8.0, y);
                                    ui.painter().circle_filled(dot_pos, 3.2, dcol);
                                    let dot_hit = Rect::from_center_size(
                                        dot_pos,
                                        Vec2::new(14.0, line_height),
                                    );
                                    let dresp = ui.interact(
                                        dot_hit,
                                        Id::new(("diag_dot", line_no)),
                                        if qf.is_some() { Sense::click() } else { Sense::hover() },
                                    );
                                    if let Some(stmt) = qf {
                                        if dresp
                                            .on_hover_text(format!("{msg}\n(Click dot to apply `{stmt}`)"))
                                            .clicked()
                                        {
                                            gutter_quick_fix = Some(stmt.clone());
                                        }
                                    } else {
                                        dresp.on_hover_text(msg);
                                    }
                                }
                                let col = if line_diag.map(|d| d.2) == Some(Severity::Error) {
                                    theme::ACCENT_RED
                                } else if line_no == tab.cursor_line {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_DIM
                                };
                                if show_ln {
                                    ui.painter().text(
                                        Pos2::new(gutter_rect.right() - 22.0, y),
                                        Align2::RIGHT_CENTER,
                                        line_no.to_string(),
                                        FontId::monospace(font_size - 0.8),
                                        col,
                                    );
                                }
                            }

                            ui.add_space(6.0);

                            let wrap_w = if word_wrap_on {
                                (clip.width() - gutter_w - 18.0).max(160.0)
                            } else {
                                f32::INFINITY
                            };
                            let glyph_w = ui
                                .fonts(|f| f.glyph_width(&FontId::monospace(font_size), 'M'))
                                .max(font_size * 0.55);

                            // Indentation guides kept invisible per user preference
                            let _ = (show_guides, tab_size);

                            // Snapshot state BEFORE TextEdit for auto-closing pairs, smart skip-over,
                            // smart backspace, and Python auto-indent!
                            let prev_content = tab.content.clone();
                            let prev_range = egui::TextEdit::load_state(ctx, edit_id)
                                .and_then(|s| s.cursor.char_range());
                            let (typed_text, pressed_bs, pressed_enter, pressed_tab, shift_tab) =
                                ctx.input(|i| {
                                    let mut txt = None;
                                    for ev in &i.events {
                                        if let egui::Event::Text(s) = ev {
                                            if s != "\n" && s != "\r" && s != "\r\n" {
                                                txt = Some(s.clone());
                                            }
                                        }
                                    }
                                    (
                                        txt,
                                        i.key_pressed(Key::Backspace),
                                        i.key_pressed(Key::Enter),
                                        i.key_pressed(Key::Tab) && !i.modifiers.shift,
                                        i.key_pressed(Key::Tab) && i.modifiers.shift,
                                    )
                                });

                            let mut layouter = |ui: &egui::Ui, string: &str, _wrap_width: f32| {
                                let job = syntax::highlight_code_for(&tab.path, string, font_size, wrap_w);
                                ui.fonts(|f| f.layout_job(job))
                            };

                            // Hide egui's default cursor (which unconditionally expands +1.5px top & bottom
                            // beyond `line_height`, poking outside the active line highlight box) and draw
                            // our own pixel-aligned blinking cursor strictly inside the line highlight.
                            let saved_cursor_stroke = ui.visuals().text_cursor.stroke;
                            ui.visuals_mut().text_cursor.stroke =
                                Stroke::new(saved_cursor_stroke.width, Color32::TRANSPARENT);

                            let mut output = egui::TextEdit::multiline(&mut tab.content)
                                .id(edit_id)
                                .font(FontId::monospace(font_size))
                                .code_editor()
                                .frame(false)
                                .desired_width(edit_w)
                                .desired_rows(28)
                                .layouter(&mut layouter)
                                .show(ui);

                            ui.visuals_mut().text_cursor.stroke = saved_cursor_stroke;
                            ctx.data_mut(|d| {
                                d.insert_temp(galley_dy_id, output.galley_pos.y - start_pos.y)
                            });
                            // Inline Find match highlights (zero-lag, drawn behind code text)
                            if self.find_open && !self.find_query.is_empty() {
                                let fmatches = find_matches_in_text(
                                    &tab.content,
                                    &self.find_query,
                                    self.find_case_sensitive,
                                    self.find_whole_word,
                                    self.find_regex,
                                );
                                let mut shapes = Vec::new();
                                for (mi, &(cs, ce, ln)) in fmatches.iter().enumerate() {
                                    if ln < first_vis + 1 || ln > last_vis {
                                        continue;
                                    }
                                    let p0 = output
                                        .galley
                                        .pos_from_cursor(&output.galley.from_ccursor(egui::text::CCursor::new(cs)))
                                        .translate(output.galley_pos.to_vec2());
                                    let p1 = output
                                        .galley
                                        .pos_from_cursor(&output.galley.from_ccursor(egui::text::CCursor::new(ce)))
                                        .translate(output.galley_pos.to_vec2());
                                    let is_cur = mi == self.find_match_idx;
                                    let r = Rect::from_min_max(
                                        Pos2::new(p0.min.x - 1.0, p0.min.y),
                                        Pos2::new(p1.min.x.max(p0.min.x + 4.0) + 1.0, p0.min.y + glyph_h),
                                    );
                                    let fill = if is_cur {
                                        blend_srgb(theme::palette().bg_editor, Color32::from_rgb(245, 158, 11), 0.45)
                                    } else {
                                        blend_srgb(theme::palette().bg_editor, Color32::from_rgb(245, 158, 11), 0.22)
                                    };
                                    shapes.push(egui::Shape::rect_filled(r, Rounding::same(2.0), fill));
                                }
                                if !shapes.is_empty() {
                                    ui.painter().set(find_hl_slot, egui::Shape::Vec(shapes));
                                }
                            }
                            if editor_has_focus {
                                if let Some(range) = output.state.cursor.char_range() {
                                    let cr = output
                                        .galley
                                        .pos_from_cursor(
                                            &output.galley.from_ccursor(range.primary),
                                        )
                                        .translate(output.galley_pos.to_vec2());
                                    // epaint aligns glyphs to the top of `line_height`, leaving extra leading below.
                                    // Center the highlight box and cursor symmetrically on the actual glyph band.
                                    let glyph_center_y = cr.min.y + glyph_h * 0.5;
                                    let hl_h = line_height;
                                    let hl_top = glyph_center_y - hl_h * 0.5;
                                    let hl_bot = glyph_center_y + hl_h * 0.5;

                                    // Fill the reserved background slot centered on the actual glyph band.
                                    let pal = theme::palette();
                                    let t = self.settings.line_highlight_alpha.clamp(0.0, 0.30);
                                    if t > 0.001 {
                                        let target = if pal.is_light {
                                            Color32::from_rgb(15, 23, 42)
                                        } else {
                                            Color32::from_rgb(255, 255, 255)
                                        };
                                        let hl_fill = blend_srgb(pal.bg_editor, target, t);
                                        let highlight_rect = Rect::from_min_max(
                                            Pos2::new(hl_code_x, hl_top),
                                            Pos2::new(hl_right, hl_bot),
                                        );
                                        ui.painter().set(
                                            hl_slot,
                                            egui::epaint::RectShape::filled(
                                                highlight_rect,
                                                Rounding::same(4.0),
                                                hl_fill,
                                            ),
                                        );
                                    }

                                    // Draw custom blinking cursor strictly centered on the glyph band inside the highlight box.
                                    if ctx.input(|i| i.focused) {
                                        let now = ctx.input(|i| i.time);
                                        let blink_id = edit_id.with("custom_cursor_blink");
                                        let cur_idx = range.primary.index;
                                        let (prev_idx, last_t) = ctx
                                            .data(|d| d.get_temp::<(usize, f64)>(blink_id))
                                            .unwrap_or((cur_idx, now));
                                        let last_t = if output.response.changed() || cur_idx != prev_idx {
                                            now
                                        } else {
                                            last_t
                                        };
                                        ctx.data_mut(|d| d.insert_temp(blink_id, (cur_idx, last_t)));

                                        let tc = &ui.visuals().text_cursor;
                                        let elapsed = (now - last_t).max(0.0);
                                        let visible = if tc.blink {
                                            let total = (tc.on_duration + tc.off_duration).max(0.1);
                                            let phase = (elapsed % (total as f64)) as f32;
                                            let wake = if phase < tc.on_duration {
                                                tc.on_duration - phase
                                            } else {
                                                total - phase
                                            };
                                            ctx.request_repaint_after_secs(wake);
                                            phase < tc.on_duration
                                        } else {
                                            true
                                        };

                                        if visible {
                                            let half_h = (hl_h * 0.5 - 2.0).max(4.0);
                                            let x = cr.min.x;
                                            let p_top = ui.painter().round_pos_to_pixel_center(
                                                Pos2::new(x, glyph_center_y - half_h),
                                            );
                                            let p_bot = ui.painter().round_pos_to_pixel_center(
                                                Pos2::new(x, glyph_center_y + half_h),
                                            );
                                            ui.painter().line_segment(
                                                [p_top, p_bot],
                                                (saved_cursor_stroke.width, saved_cursor_stroke.color),
                                            );
                                        }
                                    }
                                }
                            }

                            output.response.context_menu(|ui| {
                                ui.set_min_width(175.0);
                                let sel_range = output.state.cursor.char_range().map(|r| {
                                    let lo = r.primary.index.min(r.secondary.index);
                                    let hi = r.primary.index.max(r.secondary.index);
                                    (lo, hi)
                                });
                                let has_sel = sel_range.is_some_and(|(lo, hi)| lo < hi);
                                let label = if has_sel {
                                    "AI Suggestion"
                                } else {
                                    "AI Suggestion (Insert)"
                                };
                                if ui.button(label).clicked() {
                                    let (lo, hi) = sel_range.unwrap_or((0, 0));
                                    let sel_text: String = tab
                                        .content
                                        .chars()
                                        .skip(lo)
                                        .take(hi.saturating_sub(lo))
                                        .collect();
                                    self.ai_inline_open = true;
                                    self.ai_inline_prompt.clear();
                                    self.ai_inline_range = Some((lo, hi));
                                    self.ai_inline_selected = sel_text;
                                    ui.close_menu();
                                }
                                ui.separator();
                                let sel_text: String = if let Some((lo, hi)) = sel_range {
                                    tab.content
                                        .chars()
                                        .skip(lo)
                                        .take(hi.saturating_sub(lo))
                                        .collect()
                                } else {
                                    String::new()
                                };
                                if ui.add_enabled(has_sel, egui::Button::new("Cut")).clicked() {
                                    if let Some((lo, hi)) = sel_range {
                                        ctx.copy_text(sel_text.clone());
                                        let b_lo = tab.content.char_indices().nth(lo).map(|(b, _)| b).unwrap_or(tab.content.len());
                                        let b_hi = tab.content.char_indices().nth(hi).map(|(b, _)| b).unwrap_or(tab.content.len());
                                        tab.content.replace_range(b_lo..b_hi, "");
                                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                                        tab.dirty = true;
                                    }
                                    ui.close_menu();
                                }
                                if ui.add_enabled(has_sel, egui::Button::new("Copy")).clicked() {
                                    ctx.copy_text(sel_text.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Paste").clicked() {
                                    output.response.request_focus();
                                    ctx.input_mut(|i| {
                                        i.events.push(egui::Event::Key {
                                            key: Key::V,
                                            physical_key: Some(Key::V),
                                            pressed: true,
                                            repeat: false,
                                            modifiers: egui::Modifiers::CTRL,
                                        });
                                    });
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Select All").clicked() {
                                    let end_c = tab.content.chars().count();
                                    let mut st = output.state.clone();
                                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(end_c),
                                    )));
                                    st.store(ctx, edit_id);
                                    output.response.request_focus();
                                    ui.close_menu();
                                }
                            });

                            // Jump to line when clicked in Problems tab
                            if let Some(target_ln) = self.pending_jump_line.take() {
                                let mut char_off = 0usize;
                                for (i, l) in tab.content.split('\n').enumerate() {
                                    if i + 1 >= target_ln {
                                        break;
                                    }
                                    char_off += l.chars().count() + 1;
                                }
                                let c = egui::text::CCursor::new(char_off);
                                output.state.cursor.set_char_range(Some(
                                    egui::text::CCursorRange::one(c),
                                ));
                                output.state.clone().store(ctx, edit_id);
                                output.response.request_focus();
                            }

                            let word_at_char = |text: &str, cidx: usize| -> String {
                                let chars: Vec<char> = text.chars().collect();
                                if chars.is_empty() {
                                    return String::new();
                                }
                                let mut i = cidx.min(chars.len().saturating_sub(1));
                                let is_id = |c: char| c.is_ascii_alphanumeric() || c == '_';
                                if !is_id(chars[i]) && i > 0 && is_id(chars[i - 1]) {
                                    i -= 1;
                                }
                                if !is_id(chars[i]) {
                                    return String::new();
                                }
                                let mut lo = i;
                                while lo > 0 && is_id(chars[lo - 1]) {
                                    lo -= 1;
                                }
                                let mut hi = i + 1;
                                while hi < chars.len() && is_id(chars[hi]) {
                                    hi += 1;
                                }
                                chars[lo..hi].iter().collect()
                            };

                            if output.response.hovered() {
                                if let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) {
                                    let rel = ptr - output.galley_pos;
                                    let cc = output.galley.cursor_from_pos(rel).ccursor;
                                    let w = word_at_char(&tab.content, cc.index);
                                    if !w.is_empty() {
                                        if hover_docs_on {
                                            // Only show hover docs when the call/format is not already complete
                                            let line_start = tab.content.chars().take(cc.index).collect::<String>()
                                                .rfind('\n').map(|i| i + 1).unwrap_or(0);
                                            let rest_of_line = tab.content.get(line_start..).unwrap_or("")
                                                .split('\n').next().unwrap_or("");
                                            let already_complete = rest_of_line.contains(&format!("{w}("))
                                                && rest_of_line.contains(')');
                                            if !already_complete {
                                                if let Some(doc) = syntax::hover_doc_for(&tab.path, &w, &tab.content) {
                                                    let (sig, desc) = doc.split_once('\n').unwrap_or((&doc, ""));
                                                    egui::show_tooltip(
                                                        ctx,
                                                        output.response.layer_id,
                                                        Id::new("py_hover_doc"),
                                                        |ui| {
                                                            ui.set_max_width(360.0);
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 0.0;
                                                                if let Some((fname, params)) = sig.split_once('(') {
                                                                    ui.label(RichText::new(fname).font(FontId::monospace(12.2)).color(theme::ACCENT_BLUE).strong());
                                                                    ui.label(RichText::new(format!("({params}")).font(FontId::monospace(12.0)).color(theme::ACCENT_YELLOW));
                                                                } else {
                                                                    ui.label(RichText::new(sig).font(FontId::monospace(12.0)).color(theme::ACCENT_BLUE));
                                                                }
                                                            });
                                                            if !desc.is_empty() {
                                                                ui.add_space(3.0);
                                                                ui.label(RichText::new(desc).size(11.4).color(theme::TEXT_MUTED));
                                                            }
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                        if ctx.input(|i| i.modifiers.ctrl && i.pointer.primary_clicked()) {
                                            goto_def_target = syntax::find_definition(
                                                &w,
                                                &tab.content,
                                                &tab.path,
                                                self.root_folder.as_deref(),
                                            );
                                        }
                                    }
                                }
                            }
                            if goto_def_target.is_none()
                                && output.response.has_focus()
                                && ctx.input(|i| i.key_pressed(Key::F12))
                            {
                                if let Some(cr) = output.state.cursor.char_range() {
                                    let w = word_at_char(&tab.content, cr.primary.index);
                                    goto_def_target = syntax::find_definition(
                                        &w,
                                        &tab.content,
                                        &tab.path,
                                        self.root_folder.as_deref(),
                                    );
                                }
                            }

                            if output.response.changed() {
                                // Apply VS Code-style auto-closing pairs, wrap selection,
                                // smart skip-over, smart backspace, and Python auto-indent!
                                if let (Some(pr), Some(cur_r)) =
                                    (prev_range, output.state.cursor.char_range())
                                {
                                    let p_lo = pr.primary.index.min(pr.secondary.index);
                                    let p_hi = pr.primary.index.max(pr.secondary.index);
                                    let had_sel = p_lo != p_hi;
                                    let pair_for = |c: char| match c {
                                        '(' => Some(')'),
                                        '[' => Some(']'),
                                        '{' => Some('}'),
                                        '"' => Some('"'),
                                        '\'' => Some('\''),
                                        _ => None,
                                    };
                                    let char_to_byte = |s: &str, ci: usize| -> usize {
                                        s.char_indices()
                                            .nth(ci)
                                            .map(|(b, _)| b)
                                            .unwrap_or(s.len())
                                    };

                                    if let Some(ref ts) = typed_text {
                                        if ts.chars().count() == 1 {
                                            let ch = ts.chars().next().unwrap();
                                            let prev_after_ch = prev_content
                                                .chars()
                                                .nth(p_hi);

                                            if had_sel {
                                                if let Some(close) = pair_for(ch) {
                                                    let s_b = char_to_byte(&prev_content, p_lo);
                                                    let e_b = char_to_byte(&prev_content, p_hi);
                                                    let selected = &prev_content[s_b..e_b];
                                                    let mut next = String::with_capacity(
                                                        prev_content.len() + 2,
                                                    );
                                                    next.push_str(&prev_content[..s_b]);
                                                    next.push(ch);
                                                    next.push_str(selected);
                                                    next.push(close);
                                                    next.push_str(&prev_content[e_b..]);
                                                    tab.content = next;
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::two(
                                                            egui::text::CCursor::new(p_lo + 1),
                                                            egui::text::CCursor::new(p_hi + 1),
                                                        ),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            } else if matches!(ch, ')' | ']' | '}' | '"' | '\'')
                                                && prev_after_ch == Some(ch)
                                            {
                                                // Skip over existing closer instead of doubling it!
                                                let cur_ci = cur_r.primary.index;
                                                if cur_ci > 0 {
                                                    let b_del = char_to_byte(&tab.content, cur_ci - 1);
                                                    let b_end = char_to_byte(&tab.content, cur_ci);
                                                    tab.content.replace_range(b_del..b_end, "");
                                                    let c = egui::text::CCursor::new(cur_ci);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            } else if auto_pairs_on {
                                                if let Some(close) = pair_for(ch) {
                                                    // Auto-insert matching closing bracket/quote
                                                    let cur_ci = cur_r.primary.index;
                                                    let b_pos = char_to_byte(&tab.content, cur_ci);
                                                    tab.content.insert(b_pos, close);
                                                    let c = egui::text::CCursor::new(cur_ci);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            }
                                        }
                                    } else if pressed_bs && !had_sel && p_lo > 0 {
                                        // 1) Smart backspace: delete both chars of an empty pair
                                        let del_ch = prev_content.chars().nth(p_lo - 1);
                                        let nxt_ch = prev_content.chars().nth(p_lo);
                                        let mut deleted_pair = false;
                                        if let (Some(o), Some(c)) = (del_ch, nxt_ch) {
                                            if pair_for(o) == Some(c) {
                                                let cur_ci = cur_r.primary.index;
                                                let b_s = char_to_byte(&tab.content, cur_ci);
                                                let b_e = char_to_byte(&tab.content, cur_ci + 1);
                                                if b_s < b_e && b_e <= tab.content.len() {
                                                    tab.content.replace_range(b_s..b_e, "");
                                                    output.state.clone().store(ctx, edit_id);
                                                    deleted_pair = true;
                                                }
                                            }
                                        }
                                        // 2) Smart unindent: snap leading spaces back to previous 4-space stop
                                        if !deleted_pair {
                                            let cur_ci = cur_r.primary.index;
                                            let b_pos = char_to_byte(&tab.content, cur_ci);
                                            let line_start = tab.content[..b_pos]
                                                .rfind('\n')
                                                .map(|i| i + 1)
                                                .unwrap_or(0);
                                            let before_on_line = &tab.content[line_start..b_pos];
                                            if del_ch == Some(' ')
                                                && !before_on_line.is_empty()
                                                && before_on_line.bytes().all(|b| b == b' ')
                                            {
                                                let rem = before_on_line.len() % 4;
                                                if rem > 0 {
                                                    let del_from = b_pos - rem;
                                                    tab.content.replace_range(del_from..b_pos, "");
                                                    let c = egui::text::CCursor::new(cur_ci - rem);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            }
                                        }
                                    } else if pressed_enter && !had_sel {
                                        // Python auto-indent after newline:
                                        // - Keep previous line's indentation
                                        // - +4 spaces after ':' (ignoring trailing # comments) or after open '(', '[', '{'
                                        // - Split empty bracket pair across indented lines
                                        let cur_ci = cur_r.primary.index;
                                        let b_pos = char_to_byte(&tab.content, cur_ci);
                                        let before_cur = &tab.content[..b_pos];
                                        if let Some(nl_pos) = before_cur.rfind('\n') {
                                            let prev_line_slice = &before_cur[..nl_pos];
                                            let line_start = prev_line_slice
                                                .rfind('\n')
                                                .map(|i| i + 1)
                                                .unwrap_or(0);
                                            let prev_line = &prev_line_slice[line_start..];
                                            let base_indent: String = prev_line
                                                .chars()
                                                .take_while(|c| *c == ' ' || *c == '\t')
                                                .collect();
                                            let code_part = prev_line
                                                .split('#')
                                                .next()
                                                .unwrap_or(prev_line)
                                                .trim_end();
                                            let next_ch = tab.content[b_pos..].chars().next();
                                            let prev_last = code_part.chars().last();
                                            let open_pair = matches!(
                                                (prev_last, next_ch),
                                                (Some('('), Some(')'))
                                                    | (Some('['), Some(']'))
                                                    | (Some('{'), Some('}'))
                                            );
                                            let extra = code_part.ends_with(':')
                                                || matches!(prev_last, Some('(' | '[' | '{'));
                                            if open_pair {
                                                let insert =
                                                    format!("{base_indent}    \n{base_indent}");
                                                tab.content.insert_str(b_pos, &insert);
                                                let new_ci =
                                                    cur_ci + base_indent.chars().count() + 4;
                                                let c = egui::text::CCursor::new(new_ci);
                                                output.state.cursor.set_char_range(Some(
                                                    egui::text::CCursorRange::one(c),
                                                ));
                                                output.state.clone().store(ctx, edit_id);
                                            } else {
                                                let mut indent = base_indent;
                                                if extra {
                                                    indent.push_str("    ");
                                                }
                                                if !indent.is_empty() {
                                                    tab.content.insert_str(b_pos, &indent);
                                                    let new_ci = cur_ci + indent.chars().count();
                                                    let c = egui::text::CCursor::new(new_ci);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            }
                                        }
                                    } else if pressed_tab && !ac_was_open && !had_sel {
                                        // Replace raw '\t' with 4 spaces (Python PEP 8 standard)
                                        let cur_ci = cur_r.primary.index;
                                        if cur_ci > 0
                                            && tab.content.chars().nth(cur_ci - 1) == Some('\t')
                                        {
                                            let b_del = char_to_byte(&tab.content, cur_ci - 1);
                                            let b_end = char_to_byte(&tab.content, cur_ci);
                                            tab.content.replace_range(b_del..b_end, "    ");
                                            let c = egui::text::CCursor::new(cur_ci + 3);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
                                            output.state.clone().store(ctx, edit_id);
                                        }
                                    } else if shift_tab && !had_sel {
                                        // Shift+Tab: dedent current line by up to 4 spaces
                                        let cur_ci = cur_r.primary.index;
                                        let b_pos = char_to_byte(&tab.content, cur_ci);
                                        let line_start = tab.content[..b_pos]
                                            .rfind('\n')
                                            .map(|i| i + 1)
                                            .unwrap_or(0);
                                        let remove_n = tab.content[line_start..]
                                            .bytes()
                                            .take(4)
                                            .take_while(|b| *b == b' ')
                                            .count();
                                        if remove_n > 0 {
                                            tab.content
                                                .replace_range(line_start..line_start + remove_n, "");
                                            let new_ci = cur_ci.saturating_sub(remove_n);
                                            let c = egui::text::CCursor::new(new_ci);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
                                            output.state.clone().store(ctx, edit_id);
                                        }
                                    }
                                }

                                tab.dirty = true;
                                tab.last_edit = Some(Instant::now());
                                tab.diag_pending = true;
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                                tab.recompute_git_diffs();
                                // Instant static feedback right while typing!
                                if diag_enabled
                                    && tab
                                        .path
                                        .extension()
                                        .and_then(|e| e.to_str())
                                        .map(|e| e.eq_ignore_ascii_case("py"))
                                        .unwrap_or(false)
                                {
                                    let instant =
                                        super::diagnostics::fast_static_check(&tab.path, &tab.content);
                                    self.diagnostics.items.retain(|d| d.path != tab.path);
                                    self.diagnostics.items.extend(instant);
                                }
                            }

                            // Highlight matching bracket pair under cursor (VS Code polish!)
                            if match_brackets_on {
                                if let Some(range) = output.state.cursor.char_range() {
                                    if let Some((a, b)) = find_matching_bracket(
                                        &tab.content,
                                        range.primary.index,
                                    ) {
                                        let lo = a.min(b);
                                        let hi = a.max(b);
                                        let line_gap = tab
                                            .content
                                            .chars()
                                            .skip(lo)
                                            .take(hi - lo)
                                            .filter(|&c| c == '\n')
                                            .count();
                                        if line_gap >= 5 {
                                            let hi_col = if theme::palette().is_light {
                                                Color32::from_rgb(0, 95, 184)
                                            } else {
                                                Color32::WHITE
                                            };
                                            let b_fmt = egui::text::TextFormat {
                                                font_id: FontId::monospace(font_size),
                                                color: hi_col,
                                                line_height: Some(line_height),
                                                ..Default::default()
                                            };
                                            for ci in [a, b] {
                                                if let Some(ch) = tab.content.chars().nth(ci) {
                                                    let cr = egui::text::CCursor::new(ci);
                                                    let r = output
                                                        .galley
                                                        .pos_from_cursor(
                                                            &output.galley.from_ccursor(cr),
                                                        )
                                                        .translate(output.galley_pos.to_vec2());
                                                    let mut job = egui::text::LayoutJob::default();
                                                    job.append(
                                                        &ch.to_string(),
                                                        0.0,
                                                        b_fmt.clone(),
                                                    );
                                                    let g = ui.fonts(|f| f.layout_job(job));
                                                    ui.painter().galley(r.left_top(), g.clone(), hi_col);
                                                    ui.painter().galley(
                                                        r.left_top() + Vec2::new(0.55, 0.0),
                                                        g,
                                                        hi_col,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            let _ = glyph_w;

                            // Draw red/yellow wavy squiggly underlines for diagnostics
                            let code_left = gutter_rect.right() + 6.0;
                            let approx_cw = ui
                                .fonts(|f| f.glyph_width(&FontId::monospace(font_size), 'M'))
                                .max(font_size * 0.55);
                            for (ln, col, sev, msg, _) in &active_diags {
                                if *ln < first_vis + 1 || *ln > last_vis {
                                    continue;
                                }
                                let y_base =
                                    start_pos.y + galley_dy + (ln.saturating_sub(1) as f32) * line_height + glyph_h;
                                let line_text = tab
                                    .content
                                    .split('\n')
                                    .nth(ln.saturating_sub(1))
                                    .unwrap_or("");
                                let x_start =
                                    code_left + (col.saturating_sub(1) as f32) * approx_cw;
                                let line_end_x = code_left
                                    + (line_text.chars().count().max(*col) as f32) * approx_cw;
                                let x_end = (x_start + approx_cw * 4.0).max(line_end_x).max(x_start + 14.0);
                                let wave_col = match sev {
                                    Severity::Error => theme::ACCENT_RED,
                                    Severity::Warning => theme::ACCENT_YELLOW,
                                };
                                let step = 3.5_f32;
                                let mut x = x_start;
                                let mut up = true;
                                while x < x_end {
                                    let nx = (x + step).min(x_end);
                                    let y0 = if up { y_base } else { y_base - 2.2 };
                                    let y1 = if up { y_base - 2.2 } else { y_base };
                                    ui.painter().line_segment(
                                        [Pos2::new(x, y0), Pos2::new(nx, y1)],
                                        Stroke::new(1.1_f32, wave_col),
                                    );
                                    x = nx;
                                    up = !up;
                                }
                                let hit = Rect::from_min_max(
                                    Pos2::new(x_start, y_base - line_height),
                                    Pos2::new(x_end, y_base + 2.0),
                                );
                                ui.interact(hit, Id::new(("diag_wave", *ln, *col)), Sense::hover())
                                    .on_hover_text(msg);
                            }

                            // Update cursor Ln/Col from galley cursor_range
                            if let Some(range) = output.state.cursor.char_range() {
                                let cursor_char = range.primary.index;
                                let byte_idx = tab
                                    .content
                                    .char_indices()
                                    .nth(cursor_char)
                                    .map(|(b, _)| b)
                                    .unwrap_or(tab.content.len());
                                let before = &tab.content[..byte_idx];
                                let ln = before.matches('\n').count() + 1;
                                let col = before
                                    .rfind('\n')
                                    .map(|i| before[i + 1..].chars().count() + 1)
                                    .unwrap_or_else(|| before.chars().count() + 1);
                                tab.cursor_line = ln;
                                tab.cursor_col = col;

                                // Floating File-Type-Aware Autocomplete Bar (all languages)
                                if output.response.has_focus() && !ac_esc_pressed {
                                    let prefix_start = before
                                        .char_indices()
                                        .rfind(|&(_, c)| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
                                        .map(|(i, c)| i + c.len_utf8())
                                        .unwrap_or(0);
                                    // Keep `-` only inside CSS/HTML/Lisp-like files
                                    let active_lang = syntax::detect_language(&tab.path);
                                    let allow_dash = matches!(
                                        active_lang,
                                        syntax::Language::Css | syntax::Language::HtmlXml | syntax::Language::Clojure
                                    );
                                    let prefix_start = if allow_dash {
                                        prefix_start
                                    } else {
                                        before
                                            .char_indices()
                                            .rfind(|&(_, c)| !c.is_ascii_alphanumeric() && c != '_')
                                            .map(|(i, c)| i + c.len_utf8())
                                            .unwrap_or(0)
                                    };
                                    let prefix = &before[prefix_start..];
                                    let after_dot = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'.';
                                    let after_double_colon = prefix_start >= 2
                                        && before.as_bytes()[prefix_start - 1] == b':'
                                        && before.as_bytes()[prefix_start - 2] == b':';
                                    let after_arrow = prefix_start >= 2
                                        && before.as_bytes()[prefix_start - 1] == b'>'
                                        && before.as_bytes()[prefix_start - 2] == b'-';
                                    let after_hash = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'#';
                                    let after_at = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'@';
                                    let after_lt = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'<';

                                    let mut suggestions = syntax::suggest_completions_for(
                                        &tab.path,
                                        &tab.content,
                                        prefix,
                                        after_dot,
                                        after_double_colon,
                                        after_arrow,
                                        after_hash,
                                        after_at,
                                        after_lt,
                                    );

                                    if !suggestions.is_empty() {
                                        ac_now_open = true;
                                        suggestions.truncate(12);
                                        if self.ac_index >= suggestions.len() {
                                            self.ac_index = suggestions.len() - 1;
                                        }
                                        let mut chosen: Option<(String, &'static str)> = None;
                                        if ac_tab_pressed {
                                            chosen = Some(suggestions[self.ac_index].clone());
                                        }

                                        let cursor_pos = output
                                            .cursor_range
                                            .map(|cr| {
                                                output
                                                    .galley
                                                    .pos_from_cursor(&cr.primary)
                                                    .translate(output.galley_pos.to_vec2())
                                                    .left_bottom()
                                            })
                                            .unwrap_or(output.response.rect.left_top());

                                        egui::Area::new(Id::new("python_autocomplete"))
                                            .order(Order::Foreground)
                                            .fixed_pos(cursor_pos + Vec2::new(0.0, 2.0))
                                            .show(ctx, |ui| {
                                                Frame::none()
                                                    .fill(theme::BG_POPUP)
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        theme::BORDER_STRONG,
                                                    ))
                                                    .rounding(Rounding::same(5.0))
                                                    .shadow(egui::Shadow {
                                                        offset: Vec2::new(0.0, 4.0),
                                                        blur: 14.0,
                                                        spread: 0.0,
                                                        color: Color32::from_black_alpha(120),
                                                    })
                                                    .inner_margin(Margin::same(3.0))
                                                    .show(ui, |ui| {
                                                        ui.set_min_width(280.0);
                                                        ui.spacing_mut().item_spacing =
                                                            Vec2::new(0.0, 1.0);
                                                        for (idx, (word, kind)) in
                                                            suggestions.iter().enumerate()
                                                        {
                                                            let sel = idx == self.ac_index;
                                                            let (rr, rr_resp) = ui
                                                                .allocate_exact_size(
                                                                    Vec2::new(280.0, 22.0),
                                                                    Sense::click(),
                                                                );
                                                            if sel {
                                                                ui.painter().rect_filled(
                                                                    rr,
                                                                    Rounding::same(3.0),
                                                                    theme::BG_SELECTED,
                                                                );
                                                            } else if rr_resp.hovered() {
                                                                ui.painter().rect_filled(
                                                                    rr,
                                                                    Rounding::same(3.0),
                                                                    theme::BG_HOVER,
                                                                );
                                                            }
                                                            icons::draw_autocomplete_kind_icon(
                                                                ui,
                                                                Pos2::new(
                                                                    rr.left() + 12.0,
                                                                    rr.center().y,
                                                                ),
                                                                kind,
                                                            );
                                                            ui.painter().text(
                                                                Pos2::new(
                                                                    rr.left() + 26.0,
                                                                    rr.center().y,
                                                                ),
                                                                Align2::LEFT_CENTER,
                                                                word,
                                                                FontId::monospace(12.2),
                                                                if sel {
                                                                    theme::TEXT_BRIGHT
                                                                } else {
                                                                    theme::TEXT_PRIMARY
                                                                },
                                                            );
                                                            ui.painter().text(
                                                                Pos2::new(
                                                                    rr.right() - 8.0,
                                                                    rr.center().y,
                                                                ),
                                                                Align2::RIGHT_CENTER,
                                                                if sel { "Tab" } else { *kind },
                                                                FontId::proportional(9.8),
                                                                theme::TEXT_DIM,
                                                            );
                                                            if rr_resp.clicked()
                                                                || (rr_resp.hovered()
                                                                    && ctx.input(|i| {
                                                                        i.pointer.primary_pressed()
                                                                    }))
                                                            {
                                                                chosen =
                                                                    Some((word.clone(), *kind));
                                                            }
                                                        }
                                                    });
                                            });

                                        if let Some((word, kind)) = chosen {
                                            let replace_start = if (after_hash && word.starts_with('#'))
                                                || (after_at && word.starts_with('@'))
                                            {
                                                prefix_start.saturating_sub(1)
                                            } else {
                                                prefix_start
                                            };
                                            let next_is_paren =
                                                tab.content[byte_idx..].starts_with('(');
                                            let add_parens = (kind == "method" || kind == "fn")
                                                && !word.ends_with('!')
                                                && !word.contains(' ')
                                                && !word.starts_with('#')
                                                && !word.starts_with('@')
                                                && !next_is_paren
                                                && !matches!(
                                                    active_lang,
                                                    syntax::Language::Haskell
                                                        | syntax::Language::OCaml
                                                        | syntax::Language::FSharp
                                                        | syntax::Language::Shell
                                                        | syntax::Language::Batch
                                                        | syntax::Language::PowerShell
                                                        | syntax::Language::Assembly
                                                );
                                            let insert_text = if add_parens {
                                                format!("{word}()")
                                            } else {
                                                word.clone()
                                            };
                                            let cursor_offset = if add_parens {
                                                word.len() + 1
                                            } else {
                                                word.len()
                                            };
                                            let mut new_content = String::with_capacity(
                                                tab.content.len() + insert_text.len(),
                                            );
                                            new_content.push_str(&tab.content[..replace_start]);
                                            new_content.push_str(&insert_text);
                                            new_content.push_str(&tab.content[byte_idx..]);
                                            tab.content = new_content;
                                            tab.dirty = true;
                                            tab.last_edit = Some(Instant::now());
                                            tab.cached_line_count =
                                                tab.content.split('\n').count().max(1);
                                            let new_char_idx =
                                                tab.content[..replace_start + cursor_offset]
                                                    .chars()
                                                    .count();
                                            let c = egui::text::CCursor::new(new_char_idx);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
                                            output.state.store(ctx, output.response.id);
                                            output.response.request_focus();
                                            self.ac_index = 0;
                                            ac_now_open = false;
                                        }
                                    }
                                }
                            }
                        });
                        });
                        scroll_out
                        };
                        (
                            scroll_out.state.offset.y,
                            scroll_out.inner_rect.height(),
                            scroll_out.content_size.y,
                            ai_accept_inline,
                            ai_close_inline,
                            ai_submit_inline,
                        )
                    },
                )
                .inner
                };

                // Right-side Minimap column (docked beside editor, no vertical separator,
                // renders real miniature syntax-highlighted code and scrolls by chunk without
                // moving the editor cursor or highlighting an individual line).
                let (cur_scroll_y, editor_view_h, editor_content_h, ai_accept_inline, ai_close_inline, ai_submit_inline) = scroll_metrics;
                if show_mm && mm_rect.width() > 24.0 && mm_rect.height() > 24.0 {
                    let pal = theme::palette();
                    let mm_font_size = 1.75_f32;
                    let mm_line_h = 2.4_f32;
                    let mm_pad_x = 3.0_f32;
                    let mm_pad_y = 4.0_f32;
                    let mm_view_h = (mm_rect.height() - mm_pad_y * 2.0).max(20.0);
                    let total_lines = tab.cached_line_count.max(1);
                    let mm_content_h = total_lines as f32 * mm_line_h;
                    let max_editor_scroll = (editor_content_h - editor_view_h).max(0.0);
                    let scroll_frac = if max_editor_scroll > 0.0 {
                        (cur_scroll_y / max_editor_scroll).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let mm_max_scroll = (mm_content_h - mm_view_h).max(0.0);
                    let mm_offset_y = scroll_frac * mm_max_scroll;
                    let mm_start_line = (mm_offset_y / mm_line_h).floor() as usize;
                    let mm_sub_y = mm_offset_y - mm_start_line as f32 * mm_line_h;
                    let mm_max_vis_lines = (mm_view_h / mm_line_h).ceil() as usize;
                    let mm_end_line = (mm_start_line + mm_max_vis_lines + 2).min(total_lines);

                    let vis_editor_lines = (editor_view_h / line_height).max(1.0);
                    let chunk_h = (vis_editor_lines * mm_line_h).clamp(24.0, mm_view_h);

                    let mm_slice: String = tab
                        .content
                        .split('\n')
                        .skip(mm_start_line)
                        .take(mm_end_line.saturating_sub(mm_start_line))
                        .collect::<Vec<_>>()
                        .join("\n");

                    let mm_diags: Vec<(usize, Severity)> = self
                        .diagnostics
                        .items_for(&tab.path)
                        .map(|d| (d.line, d.severity))
                        .collect();
                    let ai_range = self.ai_inline_range;
                    let ai_review = self.ai_inline_review;
                    let ai_line_opt = if ai_review {
                        ai_range.map(|(lo, _)| {
                            tab.content.chars().take(lo).filter(|&c| c == '\n').count() + 1
                        })
                    } else {
                        None
                    };
                    let ai_span_lines = if ai_review {
                        self.ai_inline_pending_text
                            .as_deref()
                            .map(|t| t.lines().count().max(1))
                            .unwrap_or(1)
                    } else {
                        0
                    };

                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(mm_rect), |ui| {
                        ui.set_clip_rect(mm_rect);
                        let (r, mm_resp) =
                            ui.allocate_exact_size(mm_rect.size(), Sense::click_and_drag());
                        let p = ui.painter_at(r);
                        p.rect_filled(r, Rounding::ZERO, pal.bg_editor);

                        // Soft rounded chunk hover overlay (drawn behind the miniature code text)
                        if mm_resp.hovered() || mm_resp.dragged() {
                            if let Some(hp) = ctx.input(|i| i.pointer.hover_pos()) {
                                let cy = (hp.y - chunk_h * 0.5)
                                    .clamp(r.top() + 2.0, (r.bottom() - 2.0 - chunk_h).max(r.top() + 2.0));
                                let chunk_r = Rect::from_min_size(
                                    Pos2::new(r.left() + 2.0, cy),
                                    Vec2::new((r.width() - 4.0).max(8.0), chunk_h),
                                );
                                let hover_tint = if pal.is_light {
                                    Color32::from_rgb(15, 23, 42)
                                } else {
                                    Color32::from_rgb(255, 255, 255)
                                };
                                p.rect_filled(
                                    chunk_r,
                                    Rounding::same(5.0),
                                    blend_srgb(pal.bg_editor, hover_tint, 0.065),
                                );
                            }
                        }

                        // Real miniature syntax-highlighted code (no solid boxes), clipped inside
                        // the right margin so long lines never spill over the edge or markers.
                        let mm_text_clip = Rect::from_min_max(
                            Pos2::new(r.left() + mm_pad_x, r.top() + mm_pad_y),
                            Pos2::new((r.right() - 5.0).max(r.left() + mm_pad_x + 4.0), (r.bottom() - mm_pad_y).max(r.top() + mm_pad_y + 4.0)),
                        );
                        let mm_job =
                            syntax::highlight_code_minimap_for(&tab.path, &mm_slice, mm_font_size, mm_line_h);
                        let mm_galley = ui.fonts(|f| f.layout_job(mm_job));
                        ui.painter_at(mm_text_clip).galley(
                            Pos2::new(r.left() + mm_pad_x, r.top() + mm_pad_y - mm_sub_y),
                            mm_galley,
                            pal.text_primary,
                        );

                        // Git diff markers mirrored on left edge of minimap
                        for (g_line, kind) in &tab.git_line_diffs {
                            if *g_line > mm_start_line && *g_line <= mm_end_line {
                                let y = r.top()
                                    + mm_pad_y
                                    + (*g_line - 1 - mm_start_line) as f32 * mm_line_h
                                    - mm_sub_y;
                                let c = match kind {
                                    LineDiffKind::Added => theme::ACCENT_GREEN,
                                    LineDiffKind::Modified => theme::ACCENT_BLUE,
                                    LineDiffKind::Deleted => theme::ACCENT_RED,
                                };
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(r.left() + 1.0, y),
                                        Vec2::new(2.0, mm_line_h.max(2.0)),
                                    ),
                                    Rounding::same(0.5),
                                    c,
                                );
                            }
                        }

                        // Diagnostic markers (right edge) & AI edit markers (left edge)
                        for (d_line, sev) in &mm_diags {
                            if *d_line > mm_start_line && *d_line <= mm_end_line {
                                let y = r.top()
                                    + mm_pad_y
                                    + (*d_line - 1 - mm_start_line) as f32 * mm_line_h
                                    - mm_sub_y;
                                let c = match sev {
                                    Severity::Error => theme::ACCENT_RED,
                                    Severity::Warning => theme::ACCENT_YELLOW,
                                };
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(r.right() - 4.0, y),
                                        Vec2::new(3.0, mm_line_h.max(2.5)),
                                    ),
                                    Rounding::same(1.0),
                                    c,
                                );
                            }
                        }
                        if let Some(ai_ln) = ai_line_opt {
                            let ai_end = ai_ln + ai_span_lines.saturating_sub(1);
                            let vis_lo = ai_ln.max(mm_start_line + 1);
                            let vis_hi = ai_end.min(mm_end_line);
                            if vis_lo <= vis_hi {
                                let y0 = r.top()
                                    + mm_pad_y
                                    + (vis_lo - 1 - mm_start_line) as f32 * mm_line_h
                                    - mm_sub_y;
                                let h = ((vis_hi - vis_lo + 1) as f32 * mm_line_h).max(4.0);
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(r.left() + 2.0, y0),
                                        Vec2::new(2.5, h),
                                    ),
                                    Rounding::same(1.0),
                                    theme::ACCENT_GREEN,
                                );
                            }
                        }

                        // Clicking/dragging scrolls the chunk proportionally without moving cursor
                        if mm_resp.clicked() || mm_resp.dragged() {
                            if let Some(pos) = mm_resp.interact_pointer_pos() {
                                if max_editor_scroll > 0.0 && mm_content_h > chunk_h {
                                    let click_y = (pos.y - r.top() - mm_pad_y + mm_offset_y
                                        - chunk_h * 0.5)
                                        .max(0.0);
                                    let target_frac =
                                        (click_y / (mm_content_h - chunk_h)).clamp(0.0, 1.0);
                                    mm_scroll_target = Some(target_frac * max_editor_scroll);
                                }
                            }
                        }
                    });
                }

                if !review_ui_actions.is_empty() {
                    self.handle_review_ui_actions(ctx, review_ui_actions);
                }
                if ai_accept_inline {
                    self.ai_inline_open = false;
                    self.ai_inline_loading = false;
                    self.ai_inline_review = false;
                    self.ai_inline_pending_text = None;
                    self.ai_inline_rx = None;
                    self.show_toast("AI changes accepted");
                } else if self.ai_inline_open
                    && (ai_close_inline || ctx.input(|i| i.key_pressed(Key::Escape)))
                {
                    if self.ai_inline_review {
                        if let Some(idx) = self.active_tab_idx {
                            if let Some(tab) = self.open_tabs.get_mut(idx) {
                                tab.content = self.ai_inline_orig_content.clone();
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                            }
                        }
                        self.show_toast("AI changes undone");
                    }
                    self.ai_inline_open = false;
                    self.ai_inline_loading = false;
                    self.ai_inline_review = false;
                    self.ai_inline_pending_text = None;
                    self.ai_inline_rx = None;
                } else if ai_submit_inline
                    && !self.ai_inline_loading
                    && !self.ai_inline_prompt.trim().is_empty()
                {
                    if let Some(model) = self.settings.ai_config.active_model().cloned() {
                        let instr = self.ai_inline_prompt.trim().to_string();
                        let sel = self.ai_inline_selected.clone();
                        let (tx, rx) = mpsc::channel();
                        self.ai_inline_rx = Some(rx);
                        self.ai_inline_loading = true;
                        let ctx_clone = ctx.clone();
                        std::thread::spawn(move || {
                            let res = ai::generate_code_edit(&model, &instr, &sel);
                            let _ = tx.send(res);
                            ctx_clone.request_repaint();
                        });
                    } else {
                        self.show_toast("Configure an AI model in Settings → AI Providers first");
                    }
                }

                if let Some(sy) = mm_scroll_target {
                    self.pending_scroll_y = Some(sy);
                }
                if let Some(stmt) = gutter_quick_fix {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.content = syntax::insert_python_import(&tab.content, &stmt);
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                        tab.dirty = true;
                        tab.last_edit = Some(Instant::now());
                        tab.diag_pending = true;
                        tab.recompute_git_diffs();
                        let instant = super::diagnostics::fast_static_check(&tab.path, &tab.content);
                        self.diagnostics.items.retain(|d| d.path != tab.path);
                        self.diagnostics.items.extend(instant);
                        self.show_toast(format!("Added `{stmt}`"));
                    }
                }

                // Live formatted Markdown preview pane when in Split mode
                if let Some(pr) = md_preview_rect {
                    let preview_src = self.open_tabs[active_idx].content.clone();
                    let preview_path = self.open_tabs[active_idx].path.clone();
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(pr), |ui| {
                        ui.set_clip_rect(pr);
                        if show_web_preview {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Local HTML preview · static renderer").size(10.0).color(theme::TEXT_MUTED));
                            });
                            if !self.web_preview_state.status.is_empty() {
                                ui.label(RichText::new(&self.web_preview_state.status).size(10.0).color(theme::ACCENT_GREEN));
                            }
                            super::web_preview::draw(ui, &preview_src, font_size, &preview_path, &mut self.web_preview_state);
                        } else {
                            super::markdown::draw_markdown_preview(ui, &preview_src, font_size);
                        }
                    });
                }

                // Optional Split Editor secondary pane (right half, independently selectable & editable)
                if let Some(r_rect) = right_split_rect {
                    if let Some(s_idx) = self.split_tab_idx {
                        if s_idx < self.open_tabs.len() {
                            let mut close_split = false;
                            let mut next_split_idx: Option<usize> = None;
                            let tab_names: Vec<(usize, String)> = self
                                .open_tabs
                                .iter()
                                .enumerate()
                                .map(|(i, t)| {
                                    (
                                        i,
                                        t.path
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_default(),
                                    )
                                })
                                .collect();
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(r_rect), |ui| {
                                ui.set_clip_rect(r_rect);
                                let hdr_rect = Rect::from_min_size(
                                    r_rect.left_top(),
                                    Vec2::new(r_rect.width(), 24.0),
                                );
                                ui.painter().rect_filled(hdr_rect, Rounding::ZERO, theme::palette().bg_tab_bar);
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hdr_rect), |ui| {
                                    ui.horizontal_centered(|ui| {
                                        ui.add_space(8.0);
                                        let cur_label = tab_names
                                            .iter()
                                            .find(|(i, _)| *i == s_idx)
                                            .map(|(_, n)| n.clone())
                                            .unwrap_or_default();
                                        egui::ComboBox::from_id_salt("split_tab_picker")
                                            .selected_text(RichText::new(cur_label).size(11.5))
                                            .width((hdr_rect.width() - 60.0).clamp(80.0, 220.0))
                                            .show_ui(ui, |ui| {
                                                for (i, n) in &tab_names {
                                                    if ui.selectable_label(*i == s_idx, n).clicked() {
                                                        next_split_idx = Some(*i);
                                                    }
                                                }
                                            });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.add_space(6.0);
                                            if Self::small_icon_btn(ui, "Close Split View", |u, c, col| {
                                                icons::draw_close_x(u, c, 3.5, col);
                                            }) {
                                                close_split = true;
                                            }
                                        });
                                    });
                                });
                                let code_rect = Rect::from_min_max(
                                    Pos2::new(r_rect.left() + 8.0, hdr_rect.bottom() + 2.0),
                                    r_rect.right_bottom(),
                                );
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(code_rect), |ui| {
                                    egui::ScrollArea::both()
                                        .id_salt("split_code_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            let stab = &mut self.open_tabs[s_idx];
                                            let spath = stab.path.clone();
                                            let sw = (ui.available_width() - 8.0).max(160.0);
                                            let mut slay = |ui: &egui::Ui, string: &str, _ww: f32| {
                                                let job = syntax::highlight_code_for(
                                                    &spath,
                                                    string,
                                                    font_size,
                                                    if word_wrap_on { sw } else { f32::INFINITY },
                                                );
                                                ui.fonts(|f| f.layout_job(job))
                                            };
                                            let resp = egui::TextEdit::multiline(&mut stab.content)
                                                .id(Id::new(("split_editor", &spath)))
                                                .font(FontId::monospace(font_size))
                                                .code_editor()
                                                .frame(false)
                                                .desired_width(sw)
                                                .layouter(&mut slay)
                                                .show(ui)
                                                .response;
                                            if resp.changed() {
                                                stab.dirty = true;
                                                stab.last_edit = Some(Instant::now());
                                                stab.diag_pending = true;
                                                stab.cached_line_count =
                                                    stab.content.split('\n').count().max(1);
                                                stab.recompute_git_diffs();
                                            }
                                        });
                                });
                            });
                            if let Some(ni) = next_split_idx {
                                self.split_tab_idx = Some(ni);
                            }
                            if close_split {
                                self.split_tab_idx = None;
                            }
                        }
                    }
                }

                ctx.data_mut(|d| d.insert_temp(popup_id, ac_now_open));
                if let Some((def_path, def_line)) = goto_def_target {
                    self.load_file(&def_path);
                    self.pending_jump_line = Some(def_line);
                }
                });
            });
    }

    fn draw_problems_panel(&mut self, ctx: &egui::Context) {
        if !self.problems_panel_open {
            return;
        }
        let max_h = (ctx.screen_rect().height() * 0.55).max(160.0);
        let draw_h = self.problems_panel_height.clamp(100.0, max_h);
        let left_gap = if self.sidebar_open { 3.0 } else { 2.0 };
        let right_gap = if self.terminal.open { 3.0 } else { 4.0 };
        let (total_errs, total_warns) = self.diagnostics.counts_for(None);
        let bottom_tabs_snap = self.bottom_tabs.clone();
        if !bottom_tabs_snap.contains(&self.bottom_active_tab) {
            if let Some(&first) = bottom_tabs_snap.first() {
                self.bottom_active_tab = first;
            }
        }
        let bottom_active = self.bottom_active_tab;

        egui::TopBottomPanel::bottom("problems_bottom_panel")
            .exact_height(draw_h)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: left_gap,
                        right: right_gap,
                        top: 3.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                self.bottom_panel_rect = full_rect;
                // Draggable top edge to resize lower panel height
                let drag_rect = Rect::from_min_size(
                    full_rect.left_top() - Vec2::new(0.0, 2.0),
                    Vec2::new(full_rect.width(), 5.0),
                );
                let drag_resp =
                    ui.interact(drag_rect, Id::new("problems_panel_resize"), Sense::drag());
                if drag_resp.hovered() || drag_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                if drag_resp.dragged() {
                    self.problems_panel_height =
                        (self.problems_panel_height - drag_resp.drag_delta().y).clamp(100.0, max_h);
                }

                ui.painter().rect_filled(
                    full_rect,
                    Rounding::same(8.0),
                    theme::palette().bg_terminal,
                );
                ui.painter().rect_stroke(
                    full_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = full_rect.shrink(1.0);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);
                    let bar_h = 32.0;
                    let bar_rect = Rect::from_min_size(
                        inner_rect.left_top(),
                        Vec2::new(inner_rect.width(), bar_h),
                    );
                    let top_round = Rounding {
                        nw: 7.0,
                        ne: 7.0,
                        sw: 0.0,
                        se: 0.0,
                    };
                    ui.painter()
                        .rect_filled(bar_rect, top_round, theme::palette().bg_tab_bar);
                    draw_single_border_line(
                        ui.painter(),
                        bar_rect.left_bottom(),
                        bar_rect.right_bottom(),
                        theme::BORDER,
                    );

                    // Dynamic draggable tabs (Modern blended style)
                    let mut x = bar_rect.left();
                    let mut clicked_tab: Option<DockTab> = None;
                    let mut started_drag: Option<DockTab> = None;
                    for (ti, &dtab) in bottom_tabs_snap.iter().enumerate() {
                        let tab_label = self.dock_tab_label(dtab);
                        let active = dtab == bottom_active;
                        let tab_w = (tab_label.len() as f32 * 7.2 + 28.0).max(74.0);
                        let tab_rect = Rect::from_min_size(
                            Pos2::new(x, bar_rect.top()),
                            Vec2::new(tab_w, bar_h),
                        );
                        let resp = ui.interact(
                            tab_rect,
                            Id::new(("bottom_dock_tab", ti)),
                            Sense::click_and_drag(),
                        );
                        let bg = if active {
                            theme::palette().bg_terminal
                        } else if resp.hovered() {
                            theme::BG_HOVER
                        } else {
                            theme::BG_TAB_INACTIVE
                        };
                        let r_round = if ti == 0 {
                            Rounding {
                                nw: 7.0,
                                ne: 0.0,
                                sw: 0.0,
                                se: 0.0,
                            }
                        } else {
                            Rounding::ZERO
                        };
                        ui.painter().rect_filled(tab_rect, r_round, bg);
                        if active {
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(tab_rect.left(), tab_rect.bottom() - 1.0),
                                    Pos2::new(tab_rect.right(), tab_rect.bottom() + 1.0),
                                ),
                                Rounding::ZERO,
                                theme::palette().bg_terminal,
                            );
                        }
                        draw_single_border_line(
                            ui.painter(),
                            tab_rect.right_top(),
                            tab_rect.right_bottom(),
                            theme::BORDER,
                        );
                        let tcol = if dtab == DockTab::Problems {
                            if total_errs > 0 {
                                theme::ACCENT_RED
                            } else if total_warns > 0 {
                                theme::ACCENT_YELLOW
                            } else if active {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            }
                        } else if active {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        ui.painter().text(
                            tab_rect.center(),
                            Align2::CENTER_CENTER,
                            &tab_label,
                            FontId::proportional(12.0),
                            tcol,
                        );
                        let resp =
                            resp.on_hover_text("Click to switch · Drag to move between panels");
                        if resp.drag_started() {
                            started_drag = Some(dtab);
                        }
                        if resp.clicked() {
                            clicked_tab = Some(dtab);
                        }
                        x += tab_w;
                    }
                    if let Some(t) = started_drag {
                        self.dragging_dock_tab = Some(t);
                    }
                    if let Some(t) = clicked_tab {
                        self.bottom_active_tab = t;
                        self.coder_pty.active = (self.terminal.open
                            && self.right_active_tab == DockTab::Terminal)
                            || (self.problems_panel_open
                                && self.bottom_active_tab == DockTab::Terminal);
                    }

                    // Right-aligned Filter input (when Problems active) + Close (×) button
                    let mut close_panel = false;
                    let used_tab_w = x - bar_rect.left();
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(8.0);
                            if Self::small_icon_btn(ui, "Close Lower Panel", |u, c, col| {
                                icons::draw_close_x(u, c, 3.8, col);
                            }) {
                                close_panel = true;
                            }
                            if self.bottom_active_tab == DockTab::Problems {
                                ui.add_space(6.0);
                                let filter_w =
                                    (bar_rect.width() - used_tab_w - 60.0).clamp(100.0, 220.0);
                                if filter_w >= 110.0 {
                                    let fr = Rect::from_center_size(
                                        Pos2::new(
                                            ui.cursor().right() - filter_w * 0.5,
                                            bar_rect.center().y,
                                        ),
                                        Vec2::new(filter_w, 20.0),
                                    );
                                    ui.painter().rect_filled(
                                        fr,
                                        Rounding::same(3.0),
                                        theme::BG_INPUT,
                                    );
                                    ui.painter().rect_stroke(
                                        fr,
                                        Rounding::same(3.0),
                                        Stroke::new(1.0_f32, theme::BORDER),
                                    );
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new()
                                            .max_rect(fr.shrink2(Vec2::new(6.0, 1.0))),
                                        |ui| {
                                            ui.add_sized(
                                                [ui.available_width(), 16.0],
                                                egui::TextEdit::singleline(
                                                    &mut self.problems_filter,
                                                )
                                                .hint_text("Filter problems...")
                                                .frame(false),
                                            );
                                        },
                                    );
                                    ui.allocate_exact_size(
                                        Vec2::new(filter_w, 20.0),
                                        Sense::hover(),
                                    );
                                }
                            }
                        });
                    });
                    if close_panel {
                        self.problems_panel_open = false;
                        return;
                    }

                    // Body below header bar (works for ANY tab dragged here!)
                    let body_rect = Rect::from_min_max(
                        Pos2::new(inner_rect.left(), bar_rect.bottom()),
                        inner_rect.right_bottom(),
                    );
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
                        ui.set_clip_rect(body_rect);
                        match self.bottom_active_tab {
                            DockTab::Problems => self.draw_problems_body(ui),
                            DockTab::Console => self.draw_console_body(ctx, ui),
                            DockTab::Agent => {
                                self.draw_agent_body(ctx, ui);
                            }
                            DockTab::Terminal => {
                                let cwd = self.terminal.cwd.clone();
                                let shell = self.settings.term_shell.clone();
                                let t_fs = self.settings.term_font_size;
                                self.coder_pty.draw(ctx, ui, &cwd, &shell, t_fs);
                            }
                        }
                    });
                });
            });
    }

    fn draw_command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.palette_open = false;
            return;
        }

        let cmds: [(&str, &str); 16] = [
            ("File: Quick Open File (Ctrl+P)", "quick_open"),
            ("Go: Go to Symbol in File (Ctrl+Shift+O)", "goto_symbol"),
            ("Markdown: Toggle Preview", "md_toggle_preview"),
            ("File: Open Folder", "open_folder"),
            ("File: Open File", "open_file"),
            ("File: Save Active File", "save"),
            ("File: Toggle Auto Save", "toggle_autosave"),
            ("Edit: Find and Replace (Ctrl+H)", "find_replace"),
            ("View: Toggle Split Editor (Ctrl+\\)", "toggle_split"),
            ("View: Unfold All Blocks", "unfold_all"),
            ("View: Toggle Primary Sidebar", "toggle_sidebar"),
            ("View: Toggle Terminal Panel", "toggle_terminal"),
            ("Python: Create Environment", "create_env"),
            ("Python: Refresh Environments", "refresh_env"),
            ("Python: Run Active File", "run_py"),
            ("Preferences: Open Settings", "settings"),
        ];

        let q = self.palette_query.trim().to_lowercase();
        let mut chosen: Option<&str> = None;

        egui::Area::new(Id::new("command_palette"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 44.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(theme::BG_POPUP)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .rounding(Rounding::same(6.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 24.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(160),
                    })
                    .inner_margin(Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(480.0);
                        let resp = ui.add_sized(
                            [480.0, 26.0],
                            egui::TextEdit::singleline(&mut self.palette_query)
                                .hint_text("Type a command..."),
                        );
                        resp.request_focus();
                        ui.add_space(6.0);
                        for (label, id) in cmds {
                            if !q.is_empty() && !label.to_lowercase().contains(&q) {
                                continue;
                            }
                            let (r, br) =
                                ui.allocate_exact_size(Vec2::new(480.0, 26.0), Sense::click());
                            if br.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    Rounding::same(4.0),
                                    theme::BG_SELECTED,
                                );
                            }
                            ui.painter().text(
                                Pos2::new(r.left() + 10.0, r.center().y),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(12.5),
                                theme::TEXT_PRIMARY,
                            );
                            if br.clicked() {
                                chosen = Some(id);
                            }
                        }
                    });
            });

        if let Some(id) = chosen {
            self.palette_open = false;
            match id {
                "quick_open" => {
                    self.quick_open_mode = QuickOpenMode::Files;
                    self.quick_open_query.clear();
                    self.quick_open_idx = 0;
                }
                "goto_symbol" => {
                    self.quick_open_mode = QuickOpenMode::Symbols;
                    self.quick_open_query.clear();
                    self.quick_open_idx = 0;
                }
                "find_replace" => {
                    self.find_open = true;
                    self.find_show_replace = true;
                }
                "toggle_split" => {
                    if self.split_tab_idx.is_some() {
                        self.split_tab_idx = None;
                    } else if let Some(a) = self.active_tab_idx {
                        self.split_tab_idx = Some(if self.open_tabs.len() > 1 {
                            (a + 1) % self.open_tabs.len()
                        } else {
                            a
                        });
                    }
                }
                "md_toggle_preview" => {
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get_mut(i)) {
                        tab.md_mode = match tab.md_mode {
                            super::markdown::MdViewMode::Edit => super::markdown::MdViewMode::Split,
                            super::markdown::MdViewMode::Split => {
                                super::markdown::MdViewMode::Preview
                            }
                            super::markdown::MdViewMode::Preview => {
                                super::markdown::MdViewMode::Edit
                            }
                        };
                    }
                }
                "unfold_all" => {
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get_mut(i)) {
                        tab.folded_lines.clear();
                    }
                }
                "open_folder" => self.open_folder_dialog(ctx),
                "open_file" => self.open_file_dialog(),
                "save" => {
                    let _ = self.save_active_tab();
                }
                "toggle_autosave" => {
                    self.settings.auto_save = !self.settings.auto_save;
                    self.auto_save = self.settings.auto_save;
                    self.settings.save();
                }
                "toggle_sidebar" => self.sidebar_open = !self.sidebar_open,
                "toggle_terminal" => self.terminal.open = !self.terminal.open,
                "create_env" => {
                    self.sidebar_open = true;
                    self.active_tab = ActivityTab::Python;
                    self.python_mgr.show_create_modal = true;
                }
                "refresh_env" => self.python_mgr.refresh(ctx, self.root_folder.as_deref()),
                "run_py" => self.run_active_python_file(ctx),
                "settings" => {
                    self.settings_open = true;
                    self.diff_view = None;
                    self.close_sidepanels();
                }
                _ => {}
            }
        }
    }

    fn draw_quick_open(&mut self, ctx: &egui::Context) {
        if self.quick_open_mode == QuickOpenMode::None {
            return;
        }
        let (esc, down, up, enter) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::Enter),
            )
        });
        if esc {
            self.quick_open_mode = QuickOpenMode::None;
            return;
        }

        let symbol_mode = self.quick_open_mode == QuickOpenMode::Symbols
            || self.quick_open_query.starts_with('@');
        let raw_q = self
            .quick_open_query
            .strip_prefix('@')
            .unwrap_or(&self.quick_open_query)
            .trim()
            .to_string();

        // Populate file list cache asynchronously in background (never block UI thread)
        if !symbol_mode {
            if let Some(root) = self.root_folder.clone() {
                if self.project_files_root.as_ref() != Some(&root)
                    || (self.project_files_cache.is_empty() && !self.project_files_scanning)
                {
                    self.project_files_cache.clear();
                    self.project_files_root = Some(root.clone());
                    self.project_files_scanning = true;
                    self.project_files_rx = Some(spawn_project_files_scan(
                        ctx,
                        root,
                        self.settings.show_hidden_files,
                    ));
                }
            }
        }

        let mut file_hits: Vec<(i32, PathBuf, String, String)> = Vec::new();
        let mut sym_hits: Vec<(i32, String, &'static str, usize)> = Vec::new();
        if symbol_mode {
            if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                for s in syntax::extract_symbols_for(&tab.path, &tab.content) {
                    if let Some(sc) = fuzzy_score(&s.name, &raw_q) {
                        sym_hits.push((sc, s.name, s.kind, s.line));
                    }
                }
                sym_hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.3.cmp(&b.3)));
                sym_hits.truncate(16);
            }
        } else {
            let root = self.root_folder.as_deref();
            for p in &self.project_files_cache {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let rel = root
                    .and_then(|r| p.strip_prefix(r).ok())
                    .map(|rp| rp.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|| p.to_string_lossy().to_string());
                if let Some(sc) = fuzzy_score(&rel, &raw_q) {
                    let bonus = fuzzy_score(&name, &raw_q).unwrap_or(-20) + 15;
                    file_hits.push((sc + bonus, p.clone(), name, rel));
                }
            }
            file_hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
            file_hits.truncate(16);
        }

        let total = if symbol_mode {
            sym_hits.len()
        } else {
            file_hits.len()
        };
        if total == 0 {
            self.quick_open_idx = 0;
        } else {
            if down {
                self.quick_open_idx = (self.quick_open_idx + 1) % total;
            }
            if up {
                self.quick_open_idx = if self.quick_open_idx == 0 {
                    total - 1
                } else {
                    self.quick_open_idx - 1
                };
            }
            self.quick_open_idx = self.quick_open_idx.min(total - 1);
        }

        let mut pick_file: Option<PathBuf> = None;
        let mut pick_line: Option<usize> = None;

        egui::Area::new(Id::new("quick_open_overlay"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 44.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(theme::BG_POPUP)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .rounding(Rounding::same(6.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 24.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(160),
                    })
                    .inner_margin(Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(500.0);
                        let hint = if symbol_mode {
                            "Go to symbol in file..."
                        } else {
                            "Search files by name (type @ for symbols)..."
                        };
                        let resp = ui.add_sized(
                            [500.0, 26.0],
                            egui::TextEdit::singleline(&mut self.quick_open_query)
                                .id(Id::new("quick_open_input"))
                                .hint_text(hint),
                        );
                        resp.request_focus();
                        ui.add_space(6.0);
                        if symbol_mode {
                            if sym_hits.is_empty() {
                                ui.label(
                                    RichText::new("No matching symbols")
                                        .size(12.0)
                                        .color(theme::TEXT_MUTED),
                                );
                            }
                            for (i, (_, name, kind, line)) in sym_hits.iter().enumerate() {
                                let (r, br) =
                                    ui.allocate_exact_size(Vec2::new(500.0, 26.0), Sense::click());
                                if i == self.quick_open_idx || br.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        Rounding::same(4.0),
                                        theme::BG_SELECTED,
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(r.left() + 10.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    *kind,
                                    FontId::monospace(10.5),
                                    theme::ACCENT_BLUE,
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 58.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(12.5),
                                    theme::TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    Pos2::new(r.right() - 10.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    format!("Ln {line}"),
                                    FontId::monospace(10.5),
                                    theme::TEXT_DIM,
                                );
                                if br.clicked() {
                                    pick_line = Some(*line);
                                }
                            }
                        } else {
                            if file_hits.is_empty() {
                                ui.label(
                                    RichText::new(if self.root_folder.is_none() {
                                        "Open a folder first to search files"
                                    } else {
                                        "No matching files"
                                    })
                                    .size(12.0)
                                    .color(theme::TEXT_MUTED),
                                );
                            }
                            for (i, (_, p, name, rel)) in file_hits.iter().enumerate() {
                                let (r, br) =
                                    ui.allocate_exact_size(Vec2::new(500.0, 26.0), Sense::click());
                                if i == self.quick_open_idx || br.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        Rounding::same(4.0),
                                        theme::BG_SELECTED,
                                    );
                                }
                                icons::draw_file_type_icon(
                                    ui,
                                    Pos2::new(r.left() + 14.0, r.center().y),
                                    p,
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 28.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(12.5),
                                    theme::TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    Pos2::new(r.right() - 10.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    rel,
                                    FontId::proportional(10.5),
                                    theme::TEXT_DIM,
                                );
                                if br.clicked() {
                                    pick_file = Some(p.clone());
                                }
                            }
                        }
                    });
            });

        if enter && total > 0 {
            if symbol_mode {
                pick_line = Some(sym_hits[self.quick_open_idx].3);
            } else {
                pick_file = Some(file_hits[self.quick_open_idx].1.clone());
            }
        }
        if let Some(p) = pick_file {
            self.quick_open_mode = QuickOpenMode::None;
            self.load_file(&p);
        } else if let Some(ln) = pick_line {
            self.quick_open_mode = QuickOpenMode::None;
            self.pending_jump_line = Some(ln);
        }
    }

    fn draw_find_bar(&mut self, ctx: &egui::Context) {
        if !self.find_open
            || self.settings_open
            || self.diff_view.is_some()
            || self.active_tab_idx.is_none()
        {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.find_open = false;
            return;
        }
        let Some(active_idx) = self.active_tab_idx else {
            return;
        };
        let matches = find_matches_in_text(
            &self.open_tabs[active_idx].content,
            &self.find_query,
            self.find_case_sensitive,
            self.find_whole_word,
            self.find_regex,
        );
        if !matches.is_empty() && self.find_match_idx >= matches.len() {
            self.find_match_idx = 0;
        }

        let right_off = if self.terminal.open {
            self.terminal_width + 18.0
        } else {
            20.0
        };
        let mut do_replace_one = false;
        let mut do_replace_all = false;

        egui::Area::new(Id::new("editor_find_bar"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-right_off, 78.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(theme::BG_POPUP)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .rounding(Rounding::same(5.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 4.0),
                        blur: 14.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(120),
                    })
                    .inner_margin(Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                if Self::small_icon_btn(ui, "Toggle Replace", |u, c, col| {
                                    icons::draw_chevron(u, c, self.find_show_replace, col);
                                }) {
                                    self.find_show_replace = !self.find_show_replace;
                                }
                                let f_rect = Rect::from_min_size(
                                    ui.cursor().left_top(),
                                    Vec2::new(160.0, 24.0),
                                );
                                let fid = Id::new("find_bar_input");
                                ui.painter().rect_filled(
                                    f_rect,
                                    Rounding::same(3.0),
                                    theme::BG_INPUT,
                                );
                                ui.painter().rect_stroke(
                                    f_rect,
                                    Rounding::same(3.0),
                                    Stroke::new(1.0_f32, theme::ACCENT_BLUE),
                                );
                                ui.allocate_new_ui(
                                    egui::UiBuilder::new()
                                        .max_rect(f_rect.shrink2(Vec2::new(6.0, 2.0))),
                                    |ui| {
                                        ui.with_layout(
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                let r = ui.add_sized(
                                                    [ui.available_width(), 16.0],
                                                    egui::TextEdit::singleline(
                                                        &mut self.find_query,
                                                    )
                                                    .id(fid)
                                                    .hint_text("Find")
                                                    .frame(false),
                                                );
                                                if r.changed() {
                                                    self.find_match_idx = 0;
                                                    if !matches.is_empty() {
                                                        self.pending_jump_line = Some(matches[0].2);
                                                    }
                                                }
                                                if r.lost_focus()
                                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                                {
                                                    if !matches.is_empty() {
                                                        self.find_match_idx = (self.find_match_idx
                                                            + 1)
                                                            % matches.len();
                                                        self.pending_jump_line =
                                                            Some(matches[self.find_match_idx].2);
                                                    }
                                                    r.request_focus();
                                                }
                                            },
                                        );
                                    },
                                );
                                ui.allocate_exact_size(Vec2::new(160.0, 24.0), Sense::hover());

                                let toggle_pill =
                                    |ui: &mut egui::Ui, label: &str, on: &mut bool, tip: &str| {
                                        let bg = if *on {
                                            theme::ACCENT_BLUE
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let fg = if *on {
                                            Color32::WHITE
                                        } else {
                                            theme::TEXT_MUTED
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(label)
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(fg),
                                                )
                                                .fill(bg)
                                                .rounding(Rounding::same(3.0))
                                                .min_size(Vec2::new(22.0, 20.0)),
                                            )
                                            .on_hover_text(tip)
                                            .clicked()
                                        {
                                            *on = !*on;
                                        }
                                    };
                                toggle_pill(ui, "Aa", &mut self.find_case_sensitive, "Match Case");
                                toggle_pill(ui, "ab", &mut self.find_whole_word, "Whole Word");
                                toggle_pill(ui, ".*", &mut self.find_regex, "Use Regex");

                                let count_txt = if self.find_query.is_empty() {
                                    String::new()
                                } else if matches.is_empty() {
                                    "No results".to_string()
                                } else {
                                    format!("{}/{}", self.find_match_idx + 1, matches.len())
                                };
                                ui.label(
                                    RichText::new(count_txt).size(11.0).color(theme::TEXT_MUTED),
                                );

                                if Self::small_icon_btn(ui, "Previous Match", |u, c, col| {
                                    let p = u.painter();
                                    let s = Stroke::new(1.3_f32, col);
                                    p.line_segment(
                                        [c + Vec2::new(-3.5, 1.8), c + Vec2::new(0.0, -2.0)],
                                        s,
                                    );
                                    p.line_segment(
                                        [c + Vec2::new(0.0, -2.0), c + Vec2::new(3.5, 1.8)],
                                        s,
                                    );
                                }) && !matches.is_empty()
                                {
                                    self.find_match_idx = if self.find_match_idx == 0 {
                                        matches.len() - 1
                                    } else {
                                        self.find_match_idx - 1
                                    };
                                    self.pending_jump_line = Some(matches[self.find_match_idx].2);
                                }
                                if Self::small_icon_btn(ui, "Next Match", |u, c, col| {
                                    icons::draw_chevron(u, c, true, col);
                                }) && !matches.is_empty()
                                {
                                    self.find_match_idx = (self.find_match_idx + 1) % matches.len();
                                    self.pending_jump_line = Some(matches[self.find_match_idx].2);
                                }
                                if Self::small_icon_btn(ui, "Close (Esc)", |u, c, col| {
                                    icons::draw_close_x(u, c, 3.8, col);
                                }) {
                                    self.find_open = false;
                                }
                            });

                            if self.find_show_replace {
                                ui.horizontal(|ui| {
                                    ui.add_space(26.0);
                                    let r_rect = Rect::from_min_size(
                                        ui.cursor().left_top(),
                                        Vec2::new(160.0, 22.0),
                                    );
                                    ui.painter().rect_filled(
                                        r_rect,
                                        Rounding::same(3.0),
                                        theme::BG_INPUT,
                                    );
                                    ui.painter().rect_stroke(
                                        r_rect,
                                        Rounding::same(3.0),
                                        Stroke::new(1.0_f32, theme::BORDER),
                                    );
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new()
                                            .max_rect(r_rect.shrink2(Vec2::new(6.0, 2.0))),
                                        |ui| {
                                            ui.add_sized(
                                                [ui.available_width(), 16.0],
                                                egui::TextEdit::singleline(
                                                    &mut self.find_replace_query,
                                                )
                                                .hint_text("Replace")
                                                .frame(false),
                                            );
                                        },
                                    );
                                    ui.allocate_exact_size(Vec2::new(160.0, 22.0), Sense::hover());
                                    if ui
                                        .add_enabled(
                                            !matches.is_empty(),
                                            egui::Button::new(RichText::new("Replace").size(11.0)),
                                        )
                                        .clicked()
                                    {
                                        do_replace_one = true;
                                    }
                                    if ui
                                        .add_enabled(
                                            !matches.is_empty(),
                                            egui::Button::new(RichText::new("All").size(11.0)),
                                        )
                                        .clicked()
                                    {
                                        do_replace_all = true;
                                    }
                                });
                            }
                        });
                    });
            });

        if (do_replace_one || do_replace_all) && !matches.is_empty() {
            let tab = &mut self.open_tabs[active_idx];
            if do_replace_all {
                let mut next = tab.content.clone();
                for &(cs, ce, _) in matches.iter().rev() {
                    let bs = next
                        .char_indices()
                        .nth(cs)
                        .map(|(b, _)| b)
                        .unwrap_or(next.len());
                    let be = next
                        .char_indices()
                        .nth(ce)
                        .map(|(b, _)| b)
                        .unwrap_or(next.len());
                    next.replace_range(bs..be, &self.find_replace_query);
                }
                tab.content = next;
                self.find_match_idx = 0;
            } else {
                let (cs, ce, _) = matches[self.find_match_idx];
                let bs = tab
                    .content
                    .char_indices()
                    .nth(cs)
                    .map(|(b, _)| b)
                    .unwrap_or(tab.content.len());
                let be = tab
                    .content
                    .char_indices()
                    .nth(ce)
                    .map(|(b, _)| b)
                    .unwrap_or(tab.content.len());
                tab.content.replace_range(bs..be, &self.find_replace_query);
            }
            tab.cached_line_count = tab.content.split('\n').count().max(1);
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
            tab.recompute_git_diffs();
        }
    }

    fn draw_python_create_modal(&mut self, ctx: &egui::Context) {
        if !self.python_mgr.show_create_modal {
            return;
        }
        let mut close = false;
        egui::Window::new("Create Python Environment")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(300.0);
                ui.horizontal(|ui| {
                    ui.label("Manager:");
                    ui.selectable_value(&mut self.python_mgr.create_kind, EnvKind::Venv, "venv");
                    ui.selectable_value(&mut self.python_mgr.create_kind, EnvKind::Conda, "Conda");
                    ui.selectable_value(&mut self.python_mgr.create_kind, EnvKind::Uv, "uv");
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Name:    ");
                    ui.text_edit_singleline(&mut self.python_mgr.create_name);
                });
                if self.python_mgr.create_kind != EnvKind::Venv {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Python:  ");
                        ui.text_edit_singleline(&mut self.python_mgr.create_version);
                    });
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Create").color(Color32::WHITE))
                                .fill(theme::ACCENT_BLUE),
                        )
                        .clicked()
                    {
                        self.python_mgr.create_env(ctx, self.root_folder.as_deref());
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if close {
            self.python_mgr.show_create_modal = false;
        }
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.corners_applied {
            self.corners_applied = apply_win11_rounded_corners();
        }
        record_window_state(ctx);
        let is_light = match self.settings.theme_mode {
            super::settings::ThemeMode::Light => true,
            super::settings::ThemeMode::Dark => false,
            super::settings::ThemeMode::System => ctx.system_theme() == Some(egui::Theme::Light),
        };
        let theme_key = (
            is_light,
            self.settings.color_theme_idx,
            self.settings.light_theme_idx,
            self.settings.accent_idx,
        );
        let prev_theme_key = ctx
            .data(|d| d.get_temp::<(bool, usize, usize, usize)>(Id::new("applied_theme_key")));
        if prev_theme_key != Some(theme_key) {
            theme::apply_theme_variant_ex(
                ctx,
                is_light,
                self.settings.color_theme_idx,
                self.settings.light_theme_idx,
                self.settings.accent_color(),
            );
            ctx.data_mut(|d| d.insert_temp(Id::new("applied_theme_key"), theme_key));
            if prev_theme_key.is_some() {
                self.settings.save();
            }
        }
        super::markdown::set_block_unsafe_urls(self.settings.sec_block_unsafe_urls);
        super::web_preview::set_security_options(
            self.settings.sec_block_unsafe_urls,
            self.settings.sec_block_external_css,
        );
        self.terminal.shell = self.settings.term_shell.clone();
        self.poll_background(ctx);
        self.handle_global_shortcuts(ctx);
        self.handle_window_resize_edges(ctx);

        // While Settings is open, every side panel stays closed and cannot be opened.
        if self.settings_open {
            self.close_sidepanels();
        }

        self.draw_title_bar(ctx);
        self.draw_status_bar(ctx);
        self.draw_activity_bar(ctx);

        // While Settings is open, every side panel stays closed and cannot be opened.
        if self.settings_open {
            self.close_sidepanels();
        }

        self.draw_sidebar(ctx);
        self.draw_terminal_panel(ctx);
        self.draw_problems_panel(ctx);
        self.draw_editor_area(ctx);
        self.draw_dock_drag_overlay(ctx);
        self.draw_command_palette(ctx);
        self.draw_quick_open(ctx);
        self.draw_find_bar(ctx);
        self.draw_python_create_modal(ctx);
        self.settings.draw_model_modal(ctx);
        if let Some(rx) = self.ai_inline_rx.take() {
            match rx.try_recv() {
                Ok(Ok(code)) => {
                    self.ai_inline_loading = false;
                    self.ai_inline_open = false;
                    self.ai_inline_review = false;
                    self.ai_inline_pending_text = None;
                    if let (Some(idx), Some((lo, hi))) = (self.active_tab_idx, self.ai_inline_range) {
                        if let Some(tab) = self.open_tabs.get(idx) {
                            let path = tab.path.clone();
                            let base = tab.content.clone();
                            let b_lo = base.char_indices().nth(lo).map(|(b, _)| b).unwrap_or(base.len());
                            let b_hi = base.char_indices().nth(hi).map(|(b, _)| b).unwrap_or(base.len());
                            let mut proposed = String::with_capacity(base.len() + code.len());
                            proposed.push_str(&base[..b_lo]);
                            proposed.push_str(&code);
                            proposed.push_str(&base[b_hi..]);
                            self.propose_ai_edit(
                                ctx,
                                path,
                                Some(proposed),
                                true,
                                None,
                                "Inline AI edit".to_string(),
                                None,
                            );
                        }
                    }
                    ctx.request_repaint();
                }
                Ok(Err(err)) => {
                    self.ai_inline_loading = false;
                    self.show_toast(format!("AI error: {err}"));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.ai_inline_rx = Some(rx);
                    ctx.request_repaint();
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ai_inline_loading = false;
                }
            }
        }
        // Advance AI diff-review writing animation (frame-driven, capped <= 10s, respects reduced motion)
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.08);
        if self.review_mgr.tick_all(dt) {
            ctx.request_repaint();
        }
        self.handle_review_shortcuts(ctx);

        // Cline-style editor-area sweep animation (StartBeat -> Sweeping -> EndBeat)
        if let Some(mut anim) = self.edit_anim.take() {
            let mut keep = true;
            match anim.phase {
                EditAnimPhase::StartBeat => {
                    if anim.timer.elapsed().as_millis() >= 400 {
                        anim.phase = EditAnimPhase::Sweeping;
                        anim.timer = Instant::now();
                    }
                }
                EditAnimPhase::Sweeping => {
                    if anim.frame_idx < anim.frames.len() {
                        let delay = anim.frames[anim.frame_idx].delay_ms as u128;
                        if anim.timer.elapsed().as_millis() >= delay {
                            anim.active_line = anim.frames[anim.frame_idx].active_line;
                            anim.frame_idx += 1;
                            anim.timer = Instant::now();
                            if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == anim.tab_path) {
                                tab.cursor_line = anim.active_line + 1;
                            }
                        }
                    } else {
                        anim.phase = EditAnimPhase::EndBeat;
                        anim.timer = Instant::now();
                    }
                }
                EditAnimPhase::EndBeat => {
                    if anim.timer.elapsed().as_millis() >= 250 {
                        if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == anim.tab_path) {
                            tab.cursor_line = anim.first_changed_line + 1;
                        }
                        keep = false;
                    }
                }
            }
            if keep {
                self.edit_anim = Some(anim);
                ctx.request_repaint();
            }
        }

        // Smooth typewriter reveal into the active tab (line-by-line like Cline's edit preview)
        if self.ai_inline_review {
            if let Some(full_code) = self.ai_inline_pending_text.clone() {
                let total_lines = full_code.lines().count().max(1);
                // Track revealed lines instead of chars for smoother line-by-line animation
                if self.ai_inline_shown_chars < full_code.chars().count() {
                    // Advance by one line per frame for smooth preview
                    let revealed_text: String = full_code.chars().take(self.ai_inline_shown_chars).collect();
                    let revealed_lines = revealed_text.lines().count();
                    let next_lines = (revealed_lines + 1).min(total_lines);
                    // find char index at end of next_lines
                    let mut idx = 0usize;
                    let mut count = 0usize;
                    for (i, c) in full_code.char_indices() {
                        if c == '\n' {
                            count += 1;
                            if count >= next_lines {
                                idx = i + 1;
                                break;
                            }
                        }
                    }
                    if idx == 0 {
                        idx = full_code.chars().count();
                    }
                    let new_shown = idx.min(full_code.chars().count());
                    if new_shown > self.ai_inline_shown_chars {
                        self.ai_inline_shown_chars = new_shown;
                    }
                    let partial: String =
                        full_code.chars().take(self.ai_inline_shown_chars).collect();
                    if let (Some(idx_tab), Some((lo, hi))) = (self.active_tab_idx, self.ai_inline_range)
                    {
                        if let Some(tab) = self.open_tabs.get_mut(idx_tab) {
                            let base = &self.ai_inline_orig_content;
                            let b_lo = base
                                .char_indices()
                                .nth(lo)
                                .map(|(b, _)| b)
                                .unwrap_or(base.len());
                            let b_hi = base
                                .char_indices()
                                .nth(hi)
                                .map(|(b, _)| b)
                                .unwrap_or(base.len());
                            let mut next = String::with_capacity(base.len() + partial.len());
                            next.push_str(&base[..b_lo]);
                            next.push_str(&partial);
                            next.push_str(&base[b_hi..]);
                            tab.content = next;
                            tab.cached_line_count = tab.content.split('\n').count().max(1);
                            tab.dirty = true;
                        }
                    }
                    ctx.request_repaint();
                }
            }
        }
        if self.ai_inline_open {
            let cur_tab_path = self
                .active_tab_idx
                .and_then(|i| self.open_tabs.get(i))
                .map(|t| t.path.clone());
            if self.settings_open || self.diff_view.is_some() || cur_tab_path.is_none() {
                self.ai_inline_open = false;
                self.ai_inline_loading = false;
                self.ai_inline_rx = None;
                self.ai_inline_review = false;
                self.ai_inline_pending_text = None;
            }
        }
        // Inline AI is now docked directly inside `draw_editor_area` between code lines.
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.terminal.kill_running();
        self.coder_pty.stop();
        self.settings.local_ai.shutdown_owned();
        self.agent.save_sessions();
        if self.auto_save {
            self.save_all_tabs();
        }
        self.settings.save();
        self.save_session();
        save_window_state();
    }
}


impl EditorApp {
    /// **Single apply pipeline** for ALL AI code edits (agent tools, chat Apply, inline AI).
    /// No other path writes AI code into a file.
    #[allow(clippy::too_many_arguments)]
    fn propose_ai_edit(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        proposed: Option<String>,
        is_full_file: bool,
        block_id: Option<u64>,
        label: String,
        snapshot_mtime: Option<std::time::SystemTime>,
    ) {
        if let Some(bid) = block_id {
            if self.review_mgr.has_block_applied(bid) {
                self.show_toast("This code block was already applied.");
                return;
            }
        }

        // Open existing file tab without touching disk for new files.
        let disk_raw = fs::read_to_string(&path).ok();
        let tab_raw = self
            .open_tabs
            .iter()
            .find(|t| t.path == path)
            .map(|t| t.content.clone());

        let (file_kind, original_raw) = match (&proposed, &tab_raw, &disk_raw) {
            (None, Some(tc), _) => (super::review::FileKind::DeletedFile, tc.clone()),
            (None, None, Some(dc)) => (super::review::FileKind::DeletedFile, dc.clone()),
            (None, None, None) => {
                self.show_toast("File no longer exists on disk.");
                return;
            }
            (Some(_), Some(tc), _) => (super::review::FileKind::Existing, tc.clone()),
            (Some(_), None, Some(dc)) => (super::review::FileKind::Existing, dc.clone()),
            (Some(_), None, None) => (super::review::FileKind::NewFile, String::new()),
        };

        // Ensure a tab exists so the user reviews directly inside the editor.
        if !self.open_tabs.iter().any(|t| t.path == path) {
            let mut tab = OpenTab::new(path.clone(), super::review::normalize_lf(&original_raw));
            tab.dirty = false;
            self.open_tabs.push(tab);
        }
        if let Some(pos) = self.open_tabs.iter().position(|t| t.path == path) {
            self.active_tab_idx = Some(pos);
            self.agent_settings_active = false;
        }

        // Detect conflict if file changed on disk after AI read it.
        let cur_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let conflict_warning = match (snapshot_mtime, cur_mtime) {
            (Some(snap), Some(cur)) if snap != cur => {
                Some("File changed after the AI read it. Verify chunks carefully.".to_string())
            }
            _ => None,
        };

        // If a review is already pending for this file, layer onto the same review while keeping
        // original_text as the last accepted version!
        let base_for_merge = if let Some(existing) = self.review_mgr.get(&path) {
            existing.original_text.clone()
        } else {
            original_raw.clone()
        };
        let mut block_ids = if let Some(existing) = self.review_mgr.get(&path) {
            existing.source_block_ids.clone()
        } else {
            Vec::new()
        };
        if let Some(bid) = block_id {
            if !block_ids.contains(&bid) {
                block_ids.push(bid);
            }
        }

        let target_raw = match proposed {
            None => String::new(),
            Some(p_str) => match super::review::merge_proposed_content(
                &base_for_merge,
                &p_str,
                is_full_file || file_kind == super::review::FileKind::NewFile,
            ) {
                super::review::MergeResult::Merged(merged) => merged,
                super::review::MergeResult::Ambiguous(msg)
                | super::review::MergeResult::NoMatch(msg) => {
                    self.show_toast(msg);
                    return;
                }
            },
        };

        // Create checkpoint & single-step Ctrl+Z undo snapshot before apply.
        let snap_opt = if file_kind == super::review::FileKind::NewFile {
            None
        } else {
            Some(base_for_merge.clone())
        };
        if !self.review_mgr.has_active_review(&path) {
            self.review_mgr
                .create_checkpoint(label, vec![(path.clone(), snap_opt)]);
            self.last_ai_undo_tab = Some(path.clone());
        }

        let speed = super::review::DiffAnimSpeed::from_str_key(&self.settings.diff_anim_speed);
        let mut rev = super::review::FileReview::new(
            path.clone(),
            file_kind,
            &base_for_merge,
            &target_raw,
            speed,
            block_id,
            conflict_warning,
        );
        rev.source_block_ids = block_ids;

        if rev.chunks.is_empty() {
            self.show_toast("No differences to review.");
            return;
        }

        self.review_mgr.reviews.retain(|r| r.path != path);
        self.review_mgr.reviews.push(rev);
        self.review_mgr.sync_badges();
        ctx.request_repaint();
    }

    fn handle_review_ui_actions(
        &mut self,
        ctx: &egui::Context,
        actions: Vec<super::review_ui::ReviewUiAction>,
    ) {
        let Some(active_path) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i).map(|t| t.path.clone())) else {
            return;
        };
        for act in actions {
            match act {
                super::review_ui::ReviewUiAction::AcceptChunk(cid) => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.accept_chunk(cid);
                    }
                }
                super::review_ui::ReviewUiAction::RejectChunk(cid) => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.reject_chunk(cid);
                    }
                }
                super::review_ui::ReviewUiAction::AcceptAll(p) => {
                    if let Some(r) = self.review_mgr.get_mut(&p) {
                        r.accept_all();
                    }
                }
                super::review_ui::ReviewUiAction::RejectAll(p) => {
                    if let Some(r) = self.review_mgr.get_mut(&p) {
                        r.reject_all();
                    }
                }
                super::review_ui::ReviewUiAction::AcceptAllFiles => {
                    for r in &mut self.review_mgr.reviews {
                        r.accept_all();
                    }
                }
                super::review_ui::ReviewUiAction::RejectAllFiles => {
                    for r in &mut self.review_mgr.reviews {
                        r.reject_all();
                    }
                }
                super::review_ui::ReviewUiAction::SkipAnimation => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.skip_animation();
                    }
                }
                super::review_ui::ReviewUiAction::StopAnimation => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.reject_all();
                    }
                    self.show_toast("AI apply stopped — original restored.");
                }
                super::review_ui::ReviewUiAction::PrevChunk => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        if let Some(ln) = r.prev_pending_chunk() {
                            r.anim_scroll_target_line = Some(ln);
                        }
                    }
                }
                super::review_ui::ReviewUiAction::NextChunk => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        if let Some(ln) = r.next_pending_chunk() {
                            r.anim_scroll_target_line = Some(ln);
                        }
                    }
                }
                super::review_ui::ReviewUiAction::OpenFile(p) => {
                    self.load_file(&p);
                }
                super::review_ui::ReviewUiAction::RestoreCheckpoint(cp_id) => {
                    self.restore_checkpoint(cp_id);
                }
            }
        }
        self.finalize_resolved_reviews();
        ctx.request_repaint();
    }

    fn finalize_resolved_reviews(&mut self) {
        let resolved = self.review_mgr.cleanup_resolved();
        for r in resolved {
            if r.should_delete_file_on_disk() {
                let _ = fs::remove_file(&r.path);
                if let Some(pos) = self.open_tabs.iter().position(|t| t.path == r.path) {
                    self.open_tabs[pos].dirty = false;
                    self.close_tab(pos);
                }
                self.dir_cache.clear();
                self.show_toast("Deleted file after review approval.");
                continue;
            }
            let final_lf = r.materialized_lf();
            let final_disk = r.materialized_disk_content();
            let changed = final_lf != r.original_text;
            if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == r.path) {
                tab.content = final_lf;
                tab.cached_line_count = tab.content.split('\n').count().max(1);
                tab.recompute_git_diffs();
                if changed || r.file_kind == super::review::FileKind::NewFile {
                    if let Some(parent) = r.path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if fs::write(&r.path, &final_disk).is_ok() {
                        tab.dirty = false;
                        tab.disk_mtime = fs::metadata(&r.path).and_then(|m| m.modified()).ok();
                        tab.disk_conflict = false;
                        self.dir_cache.clear();
                    } else {
                        tab.dirty = true;
                    }
                }
            } else if r.accepted_count() > 0 {
                if let Some(parent) = r.path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&r.path, &final_disk);
                self.dir_cache.clear();
            }
        }
    }

    fn restore_checkpoint(&mut self, cp_id: u64) {
        let Some(pos) = self.review_mgr.checkpoints.iter().position(|c| c.id == cp_id) else {
            return;
        };
        let cp = self.review_mgr.checkpoints.remove(pos);
        for (p, orig_opt) in cp.files {
            self.review_mgr.reviews.retain(|r| r.path != p);
            match orig_opt {
                Some(orig) => {
                    let _ = fs::write(&p, &orig);
                    let norm = super::review::normalize_lf(&orig);
                    if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == p) {
                        tab.content = norm;
                        tab.dirty = false;
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                        tab.recompute_git_diffs();
                    }
                }
                None => {
                    let _ = fs::remove_file(&p);
                    if let Some(tp) = self.open_tabs.iter().position(|t| t.path == p) {
                        self.open_tabs[tp].dirty = false;
                        self.close_tab(tp);
                    }
                }
            }
        }
        self.review_mgr.sync_badges();
        self.show_toast(format!("Restored checkpoint: {}", cp.label));
    }

    fn handle_review_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(active_path) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i).map(|t| t.path.clone())) else {
            return;
        };
        let has_review = self.review_mgr.has_active_review(&active_path);
        if has_review {
            let mut acts = Vec::new();
            let is_anim = self.review_mgr.get(&active_path).is_some_and(|r| r.phase == super::review::ReviewPhase::Animating);
            let cur_cid = self.review_mgr.get(&active_path).and_then(|r| r.chunks.get(r.active_chunk_idx).map(|c| c.id));
            ctx.input(|i| {
                if is_anim && i.key_pressed(Key::Escape) {
                    acts.push(super::review_ui::ReviewUiAction::SkipAnimation);
                } else if !is_anim {
                    if i.modifiers.alt && i.modifiers.shift && i.key_pressed(Key::Y) {
                        acts.push(super::review_ui::ReviewUiAction::AcceptAll(active_path.clone()));
                    } else if i.modifiers.alt && i.modifiers.shift && i.key_pressed(Key::N) {
                        acts.push(super::review_ui::ReviewUiAction::RejectAll(active_path.clone()));
                    } else if i.modifiers.alt && i.key_pressed(Key::Y) {
                        if let Some(cid) = cur_cid {
                            acts.push(super::review_ui::ReviewUiAction::AcceptChunk(cid));
                        }
                    } else if i.modifiers.alt && i.key_pressed(Key::N) {
                        if let Some(cid) = cur_cid {
                            acts.push(super::review_ui::ReviewUiAction::RejectChunk(cid));
                        }
                    } else if i.modifiers.shift && i.key_pressed(Key::F7) {
                        acts.push(super::review_ui::ReviewUiAction::PrevChunk);
                    } else if i.key_pressed(Key::F7) {
                        acts.push(super::review_ui::ReviewUiAction::NextChunk);
                    }
                }
            });
            if !acts.is_empty() {
                self.handle_review_ui_actions(ctx, acts);
                return;
            }
        }

        // Single Ctrl+Z undoes a whole AI apply!
        let ctrl_z = ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && !i.modifiers.shift && i.key_pressed(Key::Z));
        if ctrl_z
            && (has_review || self.last_ai_undo_tab.as_ref() == Some(&active_path))
            && self
                .review_mgr
                .undo_stack
                .last()
                .is_some_and(|e| e.files.iter().any(|(p, _)| p == &active_path))
        {
            if let Some(entry) = self.review_mgr.undo_stack.pop() {
                for (p, orig_opt) in entry.files {
                    self.review_mgr.reviews.retain(|r| r.path != p);
                    match orig_opt {
                        Some(orig) => {
                            let _ = fs::write(&p, &orig);
                            let norm = super::review::normalize_lf(&orig);
                            if let Some(tab) = self.open_tabs.iter_mut().find(|t| t.path == p) {
                                tab.content = norm;
                                tab.dirty = false;
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                                tab.recompute_git_diffs();
                            }
                        }
                        None => {
                            let _ = fs::remove_file(&p);
                            if let Some(tp) = self.open_tabs.iter().position(|t| t.path == p) {
                                self.open_tabs.remove(tp);
                            }
                        }
                    }
                }
                self.last_ai_undo_tab = None;
                self.review_mgr.sync_badges();
                self.show_toast(format!("Undid AI apply: {}", entry.label));
            }
        }
    }
}

fn find_tool_on_path(tool: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            if dir.join(format!("{tool}{ext}")).is_file() {
                return true;
            }
        }
    }
    false
}

fn build_run_command_for_file(path: &Path, shell: &str) -> Option<Result<String, String>> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let p_str = path.to_string_lossy();
    let stem = path.file_stem()?.to_string_lossy();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let out_exe = parent.join(if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    });
    let out_str = out_exe.to_string_lossy();
    let is_cmd = shell.eq_ignore_ascii_case("cmd");
    let q = |s: &str| {
        if is_cmd {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            format!("'{}'", s.replace('\'', "''"))
        }
    };
    let chain = |build: String, run: String| -> String {
        if is_cmd {
            format!("{build} && {run}\r")
        } else {
            format!("{build}; if ($LASTEXITCODE -eq 0) {{ {run} }}\r")
        }
    };
    let run_exe = |exe: &str| {
        if is_cmd {
            q(exe)
        } else {
            format!("& {}", q(exe))
        }
    };

    let cmd = match ext.as_str() {
        "c" => {
            if find_tool_on_path("gcc") {
                Ok(chain(
                    format!("gcc {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else if find_tool_on_path("clang") {
                Ok(chain(
                    format!("clang {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else {
                Err("No C compiler found on PATH (install gcc / MinGW-w64 or clang).".to_string())
            }
        }
        "cpp" | "cc" | "cxx" => {
            if find_tool_on_path("g++") {
                Ok(chain(
                    format!("g++ {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else if find_tool_on_path("clang++") {
                Ok(chain(
                    format!("clang++ {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else {
                Err("No C++ compiler found on PATH (install g++ / MinGW-w64 or clang++).".to_string())
            }
        }
        "rs" => {
            if parent.join("Cargo.toml").is_file() && find_tool_on_path("cargo") {
                Ok("cargo run\r".to_string())
            } else if find_tool_on_path("rustc") {
                Ok(chain(
                    format!("rustc {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else {
                Err("No Rust toolchain found on PATH (install rustup / cargo / rustc).".to_string())
            }
        }
        "go" => {
            if find_tool_on_path("go") {
                Ok(format!("go run {}\r", q(&p_str)))
            } else {
                Err("Go compiler not found on PATH.".to_string())
            }
        }
        "java" => {
            if find_tool_on_path("javac") && find_tool_on_path("java") {
                Ok(chain(
                    format!("javac {}", q(&p_str)),
                    format!("java -cp {} {}", q(&parent.to_string_lossy()), q(&stem)),
                ))
            } else {
                Err("JDK (javac/java) not found on PATH.".to_string())
            }
        }
        "js" | "mjs" => {
            if find_tool_on_path("node") {
                Ok(format!("node {}\r", q(&p_str)))
            } else {
                Err("Node.js not found on PATH.".to_string())
            }
        }
        "ts" => {
            if find_tool_on_path("npx") {
                Ok(format!("npx ts-node {}\r", q(&p_str)))
            } else {
                Err("Node.js / npx not found on PATH.".to_string())
            }
        }
        _ => return None,
    };
    Some(cmd)
}

impl EditorApp {
    fn run_active_compiled_file(&mut self, ctx: &egui::Context) {
        self.save_active_tab();
        let Some(path) = self
            .active_tab_idx
            .and_then(|i| self.open_tabs.get(i).map(|t| t.path.clone()))
        else {
            return;
        };
        let Some(result) = build_run_command_for_file(&path, &self.settings.term_shell) else {
            self.show_toast("No build/run toolchain configured for this file type.");
            return;
        };
        match result {
            Ok(cmd) => {
                if let Some(parent) = path.parent() {
                    self.terminal.set_cwd(parent);
                }
                self.terminal.open = true;
                self.focus_dock_tab(DockTab::Terminal);
                self.coder_pty.queue_command(cmd);
                ctx.request_repaint();
            }
            Err(msg) => {
                self.show_toast(msg);
            }
        }
    }

    fn session_path() -> Option<PathBuf> {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = PathBuf::from(appdata).join("Editor");
            let _ = fs::create_dir_all(&dir);
            return Some(dir.join("session.txt"));
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("session.txt")))
    }

    fn save_session(&self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        let mut out = String::new();
        if let Some(root) = &self.root_folder {
            out.push_str(&format!("root={}\n", root.display()));
        }
        if let Some(idx) = self.active_tab_idx {
            out.push_str(&format!("active={idx}\n"));
        }
        for tab in &self.open_tabs {
            out.push_str(&format!("tab={}\n", tab.path.display()));
        }
        let _ = fs::write(path, out);
    }

    fn load_session(&mut self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        let Ok(content) = fs::read_to_string(path) else {
            return;
        };
        let mut active_idx: Option<usize> = None;
        for line in content.lines() {
            if let Some(r) = line.strip_prefix("root=") {
                let p = PathBuf::from(r.trim());
                if p.is_dir() {
                    self.expanded_dirs.insert(p.clone());
                    self.terminal.set_cwd(&p);
                    self.root_folder = Some(p);
                }
            } else if let Some(a) = line.strip_prefix("active=") {
                active_idx = a.trim().parse::<usize>().ok();
            } else if let Some(t) = line.strip_prefix("tab=") {
                let p = PathBuf::from(t.trim());
                if p.is_file() {
                    self.load_file(&p);
                }
            }
        }
        if let Some(i) = active_idx {
            if i < self.open_tabs.len() {
                self.active_tab_idx = Some(i);
            }
        }
    }
}

fn window_state_path() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("Editor");
        let _ = fs::create_dir_all(&dir);
        return Some(dir.join("window_state.txt"));
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("window_state.txt")))
}

fn load_window_state() -> Option<(f32, f32, f32, f32)> {
    let path = window_state_path()?;
    let content = fs::read_to_string(path).ok()?;
    let mut parts = content
        .split_whitespace()
        .filter_map(|s| s.parse::<f32>().ok());
    let x = parts.next()?;
    let y = parts.next()?;
    let w = parts.next()?;
    let h = parts.next()?;
    if w >= 640.0 && h >= 420.0 && x.is_finite() && y.is_finite() {
        Some((x, y, w, h))
    } else {
        None
    }
}

static LAST_WIN_GEOM: std::sync::Mutex<Option<(f32, f32, f32, f32)>> = std::sync::Mutex::new(None);

fn record_window_state(ctx: &egui::Context) {
    let (maximized, minimized, outer, inner) = ctx.input(|i| {
        let vp = i.viewport();
        (
            vp.maximized.unwrap_or(false),
            vp.minimized.unwrap_or(false),
            vp.outer_rect,
            vp.inner_rect,
        )
    });
    if maximized || minimized {
        return;
    }
    if let (Some(o), Some(inn)) = (outer, inner) {
        let w = inn.width();
        let h = inn.height();
        if w >= 640.0 && h >= 420.0 {
            if let Ok(mut g) = LAST_WIN_GEOM.lock() {
                *g = Some((o.left(), o.top(), w, h));
            }
        }
    }
}

fn save_window_state() {
    let geom = LAST_WIN_GEOM.lock().ok().and_then(|g| *g);
    if let (Some((x, y, w, h)), Some(path)) = (geom, window_state_path()) {
        let _ = fs::write(path, format!("{x} {y} {w} {h}"));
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
