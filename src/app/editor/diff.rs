use crate::app::editor::languages::syntax;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    Rounding, Sense, Stroke, Vec2,
};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum DiffRowKind {
    Same,
    Modified,
    Added,
    Removed,
}

#[derive(Clone)]
pub struct DiffRow {
    pub kind: DiffRowKind,
    pub old_ln: Option<usize>,
    pub new_ln: Option<usize>,
    pub old_text: String,
    pub new_text: String,
}

pub struct DiffView {
    pub path: PathBuf,
    pub title: String,
    pub status: String,
    pub rows: Vec<DiffRow>,
}

impl DiffView {
    pub fn compute(
        path: PathBuf,
        title: String,
        status: String,
        old_content: &str,
        new_content: &str,
    ) -> Self {
        let old_lines: Vec<&str> = if old_content.is_empty() {
            Vec::new()
        } else {
            old_content
                .split('\n')
                .map(|s| s.strip_suffix('\r').unwrap_or(s))
                .collect()
        };
        let new_lines: Vec<&str> = if new_content.is_empty() {
            Vec::new()
        } else {
            new_content
                .split('\n')
                .map(|s| s.strip_suffix('\r').unwrap_or(s))
                .collect()
        };

        let rows = build_side_by_side(&old_lines, &new_lines);
        Self {
            path,
            title,
            status,
            rows,
        }
    }

    /// Renders the full VS Code-style side-by-side Diff View inside the Editor bubble.
    /// Returns `(close_diff, open_file)`.
    pub fn draw(&self, ui: &mut egui::Ui, font_size: f32, root: Option<&Path>) -> (bool, bool) {
        let mut close_diff = false;
        let mut open_file = false;

        // 1. Tab bar header
        let bar_rect = Rect::from_min_size(
            ui.cursor().left_top(),
            Vec2::new(ui.available_width(), 35.0),
        );
        ui.painter().rect_filled(
            bar_rect,
            Rounding {
                nw: 7.0,
                ne: 7.0,
                sw: 0.0,
                se: 0.0,
            },
            theme::BG_TAB_BAR,
        );
        ui.painter().line_segment(
            [bar_rect.left_bottom(), bar_rect.right_bottom()],
            Stroke::new(1.0_f32, theme::BORDER),
        );

        let tab_w = (self.title.len() as f32 * 7.2 + 74.0).clamp(150.0, 340.0);
        let tab_r = Rect::from_min_size(bar_rect.left_top(), Vec2::new(tab_w, 35.0));
        ui.painter().rect_filled(
            tab_r,
            Rounding {
                nw: 7.0,
                ne: 0.0,
                sw: 0.0,
                se: 0.0,
            },
            theme::BG_EDITOR,
        );
        ui.painter().line_segment(
            [tab_r.right_top(), tab_r.right_bottom()],
            Stroke::new(1.0_f32, theme::BORDER),
        );
        icons::draw_file_type_icon(
            ui,
            Pos2::new(tab_r.left() + 15.0, tab_r.center().y),
            &self.path,
        );
        let status_col = match self.status.as_str() {
            "M" => theme::ACCENT_YELLOW,
            "A" | "U" | "??" => theme::ACCENT_GREEN,
            "D" => theme::ACCENT_RED,
            _ => theme::TEXT_PRIMARY,
        };
        ui.painter().text(
            Pos2::new(tab_r.left() + 28.0, tab_r.center().y),
            Align2::LEFT_CENTER,
            &self.title,
            FontId::proportional(12.2),
            status_col,
        );
        ui.painter().text(
            Pos2::new(tab_r.right() - 32.0, tab_r.center().y),
            Align2::CENTER_CENTER,
            &self.status,
            FontId::proportional(10.8),
            status_col,
        );
        let x_rect = Rect::from_center_size(
            Pos2::new(tab_r.right() - 14.0, tab_r.center().y),
            Vec2::splat(18.0),
        );
        let x_resp = ui.interact(x_rect, Id::new("diff_tab_close"), Sense::click());
        if x_resp.hovered() {
            ui.painter()
                .rect_filled(x_rect, Rounding::same(3.0), theme::BG_SELECTED);
        }
        icons::draw_close_x(
            ui,
            x_rect.center(),
            3.8,
            if x_resp.hovered() {
                theme::TEXT_BRIGHT
            } else {
                theme::TEXT_MUTED
            },
        );
        if x_resp.clicked() {
            close_diff = true;
        }

        // Open File button on far right of diff tab bar
        if self.path.is_file() {
            let of_r = Rect::from_center_size(
                Pos2::new(bar_rect.right() - 22.0, bar_rect.center().y),
                Vec2::splat(22.0),
            );
            let of_resp = ui.interact(of_r, Id::new("diff_open_file"), Sense::click());
            if of_resp.hovered() {
                ui.painter()
                    .rect_filled(of_r, Rounding::same(4.0), theme::BG_HOVER);
            }
            icons::draw_explorer_icon(
                ui,
                of_r.center(),
                if of_resp.hovered() {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_MUTED
                },
            );
            if of_resp.on_hover_text("Open File in Editor").clicked() {
                open_file = true;
            }
        }
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 35.0), Sense::hover());

        // 2. Subtle breadcrumb + diff summary header
        let adds = self
            .rows
            .iter()
            .filter(|r| matches!(r.kind, DiffRowKind::Added | DiffRowKind::Modified))
            .count();
        let dels = self
            .rows
            .iter()
            .filter(|r| matches!(r.kind, DiffRowKind::Removed | DiffRowKind::Modified))
            .count();
        let has_syntax = syntax::detect_language(&self.path) != syntax::Language::Plain;
        let rel_parts: Vec<String> = if let Some(r) = root {
            self.path
                .strip_prefix(r)
                .ok()
                .map(|p| {
                    p.components()
                        .map(|c| c.as_os_str().to_string_lossy().to_string())
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let breadcrumb = if !rel_parts.is_empty() {
            rel_parts.join("  >  ")
        } else {
            self.path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        };
        Frame::none()
            .inner_margin(Margin::symmetric(14.0, 4.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(breadcrumb)
                            .size(11.6)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("+{adds}"))
                            .size(11.2)
                            .color(theme::ACCENT_GREEN),
                    );
                    ui.label(
                        RichText::new(format!("-{dels}"))
                            .size(11.2)
                            .color(theme::ACCENT_RED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Original  |  Modified")
                                .size(10.8)
                                .color(theme::TEXT_DIM),
                        );
                    });
                });
            });

        // 3. Synchronized Side-by-Side Diff Content
        let line_h = font_size * 1.5;
        let mono = FontId::monospace(font_size);
        let glyph_w = ui
            .fonts(|f| f.glyph_width(&mono, 'M'))
            .max(font_size * 0.55);

        let bg_del_line = Color32::from_rgba_unmultiplied(150, 42, 34, 68);
        let bg_add_line = Color32::from_rgba_unmultiplied(136, 152, 86, 54);
        let bg_del_char = Color32::from_rgba_unmultiplied(215, 62, 54, 128);
        let bg_add_char = Color32::from_rgba_unmultiplied(148, 178, 86, 110);

        let has_changes = adds > 0 || dels > 0;
        Frame::none()
            .inner_margin(Margin {
                left: 0.0,
                right: 2.0,
                top: 0.0,
                bottom: 6.0,
            })
            .show(ui, |ui| {
                if !has_changes && self.rows.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("No differences found")
                                .size(13.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("diff_vertical_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let total_w = ui.available_width();
                        let divider_w = 18.0_f32;
                        let side_w = ((total_w - divider_w) * 0.5).floor().max(80.0);
                        let gutter_w = 42.0;

                        for row in &self.rows {
                            let (rr, _) =
                                ui.allocate_exact_size(Vec2::new(total_w, line_h), Sense::hover());
                            let left_r =
                                Rect::from_min_size(rr.left_top(), Vec2::new(side_w, line_h));
                            let mid_r = Rect::from_min_size(
                                Pos2::new(left_r.right(), rr.top()),
                                Vec2::new(divider_w, line_h),
                            );
                            let right_r = Rect::from_min_size(
                                Pos2::new(mid_r.right(), rr.top()),
                                Vec2::new((total_w - side_w - divider_w).max(0.0), line_h),
                            );

                            // Background shading
                            match row.kind {
                                DiffRowKind::Same => {}
                                DiffRowKind::Removed => {
                                    ui.painter()
                                        .rect_filled(left_r, Rounding::ZERO, bg_del_line);
                                }
                                DiffRowKind::Added => {
                                    ui.painter()
                                        .rect_filled(right_r, Rounding::ZERO, bg_add_line);
                                }
                                DiffRowKind::Modified => {
                                    ui.painter()
                                        .rect_filled(left_r, Rounding::ZERO, bg_del_line);
                                    ui.painter()
                                        .rect_filled(right_r, Rounding::ZERO, bg_add_line);
                                }
                            }

                            // Center VS Code-style gutter strip between Original and Modified
                            ui.painter().line_segment(
                                [mid_r.left_top(), mid_r.left_bottom()],
                                Stroke::new(1.0_f32, theme::BORDER),
                            );
                            ui.painter().line_segment(
                                [mid_r.right_top(), mid_r.right_bottom()],
                                Stroke::new(1.0_f32, theme::BORDER),
                            );
                            if matches!(row.kind, DiffRowKind::Modified) {
                                icons::draw_arrow_right_small(
                                    ui,
                                    mid_r.center(),
                                    theme::TEXT_MUTED,
                                );
                            }

                            // Left pane (Original)
                            if let Some(ln) = row.old_ln {
                                ui.painter().text(
                                    Pos2::new(left_r.left() + gutter_w - 16.0, left_r.center().y),
                                    Align2::RIGHT_CENTER,
                                    ln.to_string(),
                                    FontId::monospace(font_size - 1.0),
                                    theme::TEXT_DIM,
                                );
                            }
                            if matches!(row.kind, DiffRowKind::Removed | DiffRowKind::Modified) {
                                ui.painter().text(
                                    Pos2::new(left_r.left() + gutter_w - 7.0, left_r.center().y),
                                    Align2::CENTER_CENTER,
                                    "-",
                                    mono.clone(),
                                    theme::ACCENT_RED,
                                );
                            }

                            // Right pane (Modified)
                            if let Some(ln) = row.new_ln {
                                ui.painter().text(
                                    Pos2::new(right_r.left() + gutter_w - 16.0, right_r.center().y),
                                    Align2::RIGHT_CENTER,
                                    ln.to_string(),
                                    FontId::monospace(font_size - 1.0),
                                    theme::TEXT_DIM,
                                );
                            }
                            if matches!(row.kind, DiffRowKind::Added | DiffRowKind::Modified) {
                                ui.painter().text(
                                    Pos2::new(right_r.left() + gutter_w - 7.0, right_r.center().y),
                                    Align2::CENTER_CENTER,
                                    "+",
                                    mono.clone(),
                                    theme::ACCENT_GREEN,
                                );
                            }

                            // Inline char-level highlight on modified lines (like print(A+B) vs print(A-B))
                            let l_clip = left_r.intersect(ui.clip_rect());
                            let r_clip = right_r.intersect(ui.clip_rect());
                            if matches!(row.kind, DiffRowKind::Modified) {
                                if let Some((s, oe, ne)) =
                                    inline_diff_span(&row.old_text, &row.new_text)
                                {
                                    if oe > s {
                                        let hx =
                                            left_r.left() + gutter_w + 4.0 + s as f32 * glyph_w;
                                        let hw = ((oe - s) as f32 * glyph_w).max(4.0);
                                        ui.painter().with_clip_rect(l_clip).rect_filled(
                                            Rect::from_min_size(
                                                Pos2::new(hx, left_r.top() + 1.0),
                                                Vec2::new(hw, line_h - 2.0),
                                            ),
                                            Rounding::same(1.5),
                                            bg_del_char,
                                        );
                                    }
                                    if ne > s {
                                        let hx =
                                            right_r.left() + gutter_w + 4.0 + s as f32 * glyph_w;
                                        let hw = ((ne - s) as f32 * glyph_w).max(4.0);
                                        ui.painter().with_clip_rect(r_clip).rect_filled(
                                            Rect::from_min_size(
                                                Pos2::new(hx, right_r.top() + 1.0),
                                                Vec2::new(hw, line_h - 2.0),
                                            ),
                                            Rounding::same(1.5),
                                            bg_add_char,
                                        );
                                    }
                                }
                            }

                            // Syntax-highlighted text clipped cleanly per pane
                            let text_y = (rr.center().y - font_size * 0.62).max(rr.top());
                            if !row.old_text.is_empty() {
                                if has_syntax {
                                    let job = syntax::highlight_code_for(
                                        &self.path,
                                        &row.old_text,
                                        font_size,
                                        f32::INFINITY,
                                    );
                                    let galley = ui.fonts(|f| f.layout_job(job));
                                    ui.painter().with_clip_rect(l_clip).galley(
                                        Pos2::new(left_r.left() + gutter_w + 4.0, text_y),
                                        galley,
                                        theme::TEXT_PRIMARY,
                                    );
                                } else {
                                    ui.painter().with_clip_rect(l_clip).text(
                                        Pos2::new(
                                            left_r.left() + gutter_w + 4.0,
                                            left_r.center().y,
                                        ),
                                        Align2::LEFT_CENTER,
                                        &row.old_text,
                                        mono.clone(),
                                        theme::TEXT_PRIMARY,
                                    );
                                }
                            }
                            if !row.new_text.is_empty() {
                                if has_syntax {
                                    let job = syntax::highlight_code_for(
                                        &self.path,
                                        &row.new_text,
                                        font_size,
                                        f32::INFINITY,
                                    );
                                    let galley = ui.fonts(|f| f.layout_job(job));
                                    ui.painter().with_clip_rect(r_clip).galley(
                                        Pos2::new(right_r.left() + gutter_w + 4.0, text_y),
                                        galley,
                                        theme::TEXT_PRIMARY,
                                    );
                                } else {
                                    ui.painter().with_clip_rect(r_clip).text(
                                        Pos2::new(
                                            right_r.left() + gutter_w + 4.0,
                                            right_r.center().y,
                                        ),
                                        Align2::LEFT_CENTER,
                                        &row.new_text,
                                        mono.clone(),
                                        theme::TEXT_PRIMARY,
                                    );
                                }
                            }
                        }
                    });
            });

        (close_diff, open_file)
    }
}

fn inline_diff_span(old: &str, new: &str) -> Option<(usize, usize, usize)> {
    let o: Vec<char> = old.chars().collect();
    let n: Vec<char> = new.chars().collect();
    let mut prefix = 0;
    while prefix < o.len() && prefix < n.len() && o[prefix] == n[prefix] {
        prefix += 1;
    }
    let mut o_end = o.len();
    let mut n_end = n.len();
    while o_end > prefix && n_end > prefix && o[o_end - 1] == n[n_end - 1] {
        o_end -= 1;
        n_end -= 1;
    }
    if prefix == o_end && prefix == n_end {
        None
    } else {
        Some((prefix, o_end, n_end))
    }
}

fn build_side_by_side(old: &[&str], new: &[&str]) -> Vec<DiffRow> {
    let m = old.len();
    let n = new.len();

    // Fast path when one side is completely empty (e.g. new/untracked file)
    if m == 0 {
        return new
            .iter()
            .enumerate()
            .map(|(j, t)| DiffRow {
                kind: DiffRowKind::Added,
                old_ln: None,
                new_ln: Some(j + 1),
                old_text: String::new(),
                new_text: (*t).to_string(),
            })
            .collect();
    }
    if n == 0 {
        return old
            .iter()
            .enumerate()
            .map(|(i, t)| DiffRow {
                kind: DiffRowKind::Removed,
                old_ln: Some(i + 1),
                new_ln: None,
                old_text: (*t).to_string(),
                new_text: String::new(),
            })
            .collect();
    }

    // Trim common prefix and suffix before LCS so large files with small edits stay accurate.
    let mut prefix = 0usize;
    while prefix < m && prefix < n && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix < (m - prefix)
        && suffix < (n - prefix)
        && old[m - 1 - suffix] == new[n - 1 - suffix]
    {
        suffix += 1;
    }
    let mid_old = &old[prefix..m - suffix];
    let mid_new = &new[prefix..n - suffix];
    let mm = mid_old.len();
    let nn = mid_new.len();

    let mut rows = Vec::with_capacity(m.max(n));
    for i in 0..prefix {
        rows.push(DiffRow {
            kind: DiffRowKind::Same,
            old_ln: Some(i + 1),
            new_ln: Some(i + 1),
            old_text: old[i].to_string(),
            new_text: new[i].to_string(),
        });
    }

    // Standard LCS alignment (capped for huge changed regions)
    if mm.saturating_mul(nn) > 250_000 {
        let max_len = mm.max(nn);
        for i in 0..max_len {
            let o = mid_old.get(i).copied();
            let nw = mid_new.get(i).copied();
            let kind = match (o, nw) {
                (Some(a), Some(b)) if a == b => DiffRowKind::Same,
                (Some(_), Some(_)) => DiffRowKind::Modified,
                (None, Some(_)) => DiffRowKind::Added,
                (Some(_), None) => DiffRowKind::Removed,
                (None, None) => DiffRowKind::Same,
            };
            rows.push(DiffRow {
                kind,
                old_ln: o.map(|_| prefix + i + 1),
                new_ln: nw.map(|_| prefix + i + 1),
                old_text: o.unwrap_or("").to_string(),
                new_text: nw.unwrap_or("").to_string(),
            });
        }
    } else if mm > 0 || nn > 0 {
        let stride = nn + 1;
        let mut dp = vec![0u32; (mm + 1) * stride];
        for i in (0..mm).rev() {
            for j in (0..nn).rev() {
                dp[i * stride + j] = if mid_old[i] == mid_new[j] {
                    dp[(i + 1) * stride + j + 1] + 1
                } else {
                    dp[(i + 1) * stride + j].max(dp[i * stride + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < mm || j < nn {
            if i < mm && j < nn && mid_old[i] == mid_new[j] {
                rows.push(DiffRow {
                    kind: DiffRowKind::Same,
                    old_ln: Some(prefix + i + 1),
                    new_ln: Some(prefix + j + 1),
                    old_text: mid_old[i].to_string(),
                    new_text: mid_new[j].to_string(),
                });
                i += 1;
                j += 1;
            } else if i < mm && j < nn && dp[(i + 1) * stride + j] == dp[i * stride + j + 1] {
                rows.push(DiffRow {
                    kind: DiffRowKind::Modified,
                    old_ln: Some(prefix + i + 1),
                    new_ln: Some(prefix + j + 1),
                    old_text: mid_old[i].to_string(),
                    new_text: mid_new[j].to_string(),
                });
                i += 1;
                j += 1;
            } else if i < mm && (j == nn || dp[(i + 1) * stride + j] >= dp[i * stride + j + 1]) {
                rows.push(DiffRow {
                    kind: DiffRowKind::Removed,
                    old_ln: Some(prefix + i + 1),
                    new_ln: None,
                    old_text: mid_old[i].to_string(),
                    new_text: String::new(),
                });
                i += 1;
            } else {
                rows.push(DiffRow {
                    kind: DiffRowKind::Added,
                    old_ln: None,
                    new_ln: Some(prefix + j + 1),
                    old_text: String::new(),
                    new_text: mid_new[j].to_string(),
                });
                j += 1;
            }
        }
    }

    for k in 0..suffix {
        let oi = m - suffix + k;
        let ni = n - suffix + k;
        rows.push(DiffRow {
            kind: DiffRowKind::Same,
            old_ln: Some(oi + 1),
            new_ln: Some(ni + 1),
            old_text: old[oi].to_string(),
            new_text: new[ni].to_string(),
        });
    }
    rows
}
