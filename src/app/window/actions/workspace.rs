use crate::app::ai;
use crate::app::ai::local::ServerStatus;
use crate::app::editor::diff::DiffView;
use crate::app::editor::python::silent_command;
use crate::app::settings::SettingsCategory;
use eframe::egui::{
    self, Id,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self};
use std::thread;
use std::time::Instant;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = Some((msg.into(), Instant::now()));
    }

    /// Close every side panel (sidebar, right dock/terminal panel, bottom problems panel).
    pub(in crate::app::window) fn close_sidepanels(&mut self) {
        self.sidebar_open = false;
        self.terminal.open = false;
        self.problems_panel_open = false;
        self.coder_pty.active = false;
    }

    pub(in crate::app::window) fn ensure_dir_loaded(&mut self, dir: &Path) {
        if !self.dir_cache.contains_key(dir) {
            self.dir_cache
                .insert(dir.to_path_buf(), read_dir_sorted(dir));
        }
    }

    pub(in crate::app::window) fn invalidate_dir(&mut self, dir: &Path) {
        self.dir_cache
            .insert(dir.to_path_buf(), read_dir_sorted(dir));
        self.terminal.invalidate_cache();
    }

    pub(in crate::app::window) fn refresh_explorer(&mut self) {
        let dirs: Vec<PathBuf> = self.expanded_dirs.iter().cloned().collect();
        self.dir_cache.clear();
        for d in dirs {
            if d.is_dir() {
                self.dir_cache.insert(d.clone(), read_dir_sorted(&d));
            }
        }
    }

    pub(in crate::app::window) fn refresh_git(&mut self, ctx: &egui::Context) {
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
                                let x = line.chars().next().unwrap_or(' ');
                                let y = line.chars().nth(1).unwrap_or(' ');
                                let raw_path = line[3..].trim().trim_matches('"');
                                let file = raw_path
                                    .rsplit_once(" -> ")
                                    .map(|(_, new_p)| new_p.trim_matches('"'))
                                    .unwrap_or(raw_path)
                                    .to_string();
                                if x != ' ' && x != '?' {
                                    entries.push(GitStatusEntry {
                                        code: x.to_string(),
                                        file: file.clone(),
                                        staged: true,
                                    });
                                }
                                if y != ' ' {
                                    let code = if x == '?' && y == '?' {
                                        "U".to_string()
                                    } else {
                                        y.to_string()
                                    };
                                    entries.push(GitStatusEntry {
                                        code,
                                        file,
                                        staged: false,
                                    });
                                }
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

    pub(in crate::app::window) fn open_working_diff(&mut self, ctx: &egui::Context, rel_file: String, status: String, staged: bool) {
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
            } else if staged {
                silent_command("git")
                    .args(["show", &format!("HEAD:{git_rel}")])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .unwrap_or_default()
            } else {
                silent_command("git")
                    .args(["show", &format!(":{git_rel}")])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .or_else(|| {
                        silent_command("git")
                            .args(["show", &format!("HEAD:{git_rel}")])
                            .current_dir(&root)
                            .output()
                            .ok()
                            .filter(|o| o.status.success())
                            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    })
                    .unwrap_or_default()
            };
            let new_content = if status == "D" {
                String::new()
            } else if staged {
                silent_command("git")
                    .args(["show", &format!(":{git_rel}")])
                    .current_dir(&root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .unwrap_or_default()
            } else {
                open_buf
                    .or_else(|| fs::read_to_string(&full_path).ok())
                    .unwrap_or_default()
            };
            let fname = full_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| rel_file.clone());
            let title = if staged {
                format!("{fname} (Staged)")
            } else {
                format!("{fname} (Working Tree)")
            };
            let dv = DiffView::compute(
                full_path,
                title,
                status,
                &old_content,
                &new_content,
            );
            let _ = tx.send(dv);
            ctx.request_repaint();
        });
    }

    pub(in crate::app::window) fn open_commit_file_diff(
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

    pub(in crate::app::window) fn generate_commit_msg(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app::window) fn run_git_action(&mut self, ctx: &egui::Context, args: Vec<Vec<String>>, ok_msg: String) {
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

    pub(in crate::app::window) fn start_search(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app::window) fn replace_all_in_files(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app::window) fn request_git_base(&mut self, ctx: &egui::Context, path: PathBuf) {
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

    pub(in crate::app::window) fn poll_background(&mut self, ctx: &egui::Context) {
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
            if tab.media.is_some() || tab.large.is_some() {
                continue;
            }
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
                3500
            } else {
                4000
            };
            let due = ctx
                .data(|d| d.get_temp::<Instant>(sr_id))
                .map(|t| t.elapsed().as_millis() >= interval_ms)
                .unwrap_or(true);
            if due {
                ctx.data_mut(|d| d.insert_temp(sr_id, Instant::now()));
                if self.active_tab == ActivityTab::Explorer {
                    // Only auto-refresh modest directories on idle timer so giant trees stay snappy
                    let small_enough = self.expanded_dirs.len() <= 24
                        && self.dir_cache.values().map(|v| v.len()).sum::<usize>() <= 2500;
                    if small_enough {
                        self.refresh_explorer();
                    }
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
                    if tab.media.is_some() || tab.large.is_some() {
                        tab.disk_mtime = Some(mtime);
                        continue;
                    }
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

}
