use eframe::egui::{
    self,
};
use std::fs;
use std::time::Instant;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_agent_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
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
            let mut ac = crate::app::agent::AgentContext {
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
                crate::app::agent::AgentAction::OpenFile(p) => {
                    self.load_file(&p);
                }
                crate::app::agent::AgentAction::OpenFileAtLine(p, line) => {
                    self.load_file(&p);
                    self.pending_jump_line = Some(line.max(1));
                }
                crate::app::agent::AgentAction::ReloadFile(p) => {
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
                crate::app::agent::AgentAction::ProposeEdit {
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
                crate::app::agent::AgentAction::JumpToReview(path) => {
                    self.load_file(&path);
                    if let Some(r) = self.review_mgr.get_mut(&path) {
                        if let Some(first) = r.chunks.iter().position(|c| !c.is_resolved()) {
                            r.active_chunk_idx = first;
                            r.anim_scroll_target_line = Some(r.chunks[first].anchor_line);
                        }
                    }
                }
                crate::app::agent::AgentAction::Notify(msg) => {
                    self.show_toast(msg);
                }
                crate::app::agent::AgentAction::OpenAgentSettings => {
                    self.agent_settings_open = true;
                    self.agent_settings_active = true;
                    self.settings_open = false;
                    self.diff_view = None;
                }
            }
        }
    }

}
