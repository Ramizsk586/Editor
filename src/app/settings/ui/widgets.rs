use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::settings::*;
pub(in crate::app::settings) fn draw_section_header(ui: &mut egui::Ui, title: &str, pal: &theme::Palette) {
    ui.label(
        RichText::new(title)
            .size(11.6)
            .strong()
            .color(pal.text_muted),
    );
    ui.add_space(6.0);
}

pub(in crate::app::settings) fn draw_badge_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        FontId::proportional(10.0),
        color,
    );
    let (r, _) = ui.allocate_exact_size(Vec2::new(g.size().x + 12.0, 18.0), Sense::hover());
    ui.painter().rect_filled(
        r,
        Rounding::same(9.0),
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 24),
    );
    ui.painter().rect_stroke(
        r,
        Rounding::same(9.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 80)),
    );
    ui.painter().galley(
        Pos2::new(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5),
        g,
        color,
    );
}

pub(in crate::app::settings) fn draw_segmented_str(
    ui: &mut egui::Ui,
    id_salt: &str,
    options: &[(&str, &str)],
    value: &mut String,
    accent: Color32,
    pal: &theme::Palette,
) {
    let accent_fg = theme::contrast_fg(accent);
    Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(2.5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                for &(key, label) in options.iter() {
                    let active = value.as_str() == key;
                    let g = ui.painter().layout_no_wrap(
                        label.to_string(),
                        FontId::proportional(11.1),
                        if active { accent_fg } else { pal.text_muted },
                    );
                    let w = (g.size().x + 18.0).max(46.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 23.0), Sense::click());
                    let _ = ui.make_persistent_id((id_salt, key));
                    if active {
                        ui.painter().rect_filled(r, Rounding::same(6.0), accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(6.0), pal.bg_hover);
                    }
                    ui.painter().galley(
                        Pos2::new(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5),
                        g,
                        if active { accent_fg } else { pal.text_muted },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *value = key.to_string();
                    }
                }
            });
        });
}

pub(in crate::app::settings) fn draw_segmented_usize(
    ui: &mut egui::Ui,
    id_salt: &str,
    options: &[(usize, &str)],
    value: &mut usize,
    accent: Color32,
    pal: &theme::Palette,
) {
    let accent_fg = theme::contrast_fg(accent);
    Frame::none()
        .fill(pal.bg_input)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(2.5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                for &(key, label) in options.iter() {
                    let active = *value == key;
                    let g = ui.painter().layout_no_wrap(
                        label.to_string(),
                        FontId::proportional(11.1),
                        if active { accent_fg } else { pal.text_muted },
                    );
                    let w = (g.size().x + 18.0).max(40.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 23.0), Sense::click());
                    let _ = ui.make_persistent_id((id_salt, key));
                    if active {
                        ui.painter().rect_filled(r, Rounding::same(6.0), accent);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(6.0), pal.bg_hover);
                    }
                    ui.painter().galley(
                        Pos2::new(r.center().x - g.size().x * 0.5, r.center().y - g.size().y * 0.5),
                        g,
                        if active { accent_fg } else { pal.text_muted },
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *value = key;
                    }
                }
            });
        });
}

pub(in crate::app::settings) fn draw_theme_swatch_card(
    ui: &egui::Ui,
    r: Rect,
    pv: theme::ThemePreviewColors,
    name: &str,
    selected: bool,
    accent: Color32,
    pal: &theme::Palette,
) {
    let p = ui.painter();
    let rnd = Rounding::same(9.0);
    p.rect_filled(r, rnd, pv.editor);
    // Title strip at top
    let top_h = 10.0;
    p.rect_filled(
        Rect::from_min_size(r.left_top(), Vec2::new(r.width(), top_h)),
        Rounding { nw: 9.0, ne: 9.0, sw: 0.0, se: 0.0 },
        pv.title_bar,
    );
    // Mini sidebar
    let side_w = r.width() * 0.24;
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(r.left(), r.top() + top_h),
            Pos2::new(r.left() + side_w, r.bottom() - 20.0),
        ),
        Rounding::ZERO,
        pv.sidebar,
    );
    // Tiny simulated code lines
    for (i, wfrac) in [0.46_f32, 0.34, 0.54].iter().enumerate() {
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(r.left() + side_w + 8.0, r.top() + top_h + 6.0 + i as f32 * 6.5),
                Vec2::new((r.width() - side_w - 20.0) * *wfrac, 2.8),
            ),
            Rounding::same(1.5),
            if i == 0 { pv.accent_hint } else { pv.text_bar },
        );
    }
    // Bottom label strip
    let lbl_bar = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - 20.0), r.right_bottom());
    p.rect_filled(
        lbl_bar,
        Rounding { nw: 0.0, ne: 0.0, sw: 9.0, se: 9.0 },
        pv.title_bar,
    );
    p.circle_filled(Pos2::new(lbl_bar.left() + 10.0, lbl_bar.center().y), 3.4, pv.accent_hint);
    let label_col = if selected { accent } else { pal.text_bright };
    let _ = label_col;
    let pv_is_dark = (0.2126 * pv.title_bar.r() as f32
        + 0.7152 * pv.title_bar.g() as f32
        + 0.0722 * pv.title_bar.b() as f32)
        < 130.0;
    p.text(
        Pos2::new(lbl_bar.left() + 19.0, lbl_bar.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(10.0),
        if pv_is_dark { Color32::from_rgb(232, 234, 240) } else { Color32::from_rgb(24, 28, 36) },
    );
    if selected {
        p.rect_stroke(r, rnd, Stroke::new(2.0_f32, accent));
        let ck = Pos2::new(r.right() - 10.0, r.top() + 10.0);
        p.circle_filled(ck, 6.2, accent);
        icons::draw_check_icon(ui, ck, theme::contrast_fg(accent));
    } else {
        p.rect_stroke(r, rnd, Stroke::new(1.0_f32, pv.border));
    }
}

pub(in crate::app::settings) fn draw_row_divider(ui: &mut egui::Ui, color: Color32) {
    let y = ui.cursor().top();
    ui.painter().line_segment(
        [
            Pos2::new(ui.max_rect().left(), y),
            Pos2::new(ui.max_rect().right(), y),
        ],
        Stroke::new(1.0_f32, color),
    );
}

pub(in crate::app::settings) fn draw_setting_row(ui: &mut egui::Ui, title: &str, desc: &str, right: impl FnOnce(&mut egui::Ui)) {
    draw_setting_row_pad(ui, title, desc, 12.0, right);
}

pub(in crate::app::settings) fn draw_setting_row_pad(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    pad_y: f32,
    right: impl FnOnce(&mut egui::Ui),
) {
    let pal = theme::palette();
    Frame::none()
        .inner_margin(Margin::symmetric(0.0, pad_y))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(12.6)
                            .strong()
                            .color(pal.text_bright),
                    );
                    ui.label(RichText::new(desc).size(11.1).color(pal.text_dim));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), right);
            });
        });
}

pub(in crate::app::settings) fn draw_pill_toggle(ui: &mut egui::Ui, id_salt: &str, value: &mut bool, accent: Color32) {
    let pal = theme::palette();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let bg = if *value {
        accent
    } else if pal.is_light {
        Color32::from_rgb(203, 210, 219)
    } else {
        theme::mix_color(pal.bg_card, pal.border_strong, 0.75)
    };
    ui.painter().rect_filled(r, Rounding::same(11.0), bg);
    let knob_x = if *value {
        r.right() - 11.0
    } else {
        r.left() + 11.0
    };
    ui.painter().circle_filled(
        Pos2::new(knob_x, r.center().y),
        8.0,
        if *value {
            theme::contrast_fg(accent)
        } else if pal.is_light {
            Color32::WHITE
        } else {
            pal.text_primary
        },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let _ = id_salt;
    if resp.clicked() {
        *value = !*value;
    }
}

pub(in crate::app::settings) fn draw_value_pill(ui: &mut egui::Ui, text: &str, width: f32) {
    let pal = theme::palette();
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::same(6.0), pal.bg_input);
    ui.painter()
        .rect_stroke(r, Rounding::same(6.0), Stroke::new(1.0_f32, pal.border_strong));
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::monospace(10.8),
        pal.text_bright,
    );
}

pub(in crate::app::settings) fn draw_modern_slider_bar(
    ui: &mut egui::Ui,
    id_salt: &str,
    track_w: f32,
    fraction: f32,
    accent: Color32,
) -> Option<f32> {
    let pal = theme::palette();
    let frac = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(track_w, 24.0), Sense::hover());
    let resp = ui.interact(rect, Id::new(id_salt), Sense::click_and_drag());
    let pad = 8.0_f32;
    let x0 = rect.left() + pad;
    let x1 = rect.right() - pad;
    let span = (x1 - x0).max(1.0);
    let cy = rect.center().y;

    let mut out = None;
    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let nf = ((pos.x - x0) / span).clamp(0.0, 1.0);
            out = Some(nf);
        }
    }
    let display_f = out.unwrap_or(frac);
    let kx = x0 + span * display_f;

    let p = ui.painter();
    p.rect_filled(
        Rect::from_min_max(Pos2::new(x0, cy - 2.5), Pos2::new(x1, cy + 2.5)),
        Rounding::same(2.5),
        pal.border_strong,
    );
    if kx > x0 {
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x0, cy - 2.5), Pos2::new(kx, cy + 2.5)),
            Rounding::same(2.5),
            accent,
        );
    }
    let r = if resp.hovered() || resp.dragged() { 7.6 } else { 6.6 };
    p.circle_filled(
        Pos2::new(kx, cy),
        r,
        if pal.is_light { Color32::WHITE } else { Color32::from_rgb(245, 245, 242) },
    );
    p.circle_stroke(
        Pos2::new(kx, cy),
        r,
        Stroke::new(
            1.5_f32,
            if resp.hovered() || resp.dragged() { accent } else { pal.border_strong },
        ),
    );
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    out
}

pub(in crate::app::settings) fn draw_log_u32_slider(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut u32,
    min_v: u32,
    max_v: u32,
    accent: Color32,
) {
    let lbl = value.to_string();
    draw_value_pill(ui, &lbl, 62.0);
    ui.add_space(10.0);
    let lo = (min_v.max(1) as f32).ln();
    let hi = (max_v.max(min_v + 1) as f32).ln();
    let frac = ((((*value).clamp(min_v, max_v)) as f32).ln() - lo) / (hi - lo);
    if let Some(nf) = draw_modern_slider_bar(ui, id_salt, 190.0, frac, accent) {
        let raw = (lo + nf * (hi - lo)).exp();
        let snapped = ((raw / 256.0).round() * 256.0).clamp(min_v as f32, max_v as f32) as u32;
        *value = snapped.max(min_v).min(max_v);
    }
}

pub(in crate::app::settings) fn draw_font_slider_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    reset_id: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    accent: Color32,
) {
    let pal = theme::palette();
    draw_setting_row(ui, title, desc, |ui| {
        let (rr, rresp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
        ui.painter().rect_filled(
            rr,
            Rounding::same(6.0),
            if rresp.hovered() { pal.bg_hover } else { pal.bg_input },
        );
        ui.painter().rect_stroke(rr, Rounding::same(6.0), Stroke::new(1.0_f32, pal.border));
        icons::draw_toolbar_refresh(ui, rr.center(), pal.text_muted);
        if rresp.on_hover_text("Reset").clicked() {
            *value = default_val;
        }
        ui.add_space(8.0);
        let txt = format!("{value:.1}px").replace(".0px", "px");
        draw_value_pill(ui, &txt, 54.0);
        ui.add_space(8.0);
        ui.label(RichText::new("A").size(14.5).color(pal.text_muted));
        let lo = *range.start();
        let hi = *range.end();
        let frac = ((*value - lo) / (hi - lo).max(0.001)).clamp(0.0, 1.0);
        if let Some(nf) = draw_modern_slider_bar(ui, reset_id, 160.0, frac, accent) {
            let v = lo + nf * (hi - lo);
            *value = ((v * 2.0).round() / 2.0).clamp(lo, hi);
        }
        ui.label(RichText::new("A").size(10.5).color(pal.text_muted));
    });
}

pub(in crate::app::settings) fn draw_modal_input(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut String,
    hint: &str,
    width: f32,
    password: bool,
    accent: Color32,
) -> egui::Response {
    let pal = theme::palette();
    let fid = Id::new(id_salt);
    let has_focus = ui.memory(|m| m.has_focus(fid));
    let (fr, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    ui.painter().rect_filled(fr, Rounding::same(8.0), pal.bg_input);
    ui.painter().rect_stroke(
        fr,
        Rounding::same(8.0),
        Stroke::new(1.0_f32, if has_focus { accent } else { pal.border_strong }),
    );
    let inner = fr.shrink2(Vec2::new(10.0, 2.0));
    let mut sub = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    sub.set_clip_rect(inner);
    sub.add_sized(
        [inner.width(), 20.0],
        egui::TextEdit::singleline(value)
            .id(fid)
            .desired_width(inner.width())
            .clip_text(true)
            .password(password)
            .hint_text(hint)
            .frame(false),
    )
}

pub(in crate::app::settings) fn draw_theme_preview_card(
    ui: &egui::Ui,
    r: Rect,
    mode: ThemeMode,
    selected: bool,
    accent: Color32,
) {
    let pal = theme::palette();
    let p = ui.painter();
    let rnd = Rounding::same(10.0);
    let draw_mini_window = |clip: Rect, light: bool| {
        let cp = p.with_clip_rect(clip);
        let backdrop = if light {
            Color32::from_rgb(176, 198, 232)
        } else {
            Color32::from_rgb(20, 36, 62)
        };
        cp.rect_filled(r, rnd, backdrop);
        let win = r.shrink2(Vec2::new(15.0, 13.0));
        let win_bg = if light {
            Color32::from_rgb(242, 245, 250)
        } else {
            Color32::from_rgb(22, 24, 28)
        };
        cp.rect_filled(win, Rounding::same(7.0), win_bg);
        for (i, dc) in [
            Color32::from_rgb(255, 95, 86),
            Color32::from_rgb(255, 189, 46),
            Color32::from_rgb(39, 201, 63),
        ]
        .iter()
        .enumerate()
        {
            cp.circle_filled(
                Pos2::new(win.left() + 10.0 + i as f32 * 7.5, win.top() + 9.0),
                2.1,
                *dc,
            );
        }
        let bar_c = if light {
            Color32::from_rgb(208, 215, 226)
        } else {
            Color32::from_rgb(56, 60, 68)
        };
        for i in 0..4 {
            cp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(win.left() + 8.0, win.top() + 21.0 + i as f32 * 9.5),
                    Vec2::new(if i == 0 { 26.0 } else { 19.0 }, 3.4),
                ),
                Rounding::same(1.5),
                bar_c,
            );
        }
        let ed = Rect::from_min_max(
            Pos2::new(win.left() + 42.0, win.top() + 17.0),
            Pos2::new(win.right() - 8.0, win.bottom() - 8.0),
        );
        cp.rect_filled(
            ed,
            Rounding::same(5.0),
            if light { Color32::WHITE } else { Color32::from_rgb(32, 35, 42) },
        );
        for i in 0..3 {
            cp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(ed.left() + 9.0, ed.top() + 9.0 + i as f32 * 9.0),
                    Vec2::new((ed.width() - 24.0) * if i == 1 { 0.85 } else { 0.55 }, 3.2),
                ),
                Rounding::same(1.5),
                if i == 0 { accent.gamma_multiply(0.75) } else { bar_c },
            );
        }
        cp.circle_filled(
            Pos2::new(ed.right() - 9.0, ed.bottom() - 8.5),
            4.0,
            accent,
        );
    };

    match mode {
        ThemeMode::Light => draw_mini_window(r, true),
        ThemeMode::Dark => draw_mini_window(r, false),
        ThemeMode::System => {
            let split = Rect::from_min_max(r.left_top(), Pos2::new(r.center().x, r.bottom()));
            let split_r = Rect::from_min_max(Pos2::new(r.center().x, r.top()), r.right_bottom());
            draw_mini_window(split, true);
            draw_mini_window(split_r, false);
        }
    }

    if selected {
        p.rect_stroke(r, rnd, Stroke::new(2.0_f32, accent));
    } else {
        p.rect_stroke(r, rnd, Stroke::new(1.0_f32, pal.border_strong));
    }
}

pub(in crate::app::settings) fn draw_shortcut_preview_card(ui: &mut egui::Ui, size: Vec2, is_ctrl: bool, accent: Color32) {
    let pal = theme::palette();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let backdrop = if pal.is_light {
        Color32::from_rgb(220, 230, 244)
    } else {
        theme::mix_color(pal.bg_card, Color32::from_rgb(20, 32, 54), 0.6)
    };
    p.rect_filled(r, Rounding::same(10.0), backdrop);
    p.rect_stroke(r, Rounding::same(10.0), Stroke::new(1.0_f32, pal.border_strong));
    let win = r.shrink2(Vec2::new(16.0, 14.0));
    p.rect_filled(win, Rounding::same(6.0), pal.bg_editor);
    for (i, dc) in [
        Color32::from_rgb(255, 95, 86),
        Color32::from_rgb(255, 189, 46),
        Color32::from_rgb(39, 201, 63),
    ]
    .iter()
    .enumerate()
    {
        p.circle_filled(
            Pos2::new(win.left() + 9.0 + i as f32 * 7.0, win.top() + 8.0),
            2.0,
            *dc,
        );
    }
    let labels = if is_ctrl {
        ["Ctrl+P", "Ctrl+S", "Ctrl+,"]
    } else {
        ["Alt+Y", "Alt+N", "F7"]
    };
    let accent_fg = theme::contrast_fg(accent);
    for (i, lbl) in labels.iter().enumerate() {
        let kr = if is_ctrl {
            Rect::from_min_size(
                Pos2::new(win.left() + 26.0 + i as f32 * 50.0, win.top() + 24.0),
                Vec2::new(44.0, 20.0),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(win.left() + 18.0, win.top() + 18.0 + i as f32 * 18.0),
                Vec2::new(44.0, 15.0),
            )
        };
        if kr.right() <= win.right() - 4.0 && kr.bottom() <= win.bottom() - 4.0 {
            p.rect_filled(
                kr,
                Rounding::same(5.0),
                if i == 0 { accent } else { pal.bg_input },
            );
            p.rect_stroke(
                kr,
                Rounding::same(5.0),
                Stroke::new(1.0_f32, if i == 0 { accent } else { pal.border_strong }),
            );
            p.text(
                kr.center(),
                Align2::CENTER_CENTER,
                *lbl,
                FontId::monospace(8.8),
                if i == 0 { accent_fg } else { pal.text_primary },
            );
        }
    }
}
