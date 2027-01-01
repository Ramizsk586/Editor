use crate::app::agent::sessions::now_unix;
use crate::app::ui::icons;
use crate::app::ui::theme;
use crate::app::window::fuzzy_score;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::app::agent::types::*;
use crate::app::agent::core::*;
use crate::app::agent::tools::*;
use crate::app::agent::ui::*;
impl AgentPanelState {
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

