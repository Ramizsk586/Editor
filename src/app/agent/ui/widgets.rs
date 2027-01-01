use crate::app::ui::icons;
use crate::app::ui::theme;
use eframe::egui::{
    self, Color32, FontId, Pos2, Rect, RichText,
    Rounding, Sense, Stroke, Vec2,
};
use std::collections::HashMap;

use crate::app::agent::types::*;
/// Smooth collapsible reveal matching terax-ai: `--dur-base: 240ms`,
/// `--ease-premium: cubic-bezier(0.16, 1, 0.3, 1)` approximated cleanly with 1 - (1 - u)^4.
pub(in crate::app::agent) fn animate_terax_reveal(
    ctx: &egui::Context,
    anim_map: &mut HashMap<u64, f32>,
    key: u64,
    open: bool,
    dt: f32,
) -> f32 {
    let target = if open { 1.0_f32 } else { 0.0_f32 };
    let u = anim_map.entry(key).or_insert(target);
    let step = (dt / 0.24_f32).clamp(0.0, 1.0);
    if open && *u < 1.0 {
        *u = (*u + step).min(1.0);
        ctx.request_repaint();
    } else if !open && *u > 0.0 {
        *u = (*u - step).max(0.0);
        ctx.request_repaint();
    }
    let inv = 1.0 - *u;
    1.0 - inv * inv * inv * inv
}

/// Smoothly rotating chevron (closed '>' -> open 'v') matching terax-ai's ArrowDown01Icon animation.
pub(in crate::app::agent) fn draw_rotating_chevron(ui: &egui::Ui, center: Pos2, open_t: f32, color: Color32) {
    let angle = -std::f32::consts::FRAC_PI_2 * (1.0 - open_t.clamp(0.0, 1.0));
    let (sa, ca) = angle.sin_cos();
    let rot = |v: Vec2| Pos2::new(center.x + v.x * ca - v.y * sa, center.y + v.x * sa + v.y * ca);
    let s = Stroke::new(1.3_f32, color);
    let p = ui.painter();
    p.line_segment([rot(Vec2::new(-3.0, -1.6)), rot(Vec2::new(0.0, 1.9))], s);
    p.line_segment([rot(Vec2::new(0.0, 1.9)), rot(Vec2::new(3.0, -1.6))], s);
}

pub(in crate::app::agent) fn draw_chevron(ui: &egui::Ui, center: Pos2, open: bool, color: Color32) {
    draw_rotating_chevron(ui, center, if open { 1.0 } else { 0.0 }, color);
}

/// Crisp 12-step spinner matching terax-ai's `Loading03Icon` (`spin 1s steps(12, end) infinite`).
pub(in crate::app::agent) fn draw_spinner(ui: &egui::Ui, center: Pos2, radius: f32, color: Color32, time_s: f32) {
    let p = ui.painter();
    p.circle_stroke(center, radius, Stroke::new(1.2_f32, blend_alpha(color, 0.22)));
    let step = ((time_s * 12.0).floor() as i32).rem_euclid(12);
    let start = (step as f32 / 12.0) * std::f32::consts::TAU;
    let span = std::f32::consts::TAU * 0.62;
    let segs = 10;
    let pts: Vec<Pos2> = (0..=segs)
        .map(|i| {
            let a = start + span * (i as f32 / segs as f32);
            Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.5_f32, color)));
}

/// Smooth horizontal highlight wave matching terax-ai's `terax-shimmer`.
pub(in crate::app::agent) fn draw_shimmer_label(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    base_col: Color32,
    bright_col: Color32,
    time_s: f32,
) {
    let mut job = egui::text::LayoutJob::default();
    let len = text.chars().count().max(1) as f32;
    let phase = (time_s * 0.9).fract();
    let wave_pos = phase * (len + 6.0) - 3.0;
    for (i, ch) in text.chars().enumerate() {
        let dist = ((i as f32) - wave_pos).abs();
        let boost = (1.0 - dist / 3.2).clamp(0.0, 1.0);
        let boost = boost * boost;
        let col = theme::mix_color(base_col, bright_col, boost);
        let mut s = [0u8; 4];
        job.append(
            ch.encode_utf8(&mut s),
            0.0,
            egui::TextFormat {
                font_id: FontId::proportional(size),
                color: col,
                ..Default::default()
            },
        );
    }
    ui.label(job);
}

pub(in crate::app::agent) fn draw_blinking_dot(ui: &egui::Ui, center: Pos2, color: Color32, time_s: f32, pulse: bool) {
    let alpha = if pulse {
        0.35 + 0.65 * (0.5 + 0.5 * (time_s * 3.0).sin())
    } else {
        1.0
    };
    if pulse {
        ui.painter()
            .circle_filled(center, 4.6, blend_alpha(color, alpha * 0.25));
    }
    ui.painter()
        .circle_filled(center, 2.7, blend_alpha(color, alpha));
}

pub(in crate::app::agent) fn blend_alpha(c: Color32, factor: f32) -> Color32 {
    let a = (c.a() as f32 * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub(in crate::app::agent) fn small_pill_btn(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(10.0).color(fg))
            .fill(bg)
            .rounding(Rounding::same(4.0))
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(0.0, 18.0)),
    );
    resp
}

pub(in crate::app::agent) fn send_stop_btn(
    ui: &mut egui::Ui,
    is_stop: bool,
    enabled: bool,
    accent: Color32,
    _fg: Color32,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), sense);
    let bg = if is_stop {
        theme::ACCENT_RED
    } else if !enabled {
        blend_alpha(accent, 0.25)
    } else if resp.hovered() {
        accent
    } else {
        blend_alpha(accent, 0.9)
    };
    ui.painter().rect_filled(r, Rounding::same(5.0), bg);
    let c = r.center();
    let fg = if is_stop {
        Color32::WHITE
    } else if enabled {
        theme::contrast_fg(accent)
    } else {
        Color32::from_white_alpha(120)
    };
    if is_stop {
        ui.painter().rect_filled(
            Rect::from_center_size(c, Vec2::new(7.5, 7.5)),
            Rounding::same(1.2),
            fg,
        );
    } else {
        let s = Stroke::new(1.7_f32, fg);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, 4.5), c + Vec2::new(0.0, -4.2)], s);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(-3.6, -0.6)], s);
        ui.painter()
            .line_segment([c + Vec2::new(0.0, -4.2), c + Vec2::new(3.6, -0.6)], s);
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub(in crate::app::agent) fn icon_btn_state(
    ui: &mut egui::Ui,
    kind: AgentIcon,
    tooltip: &str,
    color: Color32,
    hover_bg: Color32,
    active: bool,
    active_accent: Color32,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::click());
    if active {
        ui.painter().rect_filled(
            r,
            Rounding::same(4.5),
            blend_alpha(active_accent, 0.16),
        );
        ui.painter().rect_stroke(
            r,
            Rounding::same(4.5),
            Stroke::new(0.75_f32, blend_alpha(active_accent, 0.55)),
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(r, Rounding::same(4.5), hover_bg);
    }
    let c = r.center();
    let p = ui.painter();
    match kind {
        AgentIcon::NewChat => icons::draw_mini_plus_icon(ui, c, color),
        AgentIcon::Shield => icons::draw_mini_shield_icon(ui, c, color),
        AgentIcon::At => {
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                "@",
                FontId::proportional(12.2),
                color,
            );
        }
        AgentIcon::Paperclip => icons::draw_paperclip_icon(ui, c, color),
        AgentIcon::Copy => icons::draw_copy_icon(ui, c, color),
        AgentIcon::Check => icons::draw_check_icon(ui, c, color),
        AgentIcon::Edit => icons::draw_edit_pencil_icon(ui, c, color),
        AgentIcon::Regen => icons::draw_toolbar_refresh(ui, c, color),
        AgentIcon::Fork => icons::draw_fork_icon(ui, c, color),
        AgentIcon::Trash => icons::draw_toolbar_delete(ui, c, color),
        AgentIcon::Continue => icons::draw_jump_down_icon(ui, c, color),
        AgentIcon::Settings => icons::draw_mini_settings_icon(ui, c, color),
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

pub(in crate::app::agent) fn short_model_name(name: &str) -> String {
    let base = name.rsplit('/').next().unwrap_or(name);
    clip_chars(base, 22)
}

pub(in crate::app::agent) fn clip_chars(s: &str, max: usize) -> String {
    let mut it = s.chars();
    let out: String = it.by_ref().take(max).collect();
    if it.next().is_some() {
        format!("{out}...")
    } else {
        out
    }
}
