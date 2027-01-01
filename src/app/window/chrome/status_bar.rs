use crate::app::editor::python::EnvKind;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Frame, Layout, RichText, Sense, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(24.0)
            .show_separator_line(false)
            .frame(Frame::none().fill(theme::palette().bg_status_bar))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                    // Live Errors & Warnings counts (click to open Problems tab!)
                    let (errs, warns) = self.diagnostics.counts_for(None);
                    let err_col = if errs > 0 {
                        theme::ACCENT_RED
                    } else {
                        theme::TEXT_MUTED
                    };
                    let warn_col = if warns > 0 {
                        theme::ACCENT_YELLOW
                    } else {
                        theme::TEXT_MUTED
                    };
                    let prob_btn_resp = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                            let (er, er_resp) =
                                ui.allocate_exact_size(Vec2::splat(13.0), Sense::click());
                            icons::draw_error_icon(ui, er.center(), err_col);
                            let e_lbl = ui.add(
                                egui::Button::new(
                                    RichText::new(errs.to_string()).size(11.0).color(err_col),
                                )
                                .frame(false),
                            );
                            ui.add_space(4.0);
                            let (wr, wr_resp) =
                                ui.allocate_exact_size(Vec2::splat(13.0), Sense::click());
                            icons::draw_warning_icon(ui, wr.center(), warn_col);
                            let w_lbl = ui.add(
                                egui::Button::new(
                                    RichText::new(warns.to_string()).size(11.0).color(warn_col),
                                )
                                .frame(false),
                            );
                            er_resp.clicked()
                                || e_lbl.clicked()
                                || wr_resp.clicked()
                                || w_lbl.clicked()
                        })
                        .inner;
                    if prob_btn_resp {
                        let is_open_on_probs = (self.problems_panel_open
                            && self.bottom_active_tab == DockTab::Problems)
                            || (self.terminal.open && self.right_active_tab == DockTab::Problems);
                        if is_open_on_probs {
                            if self.bottom_tabs.contains(&DockTab::Problems) {
                                self.problems_panel_open = false;
                            } else {
                                self.terminal.open = false;
                            }
                        } else {
                            self.focus_dock_tab(DockTab::Problems);
                        }
                    }

                    if let Some(branch) = &self.git.branch {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("⎇ {branch}"))
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.sidebar_open = true;
                            self.active_tab = ActivityTab::SourceControl;
                        }
                    }

                    let term_col = if self.terminal.open {
                        theme::ACCENT_BLUE
                    } else {
                        theme::TEXT_MUTED
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Terminal").size(11.0).color(term_col))
                                .frame(false),
                        )
                        .on_hover_text("Toggle Terminal (Ctrl+`)")
                        .clicked()
                    {
                        self.terminal.open = !self.terminal.open;
                    }

                    if self.python_mgr.busy {
                        ui.label(
                            RichText::new("Refreshing Python environments...")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                    } else if let Some((msg, _)) = &self.toast_msg {
                        ui.label(RichText::new(msg).size(11.0).color(theme::ACCENT_BLUE));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(10.0);
                        ui.spacing_mut().item_spacing = Vec2::new(12.0, 0.0);

                        let py_lbl = if let Some(env) = &self.python_mgr.active_env {
                            if env.kind == EnvKind::Venv {
                                format!("{} ({})", env.version, env.name)
                            } else {
                                env.name.clone()
                            }
                        } else {
                            "Select Python".to_string()
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(py_lbl).size(11.0).color(theme::TEXT_PRIMARY),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Open Python Environments")
                            .clicked()
                        {
                            self.sidebar_open = true;
                            self.active_tab = ActivityTab::Python;
                        }

                        let as_col = if self.auto_save {
                            theme::ACCENT_GREEN
                        } else {
                            theme::TEXT_DIM
                        };
                        let as_txt = if self.auto_save {
                            "Auto Save: On"
                        } else {
                            "Auto Save: Off"
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(as_txt).size(11.0).color(as_col))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            self.settings.auto_save = !self.settings.auto_save;
                            self.auto_save = self.settings.auto_save;
                        }

                        ui.label(RichText::new("UTF-8").size(11.0).color(theme::TEXT_MUTED));
                        ui.label(
                            RichText::new(format!("Spaces: {}", self.settings.tab_size))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );

                        if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                            ui.label(
                                RichText::new(format!(
                                    "Ln {}, Col {}",
                                    tab.cursor_line, tab.cursor_col
                                ))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                            );
                        }
                    });
                });
            });
    }

}
