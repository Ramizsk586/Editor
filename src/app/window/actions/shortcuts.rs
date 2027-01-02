use eframe::egui::{
    self, Id, Key,
    ResizeDirection, ViewportCommand,
};
use std::time::Instant;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if self.coder_pty.active && ctx.memory(|m| m.has_focus(Id::new("coder_pty_focus"))) {
            // Let the real ConPTY Terminal receive Ctrl+S, Ctrl+D, Ctrl+F, Enter, etc.
            return;
        }
        let (
            ctrl_s,
            ctrl_o,
            ctrl_alt_o,
            ctrl_w,
            ctrl_b,
            ctrl_shift_p,
            ctrl_shift_e,
            ctrl_grave,
            ctrl_shift_f,
            ctrl_f_local,
            ctrl_comma,
            ctrl_slash,
            ctrl_d,
            alt_up,
            alt_down,
            ctrl_plus,
            ctrl_minus,
            ctrl_zero,
        ) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;
            (
                ctrl && !shift && i.key_pressed(Key::S),
                ctrl && !shift && !alt && i.key_pressed(Key::O),
                ctrl && alt && i.key_pressed(Key::O),
                ctrl && !shift && i.key_pressed(Key::W),
                ctrl && i.key_pressed(Key::B),
                ctrl && shift && i.key_pressed(Key::P),
                ctrl && shift && i.key_pressed(Key::E),
                ctrl && i.key_pressed(Key::Backtick),
                ctrl && shift && i.key_pressed(Key::F),
                ctrl && !shift && i.key_pressed(Key::F),
                ctrl && i.key_pressed(Key::Comma),
                ctrl && i.key_pressed(Key::Slash),
                ctrl && !shift && i.key_pressed(Key::D),
                alt && i.key_pressed(Key::ArrowUp),
                alt && i.key_pressed(Key::ArrowDown),
                ctrl && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                ctrl && i.key_pressed(Key::Minus),
                ctrl && i.key_pressed(Key::Num0),
            )
        });

        if ctrl_s {
            if self.save_active_tab() {
                self.show_toast("Saved");
            } else {
                self.show_toast("Failed to save file");
            }
        }
        if ctrl_o {
            self.open_folder_dialog(ctx);
        }
        if ctrl_alt_o {
            self.open_file_dialog();
        }
        if ctrl_w {
            if self.settings_open {
                self.settings_open = false;
            } else if self.diff_view.is_some() {
                self.diff_view = None;
            } else if let Some(idx) = self.active_tab_idx {
                self.close_tab(idx);
            }
        }
        if ctrl_b {
            if !self.settings_open {
                self.sidebar_open = !self.sidebar_open;
            }
        }
        if ctrl_shift_p {
            self.palette_open = !self.palette_open;
            self.quick_open_mode = QuickOpenMode::None;
            self.palette_query.clear();
        }
        let (ctrl_p, ctrl_shift_o, ctrl_backslash, ctrl_h, ctrl_shift_w) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            (
                ctrl && !shift && i.key_pressed(Key::P),
                ctrl && shift && i.key_pressed(Key::O),
                ctrl && i.key_pressed(Key::Backslash),
                ctrl && !shift && i.key_pressed(Key::H),
                ctrl && shift && i.key_pressed(Key::W),
            )
        });
        if ctrl_shift_w && self.active_tab_idx.is_some() {
            self.web_preview_open = !self.web_preview_open;
            if self.web_preview_open {
                self.split_tab_idx = None;
            }
        }
        if ctrl_p {
            self.quick_open_mode = if self.quick_open_mode == QuickOpenMode::Files {
                QuickOpenMode::None
            } else {
                QuickOpenMode::Files
            };
            self.palette_open = false;
            self.quick_open_query.clear();
            self.quick_open_idx = 0;
        }
        if ctrl_shift_o && self.active_tab_idx.is_some() {
            self.quick_open_mode = if self.quick_open_mode == QuickOpenMode::Symbols {
                QuickOpenMode::None
            } else {
                QuickOpenMode::Symbols
            };
            self.palette_open = false;
            self.quick_open_query.clear();
            self.quick_open_idx = 0;
        }
        if ctrl_backslash && !self.open_tabs.is_empty() {
            if self.split_tab_idx.is_some() {
                self.split_tab_idx = None;
            } else if let Some(a) = self.active_tab_idx {
                let pick = if self.open_tabs.len() > 1 {
                    (a + 1) % self.open_tabs.len()
                } else {
                    a
                };
                self.split_tab_idx = Some(pick);
            }
        }
        if ctrl_h
            && self.active_tab_idx.is_some()
            && !self.settings_open
            && self.diff_view.is_none()
        {
            self.find_open = true;
            self.find_show_replace = true;
        }
        if ctrl_shift_e {
            self.sidebar_open = true;
            self.active_tab = ActivityTab::Python;
            self.python_mgr.show_create_modal = true;
        }
        if ctrl_grave {
            if !self.settings_open {
                self.terminal.open = !self.terminal.open;
            }
        }
        if ctrl_shift_f {
            self.sidebar_open = true;
            self.active_tab = ActivityTab::Search;
        }
        if ctrl_f_local
            && self.active_tab_idx.is_some()
            && !self.settings_open
            && self.diff_view.is_none()
        {
            self.find_open = !self.find_open;
        }
        if ctrl_comma {
            self.settings_open = !self.settings_open;
            if self.settings_open {
                self.diff_view = None;
                self.close_sidepanels();
            }
        }
        if ctrl_plus {
            if self.settings_open || self.agent_settings_active {
                self.ui_zoom = (self.ui_zoom + 0.05).min(1.5);
                ctx.set_zoom_factor(self.ui_zoom);
                self.show_toast(format!("UI Zoom: {}%", (self.ui_zoom * 100.0).round() as i32));
            } else {
                self.settings.font_size = (self.settings.font_size + 1.0).min(24.0);
                self.settings.term_font_size = (self.settings.term_font_size + 1.0).min(22.0);
                self.explorer_zoom = (self.explorer_zoom + 0.1).min(1.6);
            }
        }
        if ctrl_minus {
            if self.settings_open || self.agent_settings_active {
                self.ui_zoom = (self.ui_zoom - 0.05).max(0.75);
                ctx.set_zoom_factor(self.ui_zoom);
                self.show_toast(format!("UI Zoom: {}%", (self.ui_zoom * 100.0).round() as i32));
            } else {
                self.settings.font_size = (self.settings.font_size - 1.0).max(10.0);
                self.settings.term_font_size = (self.settings.term_font_size - 1.0).max(9.0);
                self.explorer_zoom = (self.explorer_zoom - 0.1).max(0.75);
            }
        }
        if ctrl_zero {
            self.settings.font_size = 13.5;
            self.settings.term_font_size = 12.0;
            self.explorer_zoom = 1.0;
            self.ui_zoom = 1.0;
            ctx.set_zoom_factor(1.0);
        }
        if ctrl_slash {
            self.toggle_comment_line();
        }
        if ctrl_d {
            self.duplicate_current_line();
        }
        let shift_alt_f =
            ctx.input(|i| i.modifiers.shift && i.modifiers.alt && i.key_pressed(Key::F));
        if shift_alt_f {
            self.format_active_tab();
            self.show_toast("Formatted");
        }
        if alt_up {
            self.move_current_line(true);
        }
        if alt_down {
            self.move_current_line(false);
        }
        if self.settings_open
            && !self.settings.model_modal_open
            && !self.palette_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.settings_open = false;
        }
        self.font_size = self.settings.font_size;
    }

    pub(in crate::app::window) fn toggle_comment_line(&mut self) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let tab = &mut self.open_tabs[idx];
        let mut lines: Vec<String> = tab.content.split('\n').map(|s| s.to_string()).collect();
        let li = tab.cursor_line.saturating_sub(1);
        if let Some(line) = lines.get_mut(li) {
            let lead: String = line
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let rest = &line[lead.len()..];
            if let Some(un) = rest.strip_prefix("# ") {
                *line = format!("{lead}{un}");
            } else if let Some(un) = rest.strip_prefix('#') {
                *line = format!("{lead}{un}");
            } else {
                *line = format!("{lead}# {rest}");
            }
            tab.content = lines.join("\n");
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
        }
    }

    pub(in crate::app::window) fn duplicate_current_line(&mut self) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let tab = &mut self.open_tabs[idx];
        let mut lines: Vec<String> = tab.content.split('\n').map(|s| s.to_string()).collect();
        let li = tab.cursor_line.saturating_sub(1);
        if let Some(copy) = lines.get(li).cloned() {
            lines.insert(li + 1, copy);
            tab.content = lines.join("\n");
            tab.cached_line_count = lines.len().max(1);
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
        }
    }

    pub(in crate::app::window) fn move_current_line(&mut self, up: bool) {
        let Some(idx) = self.active_tab_idx else {
            return;
        };
        let tab = &mut self.open_tabs[idx];
        let mut lines: Vec<String> = tab.content.split('\n').map(|s| s.to_string()).collect();
        let li = tab.cursor_line.saturating_sub(1);
        if up && li > 0 && li < lines.len() {
            lines.swap(li, li - 1);
            tab.cursor_line -= 1;
            tab.content = lines.join("\n");
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
            self.pending_jump_line = Some(tab.cursor_line);
        } else if !up && li + 1 < lines.len() {
            lines.swap(li, li + 1);
            tab.cursor_line += 1;
            tab.content = lines.join("\n");
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
            self.pending_jump_line = Some(tab.cursor_line);
        }
    }

    pub(in crate::app::window) fn handle_window_resize_edges(&self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if is_max {
            return;
        }
        let rect = ctx.screen_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let edge = 5.0;
        let near_l = pos.x <= rect.left() + edge;
        let near_r = pos.x >= rect.right() - edge;
        let near_t = pos.y <= rect.top() + edge;
        let near_b = pos.y >= rect.bottom() - edge;

        let dir = match (near_l, near_r, near_t, near_b) {
            (true, _, true, _) => Some((ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
            (_, true, true, _) => Some((ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
            (true, _, _, true) => Some((ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
            (_, true, _, true) => Some((ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
            (true, _, _, _) => Some((ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
            (_, true, _, _) => Some((ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
            (_, _, true, _) => Some((ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
            (_, _, _, true) => Some((ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
            _ => None,
        };
        if let Some((resize_dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
            }
        }
    }

}
