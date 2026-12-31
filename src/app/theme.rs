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
pub const TEXT_MUTED: Color32 = Color32::from_rgb(154, 154, 145);
pub const TEXT_DIM: Color32 = Color32::from_rgb(122, 122, 113);

pub const ACCENT_BLUE: Color32 = Color32::from_rgb(56, 152, 218);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(106, 185, 114);
pub const ACCENT_YELLOW: Color32 = Color32::from_rgb(225, 192, 92);
pub const ACCENT_RED: Color32 = Color32::from_rgb(224, 96, 86);
pub const ACCENT_CLOSE_HOVER: Color32 = Color32::from_rgb(196, 43, 28);

pub const WATERMARK: Color32 = Color32::from_rgb(31, 31, 27);
pub const KEYCAP_BG: Color32 = Color32::from_rgb(49, 49, 43);
pub const KEYCAP_BORDER: Color32 = Color32::from_rgb(64, 64, 56);

use std::sync::RwLock;

#[allow(dead_code)]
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
    pub bg_nav: Color32,
    pub bg_nav_active: Color32,
    pub bg_card: Color32,
    pub divider: Color32,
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
    bg_nav: Color32::from_rgb(26, 26, 24),
    bg_nav_active: Color32::from_rgb(46, 46, 41),
    bg_card: Color32::from_rgb(39, 39, 35),
    divider: Color32::from_rgb(50, 50, 44),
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
        bg_nav: Color32::from_rgb(26, 26, 24),
        bg_nav_active: Color32::from_rgb(46, 46, 41),
        bg_card: Color32::from_rgb(39, 39, 35),
        divider: Color32::from_rgb(50, 50, 44),
    })
}

/// Returns high-contrast dark or light ink for text/icons rendered on top of `bg`.
pub fn contrast_fg(bg: Color32) -> Color32 {
    let lum = 0.2126 * (bg.r() as f32) + 0.7152 * (bg.g() as f32) + 0.0722 * (bg.b() as f32);
    if lum > 142.0 {
        Color32::from_rgb(18, 22, 20)
    } else {
        Color32::from_rgb(250, 251, 252)
    }
}

/// Linearly interpolates two opaque colors in sRGB space.
pub fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8;
    let g = (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8;
    let bl = (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8;
    Color32::from_rgb(r, g, bl)
}

#[derive(Clone, Copy)]
pub struct ThemePreviewColors {
    pub title_bar: Color32,
    pub sidebar: Color32,
    pub editor: Color32,
    pub border: Color32,
    pub accent_hint: Color32,
    pub text_bar: Color32,
}

pub fn dark_theme_preview(idx: usize) -> ThemePreviewColors {
    match idx {
        1 => ThemePreviewColors {
            // Charcoal Olive
            title_bar: Color32::from_rgb(24, 26, 22),
            sidebar: Color32::from_rgb(27, 29, 24),
            editor: Color32::from_rgb(33, 35, 30),
            border: Color32::from_rgb(56, 61, 50),
            accent_hint: Color32::from_rgb(156, 204, 118),
            text_bar: Color32::from_rgb(112, 118, 102),
        },
        2 => ThemePreviewColors {
            // Midnight Slate
            title_bar: Color32::from_rgb(15, 19, 27),
            sidebar: Color32::from_rgb(18, 23, 32),
            editor: Color32::from_rgb(22, 27, 36),
            border: Color32::from_rgb(46, 56, 74),
            accent_hint: Color32::from_rgb(96, 165, 250),
            text_bar: Color32::from_rgb(100, 116, 139),
        },
        3 => ThemePreviewColors {
            // Nord Frost
            title_bar: Color32::from_rgb(35, 40, 49),
            sidebar: Color32::from_rgb(39, 44, 54),
            editor: Color32::from_rgb(46, 52, 64),
            border: Color32::from_rgb(67, 76, 94),
            accent_hint: Color32::from_rgb(136, 192, 208),
            text_bar: Color32::from_rgb(129, 161, 193),
        },
        4 => ThemePreviewColors {
            // Dracula Pro
            title_bar: Color32::from_rgb(26, 24, 34),
            sidebar: Color32::from_rgb(30, 29, 40),
            editor: Color32::from_rgb(36, 35, 46),
            border: Color32::from_rgb(64, 60, 82),
            accent_hint: Color32::from_rgb(189, 147, 249),
            text_bar: Color32::from_rgb(138, 132, 164),
        },
        5 => ThemePreviewColors {
            // Catppuccin Mocha
            title_bar: Color32::from_rgb(20, 20, 31),
            sidebar: Color32::from_rgb(24, 24, 37),
            editor: Color32::from_rgb(30, 30, 46),
            border: Color32::from_rgb(56, 58, 78),
            accent_hint: Color32::from_rgb(245, 194, 231),
            text_bar: Color32::from_rgb(127, 132, 156),
        },
        6 => ThemePreviewColors {
            // Tokyo Night
            title_bar: Color32::from_rgb(18, 19, 28),
            sidebar: Color32::from_rgb(22, 22, 30),
            editor: Color32::from_rgb(26, 27, 38),
            border: Color32::from_rgb(48, 52, 74),
            accent_hint: Color32::from_rgb(122, 162, 247),
            text_bar: Color32::from_rgb(112, 122, 158),
        },
        7 => ThemePreviewColors {
            // Obsidian OLED
            title_bar: Color32::from_rgb(6, 7, 9),
            sidebar: Color32::from_rgb(9, 10, 13),
            editor: Color32::from_rgb(13, 14, 18),
            border: Color32::from_rgb(34, 37, 46),
            accent_hint: Color32::from_rgb(52, 211, 153),
            text_bar: Color32::from_rgb(96, 102, 118),
        },
        _ => ThemePreviewColors {
            // Kilo Warm Dark
            title_bar: BG_TITLE_BAR,
            sidebar: BG_SIDEBAR,
            editor: BG_EDITOR,
            border: BORDER_STRONG,
            accent_hint: Color32::from_rgb(122, 239, 160),
            text_bar: Color32::from_rgb(124, 124, 114),
        },
    }
}

pub fn light_theme_preview(idx: usize) -> ThemePreviewColors {
    match idx {
        1 => ThemePreviewColors {
            // Solarized Light
            title_bar: Color32::from_rgb(232, 225, 206),
            sidebar: Color32::from_rgb(238, 232, 213),
            editor: Color32::from_rgb(253, 246, 227),
            border: Color32::from_rgb(211, 203, 181),
            accent_hint: Color32::from_rgb(38, 139, 210),
            text_bar: Color32::from_rgb(147, 161, 161),
        },
        2 => ThemePreviewColors {
            // Cool Mist
            title_bar: Color32::from_rgb(226, 232, 240),
            sidebar: Color32::from_rgb(235, 240, 246),
            editor: Color32::from_rgb(246, 248, 252),
            border: Color32::from_rgb(203, 213, 225),
            accent_hint: Color32::from_rgb(79, 70, 229),
            text_bar: Color32::from_rgb(100, 116, 139),
        },
        _ => ThemePreviewColors {
            // Daylight Paper
            title_bar: Color32::from_rgb(236, 239, 243),
            sidebar: Color32::from_rgb(244, 246, 248),
            editor: Color32::from_rgb(252, 252, 250),
            border: Color32::from_rgb(212, 216, 222),
            accent_hint: Color32::from_rgb(22, 163, 74),
            text_bar: Color32::from_rgb(138, 147, 158),
        },
    }
}

pub fn apply_theme(ctx: &egui::Context) {
    apply_theme_variant_ex(ctx, false, 0, 0, ACCENT_BLUE);
}

#[allow(dead_code)]
pub fn apply_theme_variant(
    ctx: &egui::Context,
    is_light: bool,
    color_theme_idx: usize,
    accent: Color32,
) {
    apply_theme_variant_ex(ctx, is_light, color_theme_idx, 0, accent);
}

pub fn apply_theme_variant_ex(
    ctx: &egui::Context,
    is_light: bool,
    color_theme_idx: usize,
    light_theme_idx: usize,
    accent: Color32,
) {
    let (
        bar,
        side,
        bg_panel,
        active_line,
        bg_popup,
        bg_input,
        bg_hover,
        bg_sel,
        border,
        border_strong,
        text_primary,
        text_bright,
        muted,
        dim,
        bg_nav,
        bg_nav_active,
        bg_card,
        divider,
    ) = if is_light {
        match light_theme_idx {
            1 => (
                // Solarized Light
                Color32::from_rgb(232, 225, 206),
                Color32::from_rgb(238, 232, 213),
                Color32::from_rgb(253, 246, 227),
                Color32::from_rgb(238, 232, 213),
                Color32::from_rgb(255, 250, 235),
                Color32::from_rgb(245, 238, 219),
                Color32::from_rgb(233, 226, 204),
                Color32::from_rgb(218, 210, 186),
                Color32::from_rgb(214, 206, 184),
                Color32::from_rgb(186, 177, 152),
                Color32::from_rgb(66, 78, 82),
                Color32::from_rgb(7, 54, 66),
                Color32::from_rgb(98, 114, 118),
                Color32::from_rgb(122, 134, 136),
                Color32::from_rgb(238, 232, 213),
                Color32::from_rgb(225, 218, 196),
                Color32::from_rgb(247, 240, 221),
                Color32::from_rgb(222, 214, 193),
            ),
            2 => (
                // Cool Mist
                Color32::from_rgb(226, 232, 240),
                Color32::from_rgb(234, 240, 246),
                Color32::from_rgb(247, 249, 252),
                Color32::from_rgb(234, 240, 249),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(239, 244, 250),
                Color32::from_rgb(226, 233, 243),
                Color32::from_rgb(209, 221, 238),
                Color32::from_rgb(209, 218, 229),
                Color32::from_rgb(176, 188, 204),
                Color32::from_rgb(30, 41, 59),
                Color32::from_rgb(15, 23, 42),
                Color32::from_rgb(71, 85, 105),
                Color32::from_rgb(100, 116, 139),
                Color32::from_rgb(233, 239, 246),
                Color32::from_rgb(217, 226, 239),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(222, 229, 238),
            ),
            _ => (
                // Daylight Paper
                Color32::from_rgb(236, 239, 243),
                Color32::from_rgb(244, 246, 248),
                Color32::from_rgb(252, 252, 250),
                Color32::from_rgb(241, 245, 250),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(243, 244, 246),
                Color32::from_rgb(233, 236, 240),
                Color32::from_rgb(219, 229, 242),
                Color32::from_rgb(218, 221, 226),
                Color32::from_rgb(188, 194, 202),
                Color32::from_rgb(31, 35, 40),
                Color32::from_rgb(13, 17, 23),
                Color32::from_rgb(80, 89, 100),
                Color32::from_rgb(108, 118, 130),
                Color32::from_rgb(241, 243, 246),
                Color32::from_rgb(225, 230, 236),
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(226, 230, 235),
            ),
        }
    } else {
        match color_theme_idx {
            1 => (
                // Charcoal Olive
                Color32::from_rgb(24, 26, 22),
                Color32::from_rgb(27, 29, 24),
                Color32::from_rgb(33, 35, 30),
                Color32::from_rgb(43, 46, 38),
                Color32::from_rgb(29, 31, 26),
                Color32::from_rgb(39, 42, 35),
                Color32::from_rgb(47, 50, 42),
                Color32::from_rgb(60, 65, 54),
                Color32::from_rgb(52, 56, 46),
                Color32::from_rgb(72, 77, 64),
                TEXT_PRIMARY,
                TEXT_BRIGHT,
                TEXT_MUTED,
                TEXT_DIM,
                Color32::from_rgb(26, 28, 23),
                Color32::from_rgb(46, 49, 40),
                Color32::from_rgb(40, 43, 36),
                Color32::from_rgb(50, 54, 45),
            ),
            2 => (
                // Midnight Slate
                Color32::from_rgb(15, 19, 27),
                Color32::from_rgb(18, 23, 32),
                Color32::from_rgb(22, 27, 36),
                Color32::from_rgb(32, 40, 54),
                Color32::from_rgb(18, 22, 30),
                Color32::from_rgb(27, 33, 44),
                Color32::from_rgb(36, 44, 58),
                Color32::from_rgb(46, 58, 78),
                Color32::from_rgb(42, 50, 66),
                Color32::from_rgb(62, 74, 96),
                Color32::from_rgb(212, 220, 232),
                Color32::from_rgb(238, 242, 248),
                Color32::from_rgb(152, 166, 186),
                Color32::from_rgb(116, 130, 152),
                Color32::from_rgb(17, 21, 30),
                Color32::from_rgb(34, 42, 56),
                Color32::from_rgb(28, 35, 47),
                Color32::from_rgb(40, 48, 64),
            ),
            3 => (
                // Nord Frost
                Color32::from_rgb(35, 40, 49),
                Color32::from_rgb(39, 44, 54),
                Color32::from_rgb(46, 52, 64),
                Color32::from_rgb(59, 66, 82),
                Color32::from_rgb(41, 47, 58),
                Color32::from_rgb(53, 60, 74),
                Color32::from_rgb(62, 70, 86),
                Color32::from_rgb(76, 86, 106),
                Color32::from_rgb(64, 72, 89),
                Color32::from_rgb(84, 94, 114),
                Color32::from_rgb(222, 228, 238),
                Color32::from_rgb(242, 245, 250),
                Color32::from_rgb(166, 178, 198),
                Color32::from_rgb(128, 142, 164),
                Color32::from_rgb(37, 42, 52),
                Color32::from_rgb(59, 66, 82),
                Color32::from_rgb(52, 59, 72),
                Color32::from_rgb(66, 74, 90),
            ),
            4 => (
                // Dracula Pro
                Color32::from_rgb(26, 24, 34),
                Color32::from_rgb(30, 29, 40),
                Color32::from_rgb(36, 35, 46),
                Color32::from_rgb(49, 47, 63),
                Color32::from_rgb(31, 30, 42),
                Color32::from_rgb(44, 42, 56),
                Color32::from_rgb(54, 51, 69),
                Color32::from_rgb(68, 64, 88),
                Color32::from_rgb(58, 54, 74),
                Color32::from_rgb(80, 75, 102),
                Color32::from_rgb(232, 230, 242),
                Color32::from_rgb(248, 248, 252),
                Color32::from_rgb(172, 166, 196),
                Color32::from_rgb(134, 128, 160),
                Color32::from_rgb(28, 27, 38),
                Color32::from_rgb(50, 47, 64),
                Color32::from_rgb(43, 41, 55),
                Color32::from_rgb(56, 53, 71),
            ),
            5 => (
                // Catppuccin Mocha
                Color32::from_rgb(20, 20, 31),
                Color32::from_rgb(24, 24, 37),
                Color32::from_rgb(30, 30, 46),
                Color32::from_rgb(44, 45, 63),
                Color32::from_rgb(26, 26, 40),
                Color32::from_rgb(38, 39, 57),
                Color32::from_rgb(49, 50, 68),
                Color32::from_rgb(69, 71, 90),
                Color32::from_rgb(52, 54, 73),
                Color32::from_rgb(76, 79, 100),
                Color32::from_rgb(205, 214, 244),
                Color32::from_rgb(236, 240, 252),
                Color32::from_rgb(160, 168, 198),
                Color32::from_rgb(126, 132, 158),
                Color32::from_rgb(23, 23, 35),
                Color32::from_rgb(45, 46, 65),
                Color32::from_rgb(37, 38, 56),
                Color32::from_rgb(50, 52, 72),
            ),
            6 => (
                // Tokyo Night
                Color32::from_rgb(18, 19, 28),
                Color32::from_rgb(22, 22, 30),
                Color32::from_rgb(26, 27, 38),
                Color32::from_rgb(39, 43, 62),
                Color32::from_rgb(21, 22, 32),
                Color32::from_rgb(33, 36, 51),
                Color32::from_rgb(41, 46, 66),
                Color32::from_rgb(56, 64, 92),
                Color32::from_rgb(44, 49, 69),
                Color32::from_rgb(64, 72, 100),
                Color32::from_rgb(198, 208, 245),
                Color32::from_rgb(230, 235, 252),
                Color32::from_rgb(152, 162, 196),
                Color32::from_rgb(116, 126, 158),
                Color32::from_rgb(20, 21, 30),
                Color32::from_rgb(39, 43, 62),
                Color32::from_rgb(33, 36, 50),
                Color32::from_rgb(44, 48, 66),
            ),
            7 => (
                // Obsidian OLED
                Color32::from_rgb(6, 7, 9),
                Color32::from_rgb(9, 10, 13),
                Color32::from_rgb(13, 14, 18),
                Color32::from_rgb(24, 26, 33),
                Color32::from_rgb(11, 12, 16),
                Color32::from_rgb(21, 23, 29),
                Color32::from_rgb(29, 32, 40),
                Color32::from_rgb(44, 48, 60),
                Color32::from_rgb(32, 35, 44),
                Color32::from_rgb(52, 57, 70),
                Color32::from_rgb(224, 228, 236),
                Color32::from_rgb(248, 249, 252),
                Color32::from_rgb(150, 158, 174),
                Color32::from_rgb(112, 120, 136),
                Color32::from_rgb(8, 9, 12),
                Color32::from_rgb(27, 30, 38),
                Color32::from_rgb(20, 22, 28),
                Color32::from_rgb(32, 35, 44),
            ),
            _ => (
                // Kilo Warm Dark (default)
                BG_TITLE_BAR,
                BG_SIDEBAR,
                BG_EDITOR,
                BG_EDITOR_ACTIVE_LINE,
                BG_POPUP,
                BG_INPUT,
                BG_HOVER,
                BG_SELECTED,
                BORDER,
                BORDER_STRONG,
                TEXT_PRIMARY,
                TEXT_BRIGHT,
                TEXT_MUTED,
                TEXT_DIM,
                Color32::from_rgb(26, 26, 24),
                Color32::from_rgb(46, 46, 41),
                Color32::from_rgb(39, 39, 35),
                Color32::from_rgb(50, 50, 44),
            ),
        }
    };

    if let Ok(mut pal) = ACTIVE_PALETTE.write() {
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
            bg_nav,
            bg_nav_active,
            bg_card,
            divider,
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

    visuals.selection.bg_fill =
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent);
    visuals.text_cursor.stroke = Stroke::new(1.8_f32, text_bright);
    visuals.hyperlink_color = accent;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.window_margin = Margin::same(10.0);
    style.spacing.menu_margin = Margin::symmetric(6.0, 6.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    // Subtle floating scrollbars (visible on hover/scroll, clean when idle)
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.dormant_handle_opacity = 0.14;
    style.spacing.scroll.active_background_opacity = 0.04;
    style.spacing.scroll.active_handle_opacity = 0.42;
    style.spacing.scroll.interact_background_opacity = 0.08;
    style.spacing.scroll.interact_handle_opacity = 0.65;
    style.spacing.scroll.handle_min_length = 28.0;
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
                    || (y >= size / 2 - (size / 16).max(1) && y <= size / 2 + (size / 16).max(1))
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
