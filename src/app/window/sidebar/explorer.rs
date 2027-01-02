use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::fs;
use std::path::{Path, PathBuf};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn expand_with_ancestors(&mut self, dir: &Path) {
        let mut cur = Some(dir);
        while let Some(d) = cur {
            self.expanded_dirs.insert(d.to_path_buf());
            if self.root_folder.as_deref() == Some(d) {
                break;
            }
            cur = d.parent();
        }
    }

    pub(in crate::app::window) fn start_pending(&mut self, action: PendingAction, initial: String) {
        self.sidebar_open = true;
        self.active_tab = ActivityTab::Explorer;
        match &action {
            PendingAction::NewFile(dir) | PendingAction::NewFolder(dir) => {
                let dir_clone = dir.clone();
                self.expand_with_ancestors(&dir_clone);
            }
            PendingAction::Rename(_) => {}
        }
        self.pending_action = Some(action);
        self.input_name = initial;
        self.pending_focus = true;
    }

    pub(in crate::app::window) fn draw_inline_explorer_input(
        &mut self,
        ui: &mut egui::Ui,
        depth: usize,
        action: &PendingAction,
    ) {
        let is_folder = match action {
            PendingAction::NewFolder(_) => true,
            PendingAction::NewFile(_) => false,
            PendingAction::Rename(p) => p.is_dir(),
        };
        let row_h = 24.0;
        let (row_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
        for d in 1..depth {
            let gx = row_rect.left() + d as f32 * 12.0 + 4.0;
            ui.painter().line_segment(
                [
                    Pos2::new(gx, row_rect.top()),
                    Pos2::new(gx, row_rect.bottom()),
                ],
                Stroke::new(1.0_f32, theme::TREE_GUIDE),
            );
        }
        let base_x = row_rect.left() + depth as f32 * 12.0 + 4.0;
        let cy = row_rect.center().y;
        let input_x = if is_folder {
            icons::draw_chevron(ui, Pos2::new(base_x, cy), false, theme::TEXT_MUTED);
            base_x + 12.0
        } else {
            let trimmed = self.input_name.trim();
            if trimmed.is_empty() || !trimmed.contains('.') {
                // Subtle generic text lines icon matching VS Code inline New File input
                let p = ui.painter();
                let s = Stroke::new(1.1_f32, theme::TEXT_MUTED);
                let ic = Pos2::new(base_x + 2.0, cy);
                p.line_segment([ic + Vec2::new(-4.0, -4.0), ic + Vec2::new(4.0, -4.0)], s);
                p.line_segment([ic + Vec2::new(-4.0, -1.3), ic + Vec2::new(2.0, -1.3)], s);
                p.line_segment([ic + Vec2::new(-4.0, 1.4), ic + Vec2::new(4.0, 1.4)], s);
                p.line_segment([ic + Vec2::new(-4.0, 4.1), ic + Vec2::new(1.5, 4.1)], s);
            } else {
                icons::draw_file_type_icon(ui, Pos2::new(base_x + 2.0, cy), Path::new(trimmed));
            }
            base_x + 14.0
        };

        let box_rect = Rect::from_min_max(
            Pos2::new(input_x, row_rect.top() + 1.0),
            Pos2::new(
                (row_rect.right() - 6.0).max(input_x + 40.0),
                row_rect.bottom() - 1.0,
            ),
        );
        ui.painter()
            .rect_filled(box_rect, Rounding::same(3.0), Color32::from_rgb(56, 56, 48));
        ui.painter().rect_stroke(
            box_rect,
            Rounding::same(3.0),
            Stroke::new(1.0_f32, Color32::from_rgb(138, 138, 122)),
        );

        let inner = box_rect.shrink2(Vec2::new(6.0, 1.0));
        let edit_id = Id::new("explorer_inline_input");
        let mut sub = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::Center)),
        );
        sub.set_clip_rect(inner);
        let resp = sub.add_sized(
            [inner.width(), 18.0],
            egui::TextEdit::singleline(&mut self.input_name)
                .id(edit_id)
                .desired_width(inner.width())
                .clip_text(true)
                .frame(false),
        );
        let was_just_focused = self.pending_focus;
        if self.pending_focus {
            resp.request_focus();
            resp.scroll_to_me(Some(Align::Center));
            self.pending_focus = false;
        }

        let pressed_enter = ui.input(|i| i.key_pressed(Key::Enter));
        let pressed_esc = ui.input(|i| i.key_pressed(Key::Escape));

        if pressed_enter {
            let name = self.input_name.trim().to_string();
            if !name.is_empty() {
                match action {
                    PendingAction::NewFile(dir) => {
                        let rel = name.replace('\\', "/");
                        let rel = rel.trim_start_matches('/');
                        let bad_rel = rel.is_empty()
                            || Path::new(rel).components().any(|c| {
                                matches!(
                                    c,
                                    std::path::Component::ParentDir
                                        | std::path::Component::Prefix(_)
                                        | std::path::Component::RootDir
                                )
                            });
                        let p = dir.join(rel);
                        if bad_rel {
                            self.show_toast(format!("Invalid file path '{name}'"));
                        } else if p.exists() {
                            self.show_toast(format!("'{name}' already exists"));
                        } else {
                            let parent_ok = match p.parent() {
                                Some(parent) if !parent.exists() => {
                                    fs::create_dir_all(parent).is_ok()
                                }
                                _ => true,
                            };
                            if parent_ok
                                && fs::OpenOptions::new()
                                    .write(true)
                                    .create_new(true)
                                    .open(&p)
                                    .is_ok()
                            {
                                if let Some(parent) = p.parent() {
                                    self.expand_with_ancestors(parent);
                                    self.invalidate_dir(parent);
                                }
                                self.invalidate_dir(dir);
                                self.selected_path = Some(p.clone());
                                self.load_file(&p);
                            } else {
                                self.show_toast(format!("Could not create '{name}'"));
                            }
                        }
                    }
                    PendingAction::NewFolder(dir) => {
                        let rel = name.replace('\\', "/");
                        let rel = rel.trim_start_matches('/');
                        let bad_rel = rel.is_empty()
                            || Path::new(rel).components().any(|c| {
                                matches!(
                                    c,
                                    std::path::Component::ParentDir
                                        | std::path::Component::Prefix(_)
                                        | std::path::Component::RootDir
                                )
                            });
                        let p = dir.join(rel);
                        if bad_rel {
                            self.show_toast(format!("Invalid folder path '{name}'"));
                        } else if p.exists() {
                            self.show_toast(format!("'{name}' already exists"));
                        } else if fs::create_dir_all(&p).is_ok() {
                            self.expand_with_ancestors(dir);
                            self.invalidate_dir(dir);
                            self.selected_path = Some(p);
                        } else {
                            self.show_toast(format!("Could not create folder '{name}'"));
                        }
                    }
                    PendingAction::Rename(old) => {
                        let bad_rename = name.contains('/')
                            || name.contains('\\')
                            || name == "."
                            || name == "..";
                        if bad_rename {
                            self.show_toast(format!("Invalid name '{name}'"));
                        } else if let Some(parent) = old.parent() {
                            let new_path = parent.join(&name);
                            if new_path != *old {
                                let case_only = old
                                    .to_string_lossy()
                                    .eq_ignore_ascii_case(&new_path.to_string_lossy());
                                if new_path.exists() && !case_only {
                                    self.show_toast(format!("'{name}' already exists"));
                                } else if fs::rename(old, &new_path).is_ok() {
                                    self.invalidate_dir(parent);
                                    if old.is_dir() {
                                        self.dir_cache.remove(old);
                                        let was_expanded = self.expanded_dirs.remove(old);
                                        if was_expanded {
                                            self.expanded_dirs.insert(new_path.clone());
                                        }
                                        let updated_exp: Vec<(PathBuf, PathBuf)> = self
                                            .expanded_dirs
                                            .iter()
                                            .filter_map(|p| {
                                                p.strip_prefix(old)
                                                    .ok()
                                                    .map(|rel| (p.clone(), new_path.join(rel)))
                                            })
                                            .collect();
                                        for (old_d, new_d) in updated_exp {
                                            self.expanded_dirs.remove(&old_d);
                                            self.expanded_dirs.insert(new_d);
                                        }
                                        for tab in self.open_tabs.iter_mut() {
                                            if let Ok(rel) = tab.path.strip_prefix(old) {
                                                tab.path = new_path.join(rel);
                                            }
                                        }
                                    } else if let Some(tab) =
                                        self.open_tabs.iter_mut().find(|t| &t.path == old)
                                    {
                                        tab.path = new_path.clone();
                                    }
                                    self.selected_path = Some(new_path);
                                } else {
                                    self.show_toast(format!("Could not rename to '{name}'"));
                                }
                            }
                        }
                    }
                }
            }
            self.pending_action = None;
            self.input_name.clear();
        } else if pressed_esc || (!was_just_focused && resp.lost_focus() && !pressed_enter) {
            self.pending_action = None;
            self.input_name.clear();
        }
    }

    pub(in crate::app::window) fn draw_tree(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize) {
        self.ensure_dir_loaded(dir);
        let Some(items) = self.dir_cache.get(dir).cloned() else {
            return;
        };

        // VS Code-style inline New File / New Folder box inside the target directory
        if let Some(action) = self.pending_action.clone() {
            let matches_dir = match &action {
                PendingAction::NewFile(d) | PendingAction::NewFolder(d) => d == dir,
                PendingAction::Rename(_) => false,
            };
            if matches_dir {
                self.draw_inline_explorer_input(ui, depth, &action);
            }
        }

        for item in items {
            if !self.settings.show_hidden_files
                && (item.name.starts_with('.')
                    || matches!(item.name.as_str(), "venv" | "env" | "__pycache__"))
            {
                continue;
            }
            // VS Code-style inline Rename input in place of the item row
            if let Some(ref action @ PendingAction::Rename(ref old)) = self.pending_action.clone() {
                if *old == item.path {
                    self.draw_inline_explorer_input(ui, depth, action);
                    if item.is_dir && self.expanded_dirs.contains(&item.path) {
                        self.draw_tree(ui, &item.path, depth + 1);
                    }
                    continue;
                }
            }

            let is_expanded = item.is_dir && self.expanded_dirs.contains(&item.path);
            let selected = self.selected_path.as_ref() == Some(&item.path);

            let z = self.explorer_zoom.clamp(0.75, 1.6);
            let row_h = 22.0 * z;
            let indent = 12.0 * z;
            let font_sz = 12.8 * z;
            let (row_rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());

            if selected {
                ui.painter()
                    .rect_filled(row_rect, Rounding::same(3.0), theme::BG_SELECTED);
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(row_rect, Rounding::same(3.0), theme::BG_HOVER);
            }

            // Subtle vertical guide lines
            for d in 1..depth {
                let gx = row_rect.left() + d as f32 * indent + 4.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(gx, row_rect.top()),
                        Pos2::new(gx, row_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, theme::TREE_GUIDE),
                );
            }

            let base_x = row_rect.left() + depth as f32 * indent + 4.0;
            let cy = row_rect.center().y;
            let text_x = if item.is_dir {
                icons::draw_chevron(ui, Pos2::new(base_x, cy), is_expanded, theme::TEXT_MUTED);
                base_x + 12.0 * z
            } else {
                icons::draw_file_type_icon(ui, Pos2::new(base_x + 2.0, cy), &item.path);
                base_x + 14.0 * z
            };

            let is_dim = item.name.starts_with('.');
            let text_col = if selected {
                theme::TEXT_BRIGHT
            } else if is_dim {
                theme::TEXT_MUTED
            } else {
                theme::TEXT_PRIMARY
            };
            ui.painter().text(
                Pos2::new(text_x, cy),
                Align2::LEFT_CENTER,
                &item.name,
                FontId::proportional(font_sz),
                text_col,
            );

            if resp.clicked() {
                self.selected_path = Some(item.path.clone());
                if item.is_dir {
                    if is_expanded {
                        self.expanded_dirs.remove(&item.path);
                    } else {
                        self.expanded_dirs.insert(item.path.clone());
                        self.invalidate_dir(&item.path);
                    }
                } else {
                    self.load_file(&item.path);
                }
            }

            let path_clone = item.path.clone();
            let name_clone = item.name.clone();
            let is_dir = item.is_dir;
            let dir_owned = dir.to_path_buf();

            resp.context_menu(|ui| {
                ui.set_min_width(160.0);
                let target_dir = if is_dir {
                    path_clone.clone()
                } else {
                    path_clone.parent().unwrap_or(&dir_owned).to_path_buf()
                };

                if ui.button("New File").clicked() {
                    self.start_pending(PendingAction::NewFile(target_dir.clone()), String::new());
                    ui.close_menu();
                }
                if ui.button("New Folder").clicked() {
                    self.start_pending(PendingAction::NewFolder(target_dir.clone()), String::new());
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Cut").clicked() {
                    self.clipboard = Some(ClipboardOp::Cut(path_clone.clone()));
                    self.show_toast(format!("Cut {name_clone}"));
                    ui.close_menu();
                }
                if ui.button("Copy").clicked() {
                    self.clipboard = Some(ClipboardOp::Copy(path_clone.clone()));
                    self.show_toast(format!("Copied {name_clone}"));
                    ui.close_menu();
                }
                if ui
                    .add_enabled(self.clipboard.is_some(), egui::Button::new("Paste"))
                    .clicked()
                {
                    self.paste_into(&target_dir);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Copy Path").clicked() {
                    ui.output_mut(|o| o.copied_text = path_clone.display().to_string());
                    self.show_toast("Copied path");
                    ui.close_menu();
                }
                if ui.button("Open in Terminal").clicked() {
                    self.terminal.set_cwd(&target_dir);
                    self.terminal.open = true;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Rename").clicked() {
                    self.start_pending(
                        PendingAction::Rename(path_clone.clone()),
                        name_clone.clone(),
                    );
                    ui.close_menu();
                }
                if ui
                    .button(RichText::new("Delete").color(theme::ACCENT_RED))
                    .clicked()
                {
                    self.delete_path(&path_clone);
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .add_enabled(
                        self.explorer_zoom < 1.6,
                        egui::Button::new("Zoom In").shortcut_text("Ctrl+="),
                    )
                    .clicked()
                {
                    self.explorer_zoom = (self.explorer_zoom + 0.1).min(1.6);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        self.explorer_zoom > 0.75,
                        egui::Button::new("Zoom Out").shortcut_text("Ctrl+-"),
                    )
                    .clicked()
                {
                    self.explorer_zoom = (self.explorer_zoom - 0.1).max(0.75);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        (self.explorer_zoom - 1.0).abs() > 0.01,
                        egui::Button::new("Reset Zoom").shortcut_text("Ctrl+0"),
                    )
                    .clicked()
                {
                    self.explorer_zoom = 1.0;
                    ui.close_menu();
                }
            });

            if is_expanded {
                self.draw_tree(ui, &item.path, depth + 1);
            }
        }
    }

    pub(in crate::app::window) fn draw_explorer_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let tree_h = ui.available_height().max(60.0);
        let explorer_rect = Rect::from_min_size(
            ui.cursor().left_top(),
            Vec2::new(ui.available_width(), tree_h),
        );
        // VS Code-style Ctrl+MouseWheel zoom inside the Explorer area
        if ui.rect_contains_pointer(explorer_rect) {
            let (ctrl, scroll_y) = ctx.input(|i| {
                let c = i.modifiers.ctrl || i.modifiers.command;
                let dy = i.raw_scroll_delta.y;
                (c, dy)
            });
            if ctrl && scroll_y.abs() > 0.5 {
                let step = if scroll_y > 0.0 { 0.08 } else { -0.08 };
                self.explorer_zoom = (self.explorer_zoom + step).clamp(0.75, 1.6);
                ctx.data_mut(|d| d.insert_temp(Id::new("wheel_zoom_consumed"), true));
            }
        }
        let z = self.explorer_zoom.clamp(0.75, 1.6);

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), tree_h),
            Layout::top_down(Align::LEFT),
            |ui| {
                Frame::none()
                    .inner_margin(Margin::symmetric(8.0, 0.0))
                    .show(ui, |ui| {
                        if let Some(root) = self.root_folder.clone() {
                            let root_name = root
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "Folder".to_string());
                            let root_exp = self.expanded_dirs.contains(&root);
                            let (h_rect, h_resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 22.0 * z),
                                Sense::click(),
                            );
                            if h_resp.hovered() {
                                ui.painter().rect_filled(
                                    h_rect,
                                    Rounding::same(3.0),
                                    theme::BG_HOVER,
                                );
                            }
                            icons::draw_chevron(
                                ui,
                                Pos2::new(h_rect.left() + 8.0, h_rect.center().y),
                                root_exp,
                                theme::TEXT_PRIMARY,
                            );
                            ui.painter().text(
                                Pos2::new(h_rect.left() + 20.0 * z, h_rect.center().y),
                                Align2::LEFT_CENTER,
                                &root_name,
                                FontId::proportional(12.8 * z),
                                theme::TEXT_BRIGHT,
                            );
                            if h_resp.clicked() {
                                self.selected_path = Some(root.clone());
                                if root_exp {
                                    self.expanded_dirs.remove(&root);
                                } else {
                                    self.expanded_dirs.insert(root.clone());
                                }
                            }
                            let root_ctx_path = root.clone();
                            h_resp.context_menu(|ui| {
                                ui.set_min_width(160.0);
                                if ui.button("New File").clicked() {
                                    self.start_pending(
                                        PendingAction::NewFile(root_ctx_path.clone()),
                                        String::new(),
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("New Folder").clicked() {
                                    self.start_pending(
                                        PendingAction::NewFolder(root_ctx_path.clone()),
                                        String::new(),
                                    );
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        self.clipboard.is_some(),
                                        egui::Button::new("Paste"),
                                    )
                                    .clicked()
                                {
                                    self.paste_into(&root_ctx_path);
                                    ui.close_menu();
                                }
                                if ui.button("Open in Terminal").clicked() {
                                    self.terminal.set_cwd(&root_ctx_path);
                                    self.terminal.open = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        self.explorer_zoom < 1.6,
                                        egui::Button::new("Zoom In").shortcut_text("Ctrl+="),
                                    )
                                    .clicked()
                                {
                                    self.explorer_zoom = (self.explorer_zoom + 0.1).min(1.6);
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        self.explorer_zoom > 0.75,
                                        egui::Button::new("Zoom Out").shortcut_text("Ctrl+-"),
                                    )
                                    .clicked()
                                {
                                    self.explorer_zoom = (self.explorer_zoom - 0.1).max(0.75);
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        (self.explorer_zoom - 1.0).abs() > 0.01,
                                        egui::Button::new("Reset Zoom").shortcut_text("Ctrl+0"),
                                    )
                                    .clicked()
                                {
                                    self.explorer_zoom = 1.0;
                                    ui.close_menu();
                                }
                            });
                            if root_exp {
                                egui::ScrollArea::vertical()
                                    .id_salt("explorer_tree")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        self.draw_tree(ui, &root, 1);
                                        let rem = ui.available_size();
                                        if rem.y > 0.0 {
                                            let (_, empty_resp) = ui.allocate_exact_size(
                                                Vec2::new(rem.x.max(10.0), rem.y),
                                                Sense::click(),
                                            );
                                            if empty_resp.clicked() {
                                                self.selected_path = None;
                                            }
                                            let root_empty = root.clone();
                                            empty_resp.context_menu(|ui| {
                                                ui.set_min_width(160.0);
                                                if ui.button("New File").clicked() {
                                                    self.start_pending(
                                                        PendingAction::NewFile(root_empty.clone()),
                                                        String::new(),
                                                    );
                                                    ui.close_menu();
                                                }
                                                if ui.button("New Folder").clicked() {
                                                    self.start_pending(
                                                        PendingAction::NewFolder(
                                                            root_empty.clone(),
                                                        ),
                                                        String::new(),
                                                    );
                                                    ui.close_menu();
                                                }
                                                ui.separator();
                                                if ui
                                                    .add_enabled(
                                                        self.clipboard.is_some(),
                                                        egui::Button::new("Paste"),
                                                    )
                                                    .clicked()
                                                {
                                                    self.paste_into(&root_empty);
                                                    ui.close_menu();
                                                }
                                                ui.separator();
                                                if ui
                                                    .add_enabled(
                                                        self.explorer_zoom < 1.6,
                                                        egui::Button::new("Zoom In")
                                                            .shortcut_text("Ctrl+="),
                                                    )
                                                    .clicked()
                                                {
                                                    self.explorer_zoom =
                                                        (self.explorer_zoom + 0.1).min(1.6);
                                                    ui.close_menu();
                                                }
                                                if ui
                                                    .add_enabled(
                                                        self.explorer_zoom > 0.75,
                                                        egui::Button::new("Zoom Out")
                                                            .shortcut_text("Ctrl+-"),
                                                    )
                                                    .clicked()
                                                {
                                                    self.explorer_zoom =
                                                        (self.explorer_zoom - 0.1).max(0.75);
                                                    ui.close_menu();
                                                }
                                                if ui
                                                    .add_enabled(
                                                        (self.explorer_zoom - 1.0).abs() > 0.01,
                                                        egui::Button::new("Reset Zoom")
                                                            .shortcut_text("Ctrl+0"),
                                                    )
                                                    .clicked()
                                                {
                                                    self.explorer_zoom = 1.0;
                                                    ui.close_menu();
                                                }
                                            });
                                        }
                                    });
                            }
                        } else {
                            ui.add_space(6.0);
                            Frame::none()
                                .inner_margin(Margin::symmetric(6.0, 0.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("You have not yet opened a folder.")
                                            .size(12.5)
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add_space(12.0);
                                    let open_folder_btn = egui::Button::new(
                                        RichText::new("Open Folder")
                                            .size(12.5)
                                            .color(Color32::WHITE),
                                    )
                                    .fill(theme::ACCENT_BLUE)
                                    .rounding(Rounding::same(3.0));
                                    if ui
                                        .add_sized([ui.available_width(), 28.0], open_folder_btn)
                                        .clicked()
                                    {
                                        self.open_folder_dialog(ctx);
                                    }
                                    ui.add_space(6.0);
                                    let open_file_btn = egui::Button::new(
                                        RichText::new("Open File")
                                            .size(12.5)
                                            .color(theme::TEXT_PRIMARY),
                                    )
                                    .fill(theme::BG_HOVER)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                                    .rounding(Rounding::same(3.0));
                                    if ui
                                        .add_sized([ui.available_width(), 28.0], open_file_btn)
                                        .clicked()
                                    {
                                        self.open_file_dialog();
                                    }
                                });
                        }
                    });
            },
        );
    }

}
