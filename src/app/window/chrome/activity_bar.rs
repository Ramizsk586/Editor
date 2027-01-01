use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_activity_bar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("activity_bar")
            .exact_width(48.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::none().fill(theme::palette().bg_title_bar))
            .show(ctx, |ui| {
                ui.add_space(2.0);
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);

                    let tabs = [
                        (ActivityTab::Explorer, "Explorer"),
                        (ActivityTab::Search, "Search (Ctrl+Shift+F)"),
                        (ActivityTab::SourceControl, "Source Control"),
                        (ActivityTab::Python, "Python Environments"),
                    ];

                    for (tab, tooltip) in tabs {
                        let is_active = self.sidebar_open && self.active_tab == tab;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(48.0, 44.0), Sense::click());
                        if is_active {
                            ui.painter().rect_filled(
                                Rect::from_center_size(rect.center(), Vec2::new(36.0, 36.0)),
                                Rounding::same(6.0),
                                Color32::from_rgb(44, 44, 39),
                            );
                            ui.painter().line_segment(
                                [
                                    Pos2::new(rect.left() + 1.0, rect.top() + 8.0),
                                    Pos2::new(rect.left() + 1.0, rect.bottom() - 8.0),
                                ],
                                Stroke::new(2.0_f32, theme::TEXT_BRIGHT),
                            );
                        }
                        let icon_color = if is_active || resp.hovered() {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };

                        match tab {
                            ActivityTab::Explorer => {
                                icons::draw_explorer_icon(ui, rect.center(), icon_color)
                            }
                            ActivityTab::Search => {
                                icons::draw_search_icon(ui, rect.center(), icon_color)
                            }
                            ActivityTab::SourceControl => {
                                icons::draw_git_icon(ui, rect.center(), icon_color);
                                if !self.git.entries.is_empty() {
                                    let badge_c = rect.center() + Vec2::new(7.5, 6.5);
                                    ui.painter().circle_filled(badge_c, 6.0, theme::ACCENT_BLUE);
                                    ui.painter().text(
                                        badge_c,
                                        Align2::CENTER_CENTER,
                                        format!("{}", self.git.entries.len().min(99)),
                                        FontId::proportional(8.5),
                                        Color32::WHITE,
                                    );
                                }
                            }
                            ActivityTab::Python => {
                                icons::draw_python_icon(ui, rect.center(), icon_color)
                            }
                        }

                        if resp.on_hover_text(tooltip).clicked() {
                            if !self.settings_open {
                                if self.active_tab == tab {
                                    self.sidebar_open = !self.sidebar_open;
                                } else {
                                    self.active_tab = tab;
                                    self.sidebar_open = true;
                                    if tab == ActivityTab::SourceControl {
                                        self.refresh_git(ctx);
                                    }
                                }
                            }
                        }
                    }

                    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                        ui.add_space(6.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(48.0, 44.0), Sense::click());
                        let color = if resp.hovered() || self.settings_open {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        icons::draw_settings_icon(ui, rect.center(), color);
                        if resp.on_hover_text("Settings").clicked() {
                            self.settings_open = !self.settings_open;
                            if self.settings_open {
                                self.diff_view = None;
                                self.close_sidepanels();
                            }
                        }
                    });
                });
            });
    }

}
