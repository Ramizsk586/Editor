use crate::app::editor::languages::syntax;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Id, Key, Margin, Order, Pos2, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::path::PathBuf;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_quick_open(&mut self, ctx: &egui::Context) {
        if self.quick_open_mode == QuickOpenMode::None {
            return;
        }
        let (esc, down, up, enter) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::Enter),
            )
        });
        if esc {
            self.quick_open_mode = QuickOpenMode::None;
            return;
        }

        let symbol_mode = self.quick_open_mode == QuickOpenMode::Symbols
            || self.quick_open_query.starts_with('@');
        let raw_q = self
            .quick_open_query
            .strip_prefix('@')
            .unwrap_or(&self.quick_open_query)
            .trim()
            .to_string();

        // Populate file list cache asynchronously in background (never block UI thread)
        if !symbol_mode {
            if let Some(root) = self.root_folder.clone() {
                if self.project_files_root.as_ref() != Some(&root)
                    || (self.project_files_cache.is_empty() && !self.project_files_scanning)
                {
                    self.project_files_cache.clear();
                    self.project_files_root = Some(root.clone());
                    self.project_files_scanning = true;
                    self.project_files_rx = Some(spawn_project_files_scan(
                        ctx,
                        root,
                        self.settings.show_hidden_files,
                    ));
                }
            }
        }

        let mut file_hits: Vec<(i32, PathBuf, String, String)> = Vec::new();
        let mut sym_hits: Vec<(i32, String, &'static str, usize)> = Vec::new();
        if symbol_mode {
            if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                for s in syntax::extract_symbols_for(&tab.path, &tab.content) {
                    if let Some(sc) = fuzzy_score(&s.name, &raw_q) {
                        sym_hits.push((sc, s.name, s.kind, s.line));
                    }
                }
                sym_hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.3.cmp(&b.3)));
                sym_hits.truncate(16);
            }
        } else {
            let root = self.root_folder.as_deref();
            for p in &self.project_files_cache {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let rel = root
                    .and_then(|r| p.strip_prefix(r).ok())
                    .map(|rp| rp.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|| p.to_string_lossy().to_string());
                if let Some(sc) = fuzzy_score(&rel, &raw_q) {
                    let bonus = fuzzy_score(&name, &raw_q).unwrap_or(-20) + 15;
                    file_hits.push((sc + bonus, p.clone(), name, rel));
                }
            }
            file_hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
            file_hits.truncate(16);
        }

        let total = if symbol_mode {
            sym_hits.len()
        } else {
            file_hits.len()
        };
        if total == 0 {
            self.quick_open_idx = 0;
        } else {
            if down {
                self.quick_open_idx = (self.quick_open_idx + 1) % total;
            }
            if up {
                self.quick_open_idx = if self.quick_open_idx == 0 {
                    total - 1
                } else {
                    self.quick_open_idx - 1
                };
            }
            self.quick_open_idx = self.quick_open_idx.min(total - 1);
        }

        let mut pick_file: Option<PathBuf> = None;
        let mut pick_line: Option<usize> = None;

        egui::Area::new(Id::new("quick_open_overlay"))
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
                        ui.set_width(500.0);
                        let hint = if symbol_mode {
                            "Go to symbol in file..."
                        } else {
                            "Search files by name (type @ for symbols)..."
                        };
                        let resp = ui.add_sized(
                            [500.0, 26.0],
                            egui::TextEdit::singleline(&mut self.quick_open_query)
                                .id(Id::new("quick_open_input"))
                                .hint_text(hint),
                        );
                        resp.request_focus();
                        ui.add_space(6.0);
                        if symbol_mode {
                            if sym_hits.is_empty() {
                                ui.label(
                                    RichText::new("No matching symbols")
                                        .size(12.0)
                                        .color(theme::TEXT_MUTED),
                                );
                            }
                            for (i, (_, name, kind, line)) in sym_hits.iter().enumerate() {
                                let (r, br) =
                                    ui.allocate_exact_size(Vec2::new(500.0, 26.0), Sense::click());
                                if i == self.quick_open_idx || br.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        Rounding::same(4.0),
                                        theme::BG_SELECTED,
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(r.left() + 10.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    *kind,
                                    FontId::monospace(10.5),
                                    theme::ACCENT_BLUE,
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 58.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(12.5),
                                    theme::TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    Pos2::new(r.right() - 10.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    format!("Ln {line}"),
                                    FontId::monospace(10.5),
                                    theme::TEXT_DIM,
                                );
                                if br.clicked() {
                                    pick_line = Some(*line);
                                }
                            }
                        } else {
                            if file_hits.is_empty() {
                                ui.label(
                                    RichText::new(if self.root_folder.is_none() {
                                        "Open a folder first to search files"
                                    } else {
                                        "No matching files"
                                    })
                                    .size(12.0)
                                    .color(theme::TEXT_MUTED),
                                );
                            }
                            for (i, (_, p, name, rel)) in file_hits.iter().enumerate() {
                                let (r, br) =
                                    ui.allocate_exact_size(Vec2::new(500.0, 26.0), Sense::click());
                                if i == self.quick_open_idx || br.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        Rounding::same(4.0),
                                        theme::BG_SELECTED,
                                    );
                                }
                                icons::draw_file_type_icon(
                                    ui,
                                    Pos2::new(r.left() + 14.0, r.center().y),
                                    p,
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 28.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(12.5),
                                    theme::TEXT_PRIMARY,
                                );
                                ui.painter().text(
                                    Pos2::new(r.right() - 10.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    rel,
                                    FontId::proportional(10.5),
                                    theme::TEXT_DIM,
                                );
                                if br.clicked() {
                                    pick_file = Some(p.clone());
                                }
                            }
                        }
                    });
            });

        if enter && total > 0 {
            if symbol_mode {
                pick_line = Some(sym_hits[self.quick_open_idx].3);
            } else {
                pick_file = Some(file_hits[self.quick_open_idx].1.clone());
            }
        }
        if let Some(p) = pick_file {
            self.quick_open_mode = QuickOpenMode::None;
            self.load_file(&p);
        } else if let Some(ln) = pick_line {
            self.quick_open_mode = QuickOpenMode::None;
            self.pending_jump_line = Some(ln);
        }
    }

}
