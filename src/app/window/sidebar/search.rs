use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::path::PathBuf;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_search_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        Frame::none()
            .inner_margin(Margin::symmetric(8.0, 2.0))
            .show(ui, |ui| {
                let mut trigger_search = false;

                // Search + Replace toggle chevron + inline toggle buttons (exact VS Code layout)
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    let (ch_rect, ch_resp) =
                        ui.allocate_exact_size(Vec2::new(16.0, 26.0), Sense::click());
                    if ch_resp.hovered() {
                        ui.painter()
                            .rect_filled(ch_rect, Rounding::same(3.0), theme::BG_HOVER);
                    }
                    icons::draw_chevron(
                        ui,
                        ch_rect.center(),
                        self.search_show_replace,
                        theme::TEXT_MUTED,
                    );
                    if ch_resp.on_hover_text("Toggle Replace").clicked() {
                        self.search_show_replace = !self.search_show_replace;
                    }

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 5.0);
                        let box_w = ui.available_width();

                        // Search box with inline Aa / ab / .* toggles
                        let s_rect =
                            Rect::from_min_size(ui.cursor().left_top(), Vec2::new(box_w, 26.0));
                        ui.painter()
                            .rect_filled(s_rect, Rounding::same(3.0), theme::BG_INPUT);
                        ui.painter().rect_stroke(
                            s_rect,
                            Rounding::same(3.0),
                            Stroke::new(1.0_f32, theme::BORDER_STRONG),
                        );
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(s_rect.shrink2(Vec2::new(6.0, 2.0))),
                            |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                                    let input_w = (ui.available_width() - 62.0).max(40.0);
                                    let resp = ui.add_sized(
                                        [input_w, 20.0],
                                        egui::TextEdit::singleline(&mut self.search_query)
                                            .hint_text("Search")
                                            .frame(false),
                                    );
                                    if resp.changed() && self.search_query.is_empty() {
                                        self.search_results.clear();
                                    }
                                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                                    {
                                        trigger_search = true;
                                    }

                                    // Inline Aa / ab toggles
                                    let toggle_pill = |ui: &mut egui::Ui,
                                                       label: &str,
                                                       active: bool,
                                                       tip: &str|
                                     -> bool {
                                        let (r, br) = ui.allocate_exact_size(
                                            Vec2::new(20.0, 18.0),
                                            Sense::click(),
                                        );
                                        if active {
                                            ui.painter().rect_filled(
                                                r,
                                                Rounding::same(2.0),
                                                Color32::from_rgba_unmultiplied(56, 152, 218, 90),
                                            );
                                            ui.painter().rect_stroke(
                                                r,
                                                Rounding::same(2.0),
                                                Stroke::new(1.0_f32, theme::ACCENT_BLUE),
                                            );
                                        } else if br.hovered() {
                                            ui.painter().rect_filled(
                                                r,
                                                Rounding::same(2.0),
                                                theme::BG_HOVER,
                                            );
                                        }
                                        ui.painter().text(
                                            r.center(),
                                            Align2::CENTER_CENTER,
                                            label,
                                            FontId::proportional(10.5),
                                            if active {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            },
                                        );
                                        br.on_hover_text(tip).clicked()
                                    };
                                    if toggle_pill(
                                        ui,
                                        "Aa",
                                        self.search_case_sensitive,
                                        "Match Case",
                                    ) {
                                        self.search_case_sensitive = !self.search_case_sensitive;
                                        trigger_search = true;
                                    }
                                    if toggle_pill(
                                        ui,
                                        "ab",
                                        self.search_whole_word,
                                        "Match Whole Word",
                                    ) {
                                        self.search_whole_word = !self.search_whole_word;
                                        trigger_search = true;
                                    }
                                    let _ = toggle_pill(ui, ".*", false, "Substring search");
                                });
                            },
                        );

                        // Replace box (collapsible)
                        if self.search_show_replace {
                            let r_row =
                                Rect::from_min_size(ui.cursor().left_top(), Vec2::new(box_w, 26.0));
                            let r_box_w = (box_w - 26.0).max(60.0);
                            let r_rect =
                                Rect::from_min_size(r_row.left_top(), Vec2::new(r_box_w, 26.0));
                            ui.painter()
                                .rect_filled(r_rect, Rounding::same(3.0), theme::BG_INPUT);
                            ui.painter().rect_stroke(
                                r_rect,
                                Rounding::same(3.0),
                                Stroke::new(1.0_f32, theme::BORDER_STRONG),
                            );
                            ui.allocate_new_ui(
                                egui::UiBuilder::new()
                                    .max_rect(r_rect.shrink2(Vec2::new(6.0, 2.0))),
                                |ui| {
                                    ui.horizontal_centered(|ui| {
                                        let input_w = (ui.available_width() - 24.0).max(30.0);
                                        ui.add_sized(
                                            [input_w, 20.0],
                                            egui::TextEdit::singleline(&mut self.search_replace)
                                                .hint_text("Replace")
                                                .frame(false),
                                        );
                                        let (ab_r, ab_resp) = ui.allocate_exact_size(
                                            Vec2::new(20.0, 18.0),
                                            Sense::click(),
                                        );
                                        if self.search_preserve_case {
                                            ui.painter().rect_filled(
                                                ab_r,
                                                Rounding::same(2.0),
                                                theme::BG_SELECTED,
                                            );
                                        }
                                        ui.painter().text(
                                            ab_r.center(),
                                            Align2::CENTER_CENTER,
                                            "AB",
                                            FontId::proportional(10.0),
                                            if self.search_preserve_case {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            },
                                        );
                                        if ab_resp.on_hover_text("Preserve Case").clicked() {
                                            self.search_preserve_case = !self.search_preserve_case;
                                        }
                                    });
                                },
                            );

                            let ra_rect = Rect::from_min_size(
                                Pos2::new(r_rect.right() + 4.0, r_row.top() + 2.0),
                                Vec2::splat(22.0),
                            );
                            let ra_resp =
                                ui.interact(ra_rect, Id::new("search_replace_all"), Sense::click());
                            if ra_resp.hovered() {
                                ui.painter().rect_filled(
                                    ra_rect,
                                    Rounding::same(3.0),
                                    theme::BG_HOVER,
                                );
                            }
                            icons::draw_check_icon(
                                ui,
                                ra_rect.center(),
                                if ra_resp.hovered() {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_MUTED
                                },
                            );
                            if ra_resp.on_hover_text("Replace All in Results").clicked() {
                                self.replace_all_in_files(ctx);
                            }
                            ui.allocate_exact_size(Vec2::new(box_w, 26.0), Sense::hover());
                        }

                        // '...' Toggle Search Details (files to include / exclude)
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if Self::small_icon_btn(
                                    ui,
                                    "Toggle Search Details",
                                    icons::draw_dots_icon,
                                ) {
                                    self.search_show_filters = !self.search_show_filters;
                                }
                            });
                        });

                        if self.search_show_filters {
                            ui.label(
                                RichText::new("files to include")
                                    .size(10.5)
                                    .color(theme::TEXT_MUTED),
                            );
                            let ir = ui.add_sized(
                                [box_w, 22.0],
                                egui::TextEdit::singleline(&mut self.search_include)
                                    .hint_text("e.g. *.py"),
                            );
                            if ir.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                trigger_search = true;
                            }
                            ui.label(
                                RichText::new("files to exclude")
                                    .size(10.5)
                                    .color(theme::TEXT_MUTED),
                            );
                            let er = ui.add_sized(
                                [box_w, 22.0],
                                egui::TextEdit::singleline(&mut self.search_exclude)
                                    .hint_text("e.g. *.pyc, dist"),
                            );
                            if er.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                trigger_search = true;
                            }
                        }
                    });
                });

                if trigger_search {
                    self.start_search(ctx);
                }

                ui.add_space(4.0);
                if self.root_folder.is_none() {
                    ui.label(
                        RichText::new("Open a folder to search across files.")
                            .size(11.8)
                            .color(theme::TEXT_DIM),
                    );
                    return;
                }

                if self.search_busy {
                    ui.label(
                        RichText::new("Searching...")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    );
                    return;
                }

                if self.search_results.is_empty() {
                    if !self.search_query.is_empty() {
                        ui.label(
                            RichText::new("No results found.")
                                .size(11.8)
                                .color(theme::TEXT_DIM),
                        );
                    }
                    return;
                }

                // Group results by file (exact VS Code tree)
                let mut grouped: Vec<(PathBuf, Vec<(usize, String)>)> = Vec::new();
                for m in &self.search_results {
                    if let Some((_, list)) = grouped.iter_mut().find(|(p, _)| p == &m.path) {
                        list.push((m.line, m.snippet.clone()));
                    } else {
                        grouped.push((m.path.clone(), vec![(m.line, m.snippet.clone())]));
                    }
                }
                ui.label(
                    RichText::new(format!(
                        "{} results in {} files",
                        self.search_results.len(),
                        grouped.len()
                    ))
                    .size(11.2)
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);

                let mut jump: Option<(PathBuf, usize)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("search_results_grouped")
                    .show(ui, |ui| {
                        for (path, hits) in grouped {
                            let collapsed = self.search_collapsed_files.contains(&path);
                            let fname = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let parent_rel = self
                                .root_folder
                                .as_ref()
                                .and_then(|r| path.parent().and_then(|p| p.strip_prefix(r).ok()))
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_default();

                            let (fr, fresp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 22.0),
                                Sense::click(),
                            );
                            if fresp.hovered() {
                                ui.painter()
                                    .rect_filled(fr, Rounding::same(3.0), theme::BG_HOVER);
                            }
                            icons::draw_chevron(
                                ui,
                                Pos2::new(fr.left() + 8.0, fr.center().y),
                                !collapsed,
                                theme::TEXT_MUTED,
                            );
                            icons::draw_file_type_icon(
                                ui,
                                Pos2::new(fr.left() + 21.0, fr.center().y),
                                &path,
                            );
                            ui.painter().text(
                                Pos2::new(fr.left() + 33.0, fr.center().y),
                                Align2::LEFT_CENTER,
                                &fname,
                                FontId::proportional(12.2),
                                theme::TEXT_PRIMARY,
                            );
                            if !parent_rel.is_empty() {
                                let name_w = fname.len() as f32 * 6.8 + 40.0;
                                ui.painter().text(
                                    Pos2::new(fr.left() + name_w, fr.center().y),
                                    Align2::LEFT_CENTER,
                                    &parent_rel,
                                    FontId::proportional(10.5),
                                    theme::TEXT_DIM,
                                );
                            }
                            // Count pill badge
                            let badge_r = Rect::from_center_size(
                                Pos2::new(fr.right() - 12.0, fr.center().y),
                                Vec2::new(20.0, 15.0),
                            );
                            ui.painter().rect_filled(
                                badge_r,
                                Rounding::same(7.5),
                                Color32::from_rgb(60, 60, 52),
                            );
                            ui.painter().text(
                                badge_r.center(),
                                Align2::CENTER_CENTER,
                                hits.len().to_string(),
                                FontId::proportional(10.0),
                                theme::TEXT_BRIGHT,
                            );
                            if fresp.clicked() {
                                if collapsed {
                                    self.search_collapsed_files.remove(&path);
                                } else {
                                    self.search_collapsed_files.insert(path.clone());
                                }
                            }

                            if !collapsed {
                                for (ln, snip) in hits {
                                    let (lr, lresp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 20.0),
                                        Sense::click(),
                                    );
                                    if lresp.hovered() {
                                        ui.painter().rect_filled(
                                            lr,
                                            Rounding::same(3.0),
                                            theme::BG_HOVER,
                                        );
                                    }
                                    ui.painter().text(
                                        Pos2::new(lr.left() + 30.0, lr.center().y),
                                        Align2::LEFT_CENTER,
                                        snip,
                                        FontId::monospace(11.0),
                                        theme::TEXT_MUTED,
                                    );
                                    if lresp.on_hover_text(format!("Line {ln}")).clicked() {
                                        jump = Some((path.clone(), ln));
                                    }
                                }
                            }
                        }
                    });
                if let Some((p, ln)) = jump {
                    self.load_file(&p);
                    self.pending_jump_line = Some(ln);
                }
            });
    }

}
