use crate::app::editor::python::EnvKind;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::path::{Path, PathBuf};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_terminal_panel(&mut self, ctx: &egui::Context) {
        if !self.terminal.open {
            return;
        }
        let win_w = ctx.screen_rect().width();
        let max_term = (win_w - 260.0).max(200.0);
        let draw_w = self.terminal_width.clamp(200.0, max_term);

        egui::SidePanel::right("terminal_panel")
            .exact_width(draw_w)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: 3.0,
                        right: 6.0,
                        top: 2.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let full_rect = ui.available_rect_before_wrap();
                ui.painter()
                    .rect_filled(full_rect, Rounding::same(8.0), theme::palette().bg_terminal);
                ui.painter().rect_stroke(
                    full_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = full_rect.shrink(1.0);
                self.right_panel_rect = full_rect;
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);

                // Header matching either Modern (blended tab bar, no blue line) or Classic (underline)
                let term_modern = self.settings.term_tab_style != "classic";
                let term_bar_h = if term_modern { 34.0 } else { 28.0 };
                let bar_rect = Rect::from_min_size(
                    ui.cursor().left_top(),
                    Vec2::new(ui.available_width(), term_bar_h),
                );
                if term_modern {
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
                }
                let margin_x = if term_modern { 0.0 } else { 12.0 };
                let margin_y = if term_modern { 0.0 } else { 6.0 };
                let right_tabs_snap = self.right_tabs.clone();
                if !right_tabs_snap.contains(&self.right_active_tab) {
                    if let Some(&first) = right_tabs_snap.first() {
                        self.right_active_tab = first;
                    }
                }
                let right_active = self.right_active_tab;
                let (e_cnt, w_cnt) = self.diagnostics.counts_for(None);
                let mut clicked_tab: Option<DockTab> = None;
                let mut started_drag: Option<DockTab> = None;
                Frame::none()
                    .inner_margin(Margin::symmetric(margin_x, margin_y))
                    .show(ui, |ui| {
                        ui.set_height(term_bar_h - margin_y * 2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = if term_modern {
                                Vec2::ZERO
                            } else {
                                Vec2::new(12.0, 0.0)
                            };

                            for (ti, &dtab) in right_tabs_snap.iter().enumerate() {
                                let label = self.dock_tab_label(dtab);
                                let active = dtab == right_active;
                                let text_col = if dtab == DockTab::Problems && !active {
                                    if e_cnt > 0 {
                                        theme::ACCENT_RED
                                    } else if w_cnt > 0 {
                                        theme::ACCENT_YELLOW
                                    } else {
                                        theme::TEXT_MUTED
                                    }
                                } else if active {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_MUTED
                                };
                                let resp = if term_modern {
                                    let w = (label.len() as f32 * 7.2 + 26.0).max(66.0);
                                    let (tr, r) = ui.allocate_exact_size(
                                        Vec2::new(w, term_bar_h),
                                        Sense::click_and_drag(),
                                    );
                                    let bg = if active {
                                        theme::palette().bg_terminal
                                    } else if r.hovered() {
                                        theme::BG_HOVER
                                    } else {
                                        theme::BG_TAB_INACTIVE
                                    };
                                    let tab_round = if ti == 0 {
                                        Rounding { nw: 7.0, ne: 0.0, sw: 0.0, se: 0.0 }
                                    } else {
                                        Rounding::ZERO
                                    };
                                    ui.painter().rect_filled(tr, tab_round, bg);
                                    if active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(tr.left(), tr.bottom() - 1.0),
                                                Pos2::new(tr.right(), tr.bottom() + 1.0),
                                            ),
                                            Rounding::ZERO,
                                            theme::palette().bg_terminal,
                                        );
                                    }
                                    draw_single_border_line(
                                        ui.painter(),
                                        tr.right_top(),
                                        tr.right_bottom(),
                                        theme::BORDER,
                                    );
                                    ui.painter().text(
                                        tr.center(),
                                        Align2::CENTER_CENTER,
                                        &label,
                                        FontId::proportional(12.0),
                                        text_col,
                                    );
                                    r
                                } else {
                                    let (tr, r) = ui.allocate_exact_size(
                                        Vec2::new((label.len() as f32 * 7.2 + 8.0).max(48.0), 18.0),
                                        Sense::click_and_drag(),
                                    );
                                    ui.painter().text(
                                        tr.center(),
                                        Align2::CENTER_CENTER,
                                        &label,
                                        FontId::proportional(12.5),
                                        text_col,
                                    );
                                    if active {
                                        ui.painter().line_segment(
                                            [
                                                tr.left_bottom() + Vec2::new(0.0, 4.0),
                                                tr.right_bottom() + Vec2::new(0.0, 4.0),
                                            ],
                                            Stroke::new(1.5_f32, theme::ACCENT_BLUE),
                                        );
                                    }
                                    r
                                };
                                let resp = resp.on_hover_text("Click to switch · Drag to move between panels");
                                if resp.drag_started() {
                                    started_drag = Some(dtab);
                                }
                                if resp.clicked() {
                                    clicked_tab = Some(dtab);
                                }
                            }
                            if let Some(t) = started_drag {
                                self.dragging_dock_tab = Some(t);
                            }
                            if let Some(t) = clicked_tab {
                                self.right_active_tab = t;
                                self.terminal.show_problems = t == DockTab::Problems;
                                self.coder_pty.active = (self.terminal.open && self.right_active_tab == DockTab::Terminal)
                                    || (self.problems_panel_open && self.bottom_active_tab == DockTab::Terminal);
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if self.terminal.running && !self.terminal.show_problems {
                                    let draw_dbg_icon_btn = |ui: &mut egui::Ui, tip: &str, col: Color32, draw: fn(&egui::Painter, Pos2, Color32)| -> bool {
                                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                        if resp.hovered() {
                                            ui.painter().rect_filled(r, Rounding::same(4.0), theme::BG_HOVER);
                                        }
                                        draw(ui.painter(), r.center(), col);
                                        resp.on_hover_text(tip).clicked()
                                    };
                                    if draw_dbg_icon_btn(ui, "Stop (Ctrl+C)", theme::ACCENT_RED, |p, c, col| {
                                        p.rect_filled(Rect::from_center_size(c, Vec2::splat(8.5)), Rounding::same(1.5), col);
                                    }) {
                                        self.terminal.kill_running();
                                    }
                                    if self.terminal.debugging {
                                        if draw_dbg_icon_btn(ui, "Local Variables", theme::ACCENT_BLUE, |p, c, col| {
                                            p.text(c, Align2::CENTER_CENTER, "{}", FontId::monospace(11.5), col);
                                        }) {
                                            let cmd = "p {k: v for k, v in locals().items() if not k.startswith('__')}";
                                            self.terminal.output.push_str(&format!("[pdb] {cmd}\n"));
                                            self.terminal.send_stdin_line(cmd);
                                        }
                                        if draw_dbg_icon_btn(ui, "Step Into (s)", theme::TEXT_PRIMARY, |p, c, col| {
                                            let s = Stroke::new(1.5_f32, col);
                                            p.line_segment([Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x, c.y + 3.0)], s);
                                            p.line_segment([Pos2::new(c.x - 3.5, c.y - 0.5), Pos2::new(c.x, c.y + 3.0)], s);
                                            p.line_segment([Pos2::new(c.x + 3.5, c.y - 0.5), Pos2::new(c.x, c.y + 3.0)], s);
                                            p.circle_filled(Pos2::new(c.x, c.y + 5.5), 1.4, col);
                                        }) {
                                            self.terminal.output.push_str("[pdb] s\n");
                                            self.terminal.send_stdin_line("s");
                                        }
                                        if draw_dbg_icon_btn(ui, "Step Over (n)", theme::TEXT_PRIMARY, |p, c, col| {
                                            let s = Stroke::new(1.5_f32, col);
                                            p.line_segment([Pos2::new(c.x - 4.5, c.y + 1.0), Pos2::new(c.x - 1.5, c.y - 3.5)], s);
                                            p.line_segment([Pos2::new(c.x - 1.5, c.y - 3.5), Pos2::new(c.x + 2.5, c.y - 3.5)], s);
                                            p.line_segment([Pos2::new(c.x + 2.5, c.y - 3.5), Pos2::new(c.x + 4.5, c.y + 1.0)], s);
                                            p.line_segment([Pos2::new(c.x + 1.5, c.y + 0.5), Pos2::new(c.x + 4.5, c.y + 1.0)], s);
                                            p.circle_filled(Pos2::new(c.x, c.y + 4.5), 1.4, col);
                                        }) {
                                            self.terminal.output.push_str("[pdb] n\n");
                                            self.terminal.send_stdin_line("n");
                                        }
                                        if draw_dbg_icon_btn(ui, "Continue (c)", theme::ACCENT_GREEN, |p, c, col| {
                                            let pts = vec![
                                                Pos2::new(c.x - 3.5, c.y - 5.0),
                                                Pos2::new(c.x + 5.0, c.y),
                                                Pos2::new(c.x - 3.5, c.y + 5.0),
                                            ];
                                            p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
                                        }) {
                                            self.terminal.output.push_str("[pdb] c\n");
                                            self.terminal.send_stdin_line("c");
                                        }
                                    }
                                    ui.add_space(6.0);
                                    let (sp_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    let angle = (ui.input(|i| i.time) as f32 * 5.2)
                                        % std::f32::consts::TAU;
                                    icons::draw_spinner(
                                        ui,
                                        sp_rect.center(),
                                        5.8,
                                        angle,
                                        theme::ACCENT_BLUE,
                                    );
                                    ctx.request_repaint();
                                    return;
                                }

                                if self.terminal.activating && !self.terminal.show_problems {
                                    let btn = egui::Button::new(
                                        RichText::new("Activating...")
                                            .size(11.0)
                                            .color(theme::TEXT_MUTED),
                                    )
                                    .fill(theme::BG_HOVER)
                                    .rounding(Rounding::same(3.0));
                                    ui.add_enabled(false, btn);
                                    ui.add_space(6.0);
                                    let (sp_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    let angle = (ui.input(|i| i.time) as f32 * 5.2)
                                        % std::f32::consts::TAU;
                                    icons::draw_spinner(
                                        ui,
                                        sp_rect.center(),
                                        5.8,
                                        angle,
                                        theme::ACCENT_BLUE,
                                    );
                                    ctx.request_repaint();
                                    return;
                                }

                                let env_to_activate = self
                                    .python_mgr
                                    .venv_envs
                                    .first()
                                    .map(|e| PathBuf::from(&e.path))
                                    .or_else(|| {
                                        self.python_mgr
                                            .active_env
                                            .as_ref()
                                            .filter(|e| e.kind == EnvKind::Venv)
                                            .map(|e| PathBuf::from(&e.path))
                                    });
                                let env_active = self.terminal.activated_env.is_some();
                                if env_active || env_to_activate.is_some() {
                                    let (ar, aresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                    if aresp.hovered() {
                                        ui.painter().rect_filled(ar, Rounding::same(4.0), theme::BG_HOVER);
                                    }
                                    let acol = if env_active {
                                        theme::ACCENT_GREEN
                                    } else if aresp.hovered() {
                                        theme::TEXT_BRIGHT
                                    } else {
                                        theme::TEXT_MUTED
                                    };
                                    icons::draw_python_icon(ui, ar.center(), acol);
                                    let tip = if env_active {
                                        "Deactivate venv in terminal"
                                    } else {
                                        "Activate project venv in terminal"
                                    };
                                    if aresp.on_hover_text(tip).clicked() {
                                        if env_active {
                                            self.terminal.deactivate_env();
                                        } else if let Some(env_path) = env_to_activate {
                                            self.terminal.activate_env(ctx, &env_path);
                                            if let Some(found) = self
                                                .python_mgr
                                                .venv_envs
                                                .iter()
                                                .find(|e| Path::new(&e.path) == env_path.as_path())
                                                .cloned()
                                            {
                                                self.python_mgr.active_env = Some(found);
                                            }
                                        }
                                    }
                                }
                            });
                        });
                    });

                if !term_modern {
                    let sep_y = ui.cursor().top();
                    draw_single_border_line(
                        ui.painter(),
                        Pos2::new(inner_rect.left(), sep_y),
                        Pos2::new(inner_rect.right(), sep_y),
                        theme::BORDER,
                    );
                }

                // Dispatch active right-dock tab body
                // Ctrl+MouseWheel zoom inside Terminal, Console, and Problems tabs
                if self.right_active_tab != DockTab::Agent && ui.rect_contains_pointer(inner_rect) {
                    let (ctrl, scroll_y) = ctx.input(|i| {
                        (i.modifiers.ctrl || i.modifiers.command, i.raw_scroll_delta.y)
                    });
                    if ctrl && scroll_y.abs() > 0.5 {
                        let step = if scroll_y > 0.0 { 1.0 } else { -1.0 };
                        self.settings.term_font_size =
                            (self.settings.term_font_size + step).clamp(9.0, 22.0);
                        ctx.data_mut(|d| d.insert_temp(Id::new("wheel_zoom_consumed"), true));
                    }
                }
                match self.right_active_tab {
                    DockTab::Terminal => {
                        let cwd = self.terminal.cwd.clone();
                        let shell = self.settings.term_shell.clone();
                        let t_fs = self.settings.term_font_size;
                        self.coder_pty.draw(ctx, ui, &cwd, &shell, t_fs);
                    }
                    DockTab::Problems => {
                        self.draw_problems_body(ui);
                    }
                    DockTab::Agent => {
                        self.draw_agent_body(ctx, ui);
                    }
                    DockTab::Console => {
                        // Output + prompt (Console)
                        self.draw_console_body(ctx, ui);
                    }
                }
                });

                // Invisible drag handle centered in the 6px gap between Editor and Right Panel
                // (full_rect is AFTER SidePanel's left: 3.0 margin; Editor adds right: 3.0).
                let gap_cx = full_rect.left() - 3.0;
                let grip = Rect::from_min_max(
                    Pos2::new(gap_cx - 4.0, full_rect.top() + 8.0),
                    Pos2::new(gap_cx + 4.0, full_rect.bottom() - 8.0),
                );
                let grip_resp = ui.interact(grip, Id::new("terminal_resize_grip"), Sense::drag());
                let editor_left = if self.sidebar_open {
                    self.sidebar_width + 48.0
                } else {
                    48.0
                };
                let show_dots = grip_resp.hovered()
                    || grip_resp.dragged()
                    || ctx.input(|i| {
                        i.pointer.hover_pos().is_some_and(|hp| {
                            hp.x >= editor_left
                                && hp.x <= full_rect.right()
                                && hp.y >= full_rect.top()
                                && hp.y <= full_rect.bottom()
                        })
                    });
                if show_dots {
                    let dot_col = if grip_resp.hovered() || grip_resp.dragged() {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_DIM
                    };
                    let cy = full_rect.center().y;
                    let gp = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        Id::new("terminal_grip_dots"),
                    ));
                    for dy in [-4.5_f32, 0.0, 4.5] {
                        gp.circle_filled(Pos2::new(gap_cx, cy + dy), 1.1, dot_col);
                    }
                }
                if grip_resp.hovered() || grip_resp.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if grip_resp.dragged() {
                    let dx = grip_resp.drag_delta().x;
                    self.terminal_width = (self.terminal_width - dx).clamp(200.0, max_term);
                }
            });
    }

}
