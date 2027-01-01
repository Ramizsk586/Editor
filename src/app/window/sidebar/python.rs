use crate::app::editor::python::{EnvKind, PythonEnv};
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_py_section_header(
        ui: &mut egui::Ui,
        label: &str,
        expanded: &mut bool,
        icon_kind: &str,
    ) {
        let (r, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.0), Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_HOVER);
        }
        icons::draw_chevron(
            ui,
            Pos2::new(r.left() + 10.0, r.center().y),
            *expanded,
            theme::TEXT_MUTED,
        );
        let text_x = if icon_kind == "globe" {
            icons::draw_globe_icon(
                ui,
                Pos2::new(r.left() + 25.0, r.center().y),
                theme::TEXT_MUTED,
            );
            r.left() + 38.0
        } else if icon_kind == "py" {
            icons::draw_python_icon(
                ui,
                Pos2::new(r.left() + 25.0, r.center().y),
                theme::TEXT_MUTED,
            );
            r.left() + 38.0
        } else {
            r.left() + 24.0
        };
        ui.painter().text(
            Pos2::new(text_x, r.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.3),
            theme::TEXT_PRIMARY,
        );
        if resp.clicked() {
            *expanded = !*expanded;
        }
    }

    pub(in crate::app::window) fn draw_py_env_row(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        env: &PythonEnv,
        allow_delete: bool,
    ) {
        let is_active = self
            .python_mgr
            .active_env
            .as_ref()
            .map(|a| a.path == env.path)
            .unwrap_or(false);
        let (r, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        if is_active {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_SELECTED);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(r, Rounding::same(3.0), theme::BG_HOVER);
        }
        // Tree guide line matching Image 4
        ui.painter().line_segment(
            [
                Pos2::new(r.left() + 14.0, r.top()),
                Pos2::new(r.left() + 14.0, r.bottom()),
            ],
            Stroke::new(1.0_f32, theme::TREE_GUIDE),
        );
        let icon_col = if is_active {
            theme::ACCENT_BLUE
        } else {
            theme::TEXT_MUTED
        };
        icons::draw_python_icon(ui, Pos2::new(r.left() + 32.0, r.center().y), icon_col);
        let display =
            if env.kind == EnvKind::Venv && !env.version.is_empty() && env.version != "venv" {
                format!("{} ({})", env.name, env.version)
            } else {
                env.name.clone()
            };
        ui.painter().text(
            Pos2::new(r.left() + 46.0, r.center().y),
            Align2::LEFT_CENTER,
            &display,
            FontId::proportional(12.2),
            if is_active {
                theme::TEXT_BRIGHT
            } else {
                theme::TEXT_PRIMARY
            },
        );
        let is_hovered = resp.hovered();
        if resp.on_hover_text(&env.path).clicked() {
            self.python_mgr.active_env = Some(env.clone());
            self.show_toast(format!("Selected {}", env.name));
        }
        if allow_delete && (is_hovered || is_active) {
            let del_rect = Rect::from_center_size(
                Pos2::new(r.right() - 12.0, r.center().y),
                Vec2::splat(18.0),
            );
            let del_resp = ui.interact(del_rect, Id::new(("py_del", &env.path)), Sense::click());
            if del_resp.hovered() {
                ui.painter()
                    .rect_filled(del_rect, Rounding::same(3.0), theme::BG_HOVER);
            }
            icons::draw_toolbar_delete(
                ui,
                del_rect.center(),
                if del_resp.hovered() {
                    theme::ACCENT_RED
                } else {
                    theme::TEXT_MUTED
                },
            );
            if del_resp.on_hover_text("Delete Environment").clicked() {
                self.python_mgr
                    .delete_env(ctx, env, self.root_folder.as_deref());
            }
        }
    }

    pub(in crate::app::window) fn draw_python_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        // Upper section: Python Projects (exact Image 4 split layout!)
        let managers_est_h = 26.0
            + if self.python_mgr.sec_env_mgrs {
                23.0 * 6.0
                    + 18.0
                    + if self.python_mgr.sec_global {
                        44.0
                    } else {
                        0.0
                    }
                    + if self.python_mgr.sec_venv { 44.0 } else { 0.0 }
                    + if self.python_mgr.sec_conda { 30.0 } else { 0.0 }
                    + if self.python_mgr.sec_pyenv { 26.0 } else { 0.0 }
                    + if self.python_mgr.sec_pipenv {
                        26.0
                    } else {
                        0.0
                    }
                    + if self.python_mgr.sec_poetry {
                        26.0
                    } else {
                        0.0
                    }
            } else {
                0.0
            };
        let top_h = (ui.available_height() - managers_est_h).max(110.0);

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), top_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                // 'v Python Projects' header with right-aligned create folder button
                let (pr, presp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                if presp.hovered() {
                    ui.painter()
                        .rect_filled(pr, Rounding::ZERO, theme::BG_HOVER);
                }
                icons::draw_chevron(
                    ui,
                    Pos2::new(pr.left() + 10.0, pr.center().y),
                    self.python_mgr.sec_projects,
                    theme::TEXT_MUTED,
                );
                ui.painter().text(
                    Pos2::new(pr.left() + 22.0, pr.center().y),
                    Align2::LEFT_CENTER,
                    "Python Projects",
                    FontId::proportional(12.2),
                    theme::TEXT_BRIGHT,
                );
                let add_r = Rect::from_center_size(
                    Pos2::new(pr.right() - 14.0, pr.center().y),
                    Vec2::splat(20.0),
                );
                let add_resp = ui.interact(add_r, Id::new("py_proj_create"), Sense::click());
                if add_resp.hovered() {
                    ui.painter()
                        .rect_filled(add_r, Rounding::same(3.0), theme::BG_SELECTED);
                }
                icons::draw_toolbar_new_folder(
                    ui,
                    add_r.center(),
                    if add_resp.hovered() {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_MUTED
                    },
                );
                if add_resp
                    .on_hover_text("Create Python Environment")
                    .clicked()
                {
                    self.python_mgr.show_create_modal = true;
                } else if presp.clicked() {
                    self.python_mgr.sec_projects = !self.python_mgr.sec_projects;
                }

                if self.python_mgr.sec_projects {
                    Frame::none()
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            if !self.python_mgr.status_msg.is_empty() {
                                ui.label(
                                    RichText::new(&self.python_mgr.status_msg).size(11.0).color(
                                        if self.python_mgr.status_is_error {
                                            theme::ACCENT_RED
                                        } else {
                                            theme::ACCENT_GREEN
                                        },
                                    ),
                                );
                            }
                            if let Some(root) = self.root_folder.clone() {
                                let name = root
                                    .file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let (rr, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0),
                                    Sense::hover(),
                                );
                                icons::draw_chevron(
                                    ui,
                                    Pos2::new(rr.left() + 10.0, rr.center().y),
                                    true,
                                    theme::TEXT_MUTED,
                                );
                                ui.painter().text(
                                    Pos2::new(rr.left() + 22.0, rr.center().y),
                                    Align2::LEFT_CENTER,
                                    &name,
                                    FontId::proportional(12.2),
                                    theme::TEXT_PRIMARY,
                                );
                                let path_off = 29.0 + name.len() as f32 * 7.0;
                                ui.painter().text(
                                    Pos2::new(rr.left() + path_off, rr.center().y),
                                    Align2::LEFT_CENTER,
                                    root.display().to_string(),
                                    FontId::proportional(10.8),
                                    theme::TEXT_DIM,
                                );
                                let venvs = self.python_mgr.venv_envs.clone();
                                if venvs.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(22.0);
                                        if ui
                                            .link(
                                                RichText::new("No .venv found — click to create")
                                                    .size(11.5)
                                                    .color(theme::TEXT_DIM),
                                            )
                                            .clicked()
                                        {
                                            self.python_mgr.create_kind = EnvKind::Venv;
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                } else {
                                    for env in &venvs {
                                        self.draw_py_env_row(ctx, ui, env, true);
                                    }
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    ui.add_space(16.0);
                                    ui.label(
                                        RichText::new("No folder opened.")
                                            .size(11.5)
                                            .color(theme::TEXT_DIM),
                                    );
                                });
                            }
                        });
                }
            },
        );

        // Lower section: Environment Managers (exact Image 4 layout!)
        let em_top = ui.cursor().top();
        draw_single_border_line(
            ui.painter(),
            Pos2::new(ui.max_rect().left(), em_top),
            Pos2::new(ui.max_rect().right(), em_top),
            theme::BORDER,
        );
        let (em_r, em_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
        if em_resp.hovered() {
            ui.painter()
                .rect_filled(em_r, Rounding::ZERO, theme::BG_HOVER);
        }
        icons::draw_chevron(
            ui,
            Pos2::new(em_r.left() + 10.0, em_r.center().y),
            self.python_mgr.sec_env_mgrs,
            theme::TEXT_MUTED,
        );
        ui.painter().text(
            Pos2::new(em_r.left() + 22.0, em_r.center().y),
            Align2::LEFT_CENTER,
            "Environment Managers",
            FontId::proportional(12.2),
            theme::TEXT_BRIGHT,
        );
        if em_resp.clicked() {
            self.python_mgr.sec_env_mgrs = !self.python_mgr.sec_env_mgrs;
        }

        if self.python_mgr.sec_env_mgrs {
            egui::ScrollArea::vertical()
                .id_salt("py_env_mgrs_scroll")
                .show(ui, |ui| {
                    Frame::none()
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            // Global
                            let mut g_exp = self.python_mgr.sec_global;
                            Self::draw_py_section_header(ui, "Global", &mut g_exp, "globe");
                            self.python_mgr.sec_global = g_exp;
                            if g_exp {
                                let globals = self.python_mgr.global_envs.clone();
                                if globals.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &globals {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }

                            // venv
                            let mut v_exp = self.python_mgr.sec_venv;
                            Self::draw_py_section_header(ui, "venv", &mut v_exp, "py");
                            self.python_mgr.sec_venv = v_exp;
                            if v_exp {
                                let venvs = self.python_mgr.venv_envs.clone();
                                if venvs.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        if ui
                                            .link(
                                                RichText::new(
                                                    "No environment found, click to create",
                                                )
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                            )
                                            .clicked()
                                        {
                                            self.python_mgr.create_kind = EnvKind::Venv;
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                } else {
                                    for env in &venvs {
                                        self.draw_py_env_row(ctx, ui, env, true);
                                    }
                                }
                            }

                            // Conda
                            let mut c_exp = self.python_mgr.sec_conda;
                            Self::draw_py_section_header(ui, "Conda", &mut c_exp, "");
                            self.python_mgr.sec_conda = c_exp;
                            if c_exp {
                                let condas = self.python_mgr.conda_envs.clone();
                                if condas.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        if ui
                                            .link(
                                                RichText::new(
                                                    "No environment found, click to create",
                                                )
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                            )
                                            .clicked()
                                        {
                                            self.python_mgr.create_kind = EnvKind::Conda;
                                            self.python_mgr.show_create_modal = true;
                                        }
                                    });
                                } else {
                                    for env in &condas {
                                        self.draw_py_env_row(ctx, ui, env, true);
                                    }
                                }
                            }

                            // PyEnv
                            let mut pe_exp = self.python_mgr.sec_pyenv;
                            Self::draw_py_section_header(ui, "PyEnv", &mut pe_exp, "");
                            self.python_mgr.sec_pyenv = pe_exp;
                            if pe_exp {
                                let items = self.python_mgr.pyenv_envs.clone();
                                if items.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &items {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }

                            // Pipenv
                            let mut pp_exp = self.python_mgr.sec_pipenv;
                            Self::draw_py_section_header(ui, "Pipenv", &mut pp_exp, "");
                            self.python_mgr.sec_pipenv = pp_exp;
                            if pp_exp {
                                let items = self.python_mgr.pipenv_envs.clone();
                                if items.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &items {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }

                            // Poetry
                            let mut po_exp = self.python_mgr.sec_poetry;
                            Self::draw_py_section_header(ui, "Poetry", &mut po_exp, "");
                            self.python_mgr.sec_poetry = po_exp;
                            if po_exp {
                                let items = self.python_mgr.poetry_envs.clone();
                                if items.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(26.0);
                                        ui.label(
                                            RichText::new("No Python environments found.")
                                                .size(11.3)
                                                .color(theme::TEXT_DIM),
                                        );
                                    });
                                } else {
                                    for env in &items {
                                        self.draw_py_env_row(ctx, ui, env, false);
                                    }
                                }
                            }
                        });
                });
        }
    }

}
