use eframe::egui::{
    self,
};
use std::fs;
use std::path::{Path, PathBuf};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn format_active_tab(&mut self) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let Some(tab) = self.open_tabs.get_mut(idx) else {
            return;
        };
        if tab.media.is_some() || tab.large.is_some() {
            return;
        }
        let is_py = tab
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("py"));
        if !is_py {
            if let Some(new_txt) = crate::app::editor::formatter::beautify_file(&tab.path, &tab.content) {
                tab.content = new_txt;
                tab.dirty = true;
                tab.last_edit = Some(Instant::now());
                tab.diag_pending = true;
                tab.cached_galley = None;
                tab.cached_mm_galley = None;
                tab.ensure_line_index();
                tab.recompute_git_diffs();
            }
            return;
        }
        let mut formatted: Option<String> = None;
        for (bin, args) in [
            ("ruff", vec!["format", "--stdin-filename", "file.py", "-"]),
            ("black", vec!["-q", "-"]),
        ] {
            if let Ok(mut child) = crate::app::editor::python::silent_command(bin)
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

    pub(in crate::app::window) fn save_active_tab(&mut self) -> bool {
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
                if tab.media.is_some() || tab.large.is_some() {
                    return false;
                }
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

    pub(in crate::app::window) fn save_all_tabs(&mut self) {
        for tab in &mut self.open_tabs {
            if tab.media.is_some() || tab.large.is_some() {
                continue;
            }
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

    pub(in crate::app::window) fn open_folder_dialog(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app::window) fn open_file_dialog(&mut self) {
        if let Some(file) = rfd::FileDialog::new().pick_file() {
            self.load_file(&file);
        }
    }

    pub(in crate::app::window) fn load_file(&mut self, path: &Path) {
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
        if crate::app::preview::media::is_media_file(path) {
            if path.is_file() {
                self.open_tabs.push(OpenTab::new_media(path.to_path_buf()));
                self.active_tab_idx = Some(self.open_tabs.len() - 1);
                self.agent_settings_active = false;
                self.ai_inline_open = false;
                self.ai_inline_rx = None;
                self.ai_inline_loading = false;
            } else {
                self.show_toast("Cannot open missing media file");
            }
            return;
        }
        // Instant virtualized open for huge files (>= 4 MB, up to multi-GB+)
        if let Ok(meta) = fs::metadata(path) {
            if meta.is_file() && meta.len() >= crate::app::editor::large_file::LARGE_FILE_THRESHOLD {
                self.open_tabs.push(OpenTab::new_large(path.to_path_buf()));
                self.active_tab_idx = Some(self.open_tabs.len() - 1);
                self.agent_settings_active = false;
                self.ai_inline_open = false;
                self.ai_inline_rx = None;
                self.ai_inline_loading = false;
                return;
            }
        }
        if let Ok(content) = fs::read_to_string(path) {
            let norm = if content.contains('\r') {
                content.replace("\r\n", "\n")
            } else {
                content
            };
            let mut tab = OpenTab::new(path.to_path_buf(), norm);
            tab.ensure_line_index();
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

    pub(in crate::app::window) fn close_tab(&mut self, idx: usize) {
        if idx >= self.open_tabs.len() {
            return;
        }
        if self.auto_save && self.open_tabs[idx].dirty && self.open_tabs[idx].media.is_none() && self.open_tabs[idx].large.is_none() && !self.review_mgr.has_active_review(&self.open_tabs[idx].path) {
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

    pub(in crate::app::window) fn resolve_python_exe(&self, _file_path: Option<&Path>) -> String {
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

    pub(in crate::app::window) fn dock_tab_label(&self, tab: DockTab) -> String {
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

    pub(in crate::app::window) fn move_dock_tab(&mut self, tab: DockTab, to: DockSide) {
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

    pub(in crate::app::window) fn focus_dock_tab(&mut self, tab: DockTab) {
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

    pub(in crate::app::window) fn run_active_python_file(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app::window) fn run_active_bat_file(&mut self, ctx: &egui::Context) {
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

    pub(in crate::app::window) fn target_dir_for_create(&self) -> Option<PathBuf> {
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

    pub(in crate::app::window) fn delete_path(&mut self, path: &Path) {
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

    pub(in crate::app::window) fn paste_into(&mut self, target_dir: &Path) {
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

}
