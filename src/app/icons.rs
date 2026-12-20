use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::TAU;
use std::path::Path;

pub fn draw_app_badge(ui: &egui::Ui, center: Pos2, size: f32) {
    let p = ui.painter();
    let r = size * 0.18;
    p.rect_filled(
        Rect::from_center_size(center, Vec2::splat(size)),
        Rounding::same(r),
        Color32::from_rgb(35, 52, 74),
    );
    let half = size * 0.5;
    let left = center.x - half * 0.48;
    let right = center.x + half * 0.50;
    let top = center.y - half * 0.50;
    let bottom = center.y + half * 0.50;
    let t = (size * 0.14).max(1.5);
    let accent = Color32::from_rgb(56, 189, 248);
    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + t, bottom)),
        Rounding::same(0.8),
        accent,
    );
    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, top + t)),
        Rounding::same(0.8),
        accent,
    );
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(left, center.y - t * 0.5),
            Pos2::new(right - t * 0.55, center.y + t * 0.5),
        ),
        Rounding::same(0.8),
        accent,
    );
    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, bottom - t), Pos2::new(right, bottom)),
        Rounding::same(0.8),
        accent,
    );
}

pub fn draw_watermark_logo(ui: &egui::Ui, center: Pos2, size: f32, bg: Color32, fg: Color32) {
    let p = ui.painter();
    let half = size * 0.5;
    let outer = Rect::from_center_size(center, Vec2::splat(size));
    p.rect_filled(outer, Rounding::same(size * 0.16), fg);

    let left = center.x - half * 0.46;
    let right = center.x + half * 0.48;
    let top = center.y - half * 0.48;
    let bottom = center.y + half * 0.48;
    let thick = size * 0.135;
    let cr = Rounding::same(4.0);

    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + thick, bottom)),
        cr,
        bg,
    );
    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, top + thick)),
        cr,
        bg,
    );
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(left, center.y - thick * 0.5),
            Pos2::new(right - thick * 0.55, center.y + thick * 0.5),
        ),
        cr,
        bg,
    );
    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, bottom - thick), Pos2::new(right, bottom)),
        cr,
        bg,
    );
}

pub fn draw_explorer_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    // Back sheet (L-shape peeking bottom-right)
    let b = Rect::from_center_size(center + Vec2::new(2.2, 2.2), Vec2::new(12.0, 14.5));
    p.line_segment([Pos2::new(b.left() + 3.0, b.bottom()), b.right_bottom()], s);
    p.line_segment([b.right_bottom(), Pos2::new(b.right(), b.top() + 3.0)], s);
    // Front sheet with folded corner
    let f = Rect::from_center_size(center + Vec2::new(-2.0, -2.0), Vec2::new(11.5, 14.0));
    let fold = 3.5;
    let pts = [
        f.left_top(),
        Pos2::new(f.right() - fold, f.top()),
        Pos2::new(f.right(), f.top() + fold),
        f.right_bottom(),
        f.left_bottom(),
        f.left_top(),
    ];
    for w in pts.windows(2) {
        p.line_segment([w[0], w[1]], s);
    }
    p.line_segment(
        [
            Pos2::new(f.right() - fold, f.top()),
            Pos2::new(f.right() - fold, f.top() + fold),
        ],
        s,
    );
    p.line_segment(
        [
            Pos2::new(f.right() - fold, f.top() + fold),
            Pos2::new(f.right(), f.top() + fold),
        ],
        s,
    );
}

pub fn draw_search_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.4_f32, color);
    let c = center + Vec2::new(-2.0, -2.0);
    p.circle_stroke(c, 5.8, s);
    p.line_segment([c + Vec2::new(4.1, 4.1), center + Vec2::new(7.4, 7.4)], s);
}

pub fn draw_git_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    let tl = center + Vec2::new(-4.5, -6.0);
    let bl = center + Vec2::new(-4.5, 6.0);
    let tr = center + Vec2::new(4.8, -2.5);
    p.line_segment([tl + Vec2::new(0.0, 2.2), bl - Vec2::new(0.0, 2.2)], s);
    p.line_segment([bl + Vec2::new(1.7, -1.6), tr + Vec2::new(-1.2, 2.0)], s);
    p.circle_stroke(tl, 2.2, s);
    p.circle_stroke(bl, 2.2, s);
    p.circle_stroke(tr, 2.2, s);
}

pub fn draw_python_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    // Upper blue snake body (outlined in activity bar)
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(-1.5, -3.5), Vec2::new(9.5, 6.5)),
        Rounding::same(2.6),
        s,
    );
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(1.5, 3.5), Vec2::new(9.5, 6.5)),
        Rounding::same(2.6),
        s,
    );
    p.line_segment(
        [center + Vec2::new(-6.0, 0.0), center + Vec2::new(6.0, 0.0)],
        Stroke::new(1.2_f32, color),
    );
    p.circle_filled(center + Vec2::new(-3.2, -4.4), 0.9, color);
    p.circle_filled(center + Vec2::new(3.2, 4.4), 0.9, color);
}

pub fn draw_settings_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    let teeth = 8;
    let r_in = 5.4_f32;
    let r_out = 7.7_f32;
    for i in 0..teeth {
        let a = i as f32 * TAU / teeth as f32;
        let a_next = (i + 1) as f32 * TAU / teeth as f32;
        let da = 0.14_f32;
        let pt = |r: f32, ang: f32| center + Vec2::new(ang.cos() * r, ang.sin() * r);
        p.line_segment([pt(r_in, a - da), pt(r_out, a - da * 0.7)], s);
        p.line_segment([pt(r_out, a - da * 0.7), pt(r_out, a + da * 0.7)], s);
        p.line_segment([pt(r_out, a + da * 0.7), pt(r_in, a + da)], s);
        p.line_segment([pt(r_in, a + da), pt(r_in, a_next - da)], s);
    }
    p.circle_stroke(center, 2.7, s);
}

pub fn draw_chevron(ui: &egui::Ui, center: Pos2, expanded: bool, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    if expanded {
        p.line_segment(
            [center + Vec2::new(-3.6, -1.8), center + Vec2::new(0.0, 2.0)],
            s,
        );
        p.line_segment(
            [center + Vec2::new(0.0, 2.0), center + Vec2::new(3.6, -1.8)],
            s,
        );
    } else {
        p.line_segment(
            [center + Vec2::new(-1.8, -3.6), center + Vec2::new(2.0, 0.0)],
            s,
        );
        p.line_segment(
            [center + Vec2::new(2.0, 0.0), center + Vec2::new(-1.8, 3.6)],
            s,
        );
    }
}

pub fn draw_close_x(ui: &egui::Ui, center: Pos2, r: f32, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    p.line_segment([center + Vec2::new(-r, -r), center + Vec2::new(r, r)], s);
    p.line_segment([center + Vec2::new(-r, r), center + Vec2::new(r, -r)], s);
}

pub fn draw_minimize(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    p.line_segment(
        [center + Vec2::new(-5.0, 0.5), center + Vec2::new(5.0, 0.5)],
        Stroke::new(1.2_f32, color),
    );
}

pub fn draw_maximize(ui: &egui::Ui, center: Pos2, maximized: bool, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    if maximized {
        p.rect_stroke(
            Rect::from_center_size(center + Vec2::new(-1.2, 1.2), Vec2::splat(7.6)),
            Rounding::same(1.5),
            s,
        );
        let b = Rect::from_center_size(center + Vec2::new(1.4, -1.4), Vec2::splat(7.6));
        p.line_segment([Pos2::new(b.left() + 1.0, b.top()), Pos2::new(b.right() - 1.5, b.top())], s);
        p.line_segment([Pos2::new(b.right(), b.top() + 1.5), Pos2::new(b.right(), b.bottom() - 1.0)], s);
    } else {
        p.rect_stroke(
            Rect::from_center_size(center, Vec2::splat(9.5)),
            Rounding::same(1.8),
            s,
        );
    }
}

pub fn draw_sidebar_toggle_icon(ui: &egui::Ui, center: Pos2, active: bool, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    let r = Rect::from_center_size(center, Vec2::new(14.5, 12.5));
    p.rect_stroke(r, Rounding::same(2.4), s);
    let split = r.left() + 6.0;
    if active {
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(r.left() + 0.8, r.top() + 0.8),
                Pos2::new(split, r.bottom() - 0.8),
            ),
            Rounding {
                nw: 1.8,
                ne: 0.0,
                sw: 1.8,
                se: 0.0,
            },
            color,
        );
    } else {
        p.line_segment([Pos2::new(split, r.top() + 0.5), Pos2::new(split, r.bottom() - 0.5)], s);
    }
}

pub fn draw_panel_toggle_icon(ui: &egui::Ui, center: Pos2, active: bool, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    let r = Rect::from_center_size(center, Vec2::new(14.5, 12.5));
    p.rect_stroke(r, Rounding::same(2.4), s);
    let split = r.right() - 6.0;
    if active {
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(split, r.top() + 0.8),
                Pos2::new(r.right() - 0.8, r.bottom() - 0.8),
            ),
            Rounding {
                nw: 0.0,
                ne: 1.8,
                sw: 0.0,
                se: 1.8,
            },
            color,
        );
    } else {
        p.line_segment([Pos2::new(split, r.top() + 0.5), Pos2::new(split, r.bottom() - 0.5)], s);
    }
}

pub fn draw_play_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    let a = center + Vec2::new(-3.0, -4.5);
    let b = center + Vec2::new(4.2, 0.0);
    let c = center + Vec2::new(-3.0, 4.5);
    p.line_segment([a, b], s);
    p.line_segment([b, c], s);
    p.line_segment([c, a], s);
}

pub fn draw_toolbar_new_file(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(-0.5, 0.0), Vec2::new(9.5, 11.5)),
        Rounding::same(1.0),
        s,
    );
    p.line_segment([center + Vec2::new(-2.8, 0.5), center + Vec2::new(1.8, 0.5)], s);
    p.line_segment([center + Vec2::new(-0.5, -1.8), center + Vec2::new(-0.5, 2.8)], s);
}

pub fn draw_toolbar_new_folder(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    let r = Rect::from_center_size(center + Vec2::new(0.0, 1.0), Vec2::new(12.0, 9.0));
    p.rect_stroke(r, Rounding::same(1.0), s);
    p.line_segment(
        [
            Pos2::new(r.left() + 0.5, r.top() - 1.5),
            Pos2::new(r.left() + 5.0, r.top() - 1.5),
        ],
        s,
    );
    p.line_segment([center + Vec2::new(-2.0, 1.0), center + Vec2::new(2.0, 1.0)], s);
    p.line_segment([center + Vec2::new(0.0, -1.0), center + Vec2::new(0.0, 3.0)], s);
}

pub fn draw_toolbar_refresh(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let r = 4.5_f32;
    let segs = 24;
    let start = -0.25_f32;
    let span = TAU * 0.78;
    let s = Stroke::new(1.35_f32, color);
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = start + span * (i as f32 / segs as f32);
        pts.push(center + Vec2::new(a.cos() * r, a.sin() * r));
    }
    p.add(egui::Shape::line(pts, s));

    // Crisp filled triangle arrowhead at the clockwise leading end (strictly inside bounds)
    let end_a = start + span;
    let tip = center + Vec2::new(end_a.cos() * r, end_a.sin() * r);
    // Tangent pointing clockwise (increasing angle)
    let tx = -end_a.sin();
    let ty = end_a.cos();
    let nx = end_a.cos();
    let ny = end_a.sin();
    let head = vec![
        tip + Vec2::new(tx * 2.2, ty * 2.2),
        tip + Vec2::new(-tx * 1.8 + nx * 2.2, -ty * 1.8 + ny * 2.2),
        tip + Vec2::new(-tx * 1.8 - nx * 2.2, -ty * 1.8 - ny * 2.2),
    ];
    p.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
}

pub fn draw_toolbar_collapse(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(1.2, -1.2), Vec2::new(8.5, 8.5)),
        Rounding::same(1.0),
        s,
    );
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(-1.2, 1.2), Vec2::new(8.5, 8.5)),
        Rounding::same(1.0),
        s,
    );
    p.line_segment([center + Vec2::new(-3.2, 1.2), center + Vec2::new(0.8, 1.2)], s);
}

pub fn draw_toolbar_delete(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment([center + Vec2::new(-5.0, -3.5), center + Vec2::new(5.0, -3.5)], s);
    p.line_segment([center + Vec2::new(-2.0, -5.2), center + Vec2::new(2.0, -5.2)], s);
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(0.0, 1.2), Vec2::new(7.5, 8.5)),
        Rounding::same(1.0),
        s,
    );
    p.line_segment([center + Vec2::new(-1.5, -1.0), center + Vec2::new(-1.5, 3.5)], s);
    p.line_segment([center + Vec2::new(1.5, -1.0), center + Vec2::new(1.5, 3.5)], s);
}

pub fn draw_folder_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    let r = Rect::from_center_size(center + Vec2::new(0.0, 0.8), Vec2::new(11.5, 8.0));
    p.rect_stroke(r, Rounding::same(1.2), s);
    p.line_segment(
        [
            Pos2::new(r.left() + 0.5, r.top() - 1.7),
            Pos2::new(r.left() + 4.5, r.top() - 1.7),
        ],
        s,
    );
    p.line_segment(
        [
            Pos2::new(r.left() + 4.5, r.top() - 1.7),
            Pos2::new(r.left() + 5.7, r.top()),
        ],
        s,
    );
}

pub fn draw_globe_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.circle_stroke(center, 5.2, s);
    p.line_segment([center + Vec2::new(-5.2, 0.0), center + Vec2::new(5.2, 0.0)], s);
    p.line_segment([center + Vec2::new(0.0, -5.2), center + Vec2::new(0.0, 5.2)], s);
}

pub fn draw_command_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment([center + Vec2::new(-4.5, -3.5), center + Vec2::new(4.5, -3.5)], s);
    p.line_segment([center + Vec2::new(-4.5, 0.0), center + Vec2::new(4.5, 0.0)], s);
    p.line_segment([center + Vec2::new(-4.5, 3.5), center + Vec2::new(1.5, 3.5)], s);
}

pub fn draw_error_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.circle_stroke(center, 5.0, s);
    draw_close_x(ui, center, 2.2, color);
}

pub fn draw_warning_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    let a = center + Vec2::new(0.0, -5.0);
    let b = center + Vec2::new(5.0, 4.2);
    let c = center + Vec2::new(-5.0, 4.2);
    p.line_segment([a, b], s);
    p.line_segment([b, c], s);
    p.line_segment([c, a], s);
    p.line_segment([center + Vec2::new(0.0, -1.6), center + Vec2::new(0.0, 1.4)], s);
    p.circle_filled(center + Vec2::new(0.0, 2.9), 0.7, color);
}

/// Rotating 3/4 circle loading spinner.
pub fn draw_spinner(ui: &egui::Ui, center: Pos2, radius: f32, angle: f32, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.7_f32, color);
    let segs = 18;
    let span = TAU * 0.75; // 3/4 circle
    for i in 0..segs {
        let a0 = angle + span * (i as f32 / segs as f32);
        let a1 = angle + span * ((i + 1) as f32 / segs as f32);
        p.line_segment(
            [
                center + Vec2::new(a0.cos() * radius, a0.sin() * radius),
                center + Vec2::new(a1.cos() * radius, a1.sin() * radius),
            ],
            s,
        );
    }
}

pub fn draw_dots_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    for dx in [-4.0_f32, 0.0, 4.0] {
        p.circle_filled(center + Vec2::new(dx, 0.0), 1.15, color);
    }
}

pub fn draw_check_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.5_f32, color);
    p.line_segment([center + Vec2::new(-4.5, 0.0), center + Vec2::new(-1.3, 3.3)], s);
    p.line_segment([center + Vec2::new(-1.3, 3.3), center + Vec2::new(4.8, -3.5)], s);
}

pub fn draw_clear_results_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment([center + Vec2::new(-5.0, -3.5), center + Vec2::new(0.5, -3.5)], s);
    p.line_segment([center + Vec2::new(-5.0, 0.0), center + Vec2::new(2.0, 0.0)], s);
    p.line_segment([center + Vec2::new(-5.0, 3.5), center + Vec2::new(5.0, 3.5)], s);
    draw_close_x(ui, center + Vec2::new(3.5, -2.5), 2.1, color);
}

pub fn draw_plus_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    p.line_segment([center + Vec2::new(-3.8, 0.0), center + Vec2::new(3.8, 0.0)], s);
    p.line_segment([center + Vec2::new(0.0, -3.8), center + Vec2::new(0.0, 3.8)], s);
}

pub fn draw_undo_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    p.line_segment([center + Vec2::new(-4.0, -1.5), center + Vec2::new(2.0, -1.5)], s);
    p.line_segment([center + Vec2::new(2.0, -1.5), center + Vec2::new(4.0, 0.8)], s);
    p.line_segment([center + Vec2::new(4.0, 0.8), center + Vec2::new(2.0, 3.2)], s);
    p.line_segment([center + Vec2::new(2.0, 3.2), center + Vec2::new(-1.5, 3.2)], s);
    p.line_segment([center + Vec2::new(-4.0, -1.5), center + Vec2::new(-1.8, -3.6)], s);
    p.line_segment([center + Vec2::new(-4.0, -1.5), center + Vec2::new(-1.8, 0.6)], s);
}

pub fn draw_github_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    p.circle_filled(center, 6.2, color);
    let inner = Color32::from_rgb(93, 91, 78);
    p.circle_filled(center + Vec2::new(0.0, 0.5), 3.6, inner);
    p.rect_filled(
        Rect::from_center_size(center + Vec2::new(0.0, 4.0), Vec2::new(3.0, 4.2)),
        Rounding::same(1.0),
        color,
    );
    p.circle_filled(center + Vec2::new(-2.0, -2.0), 1.0, inner);
    p.circle_filled(center + Vec2::new(2.0, -2.0), 1.0, inner);
}

pub fn draw_user_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.circle_stroke(center, 5.4, s);
    p.circle_stroke(center + Vec2::new(0.0, -1.4), 1.7, s);
    p.line_segment([center + Vec2::new(-2.7, 3.0), center + Vec2::new(-1.8, 1.4)], s);
    p.line_segment([center + Vec2::new(-1.8, 1.4), center + Vec2::new(1.8, 1.4)], s);
    p.line_segment([center + Vec2::new(1.8, 1.4), center + Vec2::new(2.7, 3.0)], s);
}

pub fn draw_clock_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.circle_stroke(center, 4.8, s);
    p.line_segment([center, center + Vec2::new(0.0, -2.6)], s);
    p.line_segment([center, center + Vec2::new(2.1, 1.1)], s);
}

pub fn draw_branch_target_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    p.circle_stroke(center, 4.6, Stroke::new(1.15_f32, color));
    p.circle_stroke(center, 1.9, Stroke::new(1.1_f32, color));
}

pub fn draw_commit_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment([center + Vec2::new(0.0, -5.0), center + Vec2::new(0.0, -2.1)], s);
    p.circle_stroke(center, 2.2, s);
    p.line_segment([center + Vec2::new(0.0, 2.1), center + Vec2::new(0.0, 5.0)], s);
}

pub fn draw_copy_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.05_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(-1.2, -1.2), Vec2::new(5.4, 6.4)),
        Rounding::same(0.8),
        s,
    );
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(1.6, 1.4), Vec2::new(5.4, 6.4)),
        Rounding::same(0.8),
        s,
    );
}

pub fn draw_arrow_right_small(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    p.line_segment([center + Vec2::new(-3.4, 0.0), center + Vec2::new(3.2, 0.0)], s);
    p.line_segment([center + Vec2::new(0.8, -2.4), center + Vec2::new(3.2, 0.0)], s);
    p.line_segment([center + Vec2::new(0.8, 2.4), center + Vec2::new(3.2, 0.0)], s);
}

/// Draws VS Code-style double 4-point diamond sparkle icon (AI Generate Commit).
pub fn draw_sparkle_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    let draw_star = |c: Pos2, r: f32, ri: f32| {
        let pts = [
            c + Vec2::new(0.0, -r),
            c + Vec2::new(ri, -ri),
            c + Vec2::new(r, 0.0),
            c + Vec2::new(ri, ri),
            c + Vec2::new(0.0, r),
            c + Vec2::new(-ri, ri),
            c + Vec2::new(-r, 0.0),
            c + Vec2::new(-ri, -ri),
        ];
        for i in 0..pts.len() {
            p.line_segment([pts[i], pts[(i + 1) % pts.len()]], s);
        }
    };
    draw_star(center + Vec2::new(-2.1, -1.6), 4.3, 1.35);
    draw_star(center + Vec2::new(3.1, 3.0), 2.7, 0.85);
}

pub fn draw_info_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    p.circle_stroke(center, 6.2, Stroke::new(1.2_f32, color));
    p.circle_filled(center + Vec2::new(0.0, -2.5), 0.9, color);
    p.line_segment(
        [center + Vec2::new(0.0, -0.5), center + Vec2::new(0.0, 3.3)],
        Stroke::new(1.3_f32, color),
    );
}

pub fn draw_palette_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    p.circle_stroke(center, 6.0, Stroke::new(1.2_f32, color));
    p.circle_filled(center + Vec2::new(-2.3, -1.6), 1.0, color);
    p.circle_filled(center + Vec2::new(0.6, -2.6), 1.0, color);
    p.circle_filled(center + Vec2::new(2.7, -0.4), 1.0, color);
    p.circle_filled(center + Vec2::new(-1.5, 2.0), 1.2, color);
}

pub fn draw_code_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.25_f32, color);
    p.line_segment([center + Vec2::new(-2.6, -3.4), center + Vec2::new(-5.8, 0.0)], s);
    p.line_segment([center + Vec2::new(-5.8, 0.0), center + Vec2::new(-2.6, 3.4)], s);
    p.line_segment([center + Vec2::new(2.6, -3.4), center + Vec2::new(5.8, 0.0)], s);
    p.line_segment([center + Vec2::new(5.8, 0.0), center + Vec2::new(2.6, 3.4)], s);
    p.line_segment([center + Vec2::new(1.0, -4.0), center + Vec2::new(-1.0, 4.0)], s);
}

pub fn draw_terminal_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    p.rect_stroke(Rect::from_center_size(center, Vec2::new(12.2, 9.8)), Rounding::same(1.6), s);
    p.line_segment([center + Vec2::new(-3.6, -2.0), center + Vec2::new(-1.2, 0.2)], s);
    p.line_segment([center + Vec2::new(-1.2, 0.2), center + Vec2::new(-3.6, 2.2)], s);
    p.line_segment([center + Vec2::new(0.4, 2.2), center + Vec2::new(3.6, 2.2)], s);
}

pub fn draw_keyboard_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(Rect::from_center_size(center, Vec2::new(13.2, 8.8)), Rounding::same(1.6), s);
    for dx in [-3.8_f32, -1.2, 1.4, 4.0] {
        p.circle_filled(center + Vec2::new(dx, -1.6), 0.7, color);
    }
    p.line_segment([center + Vec2::new(-3.4, 1.8), center + Vec2::new(3.4, 1.8)], s);
}

pub fn draw_cpu_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(Rect::from_center_size(center, Vec2::new(8.2, 8.2)), Rounding::same(1.2), s);
    p.rect_filled(Rect::from_center_size(center, Vec2::new(3.4, 3.4)), Rounding::same(0.5), color);
    for d in [-2.2_f32, 2.2] {
        p.line_segment([center + Vec2::new(d, -4.1), center + Vec2::new(d, -6.2)], s);
        p.line_segment([center + Vec2::new(d, 4.1), center + Vec2::new(d, 6.2)], s);
        p.line_segment([center + Vec2::new(-4.1, d), center + Vec2::new(-6.2, d)], s);
        p.line_segment([center + Vec2::new(4.1, d), center + Vec2::new(6.2, d)], s);
    }
}

pub fn draw_eye_icon(ui: &egui::Ui, center: Pos2, open: bool, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment([center + Vec2::new(-5.8, 0.0), center + Vec2::new(-2.2, -3.2)], s);
    p.line_segment([center + Vec2::new(-2.2, -3.2), center + Vec2::new(2.2, -3.2)], s);
    p.line_segment([center + Vec2::new(2.2, -3.2), center + Vec2::new(5.8, 0.0)], s);
    p.line_segment([center + Vec2::new(5.8, 0.0), center + Vec2::new(2.2, 3.2)], s);
    p.line_segment([center + Vec2::new(2.2, 3.2), center + Vec2::new(-2.2, 3.2)], s);
    p.line_segment([center + Vec2::new(-2.2, 3.2), center + Vec2::new(-5.8, 0.0)], s);
    p.circle_filled(center, 1.7, color);
    if !open {
        p.line_segment([center + Vec2::new(-4.8, 4.0), center + Vec2::new(4.8, -4.0)], s);
    }
}

pub fn draw_sun_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.circle_stroke(center, 2.5, s);
    for a in 0..8 {
        let ang = (a as f32) * std::f32::consts::FRAC_PI_4;
        let d = Vec2::new(ang.cos(), ang.sin());
        p.line_segment([center + d * 4.0, center + d * 5.6], s);
    }
}

pub fn draw_moon_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    p.circle_filled(center, 4.5, color);
    p.circle_filled(center + Vec2::new(2.1, -1.6), 4.0, Color32::from_rgb(28, 28, 25));
}

pub fn draw_monitor_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.rect_stroke(Rect::from_center_size(center + Vec2::new(0.0, -1.0), Vec2::new(10.8, 7.2)), Rounding::same(1.0), s);
    p.line_segment([center + Vec2::new(0.0, 2.6), center + Vec2::new(0.0, 4.8)], s);
    p.line_segment([center + Vec2::new(-3.0, 4.8), center + Vec2::new(3.0, 4.8)], s);
}

pub fn draw_edit_pencil_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment([center + Vec2::new(-4.2, 4.2), center + Vec2::new(3.4, -3.4)], s);
    p.line_segment([center + Vec2::new(-2.8, 4.6), center + Vec2::new(4.6, -2.8)], s);
    p.line_segment([center + Vec2::new(-4.2, 4.2), center + Vec2::new(-4.8, 5.2)], s);
    p.line_segment([center + Vec2::new(-2.8, 4.6), center + Vec2::new(-4.8, 5.2)], s);
    p.line_segment([center + Vec2::new(3.4, -3.4), center + Vec2::new(4.6, -2.8)], s);
}

pub fn draw_server_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(0.0, -3.2), Vec2::new(12.2, 4.6)),
        Rounding::same(1.2),
        s,
    );
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(0.0, 3.2), Vec2::new(12.2, 4.6)),
        Rounding::same(1.2),
        s,
    );
    p.circle_filled(center + Vec2::new(-3.5, -3.2), 0.9, color);
    p.circle_filled(center + Vec2::new(-3.5, 3.2), 0.9, color);
}

pub fn draw_arrow_left_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    p.line_segment([center + Vec2::new(2.2, -4.4), center + Vec2::new(-2.2, 0.0)], s);
    p.line_segment([center + Vec2::new(-2.2, 0.0), center + Vec2::new(2.2, 4.4)], s);
}

pub fn draw_autocomplete_kind_icon(ui: &egui::Ui, center: Pos2, kind: &str) {
    let p = ui.painter();
    match kind {
        "method" | "fn" => {
            // Purple/blue 3D cube like VS Code method icon
            let c = if kind == "method" {
                Color32::from_rgb(177, 128, 215)
            } else {
                Color32::from_rgb(78, 201, 176)
            };
            let s = Stroke::new(1.15_f32, c);
            let pts = [
                center + Vec2::new(0.0, -5.0),
                center + Vec2::new(4.5, -2.5),
                center + Vec2::new(4.5, 2.5),
                center + Vec2::new(0.0, 5.0),
                center + Vec2::new(-4.5, 2.5),
                center + Vec2::new(-4.5, -2.5),
                center + Vec2::new(0.0, -5.0),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], s);
            }
            p.line_segment([center, center + Vec2::new(0.0, 5.0)], s);
            p.line_segment([center, center + Vec2::new(-4.5, -2.5)], s);
            p.line_segment([center, center + Vec2::new(4.5, -2.5)], s);
        }
        "kw" => {
            let s = Stroke::new(1.15_f32, Color32::from_rgb(197, 134, 192));
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 7.5)),
                Rounding::same(1.5),
                s,
            );
            p.line_segment([center + Vec2::new(-2.8, 0.0), center + Vec2::new(2.8, 0.0)], s);
        }
        _ => {
            // Variable icon (light blue box)
            let s = Stroke::new(1.15_f32, Color32::from_rgb(117, 190, 255));
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 7.0)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment([center + Vec2::new(-2.5, 0.0), center + Vec2::new(2.5, 0.0)], s);
        }
    }
}

pub fn draw_file_type_icon(ui: &egui::Ui, center: Pos2, path: &Path) {
    let p = ui.painter();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "py" | "pyw" | "pyi" => {
            // Crisp Python dual-snake vector icon (zero text)
            let blue = Color32::from_rgb(56, 128, 186);
            let yellow = Color32::from_rgb(255, 212, 59);
            // Blue top snake (vertical bar + horizontal head)
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, -3.3), Vec2::new(5.8, 3.8)),
                Rounding::same(1.6),
                blue,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(-2.5, -0.8), Vec2::new(4.2, 4.6)),
                Rounding::same(1.4),
                blue,
            );
            // Yellow bottom snake
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, 3.3), Vec2::new(5.8, 3.8)),
                Rounding::same(1.6),
                yellow,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(2.5, 0.8), Vec2::new(4.2, 4.6)),
                Rounding::same(1.4),
                yellow,
            );
            // Eyes
            let eye = Color32::from_rgb(32, 32, 28);
            p.circle_filled(center + Vec2::new(-1.3, -3.9), 0.75, eye);
            p.circle_filled(center + Vec2::new(1.3, 3.9), 0.75, eye);
        }
        "rs" => {
            let orange = Color32::from_rgb(222, 118, 72);
            let s = Stroke::new(1.35_f32, orange);
            let teeth = 6;
            for i in 0..teeth {
                let a = i as f32 * TAU / teeth as f32;
                p.line_segment(
                    [
                        center + Vec2::new(a.cos() * 3.8, a.sin() * 3.8),
                        center + Vec2::new(a.cos() * 5.6, a.sin() * 5.6),
                    ],
                    s,
                );
            }
            p.circle_stroke(center, 3.8, s);
            p.circle_filled(center, 1.4, orange);
        }
        "js" | "mjs" | "ts" => {
            let c = if ext == "ts" {
                Color32::from_rgb(49, 120, 198)
            } else {
                Color32::from_rgb(240, 219, 79)
            };
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(9.8)),
                Rounding::same(1.5),
                c,
            );
            p.line_segment(
                [center + Vec2::new(-2.4, 2.2), center + Vec2::new(2.4, 2.2)],
                Stroke::new(1.4_f32, Color32::from_rgb(32, 32, 28)),
            );
        }
        "json" => {
            let s = Stroke::new(1.25_f32, Color32::from_rgb(203, 203, 65));
            p.line_segment([center + Vec2::new(-1.5, -4.5), center + Vec2::new(-3.8, -2.5)], s);
            p.line_segment([center + Vec2::new(-3.8, -2.5), center + Vec2::new(-3.8, -0.5)], s);
            p.line_segment([center + Vec2::new(-3.8, -0.5), center + Vec2::new(-5.0, 0.0)], s);
            p.line_segment([center + Vec2::new(-5.0, 0.0), center + Vec2::new(-3.8, 0.5)], s);
            p.line_segment([center + Vec2::new(-3.8, 0.5), center + Vec2::new(-3.8, 2.5)], s);
            p.line_segment([center + Vec2::new(-3.8, 2.5), center + Vec2::new(-1.5, 4.5)], s);
            p.line_segment([center + Vec2::new(1.5, -4.5), center + Vec2::new(3.8, -2.5)], s);
            p.line_segment([center + Vec2::new(3.8, -2.5), center + Vec2::new(3.8, -0.5)], s);
            p.line_segment([center + Vec2::new(3.8, -0.5), center + Vec2::new(5.0, 0.0)], s);
            p.line_segment([center + Vec2::new(5.0, 0.0), center + Vec2::new(3.8, 0.5)], s);
            p.line_segment([center + Vec2::new(3.8, 0.5), center + Vec2::new(3.8, 2.5)], s);
            p.line_segment([center + Vec2::new(3.8, 2.5), center + Vec2::new(1.5, 4.5)], s);
        }
        "toml" | "yaml" | "yml" | "ini" | "cfg" => {
            let s = Stroke::new(1.2_f32, Color32::from_rgb(168, 168, 158));
            p.line_segment([center + Vec2::new(-4.5, -3.2), center + Vec2::new(4.5, -3.2)], s);
            p.line_segment([center + Vec2::new(-4.5, 0.0), center + Vec2::new(4.5, 0.0)], s);
            p.line_segment([center + Vec2::new(-4.5, 3.2), center + Vec2::new(4.5, 3.2)], s);
            p.circle_filled(center + Vec2::new(-1.5, -3.2), 1.4, Color32::from_rgb(168, 168, 158));
            p.circle_filled(center + Vec2::new(2.0, 0.0), 1.4, Color32::from_rgb(168, 168, 158));
            p.circle_filled(center + Vec2::new(-0.5, 3.2), 1.4, Color32::from_rgb(168, 168, 158));
        }
        "md" | "txt" | "rst" => {
            let s = Stroke::new(1.1_f32, Color32::from_rgb(100, 175, 225));
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 11.5)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment([center + Vec2::new(-2.8, -2.5), center + Vec2::new(2.8, -2.5)], s);
            p.line_segment([center + Vec2::new(-2.8, 0.0), center + Vec2::new(2.8, 0.0)], s);
            p.line_segment([center + Vec2::new(-2.8, 2.5), center + Vec2::new(1.2, 2.5)], s);
        }
        "html" | "xml" | "svg" => {
            let s = Stroke::new(1.3_f32, Color32::from_rgb(227, 79, 38));
            p.line_segment([center + Vec2::new(-1.5, -3.5), center + Vec2::new(-4.5, 0.0)], s);
            p.line_segment([center + Vec2::new(-4.5, 0.0), center + Vec2::new(-1.5, 3.5)], s);
            p.line_segment([center + Vec2::new(1.5, -3.5), center + Vec2::new(4.5, 0.0)], s);
            p.line_segment([center + Vec2::new(4.5, 0.0), center + Vec2::new(1.5, 3.5)], s);
        }
        "css" | "scss" => {
            let s = Stroke::new(1.2_f32, Color32::from_rgb(66, 165, 245));
            p.line_segment([center + Vec2::new(-2.0, -4.5), center + Vec2::new(-2.0, 4.5)], s);
            p.line_segment([center + Vec2::new(2.0, -4.5), center + Vec2::new(2.0, 4.5)], s);
            p.line_segment([center + Vec2::new(-4.5, -1.8), center + Vec2::new(4.5, -1.8)], s);
            p.line_segment([center + Vec2::new(-4.5, 1.8), center + Vec2::new(4.5, 1.8)], s);
        }
        "exe" | "dll" | "ico" | "png" | "jpg" | "jpeg" => {
            let s = Stroke::new(1.1_f32, Color32::from_rgb(160, 195, 130));
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(10.5, 9.0)),
                Rounding::same(1.2),
                s,
            );
            p.circle_filled(center + Vec2::new(-2.2, -1.6), 1.1, Color32::from_rgb(160, 195, 130));
            p.line_segment([center + Vec2::new(-3.8, 3.0), center + Vec2::new(-0.5, -0.2)], s);
            p.line_segment([center + Vec2::new(-0.5, -0.2), center + Vec2::new(1.8, 1.8)], s);
            p.line_segment([center + Vec2::new(1.8, 1.8), center + Vec2::new(3.8, 0.2)], s);
        }
        _ => {
            let s = Stroke::new(1.1_f32, Color32::from_rgb(155, 155, 148));
            let r = Rect::from_center_size(center, Vec2::new(9.5, 11.5));
            let fold = 3.0;
            let pts = [
                r.left_top(),
                Pos2::new(r.right() - fold, r.top()),
                Pos2::new(r.right(), r.top() + fold),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], s);
            }
            p.line_segment(
                [
                    Pos2::new(r.right() - fold, r.top()),
                    Pos2::new(r.right() - fold, r.top() + fold),
                ],
                s,
            );
            p.line_segment(
                [
                    Pos2::new(r.right() - fold, r.top() + fold),
                    Pos2::new(r.right(), r.top() + fold),
                ],
                s,
            );
        }
    }
}
