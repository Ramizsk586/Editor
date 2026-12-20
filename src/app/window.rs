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
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2,
    Rect, ResizeDirection, RichText, Rounding, Sense, Stroke, Vec2, ViewportCommand,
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

struct OpenTab {
    path: PathBuf,
    content: String,
    dirty: bool,
    last_edit: Option<Instant>,
    diag_pending: bool,
    cursor_line: usize,
    cursor_col: usize,
    cached_line_count: usize,
}

impl OpenTab {
    fn new(path: PathBuf, content: String) -> Self {
        let line_count = content.split('\n').count().max(1);
        Self {
            path,
            content,
            dirty: false,
            last_edit: None,
            diag_pending: false,
            cursor_line: 1,
            cursor_col: 1,
            cached_line_count: line_count,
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
    outline_open: bool,
    timeline_open: bool,
    auto_save: bool,
    python_mgr: PythonManager,
    terminal: TerminalState,
    ac_index: usize,
    palette_open: bool,
    palette_query: String,
    settings_open: bool,
    settings: EditorSettings,
    diff_view: Option<DiffView>,
    diff_rx: Option<Receiver<DiffView>>,
    find_open: bool,
    find_query: String,
    find_match_idx: usize,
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
    diagnostics: DiagnosticsState,
    pending_jump_line: Option<usize>,
    breakpoints: std::collections::HashMap<PathBuf, std::collections::BTreeSet<usize>>,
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
            outline_open: false,
            timeline_open: false,
            auto_save: true,
            python_mgr: PythonManager::default(),
            terminal: TerminalState::default(),
            ac_index: 0,
            palette_open: false,
            palette_query: String::new(),
            settings_open: false,
            settings: EditorSettings::load(),
            diff_view: None,
            diff_rx: None,
            find_open: false,
            find_query: String::new(),
            find_match_idx: 0,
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
            diagnostics: DiagnosticsState::default(),
            pending_jump_line: None,
            breakpoints: std::collections::HashMap::new(),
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
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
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

    fn ensure_dir_loaded(&mut self, dir: &Path) {
        if !self.dir_cache.contains_key(dir) {
            self.dir_cache.insert(dir.to_path_buf(), read_dir_sorted(dir));
        }
    }

    fn invalidate_dir(&mut self, dir: &Path) {
        self.dir_cache.insert(dir.to_path_buf(), read_dir_sorted(dir));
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
                            if line.len() >= 4 {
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
                                    .args(["show", "--root", "--name-status", "--pretty=format:", &hash])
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
                                                files.push((st, fpath.trim_matches('"').to_string()));
                                            }
                                        }
                                    }
                                }

                                let stat = silent_command("git")
                                    .args(["show", "--root", "--shortstat", "--pretty=format:", &hash])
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

    fn poll_background(&mut self, ctx: &egui::Context) {
        self.python_mgr.ensure_initial_scan(ctx, self.root_folder.as_deref());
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
                        .map(|t| t.elapsed().as_millis() >= 400)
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
            if let Ok(results) = rx.try_recv() {
                self.search_results = results;
                self.search_busy = false;
                self.search_rx = None;
            }
        }
        if let Some(rx) = &self.git.rx {
            if let Ok(res) = rx.try_recv() {
                self.git.has_repo = res.has_repo;
                self.git.branch = res.branch;
                self.git.entries = res.entries;
                self.git.commits = res.commits;
                self.git.busy = false;
                self.git.rx = None;
            }
        }
        if let Some(rx) = &self.diff_rx {
            if let Ok(dv) = rx.try_recv() {
                self.settings_open = false;
                self.diff_view = Some(dv);
                self.diff_rx = None;
            }
        }
        let mut git_refresh_after = false;
        if let Some(rx) = &self.git.action_rx {
            if let Ok((msg, _ok)) = rx.try_recv() {
                self.git.busy = false;
                self.git.action_rx = None;
                self.show_toast(msg);
                git_refresh_after = true;
            }
        }
        if git_refresh_after {
            self.refresh_git(ctx);
        }
        if let Some(rx) = &self.git.ai_gen_rx {
            if let Ok(res) = rx.try_recv() {
                match res {
                    Ok(msg) => {
                        self.git.commit_msg = msg;
                    }
                    Err(err) => {
                        self.show_toast(err);
                    }
                }
                self.git.ai_generating = false;
                self.git.ai_gen_rx = None;
            }
        }
        if let Some((_, t)) = &self.toast_msg {
            if t.elapsed().as_secs_f32() > 2.4 {
                self.toast_msg = None;
            }
        }

        // Debounced auto-save using configurable delay from Settings page
        self.auto_save = self.settings.auto_save;
        if self.settings.auto_save {
            for tab in &mut self.open_tabs {
                if tab.dirty {
                    if let Some(last) = tab.last_edit {
                        if last.elapsed().as_millis() as u64 >= self.settings.auto_save_delay_ms
                            && fs::write(&tab.path, &tab.content).is_ok()
                        {
                            tab.dirty = false;
                            tab.last_edit = None;
                        }
                    }
                }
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
                    use std::io::Write;
                    let _ = stdin.write_all(tab.content.as_bytes());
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

    fn save_active_tab(&mut self) {
        if self.settings.format_on_save {
            self.format_active_tab();
        }
        if let Some(idx) = self.active_tab_idx {
            if let Some(tab) = self.open_tabs.get_mut(idx) {
                if fs::write(&tab.path, &tab.content).is_ok() {
                    tab.dirty = false;
                    tab.last_edit = None;
                }
            }
        }
    }

    fn save_all_tabs(&mut self) {
        for tab in &mut self.open_tabs {
            if tab.dirty && fs::write(&tab.path, &tab.content).is_ok() {
                tab.dirty = false;
                tab.last_edit = None;
            }
        }
    }

    fn open_folder_dialog(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.expanded_dirs.clear();
            self.dir_cache.clear();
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
            return;
        }
        if let Ok(content) = fs::read_to_string(path) {
            let mut tab = OpenTab::new(path.to_path_buf(), content);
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
        } else {
            self.show_toast("Cannot open binary or unreadable file");
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.open_tabs.len() {
            return;
        }
        if self.auto_save && self.open_tabs[idx].dirty {
            let _ = fs::write(&self.open_tabs[idx].path, &self.open_tabs[idx].content);
        }
        let removed_path = self.open_tabs[idx].path.clone();
        self.diagnostics.clear_path(&removed_path);
        self.open_tabs.remove(idx);
        if self.open_tabs.is_empty() {
            self.active_tab_idx = None;
        } else if let Some(active) = self.active_tab_idx {
            if active >= self.open_tabs.len() {
                self.active_tab_idx = Some(self.open_tabs.len() - 1);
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
        self.terminal.run_python_file(ctx, &py_exe, &path);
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
                ctrl && i.key_pressed(Key::W),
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
            self.save_active_tab();
            self.show_toast("Saved");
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
            self.sidebar_open = !self.sidebar_open;
        }
        if ctrl_shift_p {
            self.palette_open = !self.palette_open;
            self.palette_query.clear();
        }
        if ctrl_shift_e {
            self.sidebar_open = true;
            self.active_tab = ActivityTab::Python;
            self.python_mgr.show_create_modal = true;
        }
        if ctrl_grave {
            self.terminal.open = !self.terminal.open;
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
        let shift_alt_f = ctx.input(|i| i.modifiers.shift && i.modifiers.alt && i.key_pressed(Key::F));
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
            let lead: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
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
                                        self.start_pending(PendingAction::NewFile(dir), String::new());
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
                                    self.auto_save = !self.auto_save;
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
                            RichText::new("Selection").size(12.5).color(theme::TEXT_PRIMARY),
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
                                    if self.settings_open
            && !self.settings.model_modal_open
            && !self.palette_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.settings_open = false;
        }
        self.font_size = self.settings.font_size;
                                    ui.close_menu();
                                }
                                if ui.button("Zoom Out").clicked() {
                                    self.settings.font_size =
                                        (self.settings.font_size - 1.0).max(10.0);
                                    if self.settings_open
            && !self.settings.model_modal_open
            && !self.palette_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.settings_open = false;
        }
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
                        .unwrap_or_else(|| "Editor".to_string());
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
                            self.sidebar_open = !self.sidebar_open;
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

    fn draw_inline_explorer_input(&mut self, ui: &mut egui::Ui, depth: usize, action: &PendingAction) {
        let is_folder = match action {
            PendingAction::NewFolder(_) => true,
            PendingAction::NewFile(_) => false,
            PendingAction::Rename(p) => p.is_dir(),
        };
        let row_h = 24.0;
        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
        for d in 1..depth {
            let gx = row_rect.left() + d as f32 * 12.0 + 4.0;
            ui.painter().line_segment(
                [Pos2::new(gx, row_rect.top()), Pos2::new(gx, row_rect.bottom())],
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
            Pos2::new((row_rect.right() - 6.0).max(input_x + 40.0), row_rect.bottom() - 1.0),
        );
        ui.painter().rect_filled(box_rect, Rounding::same(3.0), Color32::from_rgb(56, 56, 48));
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
                        let p = dir.join(rel);
                        if p.exists() {
                            self.show_toast(format!("'{name}' already exists"));
                        } else {
                            let parent_ok = match p.parent() {
                                Some(parent) if !parent.exists() => fs::create_dir_all(parent).is_ok(),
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
                        let p = dir.join(rel);
                        if p.exists() {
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
                        if let Some(parent) = old.parent() {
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
            let (row_rect, resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), row_h),
                Sense::click(),
            );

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
                    [Pos2::new(gx, row_rect.top()), Pos2::new(gx, row_rect.bottom())],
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
                    self.start_pending(PendingAction::Rename(path_clone.clone()), name_clone.clone());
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
        let draw_w = self.sidebar_width.clamp(160.0, max_side);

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
                ui.painter()
                    .rect_filled(bubble_rect, Rounding::same(8.0), theme::palette().bg_sidebar);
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
                            if self.active_tab == ActivityTab::Explorer && self.root_folder.is_some()
                            {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    if Self::small_icon_btn(ui, "Delete Selected", icons::draw_toolbar_delete) {
                                        if let Some(sel) = self.selected_path.clone() {
                                            if self.root_folder.as_ref() != Some(&sel) {
                                                self.delete_path(&sel);
                                            }
                                        }
                                    }
                                    if Self::small_icon_btn(ui, "Collapse Folders", icons::draw_toolbar_collapse) {
                                        if let Some(root) = self.root_folder.clone() {
                                            self.expanded_dirs.clear();
                                            self.expanded_dirs.insert(root);
                                        }
                                    }
                                    if Self::small_icon_btn(ui, "Refresh Explorer", icons::draw_toolbar_refresh) {
                                        self.refresh_explorer();
                                    }
                                    if Self::small_icon_btn(ui, "New Folder", icons::draw_toolbar_new_folder) {
                                        if let Some(dir) = self.target_dir_for_create() {
                                            self.start_pending(PendingAction::NewFolder(dir), String::new());
                                        }
                                    }
                                    if Self::small_icon_btn(ui, "New File", icons::draw_toolbar_new_file) {
                                        if let Some(dir) = self.target_dir_for_create() {
                                            self.start_pending(PendingAction::NewFile(dir), String::new());
                                        }
                                    }
                                });
                            } else if self.active_tab == ActivityTab::Search {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    if Self::small_icon_btn(ui, "Collapse All", icons::draw_toolbar_collapse) {
                                        for m in &self.search_results {
                                            self.search_collapsed_files.insert(m.path.clone());
                                        }
                                    }
                                    if Self::small_icon_btn(ui, "Clear Search Results", icons::draw_clear_results_icon) {
                                        self.search_query.clear();
                                        self.search_results.clear();
                                        self.search_collapsed_files.clear();
                                    }
                                    if Self::small_icon_btn(ui, "Refresh", icons::draw_toolbar_refresh) {
                                        self.start_search(ctx);
                                    }
                                });
                            } else if self.active_tab == ActivityTab::SourceControl {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    if Self::small_icon_btn(ui, "More Actions", icons::draw_dots_icon) {
                                        self.refresh_git(ctx);
                                    }
                                    if Self::small_icon_btn(ui, "Refresh Git Status", icons::draw_toolbar_refresh) {
                                        self.refresh_git(ctx);
                                    }
                                });
                            } else if self.active_tab == ActivityTab::Python {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    if Self::small_icon_btn(ui, "Refresh Environments", icons::draw_toolbar_refresh) {
                                        self.python_mgr.refresh(ctx, self.root_folder.as_deref());
                                    }
                                    if Self::small_icon_btn(ui, "More Actions", icons::draw_dots_icon) {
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
                    self.sidebar_width = (self.sidebar_width + dx).clamp(160.0, max_side);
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
                                    self.start_pending(PendingAction::NewFile(root_ctx_path.clone()), String::new());
                                    ui.close_menu();
                                }
                                if ui.button("New Folder").clicked() {
                                    self.start_pending(PendingAction::NewFolder(root_ctx_path.clone()), String::new());
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(self.clipboard.is_some(), egui::Button::new("Paste"))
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
                                                    self.start_pending(PendingAction::NewFile(root_empty.clone()), String::new());
                                                    ui.close_menu();
                                                }
                                                if ui.button("New Folder").clicked() {
                                                    self.start_pending(PendingAction::NewFolder(root_empty.clone()), String::new());
                                                    ui.close_menu();
                                                }
                                                ui.separator();
                                                if ui
                                                    .add_enabled(self.clipboard.is_some(), egui::Button::new("Paste"))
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
                        let s_rect = Rect::from_min_size(
                            ui.cursor().left_top(),
                            Vec2::new(box_w, 26.0),
                        );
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
                                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                        trigger_search = true;
                                    }

                                    // Inline Aa / ab toggles
                                    let toggle_pill = |ui: &mut egui::Ui, label: &str, active: bool, tip: &str| -> bool {
                                        let (r, br) = ui.allocate_exact_size(Vec2::new(20.0, 18.0), Sense::click());
                                        if active {
                                            ui.painter().rect_filled(r, Rounding::same(2.0), Color32::from_rgba_unmultiplied(56, 152, 218, 90));
                                            ui.painter().rect_stroke(r, Rounding::same(2.0), Stroke::new(1.0_f32, theme::ACCENT_BLUE));
                                        } else if br.hovered() {
                                            ui.painter().rect_filled(r, Rounding::same(2.0), theme::BG_HOVER);
                                        }
                                        ui.painter().text(
                                            r.center(),
                                            Align2::CENTER_CENTER,
                                            label,
                                            FontId::proportional(10.5),
                                            if active { theme::TEXT_BRIGHT } else { theme::TEXT_MUTED },
                                        );
                                        br.on_hover_text(tip).clicked()
                                    };
                                    if toggle_pill(ui, "Aa", self.search_case_sensitive, "Match Case") {
                                        self.search_case_sensitive = !self.search_case_sensitive;
                                        trigger_search = true;
                                    }
                                    if toggle_pill(ui, "ab", self.search_whole_word, "Match Whole Word") {
                                        self.search_whole_word = !self.search_whole_word;
                                        trigger_search = true;
                                    }
                                    let _ = toggle_pill(ui, ".*", false, "Substring search");
                                });
                            },
                        );

                        // Replace box (collapsible)
                        if self.search_show_replace {
                            let r_row = Rect::from_min_size(
                                ui.cursor().left_top(),
                                Vec2::new(box_w, 26.0),
                            );
                            let r_box_w = (box_w - 26.0).max(60.0);
                            let r_rect = Rect::from_min_size(r_row.left_top(), Vec2::new(r_box_w, 26.0));
                            ui.painter()
                                .rect_filled(r_rect, Rounding::same(3.0), theme::BG_INPUT);
                            ui.painter().rect_stroke(
                                r_rect,
                                Rounding::same(3.0),
                                Stroke::new(1.0_f32, theme::BORDER_STRONG),
                            );
                            ui.allocate_new_ui(
                                egui::UiBuilder::new().max_rect(r_rect.shrink2(Vec2::new(6.0, 2.0))),
                                |ui| {
                                    ui.horizontal_centered(|ui| {
                                        let input_w = (ui.available_width() - 24.0).max(30.0);
                                        ui.add_sized(
                                            [input_w, 20.0],
                                            egui::TextEdit::singleline(&mut self.search_replace)
                                                .hint_text("Replace")
                                                .frame(false),
                                        );
                                        let (ab_r, ab_resp) = ui.allocate_exact_size(Vec2::new(20.0, 18.0), Sense::click());
                                        if self.search_preserve_case {
                                            ui.painter().rect_filled(ab_r, Rounding::same(2.0), theme::BG_SELECTED);
                                        }
                                        ui.painter().text(
                                            ab_r.center(),
                                            Align2::CENTER_CENTER,
                                            "AB",
                                            FontId::proportional(10.0),
                                            if self.search_preserve_case { theme::TEXT_BRIGHT } else { theme::TEXT_MUTED },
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
                            let ra_resp = ui.interact(ra_rect, Id::new("search_replace_all"), Sense::click());
                            if ra_resp.hovered() {
                                ui.painter().rect_filled(ra_rect, Rounding::same(3.0), theme::BG_HOVER);
                            }
                            icons::draw_check_icon(
                                ui,
                                ra_rect.center(),
                                if ra_resp.hovered() { theme::TEXT_BRIGHT } else { theme::TEXT_MUTED },
                            );
                            if ra_resp.on_hover_text("Replace All in Results").clicked() {
                                self.replace_all_in_files(ctx);
                            }
                            ui.allocate_exact_size(Vec2::new(box_w, 26.0), Sense::hover());
                        }

                        // '...' Toggle Search Details (files to include / exclude)
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if Self::small_icon_btn(ui, "Toggle Search Details", icons::draw_dots_icon) {
                                    self.search_show_filters = !self.search_show_filters;
                                }
                            });
                        });

                        if self.search_show_filters {
                            ui.label(RichText::new("files to include").size(10.5).color(theme::TEXT_MUTED));
                            let ir = ui.add_sized(
                                [box_w, 22.0],
                                egui::TextEdit::singleline(&mut self.search_include)
                                    .hint_text("e.g. *.py"),
                            );
                            if ir.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                trigger_search = true;
                            }
                            ui.label(RichText::new("files to exclude").size(10.5).color(theme::TEXT_MUTED));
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
                    ui.label(RichText::new("Searching...").size(11.5).color(theme::TEXT_MUTED));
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
                                ui.painter().rect_filled(fr, Rounding::same(3.0), theme::BG_HOVER);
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
            self.git.graph_height.clamp(80.0, max_graph_h).min(avail_rect.height() - 24.0)
        } else {
            24.0
        };
        let split_y = (avail_rect.bottom() - graph_h).max(avail_rect.top() + 24.0);
        let top_rect = Rect::from_min_max(avail_rect.left_top(), Pos2::new(avail_rect.right(), split_y));
        let graph_rect = Rect::from_min_max(Pos2::new(avail_rect.left(), split_y), avail_rect.right_bottom());

        // Top disjoint region: Changes + empty commit input + Commit + nested Changes (N)
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(top_rect), |ui| {
            ui.set_clip_rect(top_rect);
            // 'v Changes' outer section
            let (ch_r, ch_resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 24.0),
                Sense::click(),
            );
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
                            if ai_resp.on_hover_text("Generate Commit Message with AI").clicked() {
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
                                        let row_hovered = resp.hovered()
                                            || ui.rect_contains_pointer(r);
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
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_HOVER);
        }
        icons::draw_chevron(ui, Pos2::new(r.left() + 10.0, r.center().y), *expanded, theme::TEXT_MUTED);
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
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        if is_active {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_SELECTED);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_HOVER);
        }
        // Tree guide line matching Image 4
        ui.painter().line_segment(
            [Pos2::new(r.left() + 14.0, r.top()), Pos2::new(r.left() + 14.0, r.bottom())],
            Stroke::new(1.0_f32, theme::TREE_GUIDE),
        );
        let icon_col = if is_active {
            theme::ACCENT_BLUE
        } else {
            theme::TEXT_MUTED
        };
        icons::draw_python_icon(ui, Pos2::new(r.left() + 32.0, r.center().y), icon_col);
        let display = if env.kind == EnvKind::Venv && !env.version.is_empty() && env.version != "venv" {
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
            let del_resp = ui.interact(
                del_rect,
                Id::new(("py_del", &env.path)),
                Sense::click(),
            );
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
                23.0 * 6.0 + 18.0
                    + if self.python_mgr.sec_global { 44.0 } else { 0.0 }
                    + if self.python_mgr.sec_venv { 44.0 } else { 0.0 }
                    + if self.python_mgr.sec_conda { 30.0 } else { 0.0 }
                    + if self.python_mgr.sec_pyenv { 26.0 } else { 0.0 }
                    + if self.python_mgr.sec_pipenv { 26.0 } else { 0.0 }
                    + if self.python_mgr.sec_poetry { 26.0 } else { 0.0 }
            } else {
                0.0
            };
        let top_h = (ui.available_height() - managers_est_h).max(110.0);

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), top_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                // 'v Python Projects' header with right-aligned create folder button
                let (pr, presp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 24.0),
                    Sense::click(),
                );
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
                let add_resp =
                    ui.interact(add_r, Id::new("py_proj_create"), Sense::click());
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
                if add_resp.on_hover_text("Create Python Environment").clicked() {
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
                                    RichText::new(&self.python_mgr.status_msg)
                                        .size(11.0)
                                        .color(if self.python_mgr.status_is_error {
                                            theme::ACCENT_RED
                                        } else {
                                            theme::ACCENT_GREEN
                                        }),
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
                                                RichText::new("No environment found, click to create")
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
                                                RichText::new("No environment found, click to create")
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
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);

                // Header matching VS Code Terminal / Problems tab bar
                let (total_errs, total_warns) = self.diagnostics.counts_for(None);
                let total_probs = total_errs + total_warns;
                Frame::none()
                    .inner_margin(Margin::symmetric(12.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(12.0, 0.0);

                            // Terminal Tab
                            let term_active = !self.terminal.show_problems;
                            let term_resp = ui.add(
                                egui::Button::new(
                                    RichText::new("Terminal")
                                        .size(12.5)
                                        .color(if term_active {
                                            theme::TEXT_BRIGHT
                                        } else {
                                            theme::TEXT_MUTED
                                        })
                                        .strong(),
                                )
                                .frame(false),
                            );
                            if term_active {
                                ui.painter().line_segment(
                                    [
                                        term_resp.rect.left_bottom() + Vec2::new(0.0, 4.0),
                                        term_resp.rect.right_bottom() + Vec2::new(0.0, 4.0),
                                    ],
                                    Stroke::new(1.5_f32, theme::ACCENT_BLUE),
                                );
                            }
                            if term_resp.clicked() {
                                self.terminal.show_problems = false;
                            }

                            // Problems Tab
                            let prob_active = self.terminal.show_problems;
                            let prob_label = if total_probs > 0 {
                                format!("Problems ({total_probs})")
                            } else {
                                "Problems".to_string()
                            };
                            let prob_col = if prob_active {
                                theme::TEXT_BRIGHT
                            } else if total_errs > 0 {
                                theme::ACCENT_RED
                            } else if total_warns > 0 {
                                theme::ACCENT_YELLOW
                            } else {
                                theme::TEXT_MUTED
                            };
                            let prob_resp = ui.add(
                                egui::Button::new(
                                    RichText::new(prob_label)
                                        .size(12.5)
                                        .color(prob_col)
                                        .strong(),
                                )
                                .frame(false),
                            );
                            if prob_active {
                                ui.painter().line_segment(
                                    [
                                        prob_resp.rect.left_bottom() + Vec2::new(0.0, 4.0),
                                        prob_resp.rect.right_bottom() + Vec2::new(0.0, 4.0),
                                    ],
                                    Stroke::new(1.5_f32, theme::ACCENT_BLUE),
                                );
                            }
                            if prob_resp.clicked() {
                                self.terminal.show_problems = true;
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

                let sep_y = ui.cursor().top();
                draw_single_border_line(
                    ui.painter(),
                    Pos2::new(inner_rect.left(), sep_y),
                    Pos2::new(inner_rect.right(), sep_y),
                    theme::BORDER,
                );

                // Problems View
                if self.terminal.show_problems {
                    let mut jump_target: Option<(PathBuf, usize)> = None;
                    let diags = self.diagnostics.items.clone();
                    Frame::none()
                        .inner_margin(Margin::symmetric(10.0, 8.0))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("problems_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if diags.is_empty() {
                                        ui.label(
                                            RichText::new("No problems have been detected in open files.")
                                                .size(12.0)
                                                .color(theme::TEXT_MUTED),
                                        );
                                    } else {
                                        for d in &diags {
                                            let fname = d
                                                .path
                                                .file_name()
                                                .map(|n| n.to_string_lossy().to_string())
                                                .unwrap_or_default();
                                            let (r, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 38.0),
                                                Sense::click(),
                                            );
                                            if resp.hovered() {
                                                ui.painter().rect_filled(
                                                    r,
                                                    Rounding::same(4.0),
                                                    theme::BG_HOVER,
                                                );
                                            }
                                            let ic = Pos2::new(r.left() + 10.0, r.top() + 12.0);
                                            match d.severity {
                                                Severity::Error => icons::draw_error_icon(
                                                    ui,
                                                    ic,
                                                    theme::ACCENT_RED,
                                                ),
                                                Severity::Warning => icons::draw_warning_icon(
                                                    ui,
                                                    ic,
                                                    theme::ACCENT_YELLOW,
                                                ),
                                            }
                                            ui.painter().text(
                                                Pos2::new(r.left() + 24.0, r.top() + 12.0),
                                                Align2::LEFT_CENTER,
                                                &d.message,
                                                FontId::proportional(12.0),
                                                theme::TEXT_PRIMARY,
                                            );
                                            ui.painter().text(
                                                Pos2::new(r.left() + 24.0, r.top() + 28.0),
                                                Align2::LEFT_CENTER,
                                                format!("{fname}  [Ln {}, Col {}]", d.line, d.col),
                                                FontId::proportional(10.8),
                                                theme::TEXT_DIM,
                                            );
                                            if resp.clicked() {
                                                jump_target = Some((d.path.clone(), d.line));
                                            }
                                        }
                                    }
                                });
                        });
                    if let Some((p, ln)) = jump_target {
                        self.load_file(&p);
                        self.pending_jump_line = Some(ln);
                    }
                    return;
                }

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
                                let job =
                                    terminal::highlight_output(&self.terminal.output, t_fs, out_w);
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
                                ui.label(
                                    RichText::new(prompt)
                                        .font(FontId::monospace(t_fs))
                                        .color(if self.terminal.running {
                                            theme::ACCENT_YELLOW
                                        } else {
                                            theme::ACCENT_GREEN
                                        }),
                                );

                                let mut term_layouter =
                                    |ui: &egui::Ui, s: &str, _wrap_width: f32| {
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
                                            chosen = Some(
                                                suggestions[self.terminal.ac_index].insert.clone(),
                                            );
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
                                                        ui.spacing_mut().item_spacing =
                                                            Vec2::new(0.0, 1.0);
                                                        for (idx, s) in
                                                            suggestions.iter().enumerate()
                                                        {
                                                            let sel = idx == self.terminal.ac_index;
                                                            let (rr, rr_resp) = ui
                                                                .allocate_exact_size(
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
                                                                Pos2::new(
                                                                    rr.left() + 12.0,
                                                                    rr.center().y,
                                                                ),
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
                                                                Pos2::new(
                                                                    rr.left() + 26.0,
                                                                    rr.center().y,
                                                                ),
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
                                            let mut next = String::with_capacity(
                                                tok_start + ins.len() + 1,
                                            );
                                            next.push_str(&self.terminal.input[..tok_start]);
                                            next.push_str(&ins);
                                            self.terminal.input = next;
                                            let new_idx = self.terminal.input.chars().count();
                                            let c = egui::text::CCursor::new(new_idx);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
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

                                if output.response.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                {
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
                        self.terminal.open = true;
                        self.terminal.show_problems = true;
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
                if self.open_tabs.is_empty() {
                    self.draw_empty_welcome(ctx, ui);
                    return;
                }

                // 1. Flush VS Code Tab Bar (35px) rounded inside Editor bubble
                let mut select_idx: Option<usize> = None;
                let mut close_idx: Option<usize> = None;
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

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("tabs_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (idx, tab) in self.open_tabs.iter().enumerate() {
                                    let is_active = self.active_tab_idx == Some(idx);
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
                                        // Blend active tab seamlessly into the editor area below (hide bottom separator line)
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
                            });
                        });
                });

                if let Some(idx) = select_idx {
                    self.active_tab_idx = Some(idx);
                }
                if let Some(idx) = close_idx {
                    self.close_tab(idx);
                }

                let Some(active_idx) = self.active_tab_idx else {
                    return;
                };

                // 2. Breadcrumb Path Bar (24px) + Run Python button
                let run_clicked = {
                    let tab = &self.open_tabs[active_idx];
                    let mut run = false;
                    let bc_rect = Rect::from_min_size(
                        ui.cursor().left_top(),
                        Vec2::new(ui.available_width(), 25.0),
                    );
                    ui.painter()
                        .rect_filled(bc_rect, Rounding::ZERO, theme::palette().bg_editor);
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

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(10.0);
                                let is_py = tab
                                    .path
                                    .extension()
                                    .and_then(|e| e.to_str())
                                    .map(|e| e.eq_ignore_ascii_case("py"))
                                    .unwrap_or(false);
                                if is_py {
                                    if Self::small_icon_btn(
                                        ui,
                                        "Run Python File in Terminal",
                                        icons::draw_play_icon,
                                    ) {
                                        run = true;
                                    }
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
                                    if dresp.on_hover_text("Debug Python File (pdb)").clicked() {
                                        run = false;
                                        ctx.data_mut(|d| d.insert_temp(Id::new("trigger_debug_py"), true));
                                    }
                                    if tab.content.contains("# %%")
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Run Cell")
                                                        .size(11.0)
                                                        .color(theme::ACCENT_GREEN),
                                                )
                                                .fill(theme::BG_HOVER)
                                                .rounding(Rounding::same(3.0)),
                                            )
                                            .on_hover_text("Run current # %% cell in Terminal")
                                            .clicked()
                                    {
                                        ctx.data_mut(|d| d.insert_temp(Id::new("trigger_run_cell"), true));
                                    }
                                    let is_test_file = tab
                                        .path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .is_some_and(|n| {
                                            let l = n.to_lowercase();
                                            (l.starts_with("test_") && l.ends_with(".py"))
                                                || l.ends_with("_test.py")
                                        });
                                    if is_test_file
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Test")
                                                        .size(11.0)
                                                        .color(theme::ACCENT_BLUE),
                                                )
                                                .fill(theme::BG_HOVER)
                                                .rounding(Rounding::same(3.0)),
                                            )
                                            .on_hover_text("Run pytest on this file")
                                            .clicked()
                                    {
                                        ctx.data_mut(|d| d.insert_temp(Id::new("trigger_pytest"), true));
                                    }
                                }
                            });
                        });
                    });
                    run
                };
                if run_clicked {
                    self.run_active_python_file(ctx);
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
                        let py_exe = self
                            .terminal
                            .activated_env
                            .as_ref()
                            .map(|e| e.join("Scripts").join("python.exe"))
                            .filter(|p| p.is_file())
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| "python".to_string());
                        self.terminal.open = true;
                        self.terminal.show_problems = false;
                        self.terminal.run_raw(
                            ctx,
                            format!("\"{py_exe}\" -m pytest \"{}\" -v", path.display()),
                        );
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
                let gutter_w = if show_ln {
                    (tab.cached_line_count.to_string().len().max(2) as f32 * 8.5 + 24.0).max(46.0)
                } else {
                    18.0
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
                Frame::none()
                    .inner_margin(Margin {
                        left: 0.0,
                        right: 2.0,
                        top: 0.0,
                        bottom: 6.0,
                    })
                    .show(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("code_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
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
                                        let set = self.breakpoints.entry(tab.path.clone()).or_default();
                                        if !set.remove(&clicked_ln) {
                                            set.insert(clicked_ln);
                                        }
                                    }
                                }
                            }

                            // Draw active line highlight behind TextEdit later using background layer?
                            // Use a layer order below Foreground: paint line bg before TextEdit!
                            let active_line_y =
                                start_pos.y + (tab.cursor_line.saturating_sub(1) as f32) * line_height;
                            let highlight_rect = Rect::from_min_size(
                                Pos2::new(gutter_rect.left(), active_line_y),
                                Vec2::new(total_w.max(edit_w + gutter_w + 12.0), line_height),
                            );
                            ui.painter()
                                .rect_filled(highlight_rect, Rounding::ZERO, theme::palette().bg_editor_active_line);

                            // Paint ONLY visible line numbers + diagnostic dots
                            let active_diags: Vec<(usize, usize, Severity, String)> = self
                                .diagnostics
                                .items_for(&tab.path)
                                .map(|d| (d.line, d.col, d.severity, d.message.clone()))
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
                                let y = start_pos.y + ln as f32 * line_height + line_height * 0.5;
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
                                if let Some((_, _, sev, msg)) = line_diag {
                                    let dcol = match sev {
                                        Severity::Error => theme::ACCENT_RED,
                                        Severity::Warning => theme::ACCENT_YELLOW,
                                    };
                                    // Inline error/warning underline (squiggle indicator)
                                    let uy = start_pos.y + (ln + 1) as f32 * line_height - 2.0;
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
                                    ui.interact(
                                        dot_hit,
                                        Id::new(("diag_dot", line_no)),
                                        Sense::hover(),
                                    )
                                    .on_hover_text(msg);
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
                                        Pos2::new(gutter_rect.right() - 14.0, y),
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
                            let edit_id = ui.make_persistent_id(("code_editor", &tab.path));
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
                                let job = syntax::highlight_code(string, font_size, wrap_w);
                                ui.fonts(|f| f.layout_job(job))
                            };

                            let mut output = egui::TextEdit::multiline(&mut tab.content)
                                .id(edit_id)
                                .font(FontId::monospace(font_size))
                                .code_editor()
                                .frame(false)
                                .desired_width(edit_w)
                                .desired_rows(28)
                                .layouter(&mut layouter)
                                .show(ui);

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
                                                if let Some(doc) = syntax::hover_doc(&w, &tab.content) {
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
                                        for ci in [a, b] {
                                            let cr = egui::text::CCursor::new(ci);
                                            let r = output
                                                .galley
                                                .pos_from_cursor(&output.galley.from_ccursor(cr))
                                                .translate(output.galley_pos.to_vec2());
                                            let box_r = Rect::from_min_size(
                                                r.left_top(),
                                                Vec2::new(glyph_w + 1.0, line_height - 1.0),
                                            );
                                            ui.painter().rect_filled(
                                                box_r,
                                                Rounding::same(2.0),
                                                Color32::from_rgba_unmultiplied(210, 210, 190, 42),
                                            );
                                        }
                                    }
                                }
                            }

                            // Draw red/yellow wavy squiggly underlines for diagnostics
                            let code_left = gutter_rect.right() + 6.0;
                            let approx_cw = ui
                                .fonts(|f| f.glyph_width(&FontId::monospace(font_size), 'M'))
                                .max(font_size * 0.55);
                            for (ln, col, sev, msg) in &active_diags {
                                if *ln < first_vis + 1 || *ln > last_vis {
                                    continue;
                                }
                                let y_base =
                                    start_pos.y + (*ln as f32) * line_height - 2.0;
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

                                // Floating Python Autocomplete Bar
                                if output.response.has_focus() && !ac_esc_pressed {
                                    let prefix_start = before
                                        .rfind(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                                        .map(|i| i + 1)
                                        .unwrap_or(0);
                                    let prefix = &before[prefix_start..];
                                    let after_dot = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'.';

                                    let mut suggestions: Vec<(String, &'static str)> = Vec::new();
                                    if after_dot {
                                        for &m in syntax::PYTHON_METHODS {
                                            if (prefix.is_empty() || m.starts_with(prefix))
                                                && m != prefix
                                            {
                                                suggestions.push((m.to_string(), "method"));
                                            }
                                        }
                                    } else if !prefix.is_empty() {
                                        for &k in syntax::PYTHON_KEYWORDS {
                                            if k.starts_with(prefix) && k != prefix {
                                                suggestions.push((k.to_string(), "kw"));
                                            }
                                        }
                                        for &b in syntax::PYTHON_BUILTINS {
                                            if b.starts_with(prefix) && b != prefix {
                                                suggestions.push((b.to_string(), "fn"));
                                            }
                                        }
                                        for v in syntax::collect_identifiers(
                                            &tab.content,
                                            prefix,
                                            true,
                                        ) {
                                            suggestions.push((v, "var"));
                                        }
                                    }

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
                                                        ui.set_min_width(240.0);
                                                        ui.spacing_mut().item_spacing =
                                                            Vec2::new(0.0, 1.0);
                                                        for (idx, (word, kind)) in
                                                            suggestions.iter().enumerate()
                                                        {
                                                            let sel = idx == self.ac_index;
                                                            let (rr, rr_resp) = ui
                                                                .allocate_exact_size(
                                                                    Vec2::new(240.0, 22.0),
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
                                                                chosen =
                                                                    Some((word.clone(), *kind));
                                                            }
                                                        }
                                                    });
                                            });

                                        if let Some((word, kind)) = chosen {
                                            let next_is_paren =
                                                tab.content[byte_idx..].starts_with('(');
                                            let add_parens =
                                                (kind == "method" || kind == "fn") && !next_is_paren;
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
                                            new_content.push_str(&tab.content[..prefix_start]);
                                            new_content.push_str(&insert_text);
                                            new_content.push_str(&tab.content[byte_idx..]);
                                            tab.content = new_content;
                                            tab.dirty = true;
                                            tab.last_edit = Some(Instant::now());
                                            tab.cached_line_count =
                                                tab.content.split('\n').count().max(1);
                                            let new_char_idx =
                                                tab.content[..prefix_start + cursor_offset]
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
                });

                ctx.data_mut(|d| d.insert_temp(popup_id, ac_now_open));
                if let Some((def_path, def_line)) = goto_def_target {
                    self.load_file(&def_path);
                    self.pending_jump_line = Some(def_line);
                }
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

        let cmds: [(&str, &str); 10] = [
            ("File: Open Folder", "open_folder"),
            ("File: Open File", "open_file"),
            ("File: Save Active File", "save"),
            ("File: Toggle Auto Save", "toggle_autosave"),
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
                            let (r, br) = ui.allocate_exact_size(
                                Vec2::new(480.0, 26.0),
                                Sense::click(),
                            );
                            if br.hovered() {
                                ui.painter()
                                    .rect_filled(r, Rounding::same(4.0), theme::BG_SELECTED);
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
                "open_folder" => self.open_folder_dialog(ctx),
                "open_file" => self.open_file_dialog(),
                "save" => self.save_active_tab(),
                "toggle_autosave" => self.auto_save = !self.auto_save,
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
                }
                _ => {}
            }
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
        let content_low = self.open_tabs[active_idx].content.to_lowercase();
        let needle = self.find_query.to_lowercase();
        let matches: Vec<usize> = if needle.is_empty() {
            Vec::new()
        } else {
            let mut v = Vec::new();
            let mut start = 0;
            while let Some(pos) = content_low[start..].find(&needle) {
                let abs = start + pos;
                let line = content_low[..abs].matches('\n').count() + 1;
                v.push(line);
                start = abs + needle.len().max(1);
                if v.len() >= 500 {
                    break;
                }
            }
            v
        };
        if !matches.is_empty() && self.find_match_idx >= matches.len() {
            self.find_match_idx = 0;
        }

        let right_off = if self.terminal.open {
            self.terminal_width + 18.0
        } else {
            20.0
        };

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
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                            let f_rect = Rect::from_min_size(
                                ui.cursor().left_top(),
                                Vec2::new(180.0, 24.0),
                            );
                            let fid = Id::new("find_bar_input");
                            ui.painter()
                                .rect_filled(f_rect, Rounding::same(3.0), theme::BG_INPUT);
                            ui.painter().rect_stroke(
                                f_rect,
                                Rounding::same(3.0),
                                Stroke::new(1.0_f32, theme::ACCENT_BLUE),
                            );
                            ui.allocate_new_ui(
                                egui::UiBuilder::new().max_rect(f_rect.shrink2(Vec2::new(6.0, 2.0))),
                                |ui| {
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                        let r = ui.add_sized(
                                            [ui.available_width(), 16.0],
                                            egui::TextEdit::singleline(&mut self.find_query)
                                                .id(fid)
                                                .hint_text("Find")
                                                .frame(false),
                                        );
                                        if r.changed() {
                                            self.find_match_idx = 0;
                                            if !matches.is_empty() {
                                                self.pending_jump_line = Some(matches[0]);
                                            }
                                        }
                                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                            if !matches.is_empty() {
                                                self.find_match_idx =
                                                    (self.find_match_idx + 1) % matches.len();
                                                self.pending_jump_line =
                                                    Some(matches[self.find_match_idx]);
                                            }
                                            r.request_focus();
                                        }
                                    });
                                },
                            );
                            ui.allocate_exact_size(Vec2::new(180.0, 24.0), Sense::hover());

                            let count_txt = if needle.is_empty() {
                                String::new()
                            } else if matches.is_empty() {
                                "No results".to_string()
                            } else {
                                format!("{}/{}", self.find_match_idx + 1, matches.len())
                            };
                            ui.label(
                                RichText::new(count_txt)
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );

                            if Self::small_icon_btn(ui, "Previous Match", |u, c, col| {
                                let p = u.painter();
                                let s = Stroke::new(1.3_f32, col);
                                p.line_segment([c + Vec2::new(-3.5, 1.8), c + Vec2::new(0.0, -2.0)], s);
                                p.line_segment([c + Vec2::new(0.0, -2.0), c + Vec2::new(3.5, 1.8)], s);
                            }) && !matches.is_empty()
                            {
                                self.find_match_idx = if self.find_match_idx == 0 {
                                    matches.len() - 1
                                } else {
                                    self.find_match_idx - 1
                                };
                                self.pending_jump_line = Some(matches[self.find_match_idx]);
                            }
                            if Self::small_icon_btn(ui, "Next Match", |u, c, col| {
                                icons::draw_chevron(u, c, true, col);
                            }) && !matches.is_empty()
                            {
                                self.find_match_idx = (self.find_match_idx + 1) % matches.len();
                                self.pending_jump_line = Some(matches[self.find_match_idx]);
                            }
                            if Self::small_icon_btn(ui, "Close (Esc)", |u, c, col| {
                                icons::draw_close_x(u, c, 3.8, col);
                            }) {
                                self.find_open = false;
                            }
                        });
                    });
            });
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
                        self.python_mgr
                            .create_env(ctx, self.root_folder.as_deref());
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
            super::settings::ThemeMode::System => {
                ctx.system_theme() == Some(egui::Theme::Light)
            }
        };
        let theme_key = (
            is_light,
            self.settings.color_theme_idx,
            self.settings.accent_idx,
        );
        let prev_theme_key = ctx.data(|d| d.get_temp::<(bool, usize, usize)>(Id::new("applied_theme_key")));
        if prev_theme_key != Some(theme_key) {
            theme::apply_theme_variant(
                ctx,
                is_light,
                self.settings.color_theme_idx,
                self.settings.accent_color(),
            );
            ctx.data_mut(|d| d.insert_temp(Id::new("applied_theme_key"), theme_key));
            if prev_theme_key.is_some() {
                self.settings.save();
            }
        }
        self.terminal.shell = self.settings.term_shell.clone();
        self.poll_background(ctx);
        self.handle_global_shortcuts(ctx);
        self.handle_window_resize_edges(ctx);

        self.draw_title_bar(ctx);
        self.draw_status_bar(ctx);
        self.draw_activity_bar(ctx);
        self.draw_sidebar(ctx);
        self.draw_terminal_panel(ctx);
        self.draw_editor_area(ctx);
        self.draw_command_palette(ctx);
        self.draw_find_bar(ctx);
        self.draw_python_create_modal(ctx);
        self.settings.draw_model_modal(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.terminal.kill_running();
        self.settings.local_ai.shutdown_owned();
        if self.auto_save {
            self.save_all_tabs();
        }
        self.settings.save();
        self.save_session();
        save_window_state();
    }
}

impl EditorApp {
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
    let mut parts = content.split_whitespace().filter_map(|s| s.parse::<f32>().ok());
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

static LAST_WIN_GEOM: std::sync::Mutex<Option<(f32, f32, f32, f32)>> =
    std::sync::Mutex::new(None);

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
        .with_title("Editor")
        .with_decorations(false)
        .with_icon(theme::build_app_icon())
        .with_inner_size([1150.0, 680.0])
        .with_min_inner_size([640.0, 420.0]);

    if let Some((x, y, w, h)) = load_window_state() {
        viewport = viewport.with_inner_size([w, h]).with_position([x, y]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Editor",
        options,
        Box::new(|cc| {
            theme::apply_theme(&cc.egui_ctx);
            let mut app = EditorApp::default();
            app.load_session();
            Ok(Box::new(app))
        }),
    )
    .expect("Failed to run Editor");
}
