use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, Frame, Id, Key, Layout, Margin, Order, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::time::Instant;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_find_bar(&mut self, ctx: &egui::Context) {
        if !self.find_open
            || self.settings_open
            || self.diff_view.is_some()
            || self.active_tab_idx.is_none()
        {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.find_open = false;
            return;
        }
        let Some(active_idx) = self.active_tab_idx else {
            return;
        };
        let matches = find_matches_in_text(
            &self.open_tabs[active_idx].content,
            &self.find_query,
            self.find_case_sensitive,
            self.find_whole_word,
            self.find_regex,
        );
        if !matches.is_empty() && self.find_match_idx >= matches.len() {
            self.find_match_idx = 0;
        }

        let right_off = if self.terminal.open {
            self.terminal_width + 18.0
        } else {
            20.0
        };
        let mut do_replace_one = false;
        let mut do_replace_all = false;

        egui::Area::new(Id::new("editor_find_bar"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-right_off, 78.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(theme::BG_POPUP)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
                    .rounding(Rounding::same(5.0))
                    .shadow(egui::Shadow {
                        offset: Vec2::new(0.0, 4.0),
                        blur: 14.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(120),
                    })
                    .inner_margin(Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                if Self::small_icon_btn(ui, "Toggle Replace", |u, c, col| {
                                    icons::draw_chevron(u, c, self.find_show_replace, col);
                                }) {
                                    self.find_show_replace = !self.find_show_replace;
                                }
                                let f_rect = Rect::from_min_size(
                                    ui.cursor().left_top(),
                                    Vec2::new(160.0, 24.0),
                                );
                                let fid = Id::new("find_bar_input");
                                ui.painter().rect_filled(
                                    f_rect,
                                    Rounding::same(3.0),
                                    theme::BG_INPUT,
                                );
                                ui.painter().rect_stroke(
                                    f_rect,
                                    Rounding::same(3.0),
                                    Stroke::new(1.0_f32, theme::ACCENT_BLUE),
                                );
                                ui.allocate_new_ui(
                                    egui::UiBuilder::new()
                                        .max_rect(f_rect.shrink2(Vec2::new(6.0, 2.0))),
                                    |ui| {
                                        ui.with_layout(
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                let r = ui.add_sized(
                                                    [ui.available_width(), 16.0],
                                                    egui::TextEdit::singleline(
                                                        &mut self.find_query,
                                                    )
                                                    .id(fid)
                                                    .hint_text("Find")
                                                    .frame(false),
                                                );
                                                if r.changed() {
                                                    self.find_match_idx = 0;
                                                    if !matches.is_empty() {
                                                        self.pending_jump_line = Some(matches[0].2);
                                                    }
                                                }
                                                if r.lost_focus()
                                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                                {
                                                    if !matches.is_empty() {
                                                        self.find_match_idx = (self.find_match_idx
                                                            + 1)
                                                            % matches.len();
                                                        self.pending_jump_line =
                                                            Some(matches[self.find_match_idx].2);
                                                    }
                                                    r.request_focus();
                                                }
                                            },
                                        );
                                    },
                                );
                                ui.allocate_exact_size(Vec2::new(160.0, 24.0), Sense::hover());

                                let toggle_pill =
                                    |ui: &mut egui::Ui, label: &str, on: &mut bool, tip: &str| {
                                        let bg = if *on {
                                            theme::ACCENT_BLUE
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let fg = if *on {
                                            Color32::WHITE
                                        } else {
                                            theme::TEXT_MUTED
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(label)
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(fg),
                                                )
                                                .fill(bg)
                                                .rounding(Rounding::same(3.0))
                                                .min_size(Vec2::new(22.0, 20.0)),
                                            )
                                            .on_hover_text(tip)
                                            .clicked()
                                        {
                                            *on = !*on;
                                        }
                                    };
                                toggle_pill(ui, "Aa", &mut self.find_case_sensitive, "Match Case");
                                toggle_pill(ui, "ab", &mut self.find_whole_word, "Whole Word");
                                toggle_pill(ui, ".*", &mut self.find_regex, "Use Regex");

                                let count_txt = if self.find_query.is_empty() {
                                    String::new()
                                } else if matches.is_empty() {
                                    "No results".to_string()
                                } else {
                                    format!("{}/{}", self.find_match_idx + 1, matches.len())
                                };
                                ui.label(
                                    RichText::new(count_txt).size(11.0).color(theme::TEXT_MUTED),
                                );

                                if Self::small_icon_btn(ui, "Previous Match", |u, c, col| {
                                    let p = u.painter();
                                    let s = Stroke::new(1.3_f32, col);
                                    p.line_segment(
                                        [c + Vec2::new(-3.5, 1.8), c + Vec2::new(0.0, -2.0)],
                                        s,
                                    );
                                    p.line_segment(
                                        [c + Vec2::new(0.0, -2.0), c + Vec2::new(3.5, 1.8)],
                                        s,
                                    );
                                }) && !matches.is_empty()
                                {
                                    self.find_match_idx = if self.find_match_idx == 0 {
                                        matches.len() - 1
                                    } else {
                                        self.find_match_idx - 1
                                    };
                                    self.pending_jump_line = Some(matches[self.find_match_idx].2);
                                }
                                if Self::small_icon_btn(ui, "Next Match", |u, c, col| {
                                    icons::draw_chevron(u, c, true, col);
                                }) && !matches.is_empty()
                                {
                                    self.find_match_idx = (self.find_match_idx + 1) % matches.len();
                                    self.pending_jump_line = Some(matches[self.find_match_idx].2);
                                }
                                if Self::small_icon_btn(ui, "Close (Esc)", |u, c, col| {
                                    icons::draw_close_x(u, c, 3.8, col);
                                }) {
                                    self.find_open = false;
                                }
                            });

                            if self.find_show_replace {
                                ui.horizontal(|ui| {
                                    ui.add_space(26.0);
                                    let r_rect = Rect::from_min_size(
                                        ui.cursor().left_top(),
                                        Vec2::new(160.0, 22.0),
                                    );
                                    ui.painter().rect_filled(
                                        r_rect,
                                        Rounding::same(3.0),
                                        theme::BG_INPUT,
                                    );
                                    ui.painter().rect_stroke(
                                        r_rect,
                                        Rounding::same(3.0),
                                        Stroke::new(1.0_f32, theme::BORDER),
                                    );
                                    ui.allocate_new_ui(
                                        egui::UiBuilder::new()
                                            .max_rect(r_rect.shrink2(Vec2::new(6.0, 2.0))),
                                        |ui| {
                                            ui.add_sized(
                                                [ui.available_width(), 16.0],
                                                egui::TextEdit::singleline(
                                                    &mut self.find_replace_query,
                                                )
                                                .hint_text("Replace")
                                                .frame(false),
                                            );
                                        },
                                    );
                                    ui.allocate_exact_size(Vec2::new(160.0, 22.0), Sense::hover());
                                    if ui
                                        .add_enabled(
                                            !matches.is_empty(),
                                            egui::Button::new(RichText::new("Replace").size(11.0)),
                                        )
                                        .clicked()
                                    {
                                        do_replace_one = true;
                                    }
                                    if ui
                                        .add_enabled(
                                            !matches.is_empty(),
                                            egui::Button::new(RichText::new("All").size(11.0)),
                                        )
                                        .clicked()
                                    {
                                        do_replace_all = true;
                                    }
                                });
                            }
                        });
                    });
            });

        if (do_replace_one || do_replace_all) && !matches.is_empty() {
            let tab = &mut self.open_tabs[active_idx];
            if do_replace_all {
                let mut next = tab.content.clone();
                for &(cs, ce, _) in matches.iter().rev() {
                    let bs = next
                        .char_indices()
                        .nth(cs)
                        .map(|(b, _)| b)
                        .unwrap_or(next.len());
                    let be = next
                        .char_indices()
                        .nth(ce)
                        .map(|(b, _)| b)
                        .unwrap_or(next.len());
                    next.replace_range(bs..be, &self.find_replace_query);
                }
                tab.content = next;
                self.find_match_idx = 0;
            } else {
                let (cs, ce, _) = matches[self.find_match_idx];
                let bs = tab
                    .content
                    .char_indices()
                    .nth(cs)
                    .map(|(b, _)| b)
                    .unwrap_or(tab.content.len());
                let be = tab
                    .content
                    .char_indices()
                    .nth(ce)
                    .map(|(b, _)| b)
                    .unwrap_or(tab.content.len());
                tab.content.replace_range(bs..be, &self.find_replace_query);
            }
            tab.cached_line_count = tab.content.split('\n').count().max(1);
            tab.dirty = true;
            tab.last_edit = Some(Instant::now());
            tab.diag_pending = true;
            tab.recompute_git_diffs();
        }
    }

}
