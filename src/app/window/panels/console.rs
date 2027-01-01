use crate::app::terminal::{self};
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_console_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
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

}
