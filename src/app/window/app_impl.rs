use crate::app::ui::theme;
use eframe::egui::{
    self, Id,
};
use std::time::Instant;
use crate::app::window::*;
impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.corners_applied {
            self.corners_applied = apply_win11_rounded_corners();
        }
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ctx.data_mut(|d| d.insert_temp(Id::new("wheel_zoom_consumed"), false));
        record_window_state(ctx);
        let is_light = match self.settings.theme_mode {
            crate::app::settings::ThemeMode::Light => true,
            crate::app::settings::ThemeMode::Dark => false,
            crate::app::settings::ThemeMode::System => ctx.system_theme() == Some(egui::Theme::Light),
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
        crate::app::preview::markdown::set_block_unsafe_urls(self.settings.sec_block_unsafe_urls);
        crate::app::preview::web::set_security_options(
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
        // Fallback Ctrl+MouseWheel zoom for Agent, Settings, Search, Git, Python, and other panels
        let consumed = ctx.data(|d| d.get_temp::<bool>(Id::new("wheel_zoom_consumed")).unwrap_or(false));
        if !consumed {
            let (ctrl, scroll_y) = ctx.input(|i| {
                (i.modifiers.ctrl || i.modifiers.command, i.raw_scroll_delta.y)
            });
            if ctrl && scroll_y.abs() > 0.5 {
                let step = if scroll_y > 0.0 { 0.05 } else { -0.05 };
                self.ui_zoom = (self.ui_zoom + step).clamp(0.75, 1.5);
                ctx.set_zoom_factor(self.ui_zoom);
                self.show_toast(format!("UI Zoom: {}%", (self.ui_zoom * 100.0).round() as i32));
            }
        }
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


