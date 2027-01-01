use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::TAU;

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
