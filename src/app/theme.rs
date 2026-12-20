use eframe::egui::{self, Color32, Margin, Rounding, Shadow, Stroke, Vec2};

// Exact warm charcoal-olive dark theme sampled from the user's VS Code screenshot
pub const BG_TITLE_BAR: Color32 = Color32::from_rgb(30, 30, 26);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(32, 32, 28);
pub const BG_TAB_BAR: Color32 = Color32::from_rgb(31, 31, 27);
pub const BG_TAB_INACTIVE: Color32 = Color32::from_rgb(32, 32, 28);
pub const BG_EDITOR: Color32 = Color32::from_rgb(41, 41, 36);
pub const BG_EDITOR_ACTIVE_LINE: Color32 = Color32::from_rgb(51, 51, 44);
pub const BG_TERMINAL: Color32 = Color32::from_rgb(32, 32, 28);
pub const BG_STATUS_BAR: Color32 = Color32::from_rgb(30, 30, 26);
pub const BG_INPUT: Color32 = Color32::from_rgb(42, 42, 37);
pub const BG_POPUP: Color32 = Color32::from_rgb(36, 36, 31);
pub const BG_HOVER: Color32 = Color32::from_rgb(48, 48, 42);
pub const BG_SELECTED: Color32 = Color32::from_rgb(63, 63, 54);
pub const BG_SELECTED_INACTIVE: Color32 = Color32::from_rgb(50, 50, 43);

pub const BORDER: Color32 = Color32::from_rgb(49, 49, 43);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(66, 66, 58);
pub const TREE_GUIDE: Color32 = Color32::from_rgb(58, 58, 50);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(212, 212, 206);
pub const TEXT_BRIGHT: Color32 = Color32::from_rgb(236, 236, 230);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(138, 138, 130);
pub const TEXT_DIM: Color32 = Color32::from_rgb(98, 98, 91);

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(56, 152, 218);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(106, 185, 114);
pub const ACCENT_YELLOW: Color32 = Color32::from_rgb(225, 192, 92);
pub const ACCENT_RED: Color32 = Color32::from_rgb(224, 96, 86);
pub const ACCENT_CLOSE_HOVER: Color32 = Color32::from_rgb(196, 43, 28);

pub const WATERMARK: Color32 = Color32::from_rgb(31, 31, 27);
pub const KEYCAP_BG: Color32 = Color32::from_rgb(49, 49, 43);
pub const KEYCAP_BORDER: Color32 = Color32::from_rgb(64, 64, 56);

use std::sync::RwLock;

#[derive(Clone, Copy)]
pub struct Palette {
    pub is_light: bool,
    pub bg_title_bar: Color32,
    pub bg_sidebar: Color32,
    pub bg_tab_bar: Color32,
    pub bg_tab_inactive: Color32,
    pub bg_editor: Color32,
    pub bg_editor_active_line: Color32,
    pub bg_terminal: Color32,
    pub bg_status_bar: Color32,
    pub bg_input: Color32,
    pub bg_popup: Color32,
    pub bg_hover: Color32,
    pub bg_selected: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_bright: Color32,
    pub text_muted: Color32,
    pub text_dim: Color32,
}

static ACTIVE_PALETTE: RwLock<Palette> = RwLock::new(Palette {
    is_light: false,
    bg_title_bar: BG_TITLE_BAR,
    bg_sidebar: BG_SIDEBAR,
    bg_tab_bar: BG_TAB_BAR,
    bg_tab_inactive: BG_TAB_INACTIVE,
    bg_editor: BG_EDITOR,
    bg_editor_active_line: BG_EDITOR_ACTIVE_LINE,
    bg_terminal: BG_TERMINAL,
    bg_status_bar: BG_STATUS_BAR,
    bg_input: BG_INPUT,
    bg_popup: BG_POPUP,
    bg_hover: BG_HOVER,
    bg_selected: BG_SELECTED,
    border: BORDER,
    border_strong: BORDER_STRONG,
    text_primary: TEXT_PRIMARY,
    text_bright: TEXT_BRIGHT,
    text_muted: TEXT_MUTED,
    text_dim: TEXT_DIM,
});

pub fn palette() -> Palette {
    ACTIVE_PALETTE.read().map(|p| *p).unwrap_or(Palette {
        is_light: false,
        bg_title_bar: BG_TITLE_BAR,
        bg_sidebar: BG_SIDEBAR,
        bg_tab_bar: BG_TAB_BAR,
        bg_tab_inactive: BG_TAB_INACTIVE,
        bg_editor: BG_EDITOR,
        bg_editor_active_line: BG_EDITOR_ACTIVE_LINE,
        bg_terminal: BG_TERMINAL,
        bg_status_bar: BG_STATUS_BAR,
        bg_input: BG_INPUT,
        bg_popup: BG_POPUP,
        bg_hover: BG_HOVER,
        bg_selected: BG_SELECTED,
        border: BORDER,
        border_strong: BORDER_STRONG,
        text_primary: TEXT_PRIMARY,
        text_bright: TEXT_BRIGHT,
        text_muted: TEXT_MUTED,
        text_dim: TEXT_DIM,
    })
}

pub fn apply_theme(ctx: &egui::Context) {
    apply_theme_variant(ctx, false, 0, ACCENT_BLUE);
}

pub fn apply_theme_variant(
    ctx: &egui::Context,
    is_light: bool,
    color_theme_idx: usize,
    accent: Color32,
) {
    let (bg_panel, bg_popup, bg_input, bg_hover, bg_sel, border, border_strong, text_primary, text_bright) =
        if is_light {
            (
                Color32::from_rgb(252, 252, 250), // Crisp warm white editor
                Color32::from_rgb(255, 255, 255), // Pure white popups
                Color32::from_rgb(243, 244, 246), // Soft neutral input
                Color32::from_rgb(233, 236, 240), // Subtle hover
                Color32::from_rgb(219, 229, 242), // Clear soft selection
                Color32::from_rgb(218, 221, 226), // Crisp subtle border
                Color32::from_rgb(188, 194, 202), // Strong border
                Color32::from_rgb(31, 35, 40),    // High-contrast ink text
                Color32::from_rgb(13, 17, 23),    // Deep charcoal headings
            )
        } else {
            match color_theme_idx {
                1 => (
                    // Charcoal Olive
                    Color32::from_rgb(33, 35, 30),
                    Color32::from_rgb(29, 31, 26),
                    Color32::from_rgb(39, 42, 35),
                    Color32::from_rgb(47, 50, 42),
                    Color32::from_rgb(60, 65, 54),
                    Color32::from_rgb(52, 56, 46),
                    Color32::from_rgb(72, 77, 64),
                    TEXT_PRIMARY,
                    TEXT_BRIGHT,
                ),
                2 => (
                    // Midnight Slate
                    Color32::from_rgb(22, 27, 36),
                    Color32::from_rgb(18, 22, 30),
                    Color32::from_rgb(27, 33, 44),
                    Color32::from_rgb(36, 44, 58),
                    Color32::from_rgb(46, 58, 78),
                    Color32::from_rgb(42, 50, 66),
                    Color32::from_rgb(62, 74, 96),
                    Color32::from_rgb(212, 220, 232),
                    Color32::from_rgb(238, 242, 248),
                ),
                _ => (
                    // Kilo Warm Dark (default)
                    BG_EDITOR,
                    BG_POPUP,
                    BG_INPUT,
                    BG_HOVER,
                    BG_SELECTED,
                    BORDER,
                    BORDER_STRONG,
                    TEXT_PRIMARY,
                    TEXT_BRIGHT,
                ),
            }
        };

    if let Ok(mut pal) = ACTIVE_PALETTE.write() {
        let (bar, side, active_line, muted, dim) = if is_light {
            (
                Color32::from_rgb(236, 239, 243),
                Color32::from_rgb(244, 246, 248),
                Color32::from_rgb(241, 245, 250),
                Color32::from_rgb(89, 99, 110),
                Color32::from_rgb(132, 141, 151),
            )
        } else {
            match color_theme_idx {
                1 => (
                    Color32::from_rgb(24, 26, 22),
                    Color32::from_rgb(27, 29, 24),
                    Color32::from_rgb(43, 46, 38),
                    TEXT_MUTED,
                    TEXT_DIM,
                ),
                2 => (
                    Color32::from_rgb(15, 19, 27),
                    Color32::from_rgb(18, 23, 32),
                    Color32::from_rgb(32, 40, 54),
                    Color32::from_rgb(142, 156, 176),
                    Color32::from_rgb(100, 114, 134),
                ),
                _ => (BG_TITLE_BAR, BG_SIDEBAR, BG_EDITOR_ACTIVE_LINE, TEXT_MUTED, TEXT_DIM),
            }
        };
        *pal = Palette {
            is_light,
            bg_title_bar: bar,
            bg_sidebar: side,
            bg_tab_bar: side,
            bg_tab_inactive: side,
            bg_editor: bg_panel,
            bg_editor_active_line: active_line,
            bg_terminal: side,
            bg_status_bar: bar,
            bg_input,
            bg_popup,
            bg_hover,
            bg_selected: bg_sel,
            border,
            border_strong,
            text_primary,
            text_bright,
            text_muted: muted,
            text_dim: dim,
        };
    }

    let mut visuals = if is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.dark_mode = !is_light;
    visuals.override_text_color = Some(text_primary);
    visuals.panel_fill = bg_panel;
    visuals.window_fill = bg_popup;
    visuals.extreme_bg_color = bg_input;
    visuals.faint_bg_color = bg_hover;
    visuals.code_bg_color = bg_input;

    visuals.window_rounding = Rounding::same(6.0);
    visuals.menu_rounding = Rounding::same(5.0);
    visuals.window_shadow = Shadow {
        offset: Vec2::new(0.0, 6.0),
        blur: 18.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if is_light { 45 } else { 120 }),
    };
    visuals.popup_shadow = Shadow {
        offset: Vec2::new(0.0, 4.0),
        blur: 14.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if is_light { 40 } else { 110 }),
    };
    visuals.window_stroke = Stroke::new(1.0_f32, border_strong);

    visuals.widgets.noninteractive.bg_fill = bg_panel;
    visuals.widgets.noninteractive.weak_bg_fill = bg_panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text_primary);
    visuals.widgets.noninteractive.rounding = Rounding::same(3.0);

    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = bg_hover;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_primary);
    visuals.widgets.inactive.rounding = Rounding::same(4.0);

    visuals.widgets.hovered.bg_fill = bg_hover;
    visuals.widgets.hovered.weak_bg_fill = bg_sel;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, text_bright);
    visuals.widgets.hovered.rounding = Rounding::same(4.0);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = bg_sel;
    visuals.widgets.active.weak_bg_fill = bg_sel;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, text_bright);
    visuals.widgets.active.rounding = Rounding::same(4.0);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = bg_sel;
    visuals.widgets.open.weak_bg_fill = bg_sel;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, text_bright);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent);
    visuals.text_cursor.stroke = Stroke::new(1.8_f32, text_bright);
    visuals.hyperlink_color = accent;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.window_margin = Margin::same(10.0);
    style.spacing.menu_margin = Margin::symmetric(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    // Invisible scrollbars globally (still scrollable via mouse wheel / trackpad)
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 0.0;
    style.spacing.scroll.floating_width = 0.0;
    style.spacing.scroll.bar_inner_margin = 0.0;
    style.spacing.scroll.bar_outer_margin = 0.0;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.dormant_handle_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.0;
    style.spacing.scroll.active_handle_opacity = 0.0;
    style.spacing.scroll.interact_background_opacity = 0.0;
    style.spacing.scroll.interact_handle_opacity = 0.0;
    style.spacing.scroll.handle_min_length = 0.0;
    style.interaction.tooltip_delay = 0.35;
    ctx.set_style(style);
}

pub fn build_app_icon() -> egui::IconData {
    let size: usize = 32;
    let mut rgba = vec![0u8; size * size * 4];
    let r = (size / 6) as i32;
    for y in 0..size {
        for x in 0..size {
            let xi = x as i32;
            let yi = y as i32;
            let dx = (r - xi).max(0).max(xi - (size as i32 - 1 - r));
            let dy = (r - yi).max(0).max(yi - (size as i32 - 1 - r));
            let idx = (y * size + x) * 4;
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let bg_r = (30 + (x * 20 / size)) as u8;
            let bg_g = (41 + (y * 30 / size)) as u8;
            let bg_b = (59 + ((x + y) * 40 / (2 * size))) as u8;
            let t = (size / 10).max(2);
            let in_bar = x >= size / 4
                && x <= 3 * size / 4
                && ((y >= size / 4 && y <= size / 4 + t)
                    || (y >= size / 2 - (size / 16).max(1)
                        && y <= size / 2 + (size / 16).max(1))
                    || (y >= 3 * size / 4 - t && y <= 3 * size / 4));
            let in_left = x >= size / 4 && x <= size / 4 + t && y >= size / 4 && y <= 3 * size / 4;
            if in_bar || in_left {
                rgba[idx] = 56;
                rgba[idx + 1] = 189;
                rgba[idx + 2] = 248;
                rgba[idx + 3] = 255;
            } else {
                rgba[idx] = bg_r;
                rgba[idx + 1] = bg_g;
                rgba[idx + 2] = bg_b;
                rgba[idx + 3] = 255;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

