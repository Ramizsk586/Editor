mod explorer;
mod git;
mod python;
mod search;

use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Color32, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn toolbar_icon_btn(
        ui: &mut egui::Ui,
        tooltip: &str,
        active: bool,
        draw: impl FnOnce(&egui::Ui, Pos2, Color32),
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        if active {
            ui.painter().rect_filled(
                rect,
                Rounding::same(4.0),
                blend_srgb(theme::palette().bg_editor, theme::ACCENT_BLUE, 0.25),
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, Rounding::same(4.0), theme::BG_HOVER);
        }
        let col = if active {
            theme::ACCENT_BLUE
        } else if resp.hovered() {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_MUTED
        };
        draw(ui, rect.center(), col);
        resp.on_hover_text(tooltip)
    }

    pub(in crate::app::window) fn draw_md_edit_icon(ui: &egui::Ui, c: Pos2, col: Color32) {
        let p = ui.painter();
        let st = Stroke::new(1.2_f32, col);
        // Clean diagonal pencil
        let tip = c + Vec2::new(-4.5, 4.5);
        let top = c + Vec2::new(3.2, -3.2);
        p.line_segment([tip + Vec2::new(1.0, -1.0), top + Vec2::new(-0.8, 0.8)], st);
        p.line_segment([tip, tip + Vec2::new(2.2, -0.5)], st);
        p.line_segment([tip, tip + Vec2::new(0.5, -2.2)], st);
        p.line_segment([top + Vec2::new(-1.2, -1.2), top + Vec2::new(1.2, 1.2)], st);
        p.line_segment(
            [tip + Vec2::new(2.2, -0.5), top + Vec2::new(1.2, 1.2)],
            Stroke::new(0.95_f32, col),
        );
        p.line_segment(
            [tip + Vec2::new(0.5, -2.2), top + Vec2::new(-1.2, -1.2)],
            Stroke::new(0.95_f32, col),
        );
    }

    pub(in crate::app::window) fn draw_md_split_icon(ui: &egui::Ui, c: Pos2, col: Color32) {
        let p = ui.painter();
        let st = Stroke::new(1.15_f32, col);
        let r = Rect::from_center_size(c, Vec2::new(12.5, 10.0));
        p.rect_stroke(r, Rounding::same(1.5), st);
        p.line_segment([Pos2::new(c.x, r.top()), Pos2::new(c.x, r.bottom())], st);
        // Small horizontal text lines in right preview half
        let ls = Stroke::new(1.0_f32, col);
        for dy in [-2.2_f32, 0.0, 2.2] {
            p.line_segment(
                [
                    Pos2::new(c.x + 1.8, c.y + dy),
                    Pos2::new(r.right() - 1.6, c.y + dy),
                ],
                ls,
            );
        }
    }

    pub(in crate::app::window) fn draw_md_preview_icon(ui: &egui::Ui, c: Pos2, col: Color32) {
        let p = ui.painter();
        let st = Stroke::new(1.15_f32, col);
        // Smooth eye outline using top & bottom arcs
        let n = 10usize;
        let mut top_pts = Vec::with_capacity(n + 1);
        let mut bot_pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let x = -5.6 + t * 11.2;
            let arch = (t * std::f32::consts::PI).sin() * 3.8;
            top_pts.push(c + Vec2::new(x, -arch));
            bot_pts.push(c + Vec2::new(x, arch));
        }
        p.add(egui::Shape::line(top_pts, st));
        p.add(egui::Shape::line(bot_pts, st));
        p.circle_filled(c, 1.9, col);
    }

    pub(in crate::app::window) fn small_icon_btn(
        ui: &mut egui::Ui,
        tooltip: &str,
        draw: impl FnOnce(&egui::Ui, Pos2, Color32),
    ) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, Rounding::same(4.0), theme::BG_HOVER);
        }
        let col = if resp.hovered() {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT_MUTED
        };
        draw(ui, rect.center(), col);
        resp.on_hover_text(tooltip).clicked()
    }

    pub(in crate::app::window) fn draw_sidebar(&mut self, ctx: &egui::Context) {
        if !self.sidebar_open {
            return;
        }

        let win_w = ctx.screen_rect().width();
        let max_side = (win_w - 260.0).max(180.0);
        let draw_w = self.sidebar_width.clamp(228.0, max_side);

        egui::SidePanel::left("sidebar")
            .exact_width(draw_w)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: 2.0,
                        right: 3.0,
                        top: 2.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let bubble_rect = ui.available_rect_before_wrap();
                ui.painter().rect_filled(
                    bubble_rect,
                    Rounding::same(8.0),
                    theme::palette().bg_sidebar,
                );
                ui.painter().rect_stroke(
                    bubble_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = bubble_rect.shrink(1.0);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                    ui.set_clip_rect(inner_rect);

                    // Header
                    let title = match self.active_tab {
                        ActivityTab::Explorer => "Explorer",
                        ActivityTab::Search => "Search",
                        ActivityTab::SourceControl => "Source Control",
                        ActivityTab::Python => "Python",
                    };
                    Frame::none()
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(title)
                                        .size(12.5)
                                        .color(theme::TEXT_PRIMARY)
                                        .strong(),
                                );
                                if self.active_tab == ActivityTab::Explorer
                                    && self.root_folder.is_some()
                                {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "Delete Selected",
                                            icons::draw_toolbar_delete,
                                        ) {
                                            if let Some(sel) = self.selected_path.clone() {
                                                if self.root_folder.as_ref() != Some(&sel) {
                                                    self.delete_path(&sel);
                                                }
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Collapse Folders",
                                            icons::draw_toolbar_collapse,
                                        ) {
                                            if let Some(root) = self.root_folder.clone() {
                                                self.expanded_dirs.clear();
                                                self.expanded_dirs.insert(root);
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh Explorer",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.refresh_explorer();
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "New Folder",
                                            icons::draw_toolbar_new_folder,
                                        ) {
                                            if let Some(dir) = self.target_dir_for_create() {
                                                self.start_pending(
                                                    PendingAction::NewFolder(dir),
                                                    String::new(),
                                                );
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "New File",
                                            icons::draw_toolbar_new_file,
                                        ) {
                                            if let Some(dir) = self.target_dir_for_create() {
                                                self.start_pending(
                                                    PendingAction::NewFile(dir),
                                                    String::new(),
                                                );
                                            }
                                        }
                                    });
                                } else if self.active_tab == ActivityTab::Search {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "Collapse All",
                                            icons::draw_toolbar_collapse,
                                        ) {
                                            for m in &self.search_results {
                                                self.search_collapsed_files.insert(m.path.clone());
                                            }
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Clear Search Results",
                                            icons::draw_clear_results_icon,
                                        ) {
                                            self.search_query.clear();
                                            self.search_results.clear();
                                            self.search_collapsed_files.clear();
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.start_search(ctx);
                                        }
                                    });
                                } else if self.active_tab == ActivityTab::SourceControl {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "More Actions",
                                            icons::draw_dots_icon,
                                        ) {
                                            self.refresh_git(ctx);
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh Git Status",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.refresh_git(ctx);
                                        }
                                    });
                                } else if self.active_tab == ActivityTab::Python {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                        if Self::small_icon_btn(
                                            ui,
                                            "Refresh Environments",
                                            icons::draw_toolbar_refresh,
                                        ) {
                                            self.python_mgr
                                                .refresh(ctx, self.root_folder.as_deref());
                                        }
                                        if Self::small_icon_btn(
                                            ui,
                                            "More Actions",
                                            icons::draw_dots_icon,
                                        ) {
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                }
                            });
                        });

                    match self.active_tab {
                        ActivityTab::Explorer => self.draw_explorer_body(ctx, ui),
                        ActivityTab::Search => self.draw_search_body(ctx, ui),
                        ActivityTab::SourceControl => self.draw_git_body(ctx, ui),
                        ActivityTab::Python => self.draw_python_body(ctx, ui),
                    }
                });

                // Invisible drag handle centered in the 6px gap between Sidebar and Editor
                // (panel_outer is AFTER SidePanel's right: 3.0 margin; Editor adds left: 3.0).
                let gap_cx = bubble_rect.right() + 3.0;
                let grip = Rect::from_min_max(
                    Pos2::new(gap_cx - 4.0, bubble_rect.top() + 8.0),
                    Pos2::new(gap_cx + 4.0, bubble_rect.bottom() - 8.0),
                );
                let grip_resp = ui.interact(grip, Id::new("sidebar_resize_grip"), Sense::drag());
                let editor_right = if self.terminal.open && self.right_panel_rect.left() > gap_cx {
                    self.right_panel_rect.left()
                } else {
                    ctx.screen_rect().right()
                };
                let show_dots = grip_resp.hovered()
                    || grip_resp.dragged()
                    || ctx.input(|i| {
                        i.pointer.hover_pos().is_some_and(|hp| {
                            hp.x >= bubble_rect.left()
                                && hp.x <= editor_right
                                && hp.y >= bubble_rect.top()
                                && hp.y <= bubble_rect.bottom()
                        })
                    });
                if show_dots {
                    let dot_col = if grip_resp.hovered() || grip_resp.dragged() {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_DIM
                    };
                    let cy = bubble_rect.center().y;
                    let gp = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        Id::new("sidebar_grip_dots"),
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
                    self.sidebar_width = (self.sidebar_width + dx).clamp(228.0, max_side);
                }
            });
    }

}
