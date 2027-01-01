use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::settings::*;
use crate::app::settings::ui::*;
impl EditorSettings {
    pub(in crate::app::settings) fn draw_ai_providers_panel(
        &mut self,
        ui: &mut egui::Ui,
        body_w: f32,
        bg_card: Color32,
        card_border: Color32,
        accent: Color32,
    ) {
        let pal = theme::palette();
        let accent_fg = theme::contrast_fg(accent);
        let divider_col = pal.divider;
        let mut jump_security = false;

        // Summary strip with provider count + key storage status pill
        ui.horizontal(|ui| {
            let count_lbl = format!(
                "{} configured model{}",
                self.ai_config.models.len(),
                if self.ai_config.models.len() == 1 { "" } else { "s" }
            );
            ui.label(RichText::new(count_lbl).size(11.8).color(pal.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (k_lbl, k_col) = if self.sec_persist_api_keys {
                    ("Keys saved locally", theme::ACCENT_YELLOW)
                } else {
                    ("Keys session-only", theme::ACCENT_GREEN)
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(k_lbl).size(10.5).color(k_col))
                            .fill(Color32::from_rgba_unmultiplied(k_col.r(), k_col.g(), k_col.b(), 24))
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(k_col.r(), k_col.g(), k_col.b(), 90),
                            ))
                            .rounding(Rounding::same(10.0)),
                    )
                    .on_hover_text("Change API key storage in Security & Privacy")
                    .clicked()
                {
                    jump_security = true;
                }
            });
        });
        if jump_security {
            self.category = SettingsCategory::Security;
            return;
        }
        ui.add_space(10.0);

        if self.ai_config.models.is_empty() {
            Frame::none()
                .fill(bg_card)
                .stroke(Stroke::new(1.0_f32, card_border))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(20.0, 28.0))
                .show(ui, |ui| {
                    ui.set_width(body_w - 40.0);
                    ui.vertical_centered(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                        icons::draw_sparkle_icon(ui, ir.center(), accent);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("No providers configured yet")
                                .size(13.8)
                                .strong()
                                .color(pal.text_bright),
                        );
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(
                                "Connect a cloud provider (OpenAI, Anthropic, OpenRouter, OpenCode) or use Local Model Server.",
                            )
                            .size(11.6)
                            .color(pal.text_muted),
                        );
                        ui.add_space(12.0);
                        let cta = egui::Button::new(
                            RichText::new("+ Add custom provider")
                                .size(12.0)
                                .strong()
                                .color(accent_fg),
                        )
                        .fill(accent)
                        .rounding(Rounding::same(8.0));
                        if ui.add_sized([174.0, 32.0], cta).clicked() {
                            self.open_add_model_modal();
                        }
                    });
                });
            return;
        }

        let mut set_active: Option<usize> = None;
        let mut edit_idx: Option<usize> = None;
        let mut del_idx: Option<usize> = None;

        Frame::none()
            .fill(bg_card)
            .stroke(Stroke::new(1.0_f32, card_border))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(body_w - 28.0);
                let (th, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(th.left() + 6.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Active",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.left() + 54.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Provider",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.left() + 186.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Model ID",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.right() - 126.0, th.center().y),
                    Align2::LEFT_CENTER,
                    "Format",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );
                ui.painter().text(
                    Pos2::new(th.right() - 10.0, th.center().y),
                    Align2::RIGHT_CENTER,
                    "Actions",
                    FontId::proportional(10.6),
                    pal.text_dim,
                );

                for (i, m) in self.ai_config.models.iter().enumerate() {
                    draw_row_divider(ui, divider_col);
                    let is_active = self.ai_config.active_idx == Some(i);
                    let (rr, rresp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                    if is_active {
                        ui.painter().rect_filled(
                            rr.shrink2(Vec2::new(0.0, 2.0)),
                            Rounding::same(7.0),
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
                        );
                    } else if rresp.hovered() {
                        ui.painter().rect_filled(
                            rr.shrink2(Vec2::new(0.0, 2.0)),
                            Rounding::same(7.0),
                            pal.bg_hover,
                        );
                    }

                    // Active radio dot
                    let rc = Pos2::new(rr.left() + 20.0, rr.center().y);
                    ui.painter().circle_stroke(
                        rc,
                        6.2,
                        Stroke::new(1.5_f32, if is_active { accent } else { pal.text_dim }),
                    );
                    if is_active {
                        ui.painter().circle_filled(rc, 3.0, accent);
                    }

                    // Provider clipped cleanly so long names never overlap Model ID
                    let p_clip = Rect::from_min_max(
                        Pos2::new(rr.left() + 52.0, rr.top()),
                        Pos2::new(rr.left() + 178.0, rr.bottom()),
                    )
                    .intersect(ui.clip_rect());
                    ui.painter().with_clip_rect(p_clip).text(
                        Pos2::new(rr.left() + 54.0, rr.center().y - 6.5),
                        Align2::LEFT_CENTER,
                        &m.provider,
                        FontId::proportional(12.2),
                        pal.text_bright,
                    );
                    let is_local_ep = m.endpoint.contains("127.0.0.1") || m.endpoint.contains("localhost");
                    let (key_lbl, key_col) = if !m.api_key.trim().is_empty() {
                        ("Key set", theme::ACCENT_GREEN)
                    } else if is_local_ep {
                        ("Local", pal.text_muted)
                    } else {
                        ("No key", theme::ACCENT_YELLOW)
                    };
                    ui.painter().with_clip_rect(p_clip).text(
                        Pos2::new(rr.left() + 54.0, rr.center().y + 8.5),
                        Align2::LEFT_CENTER,
                        key_lbl,
                        FontId::proportional(10.1),
                        key_col,
                    );

                    // Model ID clipped
                    let m_clip = Rect::from_min_max(
                        Pos2::new(rr.left() + 184.0, rr.top()),
                        Pos2::new((rr.right() - 134.0).max(rr.left() + 200.0), rr.bottom()),
                    )
                    .intersect(ui.clip_rect());
                    ui.painter().with_clip_rect(m_clip).text(
                        Pos2::new(rr.left() + 186.0, rr.center().y - 5.5),
                        Align2::LEFT_CENTER,
                        &m.model,
                        FontId::monospace(11.4),
                        if is_active { accent } else { pal.text_primary },
                    );
                    ui.painter().with_clip_rect(m_clip).text(
                        Pos2::new(rr.left() + 186.0, rr.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        &m.endpoint,
                        FontId::proportional(9.8),
                        pal.text_dim,
                    );

                    // Format pill badge
                    let fmt_lbl = match m.api_format.as_str() {
                        "anthropic" => "Anthropic",
                        "ollama" | "ollama-generate" => "Ollama",
                        "openai-responses" => "Responses",
                        "opencode" => "OpenCode",
                        _ => "OpenAI",
                    };
                    let pr = Rect::from_min_size(
                        Pos2::new(rr.right() - 128.0, rr.center().y - 9.5),
                        Vec2::new(62.0, 19.0),
                    );
                    ui.painter()
                        .rect_filled(pr, Rounding::same(6.0), pal.bg_input);
                    ui.painter().rect_stroke(
                        pr,
                        Rounding::same(6.0),
                        Stroke::new(1.0_f32, pal.border),
                    );
                    ui.painter().text(
                        pr.center(),
                        Align2::CENTER_CENTER,
                        fmt_lbl,
                        FontId::proportional(9.8),
                        pal.text_muted,
                    );

                    // Edit + Delete buttons
                    let dr = Rect::from_center_size(
                        Pos2::new(rr.right() - 16.0, rr.center().y),
                        Vec2::splat(24.0),
                    );
                    let dresp = ui.interact(dr, Id::new(("ai_prov_del", i)), Sense::click());
                    if dresp.hovered() {
                        ui.painter()
                            .rect_filled(dr, Rounding::same(5.0), pal.bg_hover);
                    }
                    icons::draw_toolbar_delete(
                        ui,
                        dr.center(),
                        if dresp.hovered() {
                            theme::ACCENT_RED
                        } else {
                            pal.text_muted
                        },
                    );

                    let er = Rect::from_center_size(
                        Pos2::new(rr.right() - 44.0, rr.center().y),
                        Vec2::splat(24.0),
                    );
                    let eresp = ui.interact(er, Id::new(("ai_prov_edit", i)), Sense::click());
                    if eresp.hovered() {
                        ui.painter()
                            .rect_filled(er, Rounding::same(5.0), pal.bg_hover);
                    }
                    icons::draw_edit_pencil_icon(
                        ui,
                        er.center(),
                        if eresp.hovered() {
                            pal.text_bright
                        } else {
                            pal.text_muted
                        },
                    );

                    if dresp.on_hover_text("Delete model").clicked() {
                        del_idx = Some(i);
                    } else if eresp.on_hover_text("Edit model").clicked() {
                        edit_idx = Some(i);
                    } else if rresp.clicked() {
                        set_active = Some(i);
                    }
                }
            });

        if let Some(i) = set_active {
            self.ai_config.active_idx = Some(i);
            self.save_ai_config();
        }
        if let Some(i) = edit_idx {
            self.open_edit_model_modal(i);
        }
        if let Some(i) = del_idx {
            self.ai_config.models.remove(i);
            self.ai_config.active_idx = if self.ai_config.models.is_empty() {
                None
            } else {
                Some(
                    self.ai_config
                        .active_idx
                        .unwrap_or(0)
                        .min(self.ai_config.models.len() - 1),
                )
            };
            self.save_ai_config();
        }
    }

}
