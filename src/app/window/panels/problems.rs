use crate::app::editor::diagnostics::Severity;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::path::PathBuf;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_problems_body(&mut self, ui: &mut egui::Ui) {
        let q = self.problems_filter.trim().to_lowercase();
        let mut jump_target: Option<(PathBuf, usize)> = None;
        let mut solve_target: Option<crate::app::editor::diagnostics::Diagnostic> = None;
        let diags = self.diagnostics.items.clone();
        Frame::none()
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("bottom_problems_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let filtered: Vec<_> = diags
                            .iter()
                            .filter(|d| {
                                if q.is_empty() {
                                    return true;
                                }
                                let fname = d
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_lowercase())
                                    .unwrap_or_default();
                                d.message.to_lowercase().contains(&q) || fname.contains(&q)
                            })
                            .collect();
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new(if diags.is_empty() {
                                    "No problems have been detected in the workspace."
                                } else {
                                    "No problems match the current filter."
                                })
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                            );
                        } else {
                            for d in filtered {
                                let fname = d
                                    .path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 24.0),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        Rounding::same(4.0),
                                        theme::BG_HOVER,
                                    );
                                }
                                let ic = Pos2::new(r.left() + 10.0, r.center().y);
                                match d.severity {
                                    Severity::Error => {
                                        icons::draw_error_icon(ui, ic, theme::ACCENT_RED)
                                    }
                                    Severity::Warning => {
                                        icons::draw_warning_icon(ui, ic, theme::ACCENT_YELLOW)
                                    }
                                }
                                ui.painter().text(
                                    Pos2::new(r.left() + 24.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    &d.message,
                                    FontId::proportional(12.0),
                                    theme::TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    Pos2::new(r.right() - 8.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    format!("{fname}  [{}:{}]", d.line, d.col),
                                    FontId::monospace(10.8),
                                    theme::TEXT_DIM,
                                );
                                if resp.clicked() {
                                    jump_target = Some((d.path.clone(), d.line));
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Solve with AI").clicked() {
                                        solve_target = Some(d.clone());
                                        ui.close_menu();
                                    }
                                });
                            }
                        }
                    });
            });
        if let Some((p, ln)) = jump_target {
            self.load_file(&p);
            self.pending_jump_line = Some(ln);
        }
        if let Some(d) = solve_target {
            let kind = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            self.agent.draft = format!(
                "Fix this {kind} in `{}` at line {}: {}",
                d.path.display(),
                d.line,
                d.message
            );
            self.focus_dock_tab(DockTab::Agent);
        }
    }

    pub(in crate::app::window) fn draw_problems_panel(&mut self, ctx: &egui::Context) {
        if !self.problems_panel_open {
            return;
        }
        let max_h = (ctx.screen_rect().height() * 0.55).max(160.0);
        let draw_h = self.problems_panel_height.clamp(100.0, max_h);
        let left_gap = if self.sidebar_open { 3.0 } else { 2.0 };
        let right_gap = if self.terminal.open { 3.0 } else { 4.0 };
        let (total_errs, total_warns) = self.diagnostics.counts_for(None);
        let bottom_tabs_snap = self.bottom_tabs.clone();
        if !bottom_tabs_snap.contains(&self.bottom_active_tab) {
            if let Some(&first) = bottom_tabs_snap.first() {
                self.bottom_active_tab = first;
            }
        }
        let bottom_active = self.bottom_active_tab;

        egui::TopBottomPanel::bottom("problems_bottom_panel")
            .exact_height(draw_h)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: left_gap,
                        right: right_gap,
                        top: 3.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                self.bottom_panel_rect = full_rect;
                // Draggable top edge to resize lower panel height
                let drag_rect = Rect::from_min_size(
                    full_rect.left_top() - Vec2::new(0.0, 2.0),
                    Vec2::new(full_rect.width(), 5.0),
                );
                let drag_resp =
                    ui.interact(drag_rect, Id::new("problems_panel_resize"), Sense::drag());
                if drag_resp.hovered() || drag_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                if drag_resp.dragged() {
                    self.problems_panel_height =
                        (self.problems_panel_height - drag_resp.drag_delta().y).clamp(100.0, max_h);
                }

                ui.painter().rect_filled(
                    full_rect,
                    Rounding::same(8.0),
                    theme::palette().bg_terminal,
                );
                ui.painter().rect_stroke(
                    full_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = full_rect.shrink(1.0);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);
                    let bar_h = 32.0;
                    let bar_rect = Rect::from_min_size(
                        inner_rect.left_top(),
                        Vec2::new(inner_rect.width(), bar_h),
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

                    // Dynamic draggable tabs (Modern blended style)
                    let mut x = bar_rect.left();
                    let mut clicked_tab: Option<DockTab> = None;
                    let mut started_drag: Option<DockTab> = None;
                    for (ti, &dtab) in bottom_tabs_snap.iter().enumerate() {
                        let tab_label = self.dock_tab_label(dtab);
                        let active = dtab == bottom_active;
                        let tab_w = (tab_label.len() as f32 * 7.2 + 28.0).max(74.0);
                        let tab_rect = Rect::from_min_size(
                            Pos2::new(x, bar_rect.top()),
                            Vec2::new(tab_w, bar_h),
                        );
                        let resp = ui.interact(
                            tab_rect,
                            Id::new(("bottom_dock_tab", ti)),
                            Sense::click_and_drag(),
                        );
                        let bg = if active {
                            theme::palette().bg_terminal
                        } else if resp.hovered() {
                            theme::BG_HOVER
                        } else {
                            theme::BG_TAB_INACTIVE
                        };
                        let r_round = if ti == 0 {
                            Rounding {
                                nw: 7.0,
                                ne: 0.0,
                                sw: 0.0,
                                se: 0.0,
                            }
                        } else {
                            Rounding::ZERO
                        };
                        ui.painter().rect_filled(tab_rect, r_round, bg);
                        if active {
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(tab_rect.left(), tab_rect.bottom() - 1.0),
                                    Pos2::new(tab_rect.right(), tab_rect.bottom() + 1.0),
                                ),
                                Rounding::ZERO,
                                theme::palette().bg_terminal,
                            );
                        }
                        draw_single_border_line(
                            ui.painter(),
                            tab_rect.right_top(),
                            tab_rect.right_bottom(),
                            theme::BORDER,
                        );
                        let tcol = if dtab == DockTab::Problems {
                            if total_errs > 0 {
                                theme::ACCENT_RED
                            } else if total_warns > 0 {
                                theme::ACCENT_YELLOW
                            } else if active {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            }
                        } else if active {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        ui.painter().text(
                            tab_rect.center(),
                            Align2::CENTER_CENTER,
                            &tab_label,
                            FontId::proportional(12.0),
                            tcol,
                        );
                        let resp =
                            resp.on_hover_text("Click to switch · Drag to move between panels");
                        if resp.drag_started() {
                            started_drag = Some(dtab);
                        }
                        if resp.clicked() {
                            clicked_tab = Some(dtab);
                        }
                        x += tab_w;
                    }
                    if let Some(t) = started_drag {
                        self.dragging_dock_tab = Some(t);
                    }
                    if let Some(t) = clicked_tab {
                        self.bottom_active_tab = t;
                        self.coder_pty.active = (self.terminal.open
                            && self.right_active_tab == DockTab::Terminal)
                            || (self.problems_panel_open
                                && self.bottom_active_tab == DockTab::Terminal);
                    }

                    // Right-aligned Filter input (when Problems active) + Close (×) button
                    let mut close_panel = false;
                    let used_tab_w = x - bar_rect.left();
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(8.0);
                            if Self::small_icon_btn(ui, "Close Lower Panel", |u, c, col| {
                                icons::draw_close_x(u, c, 3.8, col);
                            }) {
                                close_panel = true;
                            }
                            if self.bottom_active_tab == DockTab::Problems {
                                ui.add_space(6.0);
                                let filter_w =
                                    (bar_rect.width() - used_tab_w - 60.0).clamp(100.0, 220.0);
                                if filter_w >= 110.0 {
                                    let fr = Rect::from_center_size(
                                        Pos2::new(
                                            ui.cursor().right() - filter_w * 0.5,
                                            bar_rect.center().y,
                                        ),
                                        Vec2::new(filter_w, 20.0),
                                    );
                                    ui.painter().rect_filled(
                                        fr,
                                        Rounding::same(3.0),
                                        theme::BG_INPUT,
                                    );
                                    ui.painter().rect_stroke(
                                        fr,
                                        Rounding::same(3.0),
                                        Stroke::new(1.0_f32, theme::BORDER),
                                    );
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new()
                                            .max_rect(fr.shrink2(Vec2::new(6.0, 1.0))),
                                        |ui| {
                                            ui.add_sized(
                                                [ui.available_width(), 16.0],
                                                egui::TextEdit::singleline(
                                                    &mut self.problems_filter,
                                                )
                                                .hint_text("Filter problems...")
                                                .frame(false),
                                            );
                                        },
                                    );
                                    ui.allocate_exact_size(
                                        Vec2::new(filter_w, 20.0),
                                        Sense::hover(),
                                    );
                                }
                            }
                        });
                    });
                    if close_panel {
                        self.problems_panel_open = false;
                        return;
                    }

                    // Body below header bar (works for ANY tab dragged here!)
                    let body_rect = Rect::from_min_max(
                        Pos2::new(inner_rect.left(), bar_rect.bottom()),
                        inner_rect.right_bottom(),
                    );
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
                        ui.set_clip_rect(body_rect);
                        match self.bottom_active_tab {
                            DockTab::Problems => self.draw_problems_body(ui),
                            DockTab::Console => self.draw_console_body(ctx, ui),
                            DockTab::Agent => {
                                self.draw_agent_body(ctx, ui);
                            }
                            DockTab::Terminal => {
                                let cwd = self.terminal.cwd.clone();
                                let shell = self.settings.term_shell.clone();
                                let t_fs = self.settings.term_font_size;
                                self.coder_pty.draw(ctx, ui, &cwd, &shell, t_fs);
                            }
                        }
                    });
                });
            });
    }

}
