use eframe::egui::{
    self, Key,
};
use std::fs;
use std::path::PathBuf;
use crate::app::window::*;
impl EditorApp {
    /// **Single apply pipeline** for ALL AI code edits (agent tools, chat Apply, inline AI).
    /// No other path writes AI code into a file.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app::window) fn propose_ai_edit(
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
            (None, Some(tc), _) => (crate::app::editor::review::FileKind::DeletedFile, tc.clone()),
            (None, None, Some(dc)) => (crate::app::editor::review::FileKind::DeletedFile, dc.clone()),
            (None, None, None) => {
                self.show_toast("File no longer exists on disk.");
                return;
            }
            (Some(_), Some(tc), _) => (crate::app::editor::review::FileKind::Existing, tc.clone()),
            (Some(_), None, Some(dc)) => (crate::app::editor::review::FileKind::Existing, dc.clone()),
            (Some(_), None, None) => (crate::app::editor::review::FileKind::NewFile, String::new()),
        };

        // Ensure a tab exists so the user reviews directly inside the editor.
        if !self.open_tabs.iter().any(|t| t.path == path) {
            let mut tab = OpenTab::new(path.clone(), crate::app::editor::review::normalize_lf(&original_raw));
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
            Some(p_str) => match crate::app::editor::review::merge_proposed_content(
                &base_for_merge,
                &p_str,
                is_full_file || file_kind == crate::app::editor::review::FileKind::NewFile,
            ) {
                crate::app::editor::review::MergeResult::Merged(merged) => merged,
                crate::app::editor::review::MergeResult::Ambiguous(msg)
                | crate::app::editor::review::MergeResult::NoMatch(msg) => {
                    self.show_toast(msg);
                    return;
                }
            },
        };

        // Create checkpoint & single-step Ctrl+Z undo snapshot before apply.
        let snap_opt = if file_kind == crate::app::editor::review::FileKind::NewFile {
            None
        } else {
            Some(base_for_merge.clone())
        };
        if !self.review_mgr.has_active_review(&path) {
            self.review_mgr
                .create_checkpoint(label, vec![(path.clone(), snap_opt)]);
            self.last_ai_undo_tab = Some(path.clone());
        }

        let speed = crate::app::editor::review::DiffAnimSpeed::from_str_key(&self.settings.diff_anim_speed);
        let mut rev = crate::app::editor::review::FileReview::new(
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

    pub(in crate::app::window) fn handle_review_ui_actions(
        &mut self,
        ctx: &egui::Context,
        actions: Vec<crate::app::editor::review::ui::ReviewUiAction>,
    ) {
        let Some(active_path) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i).map(|t| t.path.clone())) else {
            return;
        };
        for act in actions {
            match act {
                crate::app::editor::review::ui::ReviewUiAction::AcceptChunk(cid) => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.accept_chunk(cid);
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::RejectChunk(cid) => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.reject_chunk(cid);
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::AcceptAll(p) => {
                    if let Some(r) = self.review_mgr.get_mut(&p) {
                        r.accept_all();
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::RejectAll(p) => {
                    if let Some(r) = self.review_mgr.get_mut(&p) {
                        r.reject_all();
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::AcceptAllFiles => {
                    for r in &mut self.review_mgr.reviews {
                        r.accept_all();
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::RejectAllFiles => {
                    for r in &mut self.review_mgr.reviews {
                        r.reject_all();
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::SkipAnimation => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.skip_animation();
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::StopAnimation => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        r.reject_all();
                    }
                    self.show_toast("AI apply stopped — original restored.");
                }
                crate::app::editor::review::ui::ReviewUiAction::PrevChunk => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        if let Some(ln) = r.prev_pending_chunk() {
                            r.anim_scroll_target_line = Some(ln);
                        }
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::NextChunk => {
                    if let Some(r) = self.review_mgr.get_mut(&active_path) {
                        if let Some(ln) = r.next_pending_chunk() {
                            r.anim_scroll_target_line = Some(ln);
                        }
                    }
                }
                crate::app::editor::review::ui::ReviewUiAction::OpenFile(p) => {
                    self.load_file(&p);
                }
                crate::app::editor::review::ui::ReviewUiAction::RestoreCheckpoint(cp_id) => {
                    self.restore_checkpoint(cp_id);
                }
            }
        }
        self.finalize_resolved_reviews();
        ctx.request_repaint();
    }

    pub(in crate::app::window) fn finalize_resolved_reviews(&mut self) {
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
                if changed || r.file_kind == crate::app::editor::review::FileKind::NewFile {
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

    pub(in crate::app::window) fn restore_checkpoint(&mut self, cp_id: u64) {
        let Some(pos) = self.review_mgr.checkpoints.iter().position(|c| c.id == cp_id) else {
            return;
        };
        let cp = self.review_mgr.checkpoints.remove(pos);
        for (p, orig_opt) in cp.files {
            self.review_mgr.reviews.retain(|r| r.path != p);
            match orig_opt {
                Some(orig) => {
                    let _ = fs::write(&p, &orig);
                    let norm = crate::app::editor::review::normalize_lf(&orig);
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

    pub(in crate::app::window) fn handle_review_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(active_path) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i).map(|t| t.path.clone())) else {
            return;
        };
        let has_review = self.review_mgr.has_active_review(&active_path);
        if has_review {
            let mut acts = Vec::new();
            let is_anim = self.review_mgr.get(&active_path).is_some_and(|r| r.phase == crate::app::editor::review::ReviewPhase::Animating);
            let cur_cid = self.review_mgr.get(&active_path).and_then(|r| r.chunks.get(r.active_chunk_idx).map(|c| c.id));
            ctx.input(|i| {
                if is_anim && i.key_pressed(Key::Escape) {
                    acts.push(crate::app::editor::review::ui::ReviewUiAction::SkipAnimation);
                } else if !is_anim {
                    if i.modifiers.alt && i.modifiers.shift && i.key_pressed(Key::Y) {
                        acts.push(crate::app::editor::review::ui::ReviewUiAction::AcceptAll(active_path.clone()));
                    } else if i.modifiers.alt && i.modifiers.shift && i.key_pressed(Key::N) {
                        acts.push(crate::app::editor::review::ui::ReviewUiAction::RejectAll(active_path.clone()));
                    } else if i.modifiers.alt && i.key_pressed(Key::Y) {
                        if let Some(cid) = cur_cid {
                            acts.push(crate::app::editor::review::ui::ReviewUiAction::AcceptChunk(cid));
                        }
                    } else if i.modifiers.alt && i.key_pressed(Key::N) {
                        if let Some(cid) = cur_cid {
                            acts.push(crate::app::editor::review::ui::ReviewUiAction::RejectChunk(cid));
                        }
                    } else if i.modifiers.shift && i.key_pressed(Key::F7) {
                        acts.push(crate::app::editor::review::ui::ReviewUiAction::PrevChunk);
                    } else if i.key_pressed(Key::F7) {
                        acts.push(crate::app::editor::review::ui::ReviewUiAction::NextChunk);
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
                            let norm = crate::app::editor::review::normalize_lf(&orig);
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
