use crate::app::ui::theme;
use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Id, Key, Margin, Order, Pos2, Rounding, Sense, Stroke, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.palette_open = false;
            return;
        }

        let cmds: [(&str, &str); 16] = [
            ("File: Quick Open File (Ctrl+P)", "quick_open"),
            ("Go: Go to Symbol in File (Ctrl+Shift+O)", "goto_symbol"),
            ("Markdown: Toggle Preview", "md_toggle_preview"),
            ("File: Open Folder", "open_folder"),
            ("File: Open File", "open_file"),
            ("File: Save Active File", "save"),
            ("File: Toggle Auto Save", "toggle_autosave"),
            ("Edit: Find and Replace (Ctrl+H)", "find_replace"),
            ("View: Toggle Split Editor (Ctrl+\\)", "toggle_split"),
            ("View: Unfold All Blocks", "unfold_all"),
            ("View: Toggle Primary Sidebar", "toggle_sidebar"),
            ("View: Toggle Terminal Panel", "toggle_terminal"),
            ("Python: Create Environment", "create_env"),
            ("Python: Refresh Environments", "refresh_env"),
            ("Python: Run Active File", "run_py"),
            ("Preferences: Open Settings", "settings"),
        ];

        let q = self.palette_query.trim().to_lowercase();
        let mut chosen: Option<&str> = None;

        egui::Area::new(Id::new("command_palette"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 44.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(theme::BG_POPUP)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .rounding(Rounding::same(6.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 24.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(160),
                    })
                    .inner_margin(Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_width(480.0);
                        let resp = ui.add_sized(
                            [480.0, 26.0],
                            egui::TextEdit::singleline(&mut self.palette_query)
                                .hint_text("Type a command..."),
                        );
                        resp.request_focus();
                        ui.add_space(6.0);
                        for (label, id) in cmds {
                            if !q.is_empty() && !label.to_lowercase().contains(&q) {
                                continue;
                            }
                            let (r, br) =
                                ui.allocate_exact_size(Vec2::new(480.0, 26.0), Sense::click());
                            if br.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    Rounding::same(4.0),
                                    theme::BG_SELECTED,
                                );
                            }
                            ui.painter().text(
                                Pos2::new(r.left() + 10.0, r.center().y),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(12.5),
                                theme::TEXT_PRIMARY,
                            );
                            if br.clicked() {
                                chosen = Some(id);
                            }
                        }
                    });
            });

        if let Some(id) = chosen {
            self.palette_open = false;
            match id {
                "quick_open" => {
                    self.quick_open_mode = QuickOpenMode::Files;
                    self.quick_open_query.clear();
                    self.quick_open_idx = 0;
                }
                "goto_symbol" => {
                    self.quick_open_mode = QuickOpenMode::Symbols;
                    self.quick_open_query.clear();
                    self.quick_open_idx = 0;
                }
                "find_replace" => {
                    self.find_open = true;
                    self.find_show_replace = true;
                }
                "toggle_split" => {
                    if self.split_tab_idx.is_some() {
                        self.split_tab_idx = None;
                    } else if let Some(a) = self.active_tab_idx {
                        self.split_tab_idx = Some(if self.open_tabs.len() > 1 {
                            (a + 1) % self.open_tabs.len()
                        } else {
                            a
                        });
                    }
                }
                "md_toggle_preview" => {
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get_mut(i)) {
                        tab.md_mode = match tab.md_mode {
                            crate::app::preview::markdown::MdViewMode::Edit => crate::app::preview::markdown::MdViewMode::Split,
                            crate::app::preview::markdown::MdViewMode::Split => {
                                crate::app::preview::markdown::MdViewMode::Preview
                            }
                            crate::app::preview::markdown::MdViewMode::Preview => {
                                crate::app::preview::markdown::MdViewMode::Edit
                            }
                        };
                    }
                }
                "unfold_all" => {
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get_mut(i)) {
                        tab.folded_lines.clear();
                    }
                }
                "open_folder" => self.open_folder_dialog(ctx),
                "open_file" => self.open_file_dialog(),
                "save" => {
                    let _ = self.save_active_tab();
                }
                "toggle_autosave" => {
                    self.settings.auto_save = !self.settings.auto_save;
                    self.auto_save = self.settings.auto_save;
                    self.settings.save();
                }
                "toggle_sidebar" => self.sidebar_open = !self.sidebar_open,
                "toggle_terminal" => self.terminal.open = !self.terminal.open,
                "create_env" => {
                    self.sidebar_open = true;
                    self.active_tab = ActivityTab::Python;
                    self.python_mgr.show_create_modal = true;
                }
                "refresh_env" => self.python_mgr.refresh(ctx, self.root_folder.as_deref()),
                "run_py" => self.run_active_python_file(ctx),
                "settings" => {
                    self.settings_open = true;
                    self.diff_view = None;
                    self.close_sidepanels();
                }
                _ => {}
            }
        }
    }

}
