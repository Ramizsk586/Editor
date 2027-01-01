use crate::app::editor::python::EnvKind;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align2, Color32, RichText, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_python_create_modal(&mut self, ctx: &egui::Context) {
        if !self.python_mgr.show_create_modal {
            return;
        }
        let mut close = false;
        egui::Window::new("Create Python Environment")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(300.0);
                ui.horizontal(|ui| {
                    ui.label("Manager:");
                    ui.selectable_value(&mut self.python_mgr.create_kind, EnvKind::Venv, "venv");
                    ui.selectable_value(&mut self.python_mgr.create_kind, EnvKind::Conda, "Conda");
                    ui.selectable_value(&mut self.python_mgr.create_kind, EnvKind::Uv, "uv");
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Name:    ");
                    ui.text_edit_singleline(&mut self.python_mgr.create_name);
                });
                if self.python_mgr.create_kind != EnvKind::Venv {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Python:  ");
                        ui.text_edit_singleline(&mut self.python_mgr.create_version);
                    });
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Create").color(Color32::WHITE))
                                .fill(theme::ACCENT_BLUE),
                        )
                        .clicked()
                    {
                        self.python_mgr.create_env(ctx, self.root_folder.as_deref());
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if close {
            self.python_mgr.show_create_modal = false;
        }
    }
}
