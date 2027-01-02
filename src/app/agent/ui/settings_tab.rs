use crate::app::ai::AiConfig;
use crate::app::ui::icons;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align, Color32, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};

use crate::app::agent::types::*;
impl AgentPanelState {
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
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 44.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.5);
                        ui.add_space(6.0);
                        ui.label(RichText::new(title).size(11.8).color(text_bright));
                        ui.label(RichText::new(desc).size(10.2).color(text_dim));
                        ui.add_space(6.0);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                        right(ui);
                    });
                },
            );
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
                                        .inner_margin(Margin::symmetric(3.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                                for m in [AgentMode::Chat, AgentMode::Plan, AgentMode::Agent] {
                                                    let act = cur_mode == m;
                                                    let (br, bresp) = ui.allocate_exact_size(
                                                        Vec2::new(48.0, 20.0),
                                                        Sense::click(),
                                                    );
                                                    if act {
                                                        ui.painter().rect_filled(br, Rounding::same(4.5), accent);
                                                    } else if bresp.hovered() {
                                                        ui.painter().rect_filled(br, Rounding::same(4.5), hover_bg);
                                                    }
                                                    ui.painter().text(
                                                        br.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        m.label(),
                                                        FontId::proportional(10.8),
                                                        if act { accent_fg } else if bresp.hovered() { text_bright } else { text_muted },
                                                    );
                                                    if bresp.hovered() {
                                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                    }
                                                    if bresp.clicked() {
                                                        cur_mode = m;
                                                    }
                                                }
                                            });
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
                                        let (mr, mresp) = ui.allocate_exact_size(Vec2::new(60.0, 24.0), Sense::click());
                                        ui.painter().rect_filled(
                                            mr,
                                            Rounding::same(5.5),
                                            if mresp.hovered() { hover_bg } else { subtle_btn_bg },
                                        );
                                        ui.painter().rect_stroke(
                                            mr,
                                            Rounding::same(5.5),
                                            Stroke::new(0.8_f32, if mresp.hovered() { pal.border_strong } else { card_border }),
                                        );
                                        ui.painter().text(
                                            mr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "Manage",
                                            FontId::proportional(10.8),
                                            if mresp.hovered() { text_bright } else { text_primary },
                                        );
                                        if mresp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if mresp.on_hover_text("Open AI Providers settings").clicked() {
                                            open_ai_providers = true;
                                        }
                                        let cur_name = ai_config
                                            .active_model()
                                            .map(|m| m.model.rsplit('/').next().unwrap_or(&m.model).to_string())
                                            .unwrap_or_else(|| "Select model".to_string());
                                        ui.spacing_mut().interact_size.y = 24.0;
                                        egui::ComboBox::from_id_salt("agent_tab_model_cb")
                                            .selected_text(RichText::new(cur_name).size(11.0))
                                            .width(196.0)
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

}
