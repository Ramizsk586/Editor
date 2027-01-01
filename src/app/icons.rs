use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::TAU;
use std::path::Path;

pub fn draw_app_badge(ui: &egui::Ui, center: Pos2, size: f32) {
    let p = ui.painter();
    let h = size * 0.48;
    let pt = |x: f32, y: f32| Pos2::new(center.x + x * h, center.y + y * h);
    // Back diagonal (deep burnt rust)
    p.add(egui::Shape::convex_polygon(
        vec![pt(-0.82, 0.30), pt(0.42, -0.78), pt(0.68, -0.50), pt(-0.60, 0.58)],
        Color32::from_rgb(176, 54, 18),
        Stroke::NONE,
    ));
    // Front diagonal (vibrant copper-orange)
    p.add(egui::Shape::convex_polygon(
        vec![pt(-0.82, -0.30), pt(0.42, 0.78), pt(0.68, 0.50), pt(-0.60, -0.58)],
        Color32::from_rgb(234, 98, 28),
        Stroke::NONE,
    ));
    // Right vertical folded spine (bright Rust-amber)
    p.add(egui::Shape::convex_polygon(
        vec![pt(0.36, -0.76), pt(0.78, -0.52), pt(0.78, 0.52), pt(0.36, 0.76)],
        Color32::from_rgb(252, 166, 72),
        Stroke::NONE,
    ));
}

pub fn draw_watermark_logo(ui: &egui::Ui, center: Pos2, size: f32, _bg: Color32, fg: Color32) {
    let p = ui.painter();
    let h = size * 0.52;
    let pt = |x: f32, y: f32| Pos2::new(center.x + x * h, center.y + y * h);
    let back = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), (fg.a() as f32 * 0.55) as u8);
    let mid = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), (fg.a() as f32 * 0.78) as u8);
    p.add(egui::Shape::convex_polygon(
        vec![pt(-0.82, 0.30), pt(0.42, -0.78), pt(0.68, -0.50), pt(-0.60, 0.58)],
        back,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![pt(-0.82, -0.30), pt(0.42, 0.78), pt(0.68, 0.50), pt(-0.60, -0.58)],
        mid,
        Stroke::NONE,
    ));
    p.add(egui::Shape::convex_polygon(
        vec![pt(0.36, -0.76), pt(0.78, -0.52), pt(0.78, 0.52), pt(0.36, 0.76)],
        fg,
        Stroke::NONE,
    ));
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
        p.line_segment(
            [
                Pos2::new(b.left() + 1.0, b.top()),
                Pos2::new(b.right() - 1.5, b.top()),
            ],
            s,
        );
        p.line_segment(
            [
                Pos2::new(b.right(), b.top() + 1.5),
                Pos2::new(b.right(), b.bottom() - 1.0),
            ],
            s,
        );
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
        p.line_segment(
            [
                Pos2::new(split, r.top() + 0.5),
                Pos2::new(split, r.bottom() - 0.5),
            ],
            s,
        );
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
        p.line_segment(
            [
                Pos2::new(split, r.top() + 0.5),
                Pos2::new(split, r.bottom() - 0.5),
            ],
            s,
        );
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
    p.line_segment(
        [center + Vec2::new(-2.8, 0.5), center + Vec2::new(1.8, 0.5)],
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-0.5, -1.8),
            center + Vec2::new(-0.5, 2.8),
        ],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(-2.0, 1.0), center + Vec2::new(2.0, 1.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.0, -1.0), center + Vec2::new(0.0, 3.0)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(-3.2, 1.2), center + Vec2::new(0.8, 1.2)],
        s,
    );
}

pub fn draw_toolbar_delete(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment(
        [
            center + Vec2::new(-5.0, -3.5),
            center + Vec2::new(5.0, -3.5),
        ],
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-2.0, -5.2),
            center + Vec2::new(2.0, -5.2),
        ],
        s,
    );
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(0.0, 1.2), Vec2::new(7.5, 8.5)),
        Rounding::same(1.0),
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-1.5, -1.0),
            center + Vec2::new(-1.5, 3.5),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(1.5, -1.0), center + Vec2::new(1.5, 3.5)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(-5.2, 0.0), center + Vec2::new(5.2, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.0, -5.2), center + Vec2::new(0.0, 5.2)],
        s,
    );
}

pub fn draw_command_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment(
        [
            center + Vec2::new(-4.5, -3.5),
            center + Vec2::new(4.5, -3.5),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-4.5, 0.0), center + Vec2::new(4.5, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-4.5, 3.5), center + Vec2::new(1.5, 3.5)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(0.0, -1.6), center + Vec2::new(0.0, 1.4)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(-4.5, 0.0), center + Vec2::new(-1.3, 3.3)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-1.3, 3.3), center + Vec2::new(4.8, -3.5)],
        s,
    );
}

pub fn draw_clear_results_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment(
        [
            center + Vec2::new(-5.0, -3.5),
            center + Vec2::new(0.5, -3.5),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-5.0, 0.0), center + Vec2::new(2.0, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-5.0, 3.5), center + Vec2::new(5.0, 3.5)],
        s,
    );
    draw_close_x(ui, center + Vec2::new(3.5, -2.5), 2.1, color);
}

pub fn draw_plus_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    p.line_segment(
        [center + Vec2::new(-3.8, 0.0), center + Vec2::new(3.8, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.0, -3.8), center + Vec2::new(0.0, 3.8)],
        s,
    );
}

pub fn draw_undo_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    p.line_segment(
        [
            center + Vec2::new(-4.0, -1.5),
            center + Vec2::new(2.0, -1.5),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(2.0, -1.5), center + Vec2::new(4.0, 0.8)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(4.0, 0.8), center + Vec2::new(2.0, 3.2)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(2.0, 3.2), center + Vec2::new(-1.5, 3.2)],
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-4.0, -1.5),
            center + Vec2::new(-1.8, -3.6),
        ],
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-4.0, -1.5),
            center + Vec2::new(-1.8, 0.6),
        ],
        s,
    );
}

pub fn draw_github_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    draw_github_icon_bg(ui, center, color, Color32::from_rgb(93, 91, 78));
}

pub fn draw_github_icon_bg(ui: &egui::Ui, center: Pos2, color: Color32, bg: Color32) {
    let p = ui.painter();
    p.circle_filled(center, 6.0, color);
    // Ear notches
    p.line_segment([center + Vec2::new(-3.2, -5.2), center + Vec2::new(-2.0, -3.5)], Stroke::new(1.5_f32, color));
    p.line_segment([center + Vec2::new(3.2, -5.2), center + Vec2::new(2.0, -3.5)], Stroke::new(1.5_f32, color));
    // Face cutout matched to actual background
    p.circle_filled(center + Vec2::new(0.0, 0.4), 3.3, bg);
    p.rect_filled(
        Rect::from_center_size(center + Vec2::new(0.0, 3.8), Vec2::new(2.8, 3.8)),
        Rounding::same(0.9),
        color,
    );
    p.circle_filled(center + Vec2::new(-1.5, -0.3), 0.75, color);
    p.circle_filled(center + Vec2::new(1.5, -0.3), 0.75, color);
}

pub fn draw_user_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.circle_stroke(center, 5.4, s);
    p.circle_stroke(center + Vec2::new(0.0, -1.4), 1.7, s);
    p.line_segment(
        [center + Vec2::new(-2.7, 3.0), center + Vec2::new(-1.8, 1.4)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-1.8, 1.4), center + Vec2::new(1.8, 1.4)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(1.8, 1.4), center + Vec2::new(2.7, 3.0)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(0.0, -5.0), center + Vec2::new(0.0, -2.1)],
        s,
    );
    p.circle_stroke(center, 2.2, s);
    p.line_segment(
        [center + Vec2::new(0.0, 2.1), center + Vec2::new(0.0, 5.0)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(-3.4, 0.0), center + Vec2::new(3.2, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.8, -2.4), center + Vec2::new(3.2, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.8, 2.4), center + Vec2::new(3.2, 0.0)],
        s,
    );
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
    p.line_segment(
        [
            center + Vec2::new(-2.6, -3.4),
            center + Vec2::new(-5.8, 0.0),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-5.8, 0.0), center + Vec2::new(-2.6, 3.4)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(2.6, -3.4), center + Vec2::new(5.8, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(5.8, 0.0), center + Vec2::new(2.6, 3.4)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(1.0, -4.0), center + Vec2::new(-1.0, 4.0)],
        s,
    );
}

pub fn draw_terminal_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center, Vec2::new(12.2, 9.8)),
        Rounding::same(1.6),
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-3.6, -2.0),
            center + Vec2::new(-1.2, 0.2),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-1.2, 0.2), center + Vec2::new(-3.6, 2.2)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.4, 2.2), center + Vec2::new(3.6, 2.2)],
        s,
    );
}

pub fn draw_keyboard_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center, Vec2::new(13.2, 8.8)),
        Rounding::same(1.6),
        s,
    );
    for dx in [-3.8_f32, -1.2, 1.4, 4.0] {
        p.circle_filled(center + Vec2::new(dx, -1.6), 0.7, color);
    }
    p.line_segment(
        [center + Vec2::new(-3.4, 1.8), center + Vec2::new(3.4, 1.8)],
        s,
    );
}

pub fn draw_cpu_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center, Vec2::new(8.2, 8.2)),
        Rounding::same(1.2),
        s,
    );
    p.rect_filled(
        Rect::from_center_size(center, Vec2::new(3.4, 3.4)),
        Rounding::same(0.5),
        color,
    );
    for d in [-2.2_f32, 2.2] {
        p.line_segment(
            [center + Vec2::new(d, -4.1), center + Vec2::new(d, -6.2)],
            s,
        );
        p.line_segment([center + Vec2::new(d, 4.1), center + Vec2::new(d, 6.2)], s);
        p.line_segment(
            [center + Vec2::new(-4.1, d), center + Vec2::new(-6.2, d)],
            s,
        );
        p.line_segment([center + Vec2::new(4.1, d), center + Vec2::new(6.2, d)], s);
    }
}

pub fn draw_eye_icon(ui: &egui::Ui, center: Pos2, open: bool, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment(
        [
            center + Vec2::new(-5.8, 0.0),
            center + Vec2::new(-2.2, -3.2),
        ],
        s,
    );
    p.line_segment(
        [
            center + Vec2::new(-2.2, -3.2),
            center + Vec2::new(2.2, -3.2),
        ],
        s,
    );
    p.line_segment(
        [center + Vec2::new(2.2, -3.2), center + Vec2::new(5.8, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(5.8, 0.0), center + Vec2::new(2.2, 3.2)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(2.2, 3.2), center + Vec2::new(-2.2, 3.2)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-2.2, 3.2), center + Vec2::new(-5.8, 0.0)],
        s,
    );
    p.circle_filled(center, 1.7, color);
    if !open {
        p.line_segment(
            [center + Vec2::new(-4.8, 4.0), center + Vec2::new(4.8, -4.0)],
            s,
        );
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

#[allow(dead_code)]
pub fn draw_moon_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    draw_moon_icon_bg(ui, center, color, Color32::from_rgb(28, 28, 25));
}

pub fn draw_moon_icon_bg(ui: &egui::Ui, center: Pos2, color: Color32, bg: Color32) {
    let p = ui.painter();
    p.circle_filled(center, 4.5, color);
    p.circle_filled(center + Vec2::new(2.1, -1.6), 4.0, bg);
}

pub fn draw_shield_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    let top = center + Vec2::new(0.0, -5.6);
    let tr = center + Vec2::new(4.6, -3.8);
    let mr = center + Vec2::new(4.1, 0.9);
    let bot = center + Vec2::new(0.0, 5.6);
    let ml = center + Vec2::new(-4.1, 0.9);
    let tl = center + Vec2::new(-4.6, -3.8);
    p.line_segment([top, tr], s);
    p.line_segment([tr, mr], s);
    p.line_segment([mr, bot], s);
    p.line_segment([bot, ml], s);
    p.line_segment([ml, tl], s);
    p.line_segment([tl, top], s);
    p.line_segment([center + Vec2::new(-1.8, 0.2), center + Vec2::new(-0.3, 1.8)], s);
    p.line_segment([center + Vec2::new(-0.3, 1.8), center + Vec2::new(2.1, -1.4)], s);
}

pub fn draw_lock_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    let body = Rect::from_center_size(center + Vec2::new(0.0, 1.6), Vec2::new(8.6, 6.2));
    p.rect_stroke(body, Rounding::same(1.4), s);
    p.line_segment([center + Vec2::new(-2.4, -1.5), center + Vec2::new(-2.4, -3.6)], s);
    p.line_segment([center + Vec2::new(2.4, -1.5), center + Vec2::new(2.4, -3.6)], s);
    p.line_segment([center + Vec2::new(-2.4, -3.6), center + Vec2::new(-1.2, -5.0)], s);
    p.line_segment([center + Vec2::new(-1.2, -5.0), center + Vec2::new(1.2, -5.0)], s);
    p.line_segment([center + Vec2::new(1.2, -5.0), center + Vec2::new(2.4, -3.6)], s);
    p.circle_filled(center + Vec2::new(0.0, 1.6), 1.0, color);
}

pub fn draw_monitor_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.1_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center + Vec2::new(0.0, -1.0), Vec2::new(10.8, 7.2)),
        Rounding::same(1.0),
        s,
    );
    p.line_segment(
        [center + Vec2::new(0.0, 2.6), center + Vec2::new(0.0, 4.8)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-3.0, 4.8), center + Vec2::new(3.0, 4.8)],
        s,
    );
}

pub fn draw_edit_pencil_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    p.line_segment(
        [center + Vec2::new(-4.2, 4.2), center + Vec2::new(3.4, -3.4)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-2.8, 4.6), center + Vec2::new(4.6, -2.8)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-4.2, 4.2), center + Vec2::new(-4.8, 5.2)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-2.8, 4.6), center + Vec2::new(-4.8, 5.2)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(3.4, -3.4), center + Vec2::new(4.6, -2.8)],
        s,
    );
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
    p.line_segment(
        [center + Vec2::new(2.2, -4.4), center + Vec2::new(-2.2, 0.0)],
        s,
    );
    p.line_segment(
        [center + Vec2::new(-2.2, 0.0), center + Vec2::new(2.2, 4.4)],
        s,
    );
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
        "kw" | "preproc" => {
            let c = if kind == "preproc" {
                Color32::from_rgb(220, 150, 235)
            } else {
                Color32::from_rgb(197, 134, 192)
            };
            let s = Stroke::new(1.15_f32, c);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 7.5)),
                Rounding::same(1.5),
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.8, 0.0), center + Vec2::new(2.8, 0.0)],
                s,
            );
        }
        "type" | "reg" => {
            let c = if kind == "reg" {
                Color32::from_rgb(235, 190, 110)
            } else {
                Color32::from_rgb(78, 201, 176)
            };
            let s = Stroke::new(1.15_f32, c);
            p.circle_stroke(center, 4.4, s);
            p.circle_filled(center, 1.3, c);
        }
        "macro" | "cmd" => {
            let c = Color32::from_rgb(220, 200, 120);
            let s = Stroke::new(1.15_f32, c);
            p.line_segment([center + Vec2::new(-4.0, 0.0), center + Vec2::new(4.0, 0.0)], s);
            p.line_segment([center + Vec2::new(0.0, -4.0), center + Vec2::new(0.0, 4.0)], s);
        }
        "prop" | "tag" | "const" => {
            let c = match kind {
                "tag" => Color32::from_rgb(86, 156, 214),
                "const" => Color32::from_rgb(206, 145, 120),
                _ => Color32::from_rgb(156, 220, 254),
            };
            let s = Stroke::new(1.15_f32, c);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(8.5, 8.5)),
                Rounding::same(1.5),
                s,
            );
        }
        _ => {
            // Variable icon (light blue box)
            let s = Stroke::new(1.15_f32, Color32::from_rgb(117, 190, 255));
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.5, 7.0)),
                Rounding::same(1.0),
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.5, 0.0), center + Vec2::new(2.5, 0.0)],
                s,
            );
        }
    }
}

pub fn draw_file_type_icon(ui: &egui::Ui, center: Pos2, path: &Path) {
    let p = ui.painter();
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    // Special filenames first (exact visual icons, zero text)
    if fname == ".gitignore" || fname == ".gitattributes" || fname == ".gitmodules" {
        let col = Color32::from_rgb(240, 80, 50);
        let s = Stroke::new(1.25_f32, col);
        p.line_segment(
            [
                center + Vec2::new(-2.8, -3.6),
                center + Vec2::new(-2.8, 3.6),
            ],
            s,
        );
        p.line_segment(
            [center + Vec2::new(-2.8, 0.2), center + Vec2::new(2.8, -2.6)],
            s,
        );
        p.circle_filled(center + Vec2::new(-2.8, -3.6), 1.4, col);
        p.circle_filled(center + Vec2::new(-2.8, 3.6), 1.4, col);
        p.circle_filled(center + Vec2::new(2.8, -2.6), 1.4, col);
        return;
    }
    if fname == "dockerfile" || fname.starts_with("dockerfile.") {
        let blue = Color32::from_rgb(36, 150, 237);
        for (dx, dy) in [
            (-3.0, -1.5),
            (0.0, -1.5),
            (3.0, -1.5),
            (-1.5, 1.0),
            (1.5, 1.0),
        ] {
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(dx, dy), Vec2::new(2.4, 2.0)),
                Rounding::same(0.3),
                blue,
            );
        }
        p.line_segment(
            [center + Vec2::new(-5.0, 3.2), center + Vec2::new(5.0, 3.2)],
            Stroke::new(1.6_f32, blue),
        );
        return;
    }
    if fname == "license" || fname.starts_with("license.") {
        let gold = Color32::from_rgb(228, 185, 68);
        let s = Stroke::new(1.2_f32, gold);
        p.circle_stroke(center + Vec2::new(0.0, -1.6), 3.4, s);
        p.circle_filled(center + Vec2::new(0.0, -1.6), 1.3, gold);
        p.line_segment(
            [center + Vec2::new(-1.8, 1.5), center + Vec2::new(-2.4, 5.2)],
            s,
        );
        p.line_segment(
            [center + Vec2::new(1.8, 1.5), center + Vec2::new(2.4, 5.2)],
            s,
        );
        return;
    }

    match ext.as_str() {
        "ipynb" => {
            // Improved Jupyter notebook icon: elegant blue cover with ruled lines
            let nb_blue = Color32::from_rgb(33, 150, 243);
            let nb_light_blue = Color32::from_rgb(200, 220, 255);
            let ruled_gray = Color32::from_rgb(180, 180, 180);
            let _paper_warm = Color32::from_rgb(255, 245, 220);

            // Notebook cover spine (left side) - blue accent
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(-4.5, 0.0), Vec2::new(3.5, 9.0)),
                Rounding::same(0.8),
                nb_blue,
            );

            // Notebook cover front (right side) - light blue
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(1.0, 0.0), Vec2::new(5.5, 9.0)),
                Rounding::same(0.8),
                nb_light_blue,
            );

            // Spine stitching holes
            let spine_col = Color32::from_rgb(25, 80, 140);
            for i in 0..5u32 {
                let y = -2.0 + (i as f32) * 2.2;
                p.circle_filled(center + Vec2::new(-4.65, y), 0.35, spine_col);
            }

            // Ruled lines inside the notebook
            let line_col = Color32::from_rgb(200, 200, 200);
            let line_width = 1.0_f32;
            for line_idx in 0..=5u32 {
                let y_offset = -3.5 + (line_idx as f32) * 1.9;
                // Left rule line (dashed style with small gaps)
                p.line_segment(
                    [
                        center + Vec2::new(-5.0, y_offset),
                        center + Vec2::new(-1.5, y_offset),
                    ],
                    Stroke::new(line_width, line_col),
                );
                // Right rule line
                p.line_segment(
                    [
                        center + Vec2::new(1.5, y_offset),
                        center + Vec2::new(5.0, y_offset),
                    ],
                    Stroke::new(line_width, line_col),
                );
            }

            // Top margin line
            p.line_segment(
                [
                    center + Vec2::new(-5.0, -4.5),
                    center + Vec2::new(5.0, -4.5),
                ],
                Stroke::new(1.2_f32, ruled_gray),
            );

            // Small decorative dot near top-right of cover
            p.circle_filled(center + Vec2::new(4.8, -0.8), 0.4, ruled_gray);

            // Subtle shadow/giveaway effect at bottom-right
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(6.8, -1.5), Vec2::new(2.5, 1.8)),
                Rounding::same(0.5),
                Color32::from_rgba_unmultiplied(0, 0, 0, 30),
            );
        }
        "py" | "pyw" | "pyi" => {
            // Dual-snake Python icon
            let blue = Color32::from_rgb(56, 128, 186);
            let yellow = Color32::from_rgb(255, 212, 59);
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
            let eye = Color32::from_rgb(32, 32, 28);
            p.circle_filled(center + Vec2::new(-1.3, -3.9), 0.75, eye);
            p.circle_filled(center + Vec2::new(1.3, 3.9), 0.75, eye);
        }
        "rs" => {
            // Rust cogwheel / gear
            let orange = Color32::from_rgb(222, 118, 72);
            let s = Stroke::new(1.35_f32, orange);
            let teeth = 8;
            for i in 0..teeth {
                let a = i as f32 * TAU / teeth as f32;
                p.line_segment(
                    [
                        center + Vec2::new(a.cos() * 3.6, a.sin() * 3.6),
                        center + Vec2::new(a.cos() * 5.6, a.sin() * 5.6),
                    ],
                    Stroke::new(1.5_f32, orange),
                );
            }
            p.circle_stroke(center, 3.6, s);
            p.circle_filled(center, 1.5, orange);
        }
        "bat" | "cmd" => {
            // Windows batch script: amber/slate terminal frame with `>_` prompt
            let col = Color32::from_rgb(195, 224, 92);
            let s = Stroke::new(1.15_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 9.0));
            p.rect_stroke(r, Rounding::same(1.5), s);
            p.line_segment(
                [
                    r.left_top() + Vec2::new(0.0, 2.2),
                    r.right_top() + Vec2::new(0.0, 2.2),
                ],
                Stroke::new(0.9_f32, col),
            );
            // `>` chevron
            p.line_segment(
                [
                    center + Vec2::new(-3.4, -0.8),
                    center + Vec2::new(-1.2, 1.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-1.2, 1.0), center + Vec2::new(-3.4, 2.8)],
                s,
            );
            // `_` cursor
            p.line_segment(
                [center + Vec2::new(0.2, 2.6), center + Vec2::new(3.4, 2.6)],
                s,
            );
        }
        "ps1" | "psm1" => {
            // PowerShell blue terminal prompt
            let col = Color32::from_rgb(86, 156, 214);
            let s = Stroke::new(1.2_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 9.0));
            p.rect_filled(
                r,
                Rounding::same(1.5),
                Color32::from_rgba_unmultiplied(86, 156, 214, 48),
            );
            p.rect_stroke(r, Rounding::same(1.5), s);
            p.line_segment(
                [
                    center + Vec2::new(-3.0, -2.0),
                    center + Vec2::new(-0.2, 0.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-0.2, 0.2), center + Vec2::new(-3.0, 2.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(0.8, 2.2), center + Vec2::new(3.4, 2.2)],
                s,
            );
        }
        "sh" | "bash" | "zsh" => {
            // Shell script green terminal prompt
            let col = Color32::from_rgb(106, 195, 114);
            let s = Stroke::new(1.2_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 9.0));
            p.rect_stroke(r, Rounding::same(1.5), s);
            p.line_segment(
                [
                    center + Vec2::new(-3.2, -1.8),
                    center + Vec2::new(-0.6, 0.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-0.6, 0.2), center + Vec2::new(-3.2, 2.2)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(0.5, 2.2), center + Vec2::new(3.4, 2.2)],
                s,
            );
        }
        "html" | "htm" => {
            // Orange HTML shield with crisp `< >` angle brackets
            let col = Color32::from_rgb(227, 79, 38);
            let s = Stroke::new(1.3_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-2.0, -3.4),
                    center + Vec2::new(-5.0, 0.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(-2.0, 3.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.0, -3.4), center + Vec2::new(5.0, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(5.0, 0.0), center + Vec2::new(2.0, 3.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.0, -4.0), center + Vec2::new(-1.0, 4.0)],
                Stroke::new(1.15_f32, col),
            );
        }
        "xml" => {
            // Amber-orange XML angled tag
            let col = Color32::from_rgb(229, 138, 62);
            let s = Stroke::new(1.25_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-2.2, -3.2),
                    center + Vec2::new(-5.0, 0.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(-2.2, 3.2)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.2, -3.2), center + Vec2::new(5.0, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(5.0, 0.0), center + Vec2::new(2.2, 3.2)],
                s,
            );
            p.circle_filled(center, 1.1, col);
        }
        "svg" => {
            // Vector node / bezier curve icon
            let col = Color32::from_rgb(255, 177, 59);
            let s = Stroke::new(1.1_f32, col);
            p.line_segment(
                [center + Vec2::new(-4.0, 3.2), center + Vec2::new(0.0, -3.6)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(0.0, -3.6), center + Vec2::new(4.0, 3.2)],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.0, -3.6),
                    center + Vec2::new(4.0, -3.6),
                ],
                Stroke::new(0.9_f32, col),
            );
            p.circle_filled(center + Vec2::new(-4.0, 3.2), 1.3, col);
            p.circle_filled(center + Vec2::new(4.0, 3.2), 1.3, col);
            p.circle_filled(center + Vec2::new(0.0, -3.6), 1.4, col);
        }
        "css" | "scss" | "sass" | "less" => {
            // Blue `#` hashtag icon
            let col = if ext == "scss" || ext == "sass" {
                Color32::from_rgb(207, 100, 154)
            } else {
                Color32::from_rgb(66, 165, 245)
            };
            let s = Stroke::new(1.3_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-1.8, -4.6),
                    center + Vec2::new(-2.4, 4.6),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.4, -4.6), center + Vec2::new(1.8, 4.6)],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.6, -1.8),
                    center + Vec2::new(4.6, -1.8),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.6, 1.8), center + Vec2::new(4.6, 1.8)],
                s,
            );
        }
        "js" | "mjs" | "cjs" => {
            // Yellow rounded square with abstract JS wave
            let c = Color32::from_rgb(240, 219, 79);
            let dark = Color32::from_rgb(32, 32, 28);
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(10.0)),
                Rounding::same(1.8),
                c,
            );
            p.line_segment(
                [center + Vec2::new(-2.6, 1.8), center + Vec2::new(-1.2, 3.0)],
                Stroke::new(1.35_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(-1.2, 3.0), center + Vec2::new(0.0, 1.8)],
                Stroke::new(1.35_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(0.0, 1.8), center + Vec2::new(0.0, -2.8)],
                Stroke::new(1.35_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(1.4, -1.6), center + Vec2::new(3.2, -1.6)],
                Stroke::new(1.2_f32, dark),
            );
            p.line_segment(
                [center + Vec2::new(1.4, 2.2), center + Vec2::new(3.2, 2.2)],
                Stroke::new(1.2_f32, dark),
            );
        }
        "ts" | "mts" | "cts" => {
            // Blue rounded square with abstract geometric T-bar
            let c = Color32::from_rgb(49, 120, 198);
            let white = Color32::WHITE;
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(10.0)),
                Rounding::same(1.8),
                c,
            );
            p.line_segment(
                [
                    center + Vec2::new(-3.2, -1.8),
                    center + Vec2::new(2.2, -1.8),
                ],
                Stroke::new(1.4_f32, white),
            );
            p.line_segment(
                [
                    center + Vec2::new(-0.5, -1.8),
                    center + Vec2::new(-0.5, 3.0),
                ],
                Stroke::new(1.4_f32, white),
            );
        }
        "jsx" | "tsx" => {
            // Cyan React atom rings
            let col = if ext == "tsx" {
                Color32::from_rgb(49, 120, 198)
            } else {
                Color32::from_rgb(97, 218, 251)
            };
            let s = Stroke::new(1.0_f32, col);
            for angle in [0.0_f32, TAU / 3.0, 2.0 * TAU / 3.0] {
                let mut pts = Vec::with_capacity(17);
                for i in 0..=16 {
                    let t = i as f32 * TAU / 16.0;
                    let ex = t.cos() * 5.0;
                    let ey = t.sin() * 2.1;
                    let rx = ex * angle.cos() - ey * angle.sin();
                    let ry = ex * angle.sin() + ey * angle.cos();
                    pts.push(center + Vec2::new(rx, ry));
                }
                p.add(egui::Shape::line(pts, s));
            }
            p.circle_filled(center, 1.25, col);
        }
        "json" | "jsonc" => {
            // Yellow curly braces `{ }`
            let s = Stroke::new(1.25_f32, Color32::from_rgb(203, 203, 65));
            p.line_segment(
                [
                    center + Vec2::new(-1.5, -4.5),
                    center + Vec2::new(-3.8, -2.5),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-3.8, -2.5),
                    center + Vec2::new(-3.8, -0.5),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-3.8, -0.5),
                    center + Vec2::new(-5.0, 0.0),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-5.0, 0.0), center + Vec2::new(-3.8, 0.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-3.8, 0.5), center + Vec2::new(-3.8, 2.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-3.8, 2.5), center + Vec2::new(-1.5, 4.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.5, -4.5), center + Vec2::new(3.8, -2.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, -2.5), center + Vec2::new(3.8, -0.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, -0.5), center + Vec2::new(5.0, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(5.0, 0.0), center + Vec2::new(3.8, 0.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, 0.5), center + Vec2::new(3.8, 2.5)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.8, 2.5), center + Vec2::new(1.5, 4.5)],
                s,
            );
        }
        "toml" | "yaml" | "yml" | "ini" | "cfg" => {
            // Config sliders
            let col = match ext.as_str() {
                "yaml" | "yml" => Color32::from_rgb(203, 96, 119),
                "toml" => Color32::from_rgb(156, 163, 175),
                _ => Color32::from_rgb(168, 168, 158),
            };
            let s = Stroke::new(1.2_f32, col);
            p.line_segment(
                [
                    center + Vec2::new(-4.5, -3.2),
                    center + Vec2::new(4.5, -3.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.5, 0.0), center + Vec2::new(4.5, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.5, 3.2), center + Vec2::new(4.5, 3.2)],
                s,
            );
            p.circle_filled(center + Vec2::new(-1.5, -3.2), 1.4, col);
            p.circle_filled(center + Vec2::new(2.0, 0.0), 1.4, col);
            p.circle_filled(center + Vec2::new(-0.5, 3.2), 1.4, col);
        }
        "env" => {
            // Amber key icon for environment secrets
            let col = Color32::from_rgb(234, 179, 8);
            let s = Stroke::new(1.25_f32, col);
            p.circle_stroke(center + Vec2::new(-2.4, 0.0), 2.5, s);
            p.line_segment(
                [center + Vec2::new(0.1, 0.0), center + Vec2::new(4.8, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(3.0, 0.0), center + Vec2::new(3.0, 2.4)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(4.6, 0.0), center + Vec2::new(4.6, 1.8)],
                s,
            );
        }
        "lock" => {
            // Padlock icon for lockfiles
            let col = Color32::from_rgb(180, 150, 95);
            let s = Stroke::new(1.15_f32, col);
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, 1.8), Vec2::new(7.4, 5.4)),
                Rounding::same(1.2),
                col,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.1, -0.8),
                    center + Vec2::new(-2.1, -3.2),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.1, -3.2),
                    center + Vec2::new(2.1, -3.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(2.1, -3.2), center + Vec2::new(2.1, -0.8)],
                s,
            );
        }
        "md" | "markdown" | "rst" => {
            // Sky-blue Markdown frame with geometric down-arrow + zigzag peak
            let col = Color32::from_rgb(88, 175, 232);
            let s = Stroke::new(1.15_f32, col);
            let r = Rect::from_center_size(center, Vec2::new(11.4, 8.2));
            p.rect_stroke(r, Rounding::same(1.3), s);
            // Left zigzag
            p.line_segment(
                [
                    center + Vec2::new(-4.0, 2.0),
                    center + Vec2::new(-4.0, -2.0),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.0, -2.0),
                    center + Vec2::new(-2.3, 0.0),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.3, 0.0),
                    center + Vec2::new(-0.6, -2.0),
                ],
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-0.6, -2.0),
                    center + Vec2::new(-0.6, 2.0),
                ],
                s,
            );
            // Right down-arrow
            p.line_segment(
                [center + Vec2::new(2.8, -2.2), center + Vec2::new(2.8, 2.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.4, 0.6), center + Vec2::new(2.8, 2.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(4.2, 0.6), center + Vec2::new(2.8, 2.0)],
                s,
            );
        }
        "txt" | "log" => {
            // Soft gray lined document
            let col = Color32::from_rgb(175, 178, 185);
            let s = Stroke::new(1.05_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.2, 11.2)),
                Rounding::same(1.2),
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-2.8, -2.6),
                    center + Vec2::new(2.8, -2.6),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.8, 0.0), center + Vec2::new(2.8, 0.0)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-2.8, 2.6), center + Vec2::new(1.4, 2.6)],
                s,
            );
        }
        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "cs" => {
            // Blue hexagon badge with pure vector `+` bars for C++/C#
            let col = if ext == "cs" {
                Color32::from_rgb(132, 94, 194)
            } else if matches!(ext.as_str(), "cpp" | "cc" | "cxx" | "hpp") {
                Color32::from_rgb(0, 118, 198)
            } else {
                Color32::from_rgb(86, 156, 214)
            };
            let s = Stroke::new(1.3_f32, col);
            let mut pts = Vec::with_capacity(7);
            for i in 0..=6 {
                let a = i as f32 * TAU / 6.0 - TAU / 12.0;
                pts.push(center + Vec2::new(a.cos() * 5.2, a.sin() * 5.2));
            }
            p.add(egui::Shape::line(pts, s));
            if matches!(ext.as_str(), "cpp" | "cc" | "cxx" | "hpp" | "cs") {
                p.line_segment(
                    [center + Vec2::new(-2.0, 0.0), center + Vec2::new(2.0, 0.0)],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(0.0, -2.0), center + Vec2::new(0.0, 2.0)],
                    s,
                );
            } else {
                p.circle_filled(center, 1.8, col);
            }
        }
        "sql" | "db" | "sqlite" => {
            // Database cylinder stack
            let col = Color32::from_rgb(230, 162, 60);
            let s = Stroke::new(1.1_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(8.6, 8.6)),
                Rounding::same(2.6),
                s,
            );
            p.line_segment(
                [
                    center + Vec2::new(-4.3, -1.3),
                    center + Vec2::new(4.3, -1.3),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.3, 1.6), center + Vec2::new(4.3, 1.6)],
                s,
            );
        }
        "java" | "kt" | "kts" => {
            // Coffee cup (Java) / geometric diamond (Kotlin)
            if ext == "java" {
                let col = Color32::from_rgb(229, 108, 66);
                let s = Stroke::new(1.15_f32, col);
                p.rect_stroke(
                    Rect::from_center_size(center + Vec2::new(-0.5, 1.6), Vec2::new(6.8, 5.4)),
                    Rounding::same(1.5),
                    s,
                );
                p.line_segment(
                    [
                        center + Vec2::new(-1.8, -4.4),
                        center + Vec2::new(-1.8, -2.0),
                    ],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(0.8, -4.4), center + Vec2::new(0.8, -2.0)],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(3.0, 0.2), center + Vec2::new(4.4, 1.6)],
                    s,
                );
                p.line_segment(
                    [center + Vec2::new(4.4, 1.6), center + Vec2::new(3.0, 3.0)],
                    s,
                );
            } else {
                let col = Color32::from_rgb(169, 123, 255);
                let r = Rect::from_center_size(center, Vec2::splat(8.8));
                p.rect_stroke(r, Rounding::same(1.0), Stroke::new(1.15_f32, col));
                p.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.25_f32, col));
                p.line_segment([r.center(), r.right_bottom()], Stroke::new(1.25_f32, col));
            }
        }
        "go" => {
            // Cyan horizontal speed capsule + dot
            let col = Color32::from_rgb(0, 173, 216);
            let s = Stroke::new(1.3_f32, col);
            p.circle_stroke(center + Vec2::new(1.0, 0.0), 3.8, s);
            p.line_segment(
                [
                    center + Vec2::new(-5.2, -1.6),
                    center + Vec2::new(-2.8, -1.6),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-4.8, 1.6), center + Vec2::new(-2.4, 1.6)],
                s,
            );
        }
        "rb" => {
            // Ruby red gem polygon
            let col = Color32::from_rgb(204, 52, 45);
            let s = Stroke::new(1.2_f32, col);
            let pts = [
                center + Vec2::new(-3.0, -3.5),
                center + Vec2::new(3.0, -3.5),
                center + Vec2::new(5.0, -0.8),
                center + Vec2::new(0.0, 4.4),
                center + Vec2::new(-5.0, -0.8),
                center + Vec2::new(-3.0, -3.5),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], s);
            }
            p.line_segment(
                [
                    center + Vec2::new(-5.0, -0.8),
                    center + Vec2::new(5.0, -0.8),
                ],
                s,
            );
        }
        "lua" => {
            // Deep blue crescent moon + satellite dot
            let col = Color32::from_rgb(90, 120, 220);
            p.circle_filled(center + Vec2::new(-0.6, 0.4), 4.0, col);
            p.circle_filled(center + Vec2::new(3.8, -3.6), 1.3, col);
        }
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" => {
            // Picture frame with mountain & sun
            let col = Color32::from_rgb(138, 198, 130);
            let s = Stroke::new(1.1_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(10.8, 9.0)),
                Rounding::same(1.3),
                s,
            );
            p.circle_filled(center + Vec2::new(-2.4, -1.6), 1.15, col);
            p.line_segment(
                [
                    center + Vec2::new(-3.8, 3.0),
                    center + Vec2::new(-0.5, -0.2),
                ],
                s,
            );
            p.line_segment(
                [center + Vec2::new(-0.5, -0.2), center + Vec2::new(1.8, 1.8)],
                s,
            );
            p.line_segment(
                [center + Vec2::new(1.8, 1.8), center + Vec2::new(3.8, 0.2)],
                s,
            );
        }
        "exe" | "dll" | "so" | "bin" | "msi" => {
            // Binary/executable steel-blue chip icon
            let col = Color32::from_rgb(120, 175, 225);
            let s = Stroke::new(1.15_f32, col);
            let core = Rect::from_center_size(center, Vec2::splat(6.6));
            p.rect_stroke(core, Rounding::same(1.1), s);
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(2.8)),
                Rounding::same(0.5),
                col,
            );
            for d in [-1.8_f32, 1.8] {
                p.line_segment(
                    [center + Vec2::new(d, -3.3), center + Vec2::new(d, -5.0)],
                    s,
                );
                p.line_segment([center + Vec2::new(d, 3.3), center + Vec2::new(d, 5.0)], s);
                p.line_segment(
                    [center + Vec2::new(-3.3, d), center + Vec2::new(-5.0, d)],
                    s,
                );
                p.line_segment([center + Vec2::new(3.3, d), center + Vec2::new(5.0, d)], s);
            }
        }
        "zip" | "rar" | "7z" | "tar" | "gz" => {
            // Archive box with zipper teeth
            let col = Color32::from_rgb(218, 172, 76);
            let s = Stroke::new(1.15_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.6, 10.6)),
                Rounding::same(1.2),
                s,
            );
            for (idx, dy) in [-3.4_f32, -1.2, 1.0, 3.2].into_iter().enumerate() {
                let dx = if idx % 2 == 0 { -1.0 } else { 1.0 };
                p.rect_filled(
                    Rect::from_center_size(center + Vec2::new(dx * 0.6, dy), Vec2::new(2.4, 1.1)),
                    Rounding::ZERO,
                    col,
                );
            }
        }
        "pdf" => {
            // Crimson document with folded corner and accent band
            let col = Color32::from_rgb(220, 68, 62);
            let s = Stroke::new(1.15_f32, col);
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(9.4, 11.2)),
                Rounding::same(1.2),
                s,
            );
            p.rect_filled(
                Rect::from_center_size(center + Vec2::new(0.0, 1.4), Vec2::new(6.8, 2.8)),
                Rounding::same(0.7),
                col,
            );
        }
        _ => {
            // Generic folded document icon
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

pub fn draw_export_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    // Tray
    let bl = center + Vec2::new(-5.0, 4.5);
    let br = center + Vec2::new(5.0, 4.5);
    p.line_segment([center + Vec2::new(-5.0, 1.5), bl], s);
    p.line_segment([bl, br], s);
    p.line_segment([br, center + Vec2::new(5.0, 1.5)], s);
    // Up arrow
    let top = center + Vec2::new(0.0, -5.0);
    p.line_segment([center + Vec2::new(0.0, 2.0), top], s);
    p.line_segment([top, center + Vec2::new(-2.8, -2.2)], s);
    p.line_segment([top, center + Vec2::new(2.8, -2.2)], s);
}

pub fn draw_paperclip_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.25_f32, color);
    // Diagonal sleek paperclip
    let d = Vec2::new(0.707, -0.707);
    let n = Vec2::new(0.707, 0.707);
    let a = center - d * 4.5 + n * 1.4;
    let b = center + d * 4.2 + n * 1.4;
    let c = center + d * 4.2 - n * 1.8;
    let e = center - d * 2.5 - n * 1.8;
    let f = center - d * 2.5 + n * 0.2;
    let g = center + d * 2.2 + n * 0.2;
    p.line_segment([a, b], s);
    p.line_segment([b, c], s);
    p.line_segment([c, e], s);
    p.line_segment([e, f], s);
    p.line_segment([f, g], s);
}

pub fn draw_fork_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.25_f32, color);
    let top_l = center + Vec2::new(-3.2, -4.0);
    let top_r = center + Vec2::new(3.2, -4.0);
    let mid = center + Vec2::new(0.0, 0.4);
    let bot = center + Vec2::new(0.0, 4.2);
    p.line_segment([top_l, mid], s);
    p.line_segment([top_r, mid], s);
    p.line_segment([mid, bot], s);
    p.circle_filled(top_l, 1.5, color);
    p.circle_filled(top_r, 1.5, color);
    p.circle_filled(bot, 1.5, color);
}

pub fn draw_jump_down_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.35_f32, color);
    let top = center + Vec2::new(0.0, -4.2);
    let tip = center + Vec2::new(0.0, 3.8);
    p.line_segment([top, tip], s);
    p.line_segment([tip, center + Vec2::new(-3.2, 0.6)], s);
    p.line_segment([tip, center + Vec2::new(3.2, 0.6)], s);
}

pub fn draw_agent_mode_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    // Two convex triangles form a razor-sharp filled lightning bolt
    let top_tri = vec![
        center + Vec2::new(1.2, -5.2),
        center + Vec2::new(-3.6, 0.5),
        center + Vec2::new(0.8, 0.5),
    ];
    let bot_tri = vec![
        center + Vec2::new(-1.2, 5.2),
        center + Vec2::new(3.6, -0.5),
        center + Vec2::new(-0.8, -0.5),
    ];
    p.add(egui::Shape::convex_polygon(top_tri, color, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(bot_tri, color, Stroke::NONE));
}

pub fn draw_compact_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.25_f32, color);
    // Horizontal divider line in center
    p.line_segment([center + Vec2::new(-4.8, 0.0), center + Vec2::new(4.8, 0.0)], s);
    // Top inward arrow
    p.line_segment([center + Vec2::new(0.0, -5.0), center + Vec2::new(0.0, -2.1)], s);
    p.line_segment([center + Vec2::new(-2.2, -3.7), center + Vec2::new(0.0, -2.0)], s);
    p.line_segment([center + Vec2::new(2.2, -3.7), center + Vec2::new(0.0, -2.0)], s);
    // Bottom inward arrow
    p.line_segment([center + Vec2::new(0.0, 5.0), center + Vec2::new(0.0, 2.1)], s);
    p.line_segment([center + Vec2::new(-2.2, 3.7), center + Vec2::new(0.0, 2.0)], s);
    p.line_segment([center + Vec2::new(2.2, 3.7), center + Vec2::new(0.0, 2.0)], s);
}

/// Subtle, bold geometric AI spark emblem for the empty Agent chat background,
/// matching the editor area's quiet watermark style.
pub fn draw_agent_watermark(ui: &egui::Ui, center: Pos2, size: f32, color: Color32) {
    let p = ui.painter();
    let r = size * 0.44;
    let waist = r * 0.24;
    // Soft outer rounded frame ring (echoes the editor's square watermark silhouette)
    let outer = Rect::from_center_size(center, Vec2::splat(size));
    p.rect_stroke(
        outer,
        Rounding::same(size * 0.22),
        Stroke::new((size * 0.045).max(2.0), color),
    );
    // 4-point star drawn cleanly from 4 convex triangles + center diamond
    let top = Pos2::new(center.x, center.y - r);
    let bot = Pos2::new(center.x, center.y + r);
    let left = Pos2::new(center.x - r, center.y);
    let right = Pos2::new(center.x + r, center.y);
    let tl = Pos2::new(center.x - waist, center.y - waist);
    let tr = Pos2::new(center.x + waist, center.y - waist);
    let bl = Pos2::new(center.x - waist, center.y + waist);
    let br = Pos2::new(center.x + waist, center.y + waist);
    p.add(egui::Shape::convex_polygon(vec![tl, tr, br, bl], color, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![top, tr, tl], color, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![bot, bl, br], color, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![left, tl, bl], color, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(vec![right, br, tr], color, Stroke::NONE));
}

pub fn draw_mini_plus_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    p.line_segment([center + Vec2::new(-4.0, 0.0), center + Vec2::new(4.0, 0.0)], s);
    p.line_segment([center + Vec2::new(0.0, -4.0), center + Vec2::new(0.0, 4.0)], s);
}

pub fn draw_mini_shield_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.25_f32, color);
    let pts = vec![
        center + Vec2::new(0.0, -4.4),
        center + Vec2::new(3.8, -2.9),
        center + Vec2::new(3.2, 1.3),
        center + Vec2::new(0.0, 4.6),
        center + Vec2::new(-3.2, 1.3),
        center + Vec2::new(-3.8, -2.9),
    ];
    p.add(egui::Shape::closed_line(pts, s));
    p.line_segment([center + Vec2::new(-1.5, 0.1), center + Vec2::new(-0.3, 1.4)], s);
    p.line_segment([center + Vec2::new(-0.3, 1.4), center + Vec2::new(1.8, -1.2)], s);
}

pub fn draw_mini_settings_icon(ui: &egui::Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.2_f32, color);
    let r_ring = 3.2_f32;
    p.circle_stroke(center, r_ring, s);
    p.circle_stroke(center, 1.3, s);
    for i in 0..8 {
        let a = i as f32 * (TAU / 8.0);
        let dir = Vec2::new(a.cos(), a.sin());
        p.line_segment([center + dir * 3.1, center + dir * 4.8], s);
    }
}

// --- Terax-style thin 12px tool-calling icons (matching @hugeicons/core-free-icons) ---

pub fn draw_terax_file_plus_icon(ui: &egui::Ui, c: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    let r = Rect::from_center_size(c, Vec2::new(8.6, 10.2));
    p.rect_stroke(r, Rounding::same(1.5), s);
    // Tiny plus inside bottom-right
    let pc = c + Vec2::new(0.8, 1.3);
    p.line_segment([pc + Vec2::new(-1.8, 0.0), pc + Vec2::new(1.8, 0.0)], s);
    p.line_segment([pc + Vec2::new(0.0, -1.8), pc + Vec2::new(0.0, 1.8)], s);
}

pub fn draw_terax_file_edit_icon(ui: &egui::Ui, c: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    let r = Rect::from_center_size(c + Vec2::new(-0.6, 0.0), Vec2::new(8.2, 10.0));
    p.rect_stroke(r, Rounding::same(1.4), s);
    // Clean text lines
    p.line_segment([c + Vec2::new(-2.8, -2.2), c + Vec2::new(1.4, -2.2)], s);
    p.line_segment([c + Vec2::new(-2.8, 0.2), c + Vec2::new(0.4, 0.2)], s);
    p.line_segment([c + Vec2::new(-2.8, 2.6), c + Vec2::new(-0.6, 2.6)], s);
}

pub fn draw_terax_folder_add_icon(ui: &egui::Ui, c: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    // Folder outline with tab
    let pts = [
        c + Vec2::new(-4.8, -3.2),
        c + Vec2::new(-1.4, -3.2),
        c + Vec2::new(-0.2, -1.8),
        c + Vec2::new(4.8, -1.8),
        c + Vec2::new(4.8, 3.8),
        c + Vec2::new(-4.8, 3.8),
    ];
    p.add(egui::Shape::closed_line(pts.to_vec(), s));
}

pub fn draw_terax_filter_icon(ui: &egui::Ui, c: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    // Sleek funnel matching Hugeicons FilterIcon
    let pts = [
        c + Vec2::new(-4.4, -3.6),
        c + Vec2::new(4.4, -3.6),
        c + Vec2::new(1.0, 0.4),
        c + Vec2::new(1.0, 4.0),
        c + Vec2::new(-1.0, 3.2),
        c + Vec2::new(-1.0, 0.4),
    ];
    p.add(egui::Shape::closed_line(pts.to_vec(), s));
}

pub fn draw_terax_terminal_icon(ui: &egui::Ui, c: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    let r = Rect::from_center_size(c, Vec2::new(10.0, 8.2));
    p.rect_stroke(r, Rounding::same(1.6), s);
    p.line_segment([c + Vec2::new(-2.8, -1.7), c + Vec2::new(-0.8, 0.0)], s);
    p.line_segment([c + Vec2::new(-0.8, 0.0), c + Vec2::new(-2.8, 1.7)], s);
    p.line_segment([c + Vec2::new(0.4, 1.7), c + Vec2::new(2.8, 1.7)], s);
}

pub fn draw_terax_tools_icon(ui: &egui::Ui, c: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.15_f32, color);
    // Minimal diagonal wrench
    p.line_segment([c + Vec2::new(-3.4, 3.4), c + Vec2::new(1.6, -1.6)], s);
    p.circle_stroke(c + Vec2::new(2.6, -2.6), 1.9, s);
}
