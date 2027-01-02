use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2, ViewportCommand,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_title_bar(&mut self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let panel_resp = egui::TopBottomPanel::top("title_bar")
            .exact_height(34.0)
            .show_separator_line(false)
            .frame(Frame::none().fill(theme::palette().bg_title_bar))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();

                // Drag area for window movement (underneath widgets)
                let drag_rect = Rect::from_min_max(
                    Pos2::new(full_rect.left() + 260.0, full_rect.top()),
                    Pos2::new(full_rect.right() - 210.0, full_rect.bottom()),
                );
                let drag_resp =
                    ui.interact(drag_rect, Id::new("title_drag"), Sense::click_and_drag());
                if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                }

                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    icons::draw_app_badge(ui, icon_rect.center(), 18.0);
                    ui.add_space(10.0);

                    // Top Menu Bar
                    let draw_menu_item = |ui: &mut egui::Ui,
                                          row_w: f32,
                                          label: &str,
                                          shortcut: &str,
                                          has_check_col: bool,
                                          checked: bool,
                                          accent: Color32|
                     -> bool {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                Rounding::same(3.0),
                                theme::palette().bg_hover,
                            );
                        }
                        if has_check_col && checked {
                            icons::draw_check_icon(
                                ui,
                                Pos2::new(r.left() + 11.0, r.center().y),
                                accent,
                            );
                        }
                        let text_x = if has_check_col { r.left() + 24.0 } else { r.left() + 8.0 };
                        ui.painter().text(
                            Pos2::new(text_x, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.2),
                            if resp.hovered() {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_PRIMARY
                            },
                        );
                        if !shortcut.is_empty() {
                            ui.painter().text(
                                Pos2::new(r.right() - 8.0, r.center().y),
                                Align2::RIGHT_CENTER,
                                shortcut,
                                FontId::proportional(11.0),
                                theme::TEXT_DIM,
                            );
                        }
                        resp.clicked()
                    };
                    let menu_accent = self.settings.accent_color();
                    egui::menu::bar(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                        ui.spacing_mut().button_padding = Vec2::new(7.0, 3.0);
                        ui.menu_button(
                            RichText::new("File").size(12.5).color(theme::TEXT_PRIMARY),
                            |ui| {
                                let w = 188.0;
                                ui.set_min_width(w);
                                ui.set_max_width(w);
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                if draw_menu_item(ui, w, "New File", "", true, false, menu_accent) {
                                    if let Some(dir) = self.target_dir_for_create() {
                                        self.start_pending(
                                            PendingAction::NewFile(dir),
                                            String::new(),
                                        );
                                    } else {
                                        self.open_folder_dialog(ctx);
                                    }
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Open File...", "Ctrl+Alt+O", true, false, menu_accent) {
                                    self.open_file_dialog();
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Open Folder...", "Ctrl+O", true, false, menu_accent) {
                                    self.open_folder_dialog(ctx);
                                    ui.close_menu();
                                }
                                ui.separator();
                                if draw_menu_item(ui, w, "Save", "Ctrl+S", true, false, menu_accent) {
                                    self.save_active_tab();
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Save All", "", true, false, menu_accent) {
                                    self.save_all_tabs();
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Auto Save", "", true, self.auto_save, menu_accent) {
                                    self.settings.auto_save = !self.settings.auto_save;
                                    self.auto_save = self.settings.auto_save;
                                    self.settings.save();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if draw_menu_item(ui, w, "Close Tab", "Ctrl+W", true, false, menu_accent) {
                                    if let Some(idx) = self.active_tab_idx {
                                        self.close_tab(idx);
                                    }
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Exit", "", true, false, menu_accent) {
                                    self.save_all_tabs();
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }
                            },
                        );
                        ui.menu_button(
                            RichText::new("Edit").size(12.5).color(theme::TEXT_PRIMARY),
                            |ui| {
                                let w = 174.0;
                                ui.set_min_width(w);
                                ui.set_max_width(w);
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                if draw_menu_item(ui, w, "Find in Files", "Ctrl+Shift+F", false, false, menu_accent) {
                                    self.sidebar_open = true;
                                    self.active_tab = ActivityTab::Search;
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Settings", "Ctrl+,", false, false, menu_accent) {
                                    self.settings_open = true;
                                    self.diff_view = None;
                                    ui.close_menu();
                                }
                            },
                        );
                        ui.menu_button(
                            RichText::new("Selection")
                                .size(12.5)
                                .color(theme::TEXT_PRIMARY),
                            |ui| {
                                let w = 128.0;
                                ui.set_min_width(w);
                                ui.set_max_width(w);
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                if draw_menu_item(ui, w, "Run Python File", "", false, false, menu_accent) {
                                    self.run_active_python_file(ctx);
                                    ui.close_menu();
                                }
                            },
                        );
                        ui.menu_button(
                            RichText::new("View").size(12.5).color(theme::TEXT_PRIMARY),
                            |ui| {
                                let w = 198.0;
                                ui.set_min_width(w);
                                ui.set_max_width(w);
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                if draw_menu_item(ui, w, "Command Palette", "Ctrl+Shift+P", false, false, menu_accent) {
                                    self.palette_open = true;
                                    self.palette_query.clear();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if draw_menu_item(ui, w, "Toggle Sidebar", "Ctrl+B", false, false, menu_accent) {
                                    self.sidebar_open = !self.sidebar_open;
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Toggle Terminal", "Ctrl+`", false, false, menu_accent) {
                                    self.terminal.open = !self.terminal.open;
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Python Environments", "", false, false, menu_accent) {
                                    self.sidebar_open = true;
                                    self.active_tab = ActivityTab::Python;
                                    ui.close_menu();
                                }
                                ui.separator();
                                if draw_menu_item(ui, w, "Zoom In", "Ctrl+=", false, false, menu_accent) {
                                    self.settings.font_size =
                                        (self.settings.font_size + 1.0).min(24.0);
                                    self.font_size = self.settings.font_size;
                                    self.explorer_zoom = (self.explorer_zoom + 0.1).min(1.6);
                                    ui.close_menu();
                                }
                                if draw_menu_item(ui, w, "Zoom Out", "Ctrl+-", false, false, menu_accent) {
                                    self.settings.font_size =
                                        (self.settings.font_size - 1.0).max(10.0);
                                    self.font_size = self.settings.font_size;
                                    self.explorer_zoom = (self.explorer_zoom - 0.1).max(0.75);
                                    ui.close_menu();
                                }
                            },
                        );
                    });

                    // Centered VS Code Command Bar Pill
                    let title_text = self
                        .root_folder
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Rusty Coder".to_string());
                    let pill_w = (full_rect.width() * 0.36).clamp(180.0, 440.0);
                    let pill_rect = Rect::from_center_size(
                        Pos2::new(full_rect.center().x, full_rect.center().y),
                        Vec2::new(pill_w, 22.0),
                    );
                    let pill_resp =
                        ui.interact(pill_rect, Id::new("title_cmd_pill"), Sense::click());
                    let pill_bg = if pill_resp.hovered() {
                        theme::BG_SELECTED_INACTIVE
                    } else {
                        theme::BG_INPUT
                    };
                    ui.painter()
                        .rect_filled(pill_rect, Rounding::same(5.0), pill_bg);
                    ui.painter().rect_stroke(
                        pill_rect,
                        Rounding::same(5.0),
                        Stroke::new(1.0_f32, theme::BORDER_STRONG),
                    );
                    ui.painter().text(
                        pill_rect.center(),
                        Align2::CENTER_CENTER,
                        &title_text,
                        FontId::proportional(12.0),
                        theme::TEXT_MUTED,
                    );
                    if pill_resp.clicked() {
                        self.palette_open = true;
                        self.palette_query.clear();
                    }
                    pill_resp.on_hover_text("Command Palette (Ctrl+Shift+P)");

                    // Right-side layout toggles + VS Code / Win11 caption buttons
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                        // Close
                        let (c_rect, c_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 34.0), Sense::click());
                        if c_resp.hovered() {
                            let close_round = if is_max {
                                Rounding::ZERO
                            } else {
                                Rounding {
                                    nw: 0.0,
                                    ne: 7.0,
                                    sw: 0.0,
                                    se: 0.0,
                                }
                            };
                            ui.painter().rect_filled(
                                c_rect,
                                close_round,
                                theme::ACCENT_CLOSE_HOVER,
                            );
                        }
                        icons::draw_close_x(
                            ui,
                            c_rect.center(),
                            4.8,
                            if c_resp.hovered() {
                                Color32::WHITE
                            } else {
                                theme::TEXT_PRIMARY
                            },
                        );
                        if c_resp.clicked() {
                            self.save_all_tabs();
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }

                        // Maximize / Restore
                        let (m_rect, m_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 34.0), Sense::click());
                        if m_resp.hovered() {
                            ui.painter()
                                .rect_filled(m_rect, Rounding::ZERO, theme::BG_HOVER);
                        }
                        icons::draw_maximize(ui, m_rect.center(), is_max, theme::TEXT_PRIMARY);
                        if m_resp.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                        }

                        // Minimize
                        let (n_rect, n_resp) =
                            ui.allocate_exact_size(Vec2::new(46.0, 34.0), Sense::click());
                        if n_resp.hovered() {
                            ui.painter()
                                .rect_filled(n_rect, Rounding::ZERO, theme::BG_HOVER);
                        }
                        icons::draw_minimize(ui, n_rect.center(), theme::TEXT_PRIMARY);
                        if n_resp.clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }

                        // Generous separation between window controls and layout toggles
                        ui.add_space(16.0);

                        // Toggle Terminal Panel
                        let (tp_rect, tp_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                        if tp_resp.hovered() {
                            ui.painter()
                                .rect_filled(tp_rect, Rounding::same(4.0), theme::BG_HOVER);
                        }
                        icons::draw_panel_toggle_icon(
                            ui,
                            tp_rect.center(),
                            self.terminal.open,
                            if tp_resp.hovered() || self.terminal.open {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            },
                        );
                        if tp_resp.on_hover_text("Toggle Terminal (Ctrl+`)").clicked() {
                            self.terminal.open = !self.terminal.open;
                        }

                        ui.add_space(6.0);

                        // Toggle Bottom Problems Panel (middle VS Code layout icon)
                        let (bp_rect, bp_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                        if bp_resp.hovered() {
                            ui.painter()
                                .rect_filled(bp_rect, Rounding::same(4.0), theme::BG_HOVER);
                        }
                        {
                            let p = ui.painter();
                            let col = if bp_resp.hovered() || self.problems_panel_open {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            };
                            let box_r =
                                Rect::from_center_size(bp_rect.center(), Vec2::new(14.0, 12.0));
                            p.rect_stroke(box_r, Rounding::same(2.0), Stroke::new(1.2_f32, col));
                            let split_y = box_r.bottom() - 4.2;
                            if self.problems_panel_open {
                                p.rect_filled(
                                    Rect::from_min_max(
                                        Pos2::new(box_r.left() + 0.5, split_y),
                                        box_r.right_bottom() - Vec2::new(0.5, 0.5),
                                    ),
                                    Rounding {
                                        nw: 0.0,
                                        ne: 0.0,
                                        sw: 1.5,
                                        se: 1.5,
                                    },
                                    col,
                                );
                            } else {
                                p.line_segment(
                                    [
                                        Pos2::new(box_r.left(), split_y),
                                        Pos2::new(box_r.right(), split_y),
                                    ],
                                    Stroke::new(1.2_f32, col),
                                );
                            }
                        }
                        if bp_resp.on_hover_text("Toggle Problems Panel").clicked() {
                            if !self.settings_open {
                                self.problems_panel_open = !self.problems_panel_open;
                            }
                        }

                        ui.add_space(6.0);

                        // Toggle Sidebar
                        let (sb_rect, sb_resp) =
                            ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                        if sb_resp.hovered() {
                            ui.painter()
                                .rect_filled(sb_rect, Rounding::same(4.0), theme::BG_HOVER);
                        }
                        icons::draw_sidebar_toggle_icon(
                            ui,
                            sb_rect.center(),
                            self.sidebar_open,
                            if sb_resp.hovered() || self.sidebar_open {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_MUTED
                            },
                        );
                        if sb_resp.on_hover_text("Toggle Sidebar (Ctrl+B)").clicked() {
                            if !self.settings_open {
                                self.sidebar_open = !self.sidebar_open;
                            }
                        }
                    });
                });
            });
        let _ = panel_resp;
    }

}
