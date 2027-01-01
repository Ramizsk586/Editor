use super::{
    diff_add_bg, diff_add_border, diff_add_solid, diff_del_bg, diff_del_border,
    diff_del_solid, ChunkAnimState, ChunkStatus, FileReview, ReviewManager,
    ReviewPhase,
};
use crate::app::editor::languages::syntax;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    Rounding, Sense, Stroke, Vec2,
};
use std::path::PathBuf;

pub enum ReviewUiAction {
    AcceptChunk(usize),
    RejectChunk(usize),
    AcceptAll(PathBuf),
    RejectAll(PathBuf),
    AcceptAllFiles,
    RejectAllFiles,
    SkipAnimation,
    StopAnimation,
    PrevChunk,
    NextChunk,
    OpenFile(PathBuf),
    RestoreCheckpoint(u64),
}

/// Renders the inline pending-review / writing-animation view inside the editor column.
///
/// Design matches the spec strictly:
/// - Unchanged lines: plain syntax-highlighted code, NO highlight, NO flicker, NO retyping.
/// - Consecutive deleted lines share **one continuous red box** with one outer border & `-` in gutter.
/// - Consecutive added lines share **one continuous green box** with one outer border & `+` in gutter.
/// - Adjacent red + green = ONE chunk with ONE `[Accept]` `[Reject]` pair.
/// - Deleted lines are read-only ghost lines (never saved or copied as part of the file).
/// - Scrollbar/gutter mirror marks for unresolved chunks.
#[allow(clippy::too_many_arguments)]
pub fn draw_editor_review(
    ui: &mut egui::Ui,
    review: &mut FileReview,
    manager: &ReviewManager,
    code_area_rect: Rect,
    gutter_w: f32,
    line_height: f32,
    font_size: f32,
    show_ln: bool,
    intensity: f32,
    accent: Color32,
) -> Vec<ReviewUiAction> {
    let mut actions = Vec::new();
    let pal = theme::palette();
    let is_light = pal.is_light;
    let add_bg = diff_add_bg(intensity);
    let add_br = diff_add_border(intensity);
    let del_bg = diff_del_bg(intensity);
    let del_br = diff_del_border(intensity);
    let add_fg = diff_add_solid(is_light);
    let del_fg = diff_del_solid(is_light);
    let text_col = if is_light {
        Color32::from_rgb(24, 24, 27)
    } else {
        Color32::from_rgb(236, 236, 232)
    };
    let bar_h = 38.0;
    let header_extra = if review.conflict_warning.is_some() {
        24.0
    } else {
        0.0
    };

    // 1. Optional conflict warning banner
    if let Some(w) = &review.conflict_warning {
        let banner_bg =
            Color32::from_rgba_unmultiplied(245, 158, 11, if is_light { 34 } else { 42 });
        Frame::none()
            .fill(banner_bg)
            .inner_margin(Margin::symmetric(12.0, 4.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("⚠ Conflict warning: {w}"))
                        .size(11.2)
                        .color(text_col),
                );
            });
    }

    // Reserve space at bottom for the floating review bar
    let scroll_h = (code_area_rect.height() - bar_h - header_extra - 8.0).max(80.0);
    let box_w = (code_area_rect.width() - gutter_w - 28.0).max(180.0);
    let mut scroll_to_y: Option<f32> = None;

    let scroll_area = egui::ScrollArea::both()
        .id_salt(("ai_review_scroll", &review.path))
        .max_height(scroll_h)
        .auto_shrink([false, false]);

    // Detect manual user scroll during animation and stop auto-scrolling.
    let manual_scroll = ui.input(|i| {
        i.raw_scroll_delta.y.abs() > 1.0 || i.raw_scroll_delta.x.abs() > 1.0
    });
    if review.phase == ReviewPhase::Animating && manual_scroll {
        review.anim_user_scrolled = true;
        review.anim_scroll_target_line = None;
    }

    let mut chunk_track_marks: Vec<(f32, Color32)> = Vec::new();
    let mut est_total_lines = review.base_lines.len().max(1);
    for c in &review.chunks {
        if !c.is_resolved() {
            est_total_lines += c.new_lines.len();
        }
    }

    let scroll_out = scroll_area.show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let top_y = ui.cursor().top();
        let mut cur = 0usize;
        let mut display_ln = 1usize;
        let mut pending_hover_btns: Vec<(usize, Rect, f32)> = Vec::new();
        let hover_pos = ui.input(|i| i.pointer.hover_pos());

        let render_plain_line = |ui: &mut egui::Ui, ln: usize, line: &str| {
            let (row_r, _) = ui.allocate_exact_size(
                Vec2::new(gutter_w + box_w + 14.0, line_height),
                Sense::hover(),
            );
            if show_ln {
                ui.painter().text(
                    Pos2::new(row_r.left() + gutter_w - 18.0, row_r.center().y),
                    Align2::RIGHT_CENTER,
                    ln.to_string(),
                    FontId::monospace(font_size - 0.8),
                    theme::TEXT_DIM,
                );
            }
            let job = syntax::highlight_code_for(&review.path, line, font_size, f32::INFINITY);
            let galley = ui.fonts(|f| f.layout_job(job));
            ui.painter()
                .galley(Pos2::new(row_r.left() + gutter_w + 8.0, row_r.top() + (line_height - galley.size().y) * 0.5), galley, text_col);
        };

        for (c_idx, chunk) in review.chunks.iter().enumerate() {
            let anchor = chunk.anchor_line.min(review.base_lines.len());
            // Render unchanged lines before this chunk
            while cur < anchor {
                render_plain_line(ui, display_ln, &review.base_lines[cur]);
                cur += 1;
                display_ln += 1;
            }

            let old_end = (anchor + chunk.old_lines.len()).min(review.base_lines.len());
            match chunk.status {
                ChunkStatus::Accepted => {
                    // Accepted: new code stays, NO highlight, NO ghost lines!
                    for nl in &chunk.new_lines {
                        render_plain_line(ui, display_ln, nl);
                        display_ln += 1;
                    }
                    cur = old_end;
                }
                ChunkStatus::Rejected => {
                    // Rejected: original lines stay, NO highlight!
                    while cur < old_end {
                        render_plain_line(ui, display_ln, &review.base_lines[cur]);
                        cur += 1;
                        display_ln += 1;
                    }
                }
                ChunkStatus::Pending => {
                    let is_active = c_idx == review.active_chunk_idx;
                    let chunk_top_y = ui.cursor().top();
                    if (review.phase == ReviewPhase::Pending && is_active && review.anim_scroll_target_line.is_some())
                        || (review.phase == ReviewPhase::Animating
                            && review.anim_scroll_target_line == Some(chunk.anchor_line)
                            && !review.anim_user_scrolled)
                    {
                        scroll_to_y = Some((chunk_top_y - top_y - 60.0).max(0.0));
                    }

                    // Determine visible lines according to animation state
                    let show_old = !chunk.old_lines.is_empty();
                    let visible_new_lines = visible_new_slice(&chunk.new_lines, chunk.anim_state, chunk.shown_chars);

                    // Record scrollbar mark fraction
                    let frac = (display_ln as f32 / est_total_lines as f32).clamp(0.0, 1.0);
                    chunk_track_marks.push((
                        frac,
                        if !chunk.new_lines.is_empty() { add_fg } else { del_fg },
                    ));

                    // --- RED BOX (all consecutive deleted ghost lines share ONE continuous box) ---
                    let mut first_box_top: Option<f32> = None;
                    if show_old {
                        let highlight_red = chunk.anim_state != ChunkAnimState::Waiting
                            || review.phase != ReviewPhase::Animating;
                        let count = chunk.old_lines.len();
                        let total_h = count as f32 * line_height;
                        let (full_r, _) = ui.allocate_exact_size(
                            Vec2::new(gutter_w + box_w + 14.0, total_h),
                            Sense::hover(),
                        );
                        let box_r = Rect::from_min_max(
                            Pos2::new(full_r.left() + gutter_w + 2.0, full_r.top()),
                            Pos2::new(full_r.left() + gutter_w + 2.0 + box_w, full_r.bottom()),
                        );
                        first_box_top = Some(box_r.top());

                        if highlight_red {
                            let br_w = if is_active { 1.4_f32 } else { 1.0_f32 };
                            let draw_r = box_r.shrink(br_w * 0.5);
                            ui.painter().rect_filled(draw_r, Rounding::same(3.0), del_bg);
                            ui.painter().rect_stroke(draw_r, Rounding::same(3.0), Stroke::new(br_w, del_br));
                            // Gutter bar
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(full_r.left() + gutter_w - 4.0, full_r.top()),
                                    Vec2::new(3.0, total_h),
                                ),
                                Rounding::ZERO,
                                del_fg,
                            );
                        }

                        for (i, ol) in chunk.old_lines.iter().enumerate() {
                            let ly = full_r.top() + i as f32 * line_height;
                            if highlight_red {
                                // `-` gutter sign so color is not the only clue
                                ui.painter().text(
                                    Pos2::new(full_r.left() + gutter_w - 13.0, ly + line_height * 0.5),
                                    Align2::CENTER_CENTER,
                                    "-",
                                    FontId::monospace(font_size - 0.5),
                                    del_fg,
                                );
                            } else if show_ln {
                                ui.painter().text(
                                    Pos2::new(full_r.left() + gutter_w - 18.0, ly + line_height * 0.5),
                                    Align2::RIGHT_CENTER,
                                    (display_ln + i).to_string(),
                                    FontId::monospace(font_size - 0.8),
                                    theme::TEXT_DIM,
                                );
                            }
                            let job = syntax::highlight_code_for(&review.path, ol, font_size, f32::INFINITY);
                            let galley = ui.fonts(|f| f.layout_job(job));
                            let g_col = if highlight_red {
                                text_col.gamma_multiply(0.88)
                            } else {
                                text_col
                            };
                            ui.painter().galley(
                                Pos2::new(box_r.left() + 6.0, ly + (line_height - galley.size().y) * 0.5),
                                galley,
                                g_col,
                            );
                        }
                    }

                    // --- GREEN BOX (all consecutive added/replacement lines share ONE continuous box) ---
                    if !visible_new_lines.is_empty() {
                        let count = visible_new_lines.len();
                        let total_h = count as f32 * line_height;
                        let (full_r, _) = ui.allocate_exact_size(
                            Vec2::new(gutter_w + box_w + 14.0, total_h),
                            Sense::hover(),
                        );
                        let box_r = Rect::from_min_max(
                            Pos2::new(full_r.left() + gutter_w + 2.0, full_r.top()),
                            Pos2::new(full_r.left() + gutter_w + 2.0 + box_w, full_r.bottom()),
                        );
                        if first_box_top.is_none() {
                            first_box_top = Some(box_r.top());
                        }
                        let br_w = if is_active { 1.4_f32 } else { 1.0_f32 };
                        let draw_r = box_r.shrink(br_w * 0.5);
                        ui.painter().rect_filled(draw_r, Rounding::same(3.0), add_bg);
                        ui.painter().rect_stroke(draw_r, Rounding::same(3.0), Stroke::new(br_w, add_br));
                        // Gutter bar
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(full_r.left() + gutter_w - 4.0, full_r.top()),
                                Vec2::new(3.0, total_h),
                            ),
                            Rounding::ZERO,
                            add_fg,
                        );
                        for (i, nl) in visible_new_lines.iter().enumerate() {
                            let ly = full_r.top() + i as f32 * line_height;
                            // `+` gutter sign so color is not the only clue
                            ui.painter().text(
                                Pos2::new(full_r.left() + gutter_w - 13.0, ly + line_height * 0.5),
                                Align2::CENTER_CENTER,
                                "+",
                                FontId::monospace(font_size - 0.5),
                                add_fg,
                            );
                            let job = syntax::highlight_code_for(&review.path, nl, font_size, f32::INFINITY);
                            let galley = ui.fonts(|f| f.layout_job(job));
                            ui.painter().galley(
                                Pos2::new(box_r.left() + 6.0, ly + (line_height - galley.size().y) * 0.5),
                                galley,
                                text_col,
                            );
                        }
                        // Blinking caret while typing the last revealed line
                        if review.phase == ReviewPhase::Animating
                            && chunk.anim_state == ChunkAnimState::TypingNew
                        {
                            let last_idx = count - 1;
                            let last_text = &visible_new_lines[last_idx];
                            let job = syntax::highlight_code_for(&review.path, last_text, font_size, f32::INFINITY);
                            let galley = ui.fonts(|f| f.layout_job(job));
                            let cx = box_r.left() + 6.0 + galley.size().x + 1.0;
                            let cy = full_r.top() + last_idx as f32 * line_height + 2.0;
                            ui.painter().rect_filled(
                                Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(2.0, line_height - 4.0)),
                                Rounding::ZERO,
                                add_fg,
                            );
                        }
                    }

                    // --- Inline [Accept] [Reject] buttons shown ONLY on hover ---
                    // Deferred until after all lines are laid out so ui.cursor() never rewinds or overlaps text.
                    let mut chunk_full_h = 0.0_f32;
                    if show_old {
                        chunk_full_h += chunk.old_lines.len() as f32 * line_height;
                    }
                    if !visible_new_lines.is_empty() {
                        chunk_full_h += visible_new_lines.len() as f32 * line_height;
                    }
                    if review.phase == ReviewPhase::Pending {
                        if let Some(btn_y) = first_box_top {
                            let c_rect = Rect::from_min_size(
                                Pos2::new(code_area_rect.left() + gutter_w + 2.0, btn_y),
                                Vec2::new(box_w, chunk_full_h.max(line_height)),
                            );
                            pending_hover_btns.push((chunk.id, c_rect, btn_y));
                        }
                    }

                    cur = old_end;
                    display_ln += chunk.new_lines.len().max(chunk.old_lines.len());
                }
            }
        }

        // Remaining unchanged lines after last chunk
        while cur < review.base_lines.len() {
            render_plain_line(ui, display_ln, &review.base_lines[cur]);
            cur += 1;
            display_ln += 1;
        }
        // Bottom padding so last chunk isn't hidden behind floating bar
        ui.allocate_exact_size(Vec2::new(1.0, 48.0), Sense::hover());

        // Render [Accept] [Reject] buttons ONLY for the chunk currently under the mouse pointer.
        for (cid, c_rect, btn_y) in pending_hover_btns {
            let expanded = c_rect.expand2(Vec2::new(8.0, 2.0));
            if hover_pos.is_some_and(|p| expanded.contains(p)) {
                let btn_area = Rect::from_min_size(
                    Pos2::new(c_rect.right() - 118.0, btn_y + 2.0),
                    Vec2::new(114.0, 20.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(btn_area), |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        let rej_btn = egui::Button::new(
                            RichText::new("Reject").size(10.0).color(text_col),
                        )
                        .fill(Color32::from_rgba_unmultiplied(248, 81, 73, 185))
                        .stroke(Stroke::new(0.8_f32, del_br))
                        .rounding(Rounding::same(4.0));
                        if ui.add_sized([48.0, 18.0], rej_btn).clicked() {
                            actions.push(ReviewUiAction::RejectChunk(cid));
                        }
                        let acc_btn = egui::Button::new(
                            RichText::new("Accept").size(10.0).strong().color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(46, 160, 67))
                        .rounding(Rounding::same(4.0));
                        if ui.add_sized([50.0, 18.0], acc_btn).clicked() {
                            actions.push(ReviewUiAction::AcceptChunk(cid));
                        }
                    });
                });
            }
        }

        if let Some(target_y) = scroll_to_y {
            ui.scroll_to_rect(
                Rect::from_min_size(Pos2::new(0.0, top_y + target_y), Vec2::new(10.0, line_height * 4.0)),
                Some(Align::Center),
            );
            if review.phase == ReviewPhase::Pending {
                review.anim_scroll_target_line = None;
            }
        }
    });

    // Draw green/red chunk marks on the right edge (scrollbar track)
    let track_r = scroll_out.inner_rect;
    for (frac, col) in chunk_track_marks {
        let my = track_r.top() + frac * track_r.height();
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(track_r.right() - 5.0, my - 2.0), Vec2::new(4.0, 4.0)),
            Rounding::same(1.0),
            col,
        );
    }

    // --- 2. Floating Review Control Bar (aligned with highlighted code box) ---
    let box_left = code_area_rect.left() + gutter_w + 2.0;
    let bar_rect = Rect::from_min_size(
        Pos2::new(
            box_left,
            (code_area_rect.bottom() - bar_h - 6.0).max(code_area_rect.top() + 6.0),
        ),
        Vec2::new(box_w, bar_h),
    );
    egui::Area::new(Id::new(("ai_review_floating_bar", &review.path)))
        .order(egui::Order::Foreground)
        .fixed_pos(bar_rect.left_top())
        .show(ui.ctx(), |ui| {
            Frame::none()
                .fill(if is_light {
                    Color32::from_rgb(245, 245, 242)
                } else {
                    Color32::from_rgb(32, 32, 28)
                })
                .stroke(Stroke::new(1.0_f32, pal.border_strong))
                .rounding(Rounding::same(10.0))
                .shadow(egui::Shadow {
                    offset: Vec2::new(0.0, 4.0),
                    blur: 14.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(if is_light { 35 } else { 120 }),
                })
                .inner_margin(Margin::symmetric(12.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                        if review.phase == ReviewPhase::Animating {
                            let idx = (review.anim_chunk_idx + 1).min(review.chunks.len());
                            ui.label(
                                RichText::new(format!(
                                    "Writing chunk {idx} of {}…",
                                    review.chunks.len()
                                ))
                                .size(11.5)
                                .strong()
                                .color(text_col),
                            );
                            let skip_btn = egui::Button::new(
                                RichText::new("Skip (Esc)").size(11.0).color(text_col),
                            )
                            .fill(pal.bg_hover)
                            .rounding(Rounding::same(6.0));
                            if ui.add(skip_btn).clicked() {
                                actions.push(ReviewUiAction::SkipAnimation);
                            }
                            let stop_btn = egui::Button::new(
                                RichText::new("Stop & Reject").size(11.0).color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(207, 34, 46))
                            .rounding(Rounding::same(6.0));
                            if ui.add(stop_btn).clicked() {
                                actions.push(ReviewUiAction::StopAnimation);
                            }
                        } else {
                            let (pos, total) = review.pending_position_counter();
                            let (add_n, rem_n) = review.diff_counts();
                            if ui.small_button("<").on_hover_text("Previous chunk (Shift+F7)").clicked() {
                                actions.push(ReviewUiAction::PrevChunk);
                            }
                            ui.label(
                                RichText::new(format!("{pos} of {total}"))
                                    .size(11.2)
                                    .monospace()
                                    .color(text_col),
                            );
                            if ui.small_button(">").on_hover_text("Next chunk (F7)").clicked() {
                                actions.push(ReviewUiAction::NextChunk);
                            }
                            ui.label(
                                RichText::new(format!("+{add_n} -{rem_n}"))
                                    .size(10.8)
                                    .monospace()
                                    .color(pal.text_muted),
                            );

                            // Multi-file dropdown when more than 1 file has pending changes
                            let all_active = manager.active_reviews();
                            if all_active.len() > 1 {
                                let files_lbl = format!("{} files", all_active.len());
                                ui.menu_button(
                                    RichText::new(files_lbl).size(11.0).color(accent),
                                    |ui| {
                                        for fr in &all_active {
                                            let fn_str = fr
                                                .path
                                                .file_name()
                                                .and_then(|n| n.to_str())
                                                .unwrap_or("file");
                                            let (fa, fr_rem) = fr.diff_counts();
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .selectable_label(
                                                        fr.path == review.path,
                                                        format!("{fn_str}  +{fa} -{fr_rem}"),
                                                    )
                                                    .clicked()
                                                {
                                                    actions.push(ReviewUiAction::OpenFile(fr.path.clone()));
                                                    ui.close_menu();
                                                }
                                                if ui.small_button("OK").on_hover_text("Accept file").clicked() {
                                                    actions.push(ReviewUiAction::AcceptAll(fr.path.clone()));
                                                    ui.close_menu();
                                                }
                                                if ui.small_button("X").on_hover_text("Reject file").clicked() {
                                                    actions.push(ReviewUiAction::RejectAll(fr.path.clone()));
                                                    ui.close_menu();
                                                }
                                            });
                                        }
                                        ui.separator();
                                        ui.horizontal(|ui| {
                                            if ui.small_button("Accept All Files").clicked() {
                                                actions.push(ReviewUiAction::AcceptAllFiles);
                                                ui.close_menu();
                                            }
                                            if ui.small_button("Reject All Files").clicked() {
                                                actions.push(ReviewUiAction::RejectAllFiles);
                                                ui.close_menu();
                                            }
                                        });
                                    },
                                );
                            }

                            // Checkpoint Restore button scoped to the currently reviewed file
                            if let Some(cp) = manager
                                .checkpoints
                                .iter()
                                .rev()
                                .find(|cp| cp.files.iter().any(|(p, _)| p == &review.path))
                            {
                                let cp_btn = egui::Button::new(
                                    RichText::new("Restore").size(10.8).color(pal.text_muted),
                                )
                                .fill(pal.bg_hover)
                                .rounding(Rounding::same(6.0));
                                if ui
                                    .add(cp_btn)
                                    .on_hover_text(format!("Restore checkpoint: {}", cp.label))
                                    .clicked()
                                {
                                    actions.push(ReviewUiAction::RestoreCheckpoint(cp.id));
                                }
                            }

                            let rej_all = egui::Button::new(
                                RichText::new("Reject All").size(11.0).color(text_col),
                            )
                            .fill(Color32::from_rgba_unmultiplied(248, 81, 73, 55))
                            .stroke(Stroke::new(0.8_f32, del_br))
                            .rounding(Rounding::same(6.0));
                            if ui
                                .add(rej_all)
                                .on_hover_text("Reject all chunks (Alt+Shift+N)")
                                .clicked()
                            {
                                actions.push(ReviewUiAction::RejectAll(review.path.clone()));
                            }
                            let acc_all = egui::Button::new(
                                RichText::new("Accept All").size(11.0).strong().color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(46, 160, 67))
                            .rounding(Rounding::same(6.0));
                            if ui
                                .add(acc_all)
                                .on_hover_text("Accept all chunks (Alt+Shift+Y)")
                                .clicked()
                            {
                                actions.push(ReviewUiAction::AcceptAll(review.path.clone()));
                            }
                        }
                    });
                });
        });

    actions
}

fn visible_new_slice(lines: &[String], state: ChunkAnimState, shown_chars: usize) -> Vec<String> {
    if lines.is_empty() {
        return Vec::new();
    }
    match state {
        ChunkAnimState::Waiting | ChunkAnimState::ShowingOld => Vec::new(),
        ChunkAnimState::Done => lines.to_vec(),
        ChunkAnimState::TypingNew => {
            let mut rem = shown_chars;
            let mut out = Vec::new();
            for line in lines {
                if rem == 0 {
                    break;
                }
                let len = line.chars().count();
                if rem >= len {
                    out.push(line.clone());
                    rem = rem.saturating_sub(len + 1);
                } else {
                    out.push(line.chars().take(rem).collect());
                    break;
                }
            }
            out
        }
    }
}
