use crate::app::ai::AiConfig;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    RichText, Rounding, Sense, Stroke, Vec2,
};
use crate::app::settings::*;
use crate::app::settings::ui::*;
impl EditorSettings {
    /// Renders the redesigned modern Settings page inside the Editor bubble.
    /// Returns `true` if the user closed the Settings page.
    pub fn draw_page(&mut self, ui: &mut egui::Ui) -> bool {
        let mut close_page = false;
        let pal = theme::palette();
        let accent = self.accent_color();
        let accent_fg = theme::contrast_fg(accent);
        let bg_sidebar = pal.bg_nav;
        let bg_main = pal.bg_editor;
        let bg_card = pal.bg_card;
        let card_border = pal.border;
        let divider_col = pal.divider;
        let nav_active_bg = pal.bg_nav_active;
        let hover_bg = pal.bg_hover;
        let input_bg = pal.bg_input;
        let text_bright = pal.text_bright;
        let text_primary = pal.text_primary;
        let text_muted = pal.text_muted;
        let text_dim = pal.text_dim;
        let is_light = pal.is_light;
        let subtle_btn_bg = if is_light {
            theme::mix_color(pal.bg_card, pal.bg_hover, 0.7)
        } else {
            theme::mix_color(pal.bg_card, pal.border_strong, 0.35)
        };
        let row_pad_y = match self.ui_density.as_str() {
            "compact" => 6.0_f32,
            "spacious" => 12.0_f32,
            _ => 8.5_f32,
        };

        let full_rect = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(full_rect, Rounding::same(7.0), bg_main);

        let nav_w = 200.0_f32.min(full_rect.width() * 0.32).max(156.0);
        let nav_rect = Rect::from_min_max(
            full_rect.left_top(),
            Pos2::new(full_rect.left() + nav_w, full_rect.bottom()),
        );
        let content_rect = Rect::from_min_max(
            Pos2::new(full_rect.left() + nav_w + 1.0, full_rect.top()),
            full_rect.right_bottom(),
        );

        ui.painter().rect_filled(
            nav_rect,
            Rounding {
                nw: 7.0,
                ne: 0.0,
                sw: 7.0,
                se: 0.0,
            },
            bg_sidebar,
        );
        ui.painter().line_segment(
            [nav_rect.right_top(), nav_rect.right_bottom()],
            Stroke::new(1.0_f32, pal.border),
        );

        // ================= LEFT SETTINGS SIDEBAR =================
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(nav_rect), |ui| {
            ui.set_clip_rect(nav_rect);
            Frame::none()
                .inner_margin(Margin::symmetric(12.0, 14.0))
                .show(ui, |ui| {
                    // Search settings pill with clear button
                    let fid = Id::new("settings_search_input");
                    let has_focus = ui.memory(|m| m.has_focus(fid));
                    let (sr, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::hover());
                    ui.painter()
                        .rect_filled(sr, Rounding::same(8.0), input_bg);
                    ui.painter().rect_stroke(
                        sr,
                        Rounding::same(8.0),
                        Stroke::new(
                            1.0_f32,
                            if has_focus { accent } else { pal.border_strong },
                        ),
                    );
                    icons::draw_search_icon(
                        ui,
                        Pos2::new(sr.left() + 14.0, sr.center().y),
                        text_dim,
                    );
                    let right_pad = if self.search_query.is_empty() { 8.0 } else { 24.0 };
                    let inner_s = Rect::from_min_max(
                        Pos2::new(sr.left() + 26.0, sr.top() + 2.0),
                        Pos2::new(sr.right() - right_pad, sr.bottom() - 2.0),
                    );
                    let mut sub = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(inner_s)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    sub.set_clip_rect(inner_s);
                    sub.add_sized(
                        [inner_s.width(), 18.0],
                        egui::TextEdit::singleline(&mut self.search_query)
                            .id(fid)
                            .desired_width(inner_s.width())
                            .clip_text(true)
                            .hint_text("Search settings…")
                            .frame(false),
                    );
                    if !self.search_query.is_empty() {
                        let cr = Rect::from_center_size(
                            Pos2::new(sr.right() - 12.0, sr.center().y),
                            Vec2::splat(16.0),
                        );
                        let cresp = ui.interact(cr, Id::new("settings_search_clear"), Sense::click());
                        icons::draw_close_x(
                            ui,
                            cr.center(),
                            3.5,
                            if cresp.hovered() { text_bright } else { text_dim },
                        );
                        if cresp.on_hover_text("Clear search").clicked() {
                            self.search_query.clear();
                        }
                    }

                    ui.add_space(12.0);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

                    let draw_nav_hdr = |ui: &mut egui::Ui, label: &str| {
                        ui.add_space(10.0);
                        ui.painter().text(
                            Pos2::new(ui.cursor().left() + 10.0, ui.cursor().top() + 7.0),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(9.8),
                            text_dim,
                        );
                        ui.add_space(16.0);
                    };

                    let draw_nav = |ui: &mut egui::Ui,
                                    cat: SettingsCategory,
                                    active: SettingsCategory,
                                    searching: bool,
                                    label: &str|
                     -> bool {
                        let is_sel = !searching && active == cat;
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        if is_sel {
                            ui.painter()
                                .rect_filled(r, Rounding::same(7.0), nav_active_bg);
                            // Crisp accent indicator bar on the active tab
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(r.left() + 2.0, r.top() + 7.0),
                                    Vec2::new(3.0, r.height() - 14.0),
                                ),
                                Rounding::same(2.0),
                                accent,
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                Rounding::same(7.0),
                                hover_bg.gamma_multiply(0.65),
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let ic_col = if is_sel {
                            accent
                        } else if resp.hovered() {
                            text_bright
                        } else {
                            text_muted
                        };
                        let ic_pos = Pos2::new(r.left() + 18.0, r.center().y);
                        match cat {
                            SettingsCategory::About => icons::draw_info_icon(ui, ic_pos, ic_col),
                            SettingsCategory::Appearance => {
                                icons::draw_palette_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Editor => icons::draw_code_icon(ui, ic_pos, ic_col),
                            SettingsCategory::FilesPython => {
                                icons::draw_python_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Terminal => {
                                icons::draw_terminal_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Security => {
                                icons::draw_shield_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::Shortcuts => {
                                icons::draw_keyboard_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::AIProviders => {
                                icons::draw_cpu_icon(ui, ic_pos, ic_col)
                            }
                            SettingsCategory::LocalModels => {
                                icons::draw_server_icon(ui, ic_pos, ic_col)
                            }
                        }
                        ui.painter().text(
                            Pos2::new(r.left() + 36.0, r.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(12.4),
                            if is_sel { text_bright } else { text_primary },
                        );
                        resp.clicked()
                    };

                    let searching = !self.search_query.trim().is_empty();
                    draw_nav_hdr(ui, "GENERAL");
                    for (cat, lbl) in [
                        (SettingsCategory::Appearance, "Appearance"),
                        (SettingsCategory::Editor, "Text Editor"),
                        (SettingsCategory::FilesPython, "Files & Python"),
                        (SettingsCategory::Terminal, "Terminal"),
                        (SettingsCategory::Shortcuts, "Shortcuts"),
                    ] {
                        if draw_nav(ui, cat, self.category, searching, lbl) {
                            self.category = cat;
                            self.search_query.clear();
                            self.confirm_reset_all = false;
                            self.confirm_clear_keys = false;
                        }
                    }

                    draw_nav_hdr(ui, "PRIVACY");
                    if draw_nav(
                        ui,
                        SettingsCategory::Security,
                        self.category,
                        searching,
                        "Security & Privacy",
                    ) {
                        self.category = SettingsCategory::Security;
                        self.search_query.clear();
                        self.confirm_clear_keys = false;
                    }

                    draw_nav_hdr(ui, "AI");
                    if draw_nav(
                        ui,
                        SettingsCategory::AIProviders,
                        self.category,
                        searching,
                        "AI Providers",
                    ) {
                        self.category = SettingsCategory::AIProviders;
                        self.search_query.clear();
                    }
                    if draw_nav(
                        ui,
                        SettingsCategory::LocalModels,
                        self.category,
                        searching,
                        "Local Model Server",
                    ) {
                        self.category = SettingsCategory::LocalModels;
                        self.local_ai.ensure_scanned();
                        self.search_query.clear();
                    }

                    draw_nav_hdr(ui, "INFO");
                    if draw_nav(ui, SettingsCategory::About, self.category, searching, "About") {
                        self.category = SettingsCategory::About;
                        self.search_query.clear();
                        self.confirm_reset_all = false;
                    }
                });
        });

        // ================= RIGHT SETTINGS CONTENT =================
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            ui.set_clip_rect(content_rect);
            let q = self.search_query.trim().to_lowercase();
            let searching = !q.is_empty();

            let (header_title, header_sub) = if searching {
                ("Search Results", format!("Showing settings matching \"{}\"", self.search_query.trim()))
            } else {
                match self.category {
                    SettingsCategory::About => (
                        "About",
                        "Version info, configuration paths, and reset controls.".to_string(),
                    ),
                    SettingsCategory::Appearance => (
                        "Appearance",
                        "Themes, accent colors, typography, and diff visuals.".to_string(),
                    ),
                    SettingsCategory::Editor => (
                        "Text Editor",
                        "Indentation, guides, wrapping, and save formatting.".to_string(),
                    ),
                    SettingsCategory::FilesPython => (
                        "Files & Python",
                        "Auto-save behavior, hidden files, and Python tooling.".to_string(),
                    ),
                    SettingsCategory::Terminal => (
                        "Terminal",
                        "Default shell, font sizing, and command behavior.".to_string(),
                    ),
                    SettingsCategory::Security => (
                        "Security & Privacy",
                        "Sandbox guardrails, preview safety, and API key protection.".to_string(),
                    ),
                    SettingsCategory::Shortcuts => (
                        "Shortcuts",
                        "Keyboard bindings for navigation, editing, and AI review.".to_string(),
                    ),
                    SettingsCategory::AIProviders => (
                        "AI Providers",
                        "Configure cloud APIs and local inference endpoints.".to_string(),
                    ),
                    SettingsCategory::LocalModels => (
                        "Local Model Server",
                        "Manage LM Studio, Ollama, and llama.cpp local models.".to_string(),
                    ),
                }
            };

            // Content header bar with title + subtitle + hairline divider
            let (hr, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::hover());
            ui.painter().text(
                Pos2::new(hr.left() + 22.0, hr.top() + 19.0),
                Align2::LEFT_CENTER,
                header_title,
                FontId::proportional(15.5),
                text_bright,
            );
            ui.painter().text(
                Pos2::new(hr.left() + 22.0, hr.top() + 37.0),
                Align2::LEFT_CENTER,
                &header_sub,
                FontId::proportional(11.0),
                text_muted,
            );
            ui.painter().line_segment(
                [
                    Pos2::new(hr.left() + 22.0, hr.bottom() - 1.0),
                    Pos2::new(hr.right() - 22.0, hr.bottom() - 1.0),
                ],
                Stroke::new(1.0_f32, divider_col),
            );

            // Contextual header actions
            if !searching && self.category == SettingsCategory::AIProviders {
                let btn_r = Rect::from_min_max(
                    Pos2::new(hr.right() - 142.0, hr.center().y - 15.0),
                    Pos2::new(hr.right() - 28.0, hr.center().y + 15.0),
                );
                let bresp = ui.interact(btn_r, Id::new("settings_add_model_btn"), Sense::click());
                ui.painter().rect_filled(
                    btn_r,
                    Rounding::same(8.0),
                    if bresp.hovered() {
                        accent
                    } else {
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 230)
                    },
                );
                icons::draw_plus_icon(
                    ui,
                    Pos2::new(btn_r.left() + 14.0, btn_r.center().y),
                    accent_fg,
                );
                ui.painter().text(
                    Pos2::new(btn_r.left() + 25.0, btn_r.center().y),
                    Align2::LEFT_CENTER,
                    "Add model",
                    FontId::proportional(12.2),
                    accent_fg,
                );
                if bresp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if bresp.on_hover_text("Add custom AI provider").clicked() {
                    self.open_add_model_modal();
                }
            } else if !searching && self.category == SettingsCategory::Security {
                let (sc, total) = self.security_score();
                let (badge_lbl, badge_col) = if sc == total {
                    ("Hardened", theme::ACCENT_GREEN)
                } else if sc >= 5 {
                    ("Protected", accent)
                } else {
                    ("Review", theme::ACCENT_YELLOW)
                };
                let pill_txt = format!("{badge_lbl}  {sc}/{total}");
                let bg = Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 28);
                let br = Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 110);
                let pr = Rect::from_min_max(
                    Pos2::new(hr.right() - 140.0, hr.center().y - 12.0),
                    Pos2::new(hr.right() - 28.0, hr.center().y + 12.0),
                );
                ui.painter().rect_filled(pr, Rounding::same(12.0), bg);
                ui.painter()
                    .rect_stroke(pr, Rounding::same(12.0), Stroke::new(1.0_f32, br));
                ui.painter().text(
                    pr.center(),
                    Align2::CENTER_CENTER,
                    pill_txt,
                    FontId::proportional(11.0),
                    badge_col,
                );
            }
            let _ = &mut close_page;

            // Scrollable main settings body (compact margins + clean scrollbar gutter)
            Frame::none()
                .inner_margin(Margin {
                    left: 22.0,
                    right: 14.0,
                    top: 10.0,
                    bottom: 16.0,
                })
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("settings_redesign_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let body_w = (ui.available_width() - 12.0).max(480.0);
                            ui.set_min_width(body_w);
                            ui.set_max_width(body_w);

                            let match_q = |keys: &str| q.is_empty() || keys.contains(&q);
                            let mut any_section_shown = false;

                            // --------- APPEARANCE ---------
                            if (self.category == SettingsCategory::Appearance && !searching)
                                || (searching
                                    && match_q(
                                        "appearance theme mode light dark system color palette nord dracula catppuccin tokyo night oled solarized cool mist daylight kilo olive slate accent swatch density compact spacious diff highlight intensity animation speed font size text",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    draw_section_header(ui, "Appearance", &pal);
                                }
                                // 3 visual mini-window theme mode cards
                                let gap = 14.0_f32;
                                let card_w = ((body_w - gap * 2.0) / 3.0).max(110.0);
                                let card_h = 100.0_f32;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                    for (mode, lbl) in [
                                        (ThemeMode::Light, "Light"),
                                        (ThemeMode::Dark, "Dark"),
                                        (ThemeMode::System, "System"),
                                    ] {
                                        let sel = self.theme_mode == mode;
                                        ui.vertical(|ui| {
                                            let (pr, presp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_h),
                                                Sense::click(),
                                            );
                                            draw_theme_preview_card(ui, pr, mode, sel, accent);
                                            if presp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if presp.clicked() {
                                                self.theme_mode = mode;
                                            }
                                            ui.add_space(6.0);
                                            let (lr, _) = ui.allocate_exact_size(
                                                Vec2::new(card_w, 18.0),
                                                Sense::hover(),
                                            );
                                            let lbl_col = if sel { text_bright } else { text_muted };
                                            match mode {
                                                ThemeMode::Light => icons::draw_sun_icon(
                                                    ui,
                                                    Pos2::new(lr.center().x - 20.0, lr.center().y),
                                                    lbl_col,
                                                ),
                                                ThemeMode::Dark => icons::draw_moon_icon_bg(
                                                    ui,
                                                    Pos2::new(lr.center().x - 20.0, lr.center().y),
                                                    lbl_col,
                                                    bg_main,
                                                ),
                                                ThemeMode::System => icons::draw_monitor_icon(
                                                    ui,
                                                    Pos2::new(lr.center().x - 26.0, lr.center().y),
                                                    lbl_col,
                                                ),
                                            }
                                            ui.painter().text(
                                                Pos2::new(lr.center().x + 6.0, lr.center().y),
                                                Align2::CENTER_CENTER,
                                                lbl,
                                                FontId::proportional(11.8),
                                                lbl_col,
                                            );
                                        });
                                    }
                                });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Dark Themes", &pal);
                                // 4x2 visual theme swatch gallery
                                let tgap = 10.0_f32;
                                let tw = ((body_w - tgap * 3.0) / 4.0).max(120.0);
                                let th = 64.0_f32;
                                for row in 0..2 {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(tgap, 0.0);
                                        for col in 0..4 {
                                            let idx = row * 4 + col;
                                            let name = COLOR_THEMES[idx];
                                            let pv = theme::dark_theme_preview(idx);
                                            let sel = self.color_theme_idx == idx;
                                            let (tr, tresp) = ui.allocate_exact_size(
                                                Vec2::new(tw, th),
                                                Sense::click(),
                                            );
                                            draw_theme_swatch_card(ui, tr, pv, name, sel, accent, &pal);
                                            if tresp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if tresp.on_hover_text(format!("Apply {name}")).clicked() {
                                                self.color_theme_idx = idx;
                                                if self.theme_mode == ThemeMode::Light {
                                                    self.theme_mode = ThemeMode::Dark;
                                                }
                                            }
                                        }
                                    });
                                    ui.add_space(tgap);
                                }

                                ui.add_space(8.0);
                                draw_section_header(ui, "Light Themes", &pal);
                                let lw = ((body_w - tgap * 2.0) / 3.0).max(120.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(tgap, 0.0);
                                    for (idx, name) in LIGHT_THEMES.iter().enumerate() {
                                        let pv = theme::light_theme_preview(idx);
                                        let sel = self.light_theme_idx == idx;
                                        let (tr, tresp) = ui.allocate_exact_size(
                                            Vec2::new(lw, 58.0),
                                            Sense::click(),
                                        );
                                        draw_theme_swatch_card(ui, tr, pv, name, sel, accent, &pal);
                                        if tresp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if tresp.on_hover_text(format!("Apply {name}")).clicked() {
                                            self.light_theme_idx = idx;
                                            if self.theme_mode == ThemeMode::Dark {
                                                self.theme_mode = ThemeMode::Light;
                                            }
                                        }
                                    }
                                });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Personalization", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        draw_setting_row_pad(
                                            ui,
                                            "Accent color",
                                            "Highlight active tabs, toggles, borders, and primary buttons.",
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing =
                                                        Vec2::new(4.0, 0.0);
                                                    for (idx, col) in
                                                        ACCENT_SWATCHES.iter().enumerate()
                                                    {
                                                        let sel = self.accent_idx == idx;
                                                        let (sr, sresp) = ui.allocate_exact_size(
                                                            Vec2::splat(25.0),
                                                            Sense::click(),
                                                        );
                                                        if sel {
                                                            ui.painter().circle_stroke(
                                                                sr.center(),
                                                                10.8,
                                                                Stroke::new(1.6_f32, *col),
                                                            );
                                                        } else if sresp.hovered() {
                                                            ui.painter().rect_filled(
                                                                sr,
                                                                Rounding::same(7.0),
                                                                hover_bg,
                                                            );
                                                        }
                                                        ui.painter().circle_filled(
                                                            sr.center(),
                                                            7.8,
                                                            *col,
                                                        );
                                                        if sel {
                                                            icons::draw_check_icon(
                                                                ui,
                                                                sr.center(),
                                                                theme::contrast_fg(*col),
                                                            );
                                                        }
                                                        if sresp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        if sresp
                                                            .on_hover_text(ACCENT_NAMES[idx])
                                                            .clicked()
                                                        {
                                                            self.accent_idx = idx;
                                                        }
                                                    }
                                                });
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);

                                        draw_setting_row_pad(
                                            ui,
                                            "Interface density",
                                            "Control row spacing inside Settings cards.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "ui_density_seg",
                                                    &[
                                                        ("compact", "Compact"),
                                                        ("comfortable", "Comfortable"),
                                                        ("spacious", "Spacious"),
                                                    ],
                                                    &mut self.ui_density,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);

                                        let mut autosave = self.auto_save;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save",
                                            "Automatically save edited files after a short delay.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(
                                                    ui,
                                                    "toggle_autosave_app",
                                                    &mut autosave,
                                                    accent,
                                                );
                                            },
                                        );
                                        self.auto_save = autosave;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "AI Diff & Review", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 4.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut pct = (self.diff_highlight_intensity * 100.0).round();
                                        draw_setting_row_pad(
                                            ui,
                                            "Highlight intensity",
                                            "Opacity of green/red diff boxes and borders.",
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    let frac = ((pct - 10.0) / 90.0).clamp(0.0, 1.0);
                                                    if let Some(nf) = draw_modern_slider_bar(
                                                        ui,
                                                        "diff_intensity_sl",
                                                        140.0,
                                                        frac,
                                                        accent,
                                                    ) {
                                                        pct = ((10.0 + nf * 90.0) / 5.0).round() * 5.0;
                                                        self.diff_highlight_intensity =
                                                            (pct / 100.0).clamp(0.1, 1.0);
                                                    }
                                                    draw_value_pill(
                                                        ui,
                                                        &format!("{}%", pct as i32),
                                                        48.0,
                                                    );
                                                });
                                            },
                                        );
                                        let pv_int = self.diff_highlight_intensity;
                                        let del_bg = crate::app::editor::review::diff_del_bg(pv_int);
                                        let del_br = crate::app::editor::review::diff_del_border(pv_int);
                                        let add_bg = crate::app::editor::review::diff_add_bg(pv_int);
                                        let add_br = crate::app::editor::review::diff_add_border(pv_int);
                                        let txt_col = if is_light {
                                            Color32::from_rgb(24, 24, 27)
                                        } else {
                                            Color32::from_rgb(240, 240, 236)
                                        };
                                        Frame::none()
                                            .fill(del_bg)
                                            .stroke(Stroke::new(1.0_f32, del_br))
                                            .rounding(Rounding::same(4.0))
                                            .inner_margin(Margin::symmetric(8.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new("- let sum = 0;")
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(txt_col),
                                                );
                                            });
                                        ui.add_space(3.0);
                                        Frame::none()
                                            .fill(add_bg)
                                            .stroke(Stroke::new(1.0_f32, add_br))
                                            .rounding(Rounding::same(4.0))
                                            .inner_margin(Margin::symmetric(8.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new("+ let sum = 0.0; const tax = 0.18;")
                                                        .size(11.0)
                                                        .monospace()
                                                        .color(txt_col),
                                                );
                                            });
                                        ui.add_space(8.0);
                                        draw_row_divider(ui, divider_col);

                                        draw_setting_row_pad(
                                            ui,
                                            "Animation speed",
                                            "Typing speed when AI writes code into the editor.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "diff_anim_seg",
                                                    &[
                                                        ("slow", "Slow"),
                                                        ("normal", "Normal"),
                                                        ("fast", "Fast"),
                                                        ("off", "Off"),
                                                    ],
                                                    &mut self.diff_anim_speed,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Text Size", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut efs = self.font_size;
                                        draw_font_slider_row(
                                            ui,
                                            "Editor",
                                            "Code editor, tabs, and diff view.",
                                            "reset_efs",
                                            &mut efs,
                                            10.0..=24.0,
                                            13.5,
                                            accent,
                                        );
                                        self.font_size = efs;
                                        draw_row_divider(ui, divider_col);
                                        let mut tfs = self.term_font_size;
                                        draw_font_slider_row(
                                            ui,
                                            "Terminal",
                                            "Inbuilt PowerShell, CMD, and Python output.",
                                            "reset_tfs",
                                            &mut tfs,
                                            10.0..=18.0,
                                            12.0,
                                            accent,
                                        );
                                        self.term_font_size = tfs;
                                    });
                            }

                            // --------- TEXT EDITOR ---------
                            if (self.category == SettingsCategory::Editor && !searching)
                                || (searching
                                    && match_q(
                                        "editor tab size spaces line numbers indent guides auto close brackets match word wrap minimap trim trailing whitespace final newline line highlight intensity",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                }
                                draw_section_header(ui, "Editing & Formatting", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        draw_setting_row_pad(
                                            ui,
                                            "Tab Size",
                                            "Spaces inserted per Tab (4 is PEP 8 standard).",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_usize(
                                                    ui,
                                                    "tab_size_seg",
                                                    &[(2, "2"), (4, "4"), (8, "8")],
                                                    &mut self.tab_size,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);
                                        let mut ap = self.auto_pairs;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Closing Brackets",
                                            "Insert matching (), [], {}, \"\", and '' pairs.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_autopairs", &mut ap, accent);
                                            },
                                        );
                                        self.auto_pairs = ap;
                                        draw_row_divider(ui, divider_col);
                                        let mut ttw = self.trim_trailing_whitespace;
                                        draw_setting_row_pad(
                                            ui,
                                            "Trim Trailing Whitespace",
                                            "Remove stray spaces/tabs at line ends when saving.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_trim_ws", &mut ttw, accent);
                                            },
                                        );
                                        self.trim_trailing_whitespace = ttw;
                                        draw_row_divider(ui, divider_col);
                                        let mut ifn = self.insert_final_newline;
                                        draw_setting_row_pad(
                                            ui,
                                            "Insert Final Newline",
                                            "Ensure saved files end with a trailing newline.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_final_nl", &mut ifn, accent);
                                            },
                                        );
                                        self.insert_final_newline = ifn;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Visual Guides & Display", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut ln = self.show_line_numbers;
                                        draw_setting_row_pad(
                                            ui,
                                            "Line Numbers",
                                            "Display line numbers in the editor gutter.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_linenums", &mut ln, accent);
                                            },
                                        );
                                        self.show_line_numbers = ln;
                                        draw_row_divider(ui, divider_col);
                                        let mut ig = self.show_indent_guides;
                                        draw_setting_row_pad(
                                            ui,
                                            "Indentation Guides",
                                            "Render vertical guides for nested code blocks.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_indentguides", &mut ig, accent);
                                            },
                                        );
                                        self.show_indent_guides = ig;
                                        draw_row_divider(ui, divider_col);
                                        let mut mb = self.match_brackets;
                                        draw_setting_row_pad(
                                            ui,
                                            "Match Brackets",
                                            "Highlight matching brackets near the cursor.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_matchbrackets", &mut mb, accent);
                                            },
                                        );
                                        self.match_brackets = mb;
                                        draw_row_divider(ui, divider_col);
                                        let mut ww = self.word_wrap;
                                        draw_setting_row_pad(
                                            ui,
                                            "Word Wrap",
                                            "Wrap long code lines inside the editor viewport.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_wordwrap", &mut ww, accent);
                                            },
                                        );
                                        self.word_wrap = ww;
                                        draw_row_divider(ui, divider_col);
                                        let mut mm = self.show_minimap;
                                        draw_setting_row_pad(
                                            ui,
                                            "Minimap",
                                            "Show the vertical code overview bar on the right edge.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_minimap_ed", &mut mm, accent);
                                            },
                                        );
                                        self.show_minimap = mm;
                                        draw_row_divider(ui, divider_col);
                                        let mut lha = self.line_highlight_alpha;
                                        draw_setting_row_pad(
                                            ui,
                                            "Active Line Highlight",
                                            "Background highlight opacity for the cursor line.",
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    let frac = (lha / 0.30).clamp(0.0, 1.0);
                                                    if let Some(nf) = draw_modern_slider_bar(
                                                        ui,
                                                        "line_hl_sl_ed",
                                                        140.0,
                                                        frac,
                                                        accent,
                                                    ) {
                                                        lha = (nf * 0.30).clamp(0.0, 0.30);
                                                    }
                                                    draw_value_pill(
                                                        ui,
                                                        &format!("{}%", (lha * 100.0).round() as i32),
                                                        48.0,
                                                    );
                                                });
                                            },
                                        );
                                        self.line_highlight_alpha = lha;
                                    });
                            }

                            // --------- FILES & PYTHON ---------
                            if (self.category == SettingsCategory::FilesPython && !searching)
                                || (searching
                                    && match_q(
                                        "files auto save delay focus loss hidden dotfiles minimap format ruff black hover docs python diagnostics ast errors problems",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                }
                                draw_section_header(ui, "Saving & Explorer", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut autosave = self.auto_save;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save",
                                            "Automatically write changes to disk while editing.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_autosave_fp", &mut autosave, accent);
                                            },
                                        );
                                        self.auto_save = autosave;
                                        draw_row_divider(ui, divider_col);
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save Delay",
                                            "Wait time after typing stops before saving.",
                                            row_pad_y,
                                            |ui| {
                                                let mut d = self.auto_save_delay_ms as usize;
                                                draw_segmented_usize(
                                                    ui,
                                                    "autosave_delay_seg",
                                                    &[(300, "300ms"), (600, "600ms"), (1000, "1s"), (2000, "2s")],
                                                    &mut d,
                                                    accent,
                                                    &pal,
                                                );
                                                self.auto_save_delay_ms = d as u64;
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);
                                        let mut focus_save = self.auto_save_on_focus_loss;
                                        draw_setting_row_pad(
                                            ui,
                                            "Auto Save on Focus Loss",
                                            "Save dirty files when switching away from the editor.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_autosave_focus", &mut focus_save, accent);
                                            },
                                        );
                                        self.auto_save_on_focus_loss = focus_save;
                                        draw_row_divider(ui, divider_col);
                                        let mut hf = self.show_hidden_files;
                                        draw_setting_row_pad(
                                            ui,
                                            "Show Hidden Files & Folders",
                                            "Show .git, .venv, venv, __pycache__ and dotfiles in Explorer.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_hidden_files", &mut hf, accent);
                                            },
                                        );
                                        self.show_hidden_files = hf;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Python Tooling", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut diag = self.diagnostics_enabled;
                                        draw_setting_row_pad(
                                            ui,
                                            "Syntax Diagnostics",
                                            "Check Python files with ast.parse and flag errors.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_diag", &mut diag, accent);
                                            },
                                        );
                                        self.diagnostics_enabled = diag;
                                        draw_row_divider(ui, divider_col);
                                        let mut fos = self.format_on_save;
                                        draw_setting_row_pad(
                                            ui,
                                            "Format on Save",
                                            "Format Python files with ruff/black on save (Shift+Alt+F).",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_format_on_save", &mut fos, accent);
                                            },
                                        );
                                        self.format_on_save = fos;
                                        draw_row_divider(ui, divider_col);
                                        let mut hd = self.show_hover_docs;
                                        draw_setting_row_pad(
                                            ui,
                                            "Hover Docs",
                                            "Show signature & docs tooltip when hovering code.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_hover_docs", &mut hd, accent);
                                            },
                                        );
                                        self.show_hover_docs = hd;
                                    });
                            }

                            // --------- TERMINAL ---------
                            if (self.category == SettingsCategory::Terminal && !searching)
                                || (searching
                                    && match_q(
                                        "terminal font size shell powershell cmd pwsh autocomplete clear run venv tab bar style modern classic preview",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                }
                                draw_section_header(ui, "Shell & Behavior", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        draw_setting_row_pad(
                                            ui,
                                            "Default Shell",
                                            "Choose the shell used to run commands and scripts.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "term_shell_seg",
                                                    &[
                                                        ("powershell", "PowerShell"),
                                                        ("pwsh", "pwsh"),
                                                        ("cmd", "CMD"),
                                                    ],
                                                    &mut self.term_shell,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                        draw_row_divider(ui, divider_col);
                                        let mut ac = self.term_autocomplete;
                                        draw_setting_row_pad(
                                            ui,
                                            "Command Autocomplete",
                                            "Show suggestion popup for commands, flags, and files.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_term_ac", &mut ac, accent);
                                            },
                                        );
                                        self.term_autocomplete = ac;
                                        draw_row_divider(ui, divider_col);
                                        let mut clr = self.term_clear_on_run;
                                        draw_setting_row_pad(
                                            ui,
                                            "Clear Before Run",
                                            "Clear previous output when running a script.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "toggle_term_clear", &mut clr, accent);
                                            },
                                        );
                                        self.term_clear_on_run = clr;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Display & Preview", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut tfs = self.term_font_size;
                                        draw_font_slider_row(
                                            ui,
                                            "Terminal Font Size",
                                            "Controls text size in the inbuilt terminal.",
                                            "reset_tfs_tab",
                                            &mut tfs,
                                            10.0..=18.0,
                                            12.0,
                                            accent,
                                        );
                                        self.term_font_size = tfs;
                                        draw_row_divider(ui, divider_col);
                                        draw_setting_row_pad(
                                            ui,
                                            "Tab Bar Style",
                                            "Modern blends the active tab seamlessly into the panel.",
                                            row_pad_y,
                                            |ui| {
                                                draw_segmented_str(
                                                    ui,
                                                    "term_tab_style_seg",
                                                    &[("modern", "Modern"), ("classic", "Classic")],
                                                    &mut self.term_tab_style,
                                                    accent,
                                                    &pal,
                                                );
                                            },
                                        );
                                    });

                                ui.add_space(12.0);
                                // Live terminal preview box
                                Frame::none()
                                    .fill(pal.bg_terminal)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(14.0, 12.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 28.0);
                                        let pfx = if self.term_shell == "cmd" {
                                            "D:\\Editor> "
                                        } else {
                                            "PS D:\\Editor> "
                                        };
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            ui.label(
                                                RichText::new(pfx)
                                                    .monospace()
                                                    .size(self.term_font_size)
                                                    .color(accent),
                                            );
                                            ui.label(
                                                RichText::new("cargo --version")
                                                    .monospace()
                                                    .size(self.term_font_size)
                                                    .color(text_bright),
                                            );
                                        });
                                        ui.label(
                                            RichText::new("cargo 1.101.0 (stable)")
                                                .monospace()
                                                .size((self.term_font_size - 0.5).max(9.5))
                                                .color(text_muted),
                                        );
                                    });
                            }

                            // --------- SECURITY & PRIVACY ---------
                            if (self.category == SettingsCategory::Security && !searching)
                                || (searching
                                    && match_q(
                                        "security privacy sandbox workspace shell command delete folder confirm url scheme css stylesheet api key mask persist clear backup config",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                    draw_section_header(ui, "Security & Privacy", &pal);
                                }
                                // Hero Posture Score card
                                let (sc, total) = self.security_score();
                                let frac = sc as f32 / total as f32;
                                let status_col = if sc == total {
                                    theme::ACCENT_GREEN
                                } else if sc >= 5 {
                                    accent
                                } else {
                                    theme::ACCENT_YELLOW
                                };
                                let status_title = if sc == total {
                                    "Hardened configuration"
                                } else if sc >= 5 {
                                    "Standard protection active"
                                } else {
                                    "Review recommended — some guardrails are off"
                                };
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(status_col.r(), status_col.g(), status_col.b(), 100),
                                    ))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 14.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        ui.horizontal(|ui| {
                                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                                            ui.painter().rect_filled(
                                                ir,
                                                Rounding::same(8.0),
                                                Color32::from_rgba_unmultiplied(status_col.r(), status_col.g(), status_col.b(), 30),
                                            );
                                            icons::draw_shield_icon(ui, ir.center(), status_col);
                                            ui.add_space(6.0);
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(status_title)
                                                        .size(13.2)
                                                        .strong()
                                                        .color(text_bright),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{sc} of {total} recommended security checks enabled"
                                                    ))
                                                    .size(11.2)
                                                    .color(text_muted),
                                                );
                                            });
                                        });
                                        ui.add_space(10.0);
                                        let (bar_r, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 6.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            bar_r,
                                            Rounding::same(3.0),
                                            pal.border_strong,
                                        );
                                        let fw = (bar_r.width() * frac).max(6.0);
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(bar_r.min, Vec2::new(fw, bar_r.height())),
                                            Rounding::same(3.0),
                                            status_col,
                                        );
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Workspace & AI Guardrails", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut sb = self.sec_workspace_sandbox;
                                        draw_setting_row_pad(
                                            ui,
                                            "Strict Workspace Sandbox",
                                            "Block AI file tools from modifying or deleting files outside the open folder.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_sandbox", &mut sb, accent);
                                            },
                                        );
                                        self.sec_workspace_sandbox = sb;
                                        draw_row_divider(ui, divider_col);

                                        let mut cs = self.sec_confirm_shell_cmds;
                                        draw_setting_row_pad(
                                            ui,
                                            "Always Confirm Shell Commands",
                                            "Prompt before running AI terminal commands even when Auto-Approve is ON.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_confirm_sh", &mut cs, accent);
                                            },
                                        );
                                        self.sec_confirm_shell_cmds = cs;
                                        draw_row_divider(ui, divider_col);

                                        let mut cd = self.sec_confirm_recursive_delete;
                                        draw_setting_row_pad(
                                            ui,
                                            "Always Confirm Folder Deletions",
                                            "Prompt before AI removes folders even when Auto-Approve is ON.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_confirm_del", &mut cd, accent);
                                            },
                                        );
                                        self.sec_confirm_recursive_delete = cd;
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Preview & Network Protection", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut bu = self.sec_block_unsafe_urls;
                                        draw_setting_row_pad(
                                            ui,
                                            "Block Unsafe Link Schemes",
                                            "Allow only http://, https://, and mailto: in Markdown and HTML previews.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_block_urls", &mut bu, accent);
                                            },
                                        );
                                        self.sec_block_unsafe_urls = bu;
                                        draw_row_divider(ui, divider_col);

                                        let mut bc = self.sec_block_external_css;
                                        draw_setting_row_pad(
                                            ui,
                                            "Restrict External Stylesheets",
                                            "Only load relative CSS files inside the HTML file's directory (blocks UNC/traversal).",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_block_css", &mut bc, accent);
                                            },
                                        );
                                        self.sec_block_external_css = bc;
                                        draw_row_divider(ui, divider_col);

                                        let mut lan = self.local_ai.config.serve_lan;
                                        draw_setting_row_pad(
                                            ui,
                                            "Bind Local AI Server to LAN (0.0.0.0)",
                                            if lan {
                                                "Warning: exposes local inference server to your entire local network."
                                            } else {
                                                "Safe: local AI server binds strictly to localhost (127.0.0.1)."
                                            },
                                            row_pad_y,
                                            |ui| {
                                                ui.horizontal(|ui| {
                                                    if lan {
                                                        draw_badge_pill(ui, "Exposed", theme::ACCENT_YELLOW);
                                                        ui.add_space(6.0);
                                                    }
                                                    draw_pill_toggle(ui, "sec_lan", &mut lan, accent);
                                                });
                                            },
                                        );
                                        if lan != self.local_ai.config.serve_lan {
                                            self.local_ai.config.serve_lan = lan;
                                            self.local_ai.config.save();
                                        }
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "API Key Privacy", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let mut mask_ui = self.sec_mask_api_keys_in_ui;
                                        draw_setting_row_pad(
                                            ui,
                                            "Mask API Keys in UI",
                                            "Prevent revealing plaintext API keys inside provider modals.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_mask_ui", &mut mask_ui, accent);
                                            },
                                        );
                                        if mask_ui && !self.sec_mask_api_keys_in_ui {
                                            self.draft_show_key = false;
                                        }
                                        self.sec_mask_api_keys_in_ui = mask_ui;
                                        draw_row_divider(ui, divider_col);

                                        let mut persist = self.sec_persist_api_keys;
                                        draw_setting_row_pad(
                                            ui,
                                            "Persist API Keys to Disk",
                                            "When off, keys stay in memory for this session only and are omitted from models.json.",
                                            row_pad_y,
                                            |ui| {
                                                draw_pill_toggle(ui, "sec_persist_keys", &mut persist, accent);
                                            },
                                        );
                                        if persist != self.sec_persist_api_keys {
                                            self.sec_persist_api_keys = persist;
                                            self.save_ai_config();
                                        }
                                    });

                                ui.add_space(18.0);
                                draw_section_header(ui, "Quick Actions", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 12.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                            let clear_lbl = if self.confirm_clear_keys {
                                                "Confirm Clear All API Keys"
                                            } else {
                                                "Clear Saved API Keys"
                                            };
                                            let clear_col = if self.confirm_clear_keys {
                                                theme::ACCENT_RED
                                            } else {
                                                subtle_btn_bg
                                            };
                                            let clear_fg = if self.confirm_clear_keys {
                                                Color32::WHITE
                                            } else {
                                                text_primary
                                            };
                                            let cb = egui::Button::new(
                                                RichText::new(clear_lbl).size(11.6).color(clear_fg),
                                            )
                                            .fill(clear_col)
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if self.confirm_clear_keys { theme::ACCENT_RED } else { card_border },
                                            ))
                                            .rounding(Rounding::same(7.0));
                                            if ui.add_sized([168.0, 30.0], cb).clicked() {
                                                if self.confirm_clear_keys {
                                                    for m in &mut self.ai_config.models {
                                                        m.api_key.clear();
                                                    }
                                                    self.draft_api_key.clear();
                                                    self.ai_config.save_with_keys(false);
                                                    self.confirm_clear_keys = false;
                                                    self.settings_status_msg = Some(("Cleared all API keys from memory and disk.".to_string(), false));
                                                } else {
                                                    self.confirm_clear_keys = true;
                                                }
                                            }

                                            let bk_btn = egui::Button::new(
                                                RichText::new("Clear Session Backups")
                                                    .size(11.6)
                                                    .color(text_primary),
                                            )
                                            .fill(subtle_btn_bg)
                                            .stroke(Stroke::new(1.0_f32, card_border))
                                            .rounding(Rounding::same(7.0));
                                            if ui.add_sized([156.0, 30.0], bk_btn).clicked() {
                                                self.confirm_clear_keys = false;
                                                let mut removed = 0usize;
                                                if let Ok(appdata) = std::env::var("APPDATA") {
                                                    let bdir = std::path::PathBuf::from(appdata).join("Editor").join("backups");
                                                    if let Ok(rd) = std::fs::read_dir(&bdir) {
                                                        for entry in rd.flatten() {
                                                            if std::fs::remove_file(entry.path()).is_ok() {
                                                                removed += 1;
                                                            }
                                                        }
                                                    }
                                                }
                                                self.settings_status_msg = Some((format!("Removed {removed} backup file(s)."), false));
                                            }

                                            let open_btn = egui::Button::new(
                                                RichText::new("Open Config Folder")
                                                    .size(11.6)
                                                    .color(text_primary),
                                            )
                                            .fill(subtle_btn_bg)
                                            .stroke(Stroke::new(1.0_f32, card_border))
                                            .rounding(Rounding::same(7.0));
                                            if ui.add_sized([144.0, 30.0], open_btn).clicked() {
                                                if let Some(dir) = Self::settings_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                                                    let _ = crate::app::editor::python::silent_command("explorer.exe").arg(&dir).spawn();
                                                    self.settings_status_msg = Some(("Opened config folder in Explorer.".to_string(), false));
                                                }
                                            }
                                        });
                                        if let Some((msg, is_err)) = &self.settings_status_msg {
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new(msg)
                                                    .size(11.2)
                                                    .color(if *is_err { theme::ACCENT_RED } else { accent }),
                                            );
                                        }
                                    });
                            }

                            // --------- SHORTCUTS ---------
                            if (self.category == SettingsCategory::Shortcuts && !searching)
                                || (searching && match_q("shortcuts keybindings hotkeys ctrl alt shift f7 palette quick open symbol split preview review accept reject undo"))
                            {
                                any_section_shown = true;
                                if !searching {
                                    let gap = 14.0_f32;
                                    let cw = ((body_w - gap) * 0.5).max(160.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                                        draw_shortcut_preview_card(ui, Vec2::new(cw, 102.0), true, accent);
                                        draw_shortcut_preview_card(ui, Vec2::new(cw, 102.0), false, accent);
                                    });
                                    ui.add_space(18.0);
                                }
                                let draw_shortcut_group = |ui: &mut egui::Ui, title: &str, rows: &[(&str, &str)]| {
                                    draw_section_header(ui, title, &pal);
                                    Frame::none()
                                        .fill(bg_card)
                                        .stroke(Stroke::new(1.0_f32, card_border))
                                        .rounding(Rounding::same(10.0))
                                        .inner_margin(Margin::symmetric(16.0, 2.0))
                                        .show(ui, |ui| {
                                            ui.set_width(body_w - 32.0);
                                            for (idx, (lbl, keys)) in rows.iter().enumerate() {
                                                if idx > 0 {
                                                    draw_row_divider(ui, divider_col);
                                                }
                                                let (r, _) = ui.allocate_exact_size(
                                                    Vec2::new(ui.available_width(), 36.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().text(
                                                    Pos2::new(r.left(), r.center().y),
                                                    Align2::LEFT_CENTER,
                                                    *lbl,
                                                    FontId::proportional(12.3),
                                                    text_bright,
                                                );
                                                let kg = ui.painter().layout_no_wrap(
                                                    (*keys).to_string(),
                                                    FontId::monospace(10.6),
                                                    text_primary,
                                                );
                                                let kw = kg.size().x + 18.0;
                                                let kr = Rect::from_min_max(
                                                    Pos2::new(r.right() - kw, r.center().y - 11.0),
                                                    Pos2::new(r.right(), r.center().y + 11.0),
                                                );
                                                ui.painter().rect_filled(kr, Rounding::same(6.0), pal.bg_input);
                                                ui.painter().rect_stroke(
                                                    kr,
                                                    Rounding::same(6.0),
                                                    Stroke::new(1.0_f32, pal.border_strong),
                                                );
                                                ui.painter().galley(
                                                    Pos2::new(
                                                        kr.center().x - kg.size().x * 0.5,
                                                        kr.center().y - kg.size().y * 0.5,
                                                    ),
                                                    kg,
                                                    text_primary,
                                                );
                                            }
                                        });
                                    ui.add_space(16.0);
                                };
                                draw_shortcut_group(
                                    ui,
                                    "Navigation & Windows",
                                    &[
                                        ("Command Palette", "Ctrl+Shift+P"),
                                        ("Quick Open File", "Ctrl+P"),
                                        ("Go to Symbol", "Ctrl+Shift+O"),
                                        ("Open Folder", "Ctrl+O"),
                                        ("Open File", "Ctrl+Alt+O"),
                                        ("Toggle Sidebar", "Ctrl+B"),
                                        ("Toggle Terminal", "Ctrl+`"),
                                        ("Toggle Split Editor", "Ctrl+\\"),
                                        ("Toggle Web Preview", "Ctrl+Shift+W"),
                                        ("Open Settings", "Ctrl+,"),
                                    ],
                                );
                                draw_shortcut_group(
                                    ui,
                                    "Editing & Search",
                                    &[
                                        ("Save File", "Ctrl+S"),
                                        ("Close Tab", "Ctrl+W"),
                                        ("Find in File", "Ctrl+F"),
                                        ("Find & Replace", "Ctrl+H"),
                                        ("Find in Files", "Ctrl+Shift+F"),
                                        ("Toggle Comment", "Ctrl+/"),
                                        ("Duplicate Line", "Ctrl+D"),
                                        ("Move Line Up / Down", "Alt+Up / Down"),
                                        ("Zoom In / Out / Reset", "Ctrl+= / - / 0"),
                                    ],
                                );
                                draw_shortcut_group(
                                    ui,
                                    "AI Diff Review",
                                    &[
                                        ("Accept Current Chunk", "Alt+Y"),
                                        ("Reject Current Chunk", "Alt+N"),
                                        ("Accept All Chunks", "Alt+Shift+Y"),
                                        ("Reject All Chunks", "Alt+Shift+N"),
                                        ("Next / Previous Chunk", "F7 / Shift+F7"),
                                        ("Undo Last AI Apply", "Ctrl+Z"),
                                    ],
                                );
                            }

                            // --------- AI PROVIDERS ---------
                            if (self.category == SettingsCategory::AIProviders && !searching)
                                || (searching
                                    && match_q(
                                        "ai providers models api key endpoint openai anthropic ollama openrouter opencode responses commit generate",
                                    ))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new("AI Providers")
                                                .size(12.0)
                                                .strong()
                                                .color(text_muted),
                                        );
                                        if ui.small_button("+ Add model").clicked() {
                                            self.open_add_model_modal();
                                        }
                                    });
                                    ui.add_space(6.0);
                                }
                                self.draw_ai_providers_panel(ui, body_w, bg_card, card_border, accent);
                            }

                            // --------- LOCAL MODEL SERVER ---------
                            if (self.category == SettingsCategory::LocalModels && !searching)
                                || (searching
                                    && match_q("local model server llama cpp gguf lmstudio ollama port gpu context vulkan cuda"))
                            {
                                any_section_shown = true;
                                self.local_ai.ensure_scanned();
                                if searching {
                                    ui.add_space(12.0);
                                    draw_section_header(ui, "Local Model Server", &pal);
                                }
                                self.draw_local_models_panel(ui, body_w, bg_card, card_border, divider_col, accent);
                            }

                            // --------- ABOUT ---------
                            if (self.category == SettingsCategory::About && !searching)
                                || (searching && match_q("about version editor rust eframe github releases config reset defaults diagnostics export"))
                            {
                                any_section_shown = true;
                                if searching {
                                    ui.add_space(12.0);
                                    draw_section_header(ui, "About", &pal);
                                }
                                let active_theme_name = if pal.is_light {
                                    LIGHT_THEMES.get(self.light_theme_idx).copied().unwrap_or(LIGHT_THEMES[0])
                                } else {
                                    COLOR_THEMES.get(self.color_theme_idx).copied().unwrap_or(COLOR_THEMES[0])
                                };
                                let accent_name = ACCENT_NAMES.get(self.accent_idx).copied().unwrap_or("Mint Green");
                                let (sec_ok, sec_tot) = self.security_score();

                                // Hero identity card with accent stripe and proper vector icon links
                                let hero_resp = Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(12.0))
                                    .inner_margin(Margin::symmetric(22.0, 20.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 44.0);
                                        ui.horizontal(|ui| {
                                            let (br, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                                            ui.painter().rect_filled(
                                                br,
                                                Rounding::same(13.0),
                                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 20),
                                            );
                                            icons::draw_app_badge(ui, br.center(), 44.0);
                                            ui.add_space(12.0);
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new("Rusty Coder")
                                                            .size(19.0)
                                                            .strong()
                                                            .color(text_bright),
                                                    );
                                                    draw_badge_pill(ui, "v0.0.1-beta", accent);
                                                    draw_badge_pill(ui, "Windows x64", text_muted);
                                                });
                                                ui.add_space(2.0);
                                                ui.label(
                                                    RichText::new("Lightweight native code editor with integrated terminal, notebooks, and AI workflows.")
                                                        .size(11.9)
                                                        .color(text_muted),
                                                );
                                                ui.add_space(10.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                                    let draw_link_pill = |ui: &mut egui::Ui, id_s: &str, label: &str, url: &str, is_gh: bool| {
                                                        let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(11.3), text_bright);
                                                        let w = g.size().x + 48.0;
                                                        let (lr, lresp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                                                        let fill = if lresp.hovered() {
                                                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 30)
                                                        } else {
                                                            subtle_btn_bg
                                                        };
                                                        let br_c = if lresp.hovered() { accent } else { card_border };
                                                        ui.painter().rect_filled(lr, Rounding::same(7.0), fill);
                                                        ui.painter().rect_stroke(lr, Rounding::same(7.0), Stroke::new(1.0_f32, br_c));
                                                        let ic_c = if lresp.hovered() { accent } else { text_primary };
                                                        if is_gh {
                                                            icons::draw_github_icon_bg(ui, Pos2::new(lr.left() + 14.0, lr.center().y), ic_c, fill);
                                                        } else {
                                                            icons::draw_globe_icon(ui, Pos2::new(lr.left() + 14.0, lr.center().y), ic_c);
                                                        }
                                                        ui.painter().galley(
                                                            Pos2::new(lr.left() + 26.0, lr.center().y - g.size().y * 0.5),
                                                            g,
                                                            text_bright,
                                                        );
                                                        icons::draw_arrow_right_small(ui, Pos2::new(lr.right() - 12.0, lr.center().y), if lresp.hovered() { accent } else { text_dim });
                                                        if lresp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        let _ = ui.make_persistent_id(id_s);
                                                        if lresp.on_hover_text(url).clicked() {
                                                            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                                                        }
                                                    };
                                                    draw_link_pill(ui, "about_gh_link", "GitHub Repo", "https://github.com/Ramizsk586/Editor", true);
                                                    draw_link_pill(ui, "about_rel_link", "Release Notes", "https://github.com/Ramizsk586/Editor/releases", false);
                                                });
                                            });
                                        });
                                        ui.add_space(14.0);
                                        draw_row_divider(ui, divider_col);
                                        ui.add_space(10.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                            for tech in ["Rust 2021", "eframe 0.30", "portable-pty", "vt100", "serde_json", "arboard"] {
                                                draw_badge_pill(ui, tech, text_muted);
                                            }
                                        });
                                    });
                                // Subtle accent top stripe inside the hero card
                                let hr_rect = hero_resp.response.rect;
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(hr_rect.left() + 18.0, hr_rect.top()),
                                        Vec2::new((hr_rect.width() - 36.0).max(20.0), 2.5),
                                    ),
                                    Rounding::same(1.5),
                                    accent.gamma_multiply(0.75),
                                );

                                ui.add_space(16.0);
                                // 3-column interactive quick stats strip
                                let sgap = 12.0_f32;
                                let sw = ((body_w - sgap * 2.0) / 3.0).max(140.0);
                                let mut jump_cat: Option<SettingsCategory> = None;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(sgap, 0.0);
                                    for (cid, label, value, sub, cat, col) in [
                                        ("stat_themes", "Themes", "11".to_string(), format!("{active_theme_name}"), SettingsCategory::Appearance, accent),
                                        ("stat_ai", "AI Models", self.ai_config.models.len().to_string(), if self.sec_persist_api_keys { "Keys saved locally".to_string() } else { "Session-only keys".to_string() }, SettingsCategory::AIProviders, theme::ACCENT_BLUE),
                                        ("stat_sec", "Security", format!("{sec_ok}/{sec_tot}"), if sec_ok == sec_tot { "Hardened".to_string() } else { "Checks enabled".to_string() }, SettingsCategory::Security, if sec_ok == sec_tot { theme::ACCENT_GREEN } else { theme::ACCENT_YELLOW }),
                                    ] {
                                        let (sr, sresp) = ui.allocate_exact_size(Vec2::new(sw, 72.0), Sense::click());
                                        let sbg = if sresp.hovered() { hover_bg } else { bg_card };
                                        let sbr = if sresp.hovered() { col } else { card_border };
                                        ui.painter().rect_filled(sr, Rounding::same(10.0), sbg);
                                        ui.painter().rect_stroke(sr, Rounding::same(10.0), Stroke::new(1.0_f32, sbr));
                                        let ib = Rect::from_min_size(Pos2::new(sr.left() + 14.0, sr.top() + 14.0), Vec2::splat(28.0));
                                        ui.painter().rect_filled(ib, Rounding::same(7.0), Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26));
                                        match cat {
                                            SettingsCategory::Appearance => icons::draw_palette_icon(ui, ib.center(), col),
                                            SettingsCategory::AIProviders => icons::draw_cpu_icon(ui, ib.center(), col),
                                            _ => icons::draw_shield_icon(ui, ib.center(), col),
                                        }
                                        ui.painter().text(Pos2::new(ib.right() + 10.0, ib.top() + 7.0), Align2::LEFT_CENTER, label, FontId::proportional(11.0), text_muted);
                                        ui.painter().text(Pos2::new(ib.right() + 10.0, ib.bottom() - 5.0), Align2::LEFT_CENTER, &value, FontId::proportional(16.0), text_bright);
                                        let sub_clip = Rect::from_min_max(Pos2::new(sr.left() + 14.0, sr.bottom() - 22.0), Pos2::new(sr.right() - 12.0, sr.bottom() - 4.0)).intersect(ui.clip_rect());
                                        ui.painter().with_clip_rect(sub_clip).text(Pos2::new(sr.left() + 14.0, sr.bottom() - 13.0), Align2::LEFT_CENTER, &sub, FontId::proportional(10.6), text_dim);
                                        if sresp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let _ = ui.make_persistent_id(cid);
                                        if sresp.on_hover_text(format!("Open {label} settings")).clicked() {
                                            jump_cat = Some(cat);
                                        }
                                    }
                                });
                                if let Some(c) = jump_cat {
                                    self.category = c;
                                }

                                ui.add_space(18.0);
                                draw_section_header(ui, "Configuration & Storage", &pal);
                                Frame::none()
                                    .fill(bg_card)
                                    .stroke(Stroke::new(1.0_f32, card_border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::symmetric(16.0, 6.0))
                                    .show(ui, |ui| {
                                        ui.set_width(body_w - 32.0);
                                        let settings_path_s = Self::settings_path()
                                            .map(|p| p.to_string_lossy().to_string())
                                            .unwrap_or_else(|| "Unavailable".to_string());
                                        let models_path_s = AiConfig::config_path().to_string_lossy().to_string();
                                        let rows = [
                                            ("Active Theme", active_theme_name.to_string(), false, "theme"),
                                            ("Accent Color", accent_name.to_string(), false, "accent"),
                                            ("Settings File", settings_path_s.clone(), true, "settings"),
                                            ("AI Models Config", models_path_s.clone(), true, "models"),
                                        ];
                                        for (idx, (lbl, val, copyable, icon_kind)) in rows.iter().enumerate() {
                                            if idx > 0 {
                                                draw_row_divider(ui, divider_col);
                                            }
                                            let (rr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
                                            let ic_pos = Pos2::new(rr.left() + 8.0, rr.center().y);
                                            match *icon_kind {
                                                "theme" => icons::draw_palette_icon(ui, ic_pos, accent),
                                                "accent" => icons::draw_sparkle_icon(ui, ic_pos, accent),
                                                "settings" => icons::draw_code_icon(ui, ic_pos, text_muted),
                                                _ => icons::draw_cpu_icon(ui, ic_pos, text_muted),
                                            }
                                            ui.painter().text(
                                                Pos2::new(rr.left() + 26.0, rr.center().y),
                                                Align2::LEFT_CENTER,
                                                *lbl,
                                                FontId::proportional(12.0),
                                                text_bright,
                                            );
                                            let right_limit = if *copyable { rr.right() - 32.0 } else { rr.right() - 4.0 };
                                            let vclip = Rect::from_min_max(
                                                Pos2::new(rr.left() + 168.0, rr.top()),
                                                Pos2::new(right_limit.max(rr.left() + 180.0), rr.bottom()),
                                            ).intersect(ui.clip_rect());
                                            ui.painter().with_clip_rect(vclip).text(
                                                Pos2::new(rr.left() + 170.0, rr.center().y),
                                                Align2::LEFT_CENTER,
                                                val,
                                                FontId::monospace(11.0),
                                                text_muted,
                                            );
                                            if *copyable {
                                                let cp_r = Rect::from_center_size(Pos2::new(rr.right() - 14.0, rr.center().y), Vec2::splat(22.0));
                                                let cp_resp = ui.interact(cp_r, Id::new(("about_copy_path", idx)), Sense::click());
                                                if cp_resp.hovered() {
                                                    ui.painter().rect_filled(cp_r, Rounding::same(5.0), hover_bg);
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                icons::draw_copy_icon(ui, cp_r.center(), if cp_resp.hovered() { text_bright } else { text_dim });
                                                if cp_resp.on_hover_text("Copy path").clicked() {
                                                    ui.ctx().copy_text(val.clone());
                                                    self.settings_status_msg = Some((format!("Copied {lbl} path."), false));
                                                }
                                            }
                                        }
                                        draw_row_divider(ui, divider_col);
                                        ui.add_space(10.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                            let draw_icon_action = |ui: &mut egui::Ui, id_s: &str, label: &str, width: f32, fill: Color32, stroke_c: Color32, fg: Color32, kind: &str| -> bool {
                                                let (br, bresp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
                                                let bg = if bresp.hovered() && kind != "reset_hot" { hover_bg } else { fill };
                                                ui.painter().rect_filled(br, Rounding::same(8.0), bg);
                                                ui.painter().rect_stroke(br, Rounding::same(8.0), Stroke::new(1.0_f32, if bresp.hovered() && kind != "reset_hot" { pal.border_strong } else { stroke_c }));
                                                let ip = Pos2::new(br.left() + 16.0, br.center().y);
                                                match kind {
                                                    "folder" => icons::draw_folder_icon(ui, ip, fg),
                                                    "copy" => icons::draw_copy_icon(ui, ip, fg),
                                                    _ => icons::draw_toolbar_refresh(ui, ip, fg),
                                                }
                                                ui.painter().text(
                                                    Pos2::new(br.left() + 30.0, br.center().y),
                                                    Align2::LEFT_CENTER,
                                                    label,
                                                    FontId::proportional(11.6),
                                                    fg,
                                                );
                                                if bresp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                }
                                                let _ = ui.make_persistent_id(id_s);
                                                bresp.clicked()
                                            };

                                            if draw_icon_action(ui, "about_open_cfg", "Open Config Folder", 158.0, subtle_btn_bg, card_border, text_primary, "folder") {
                                                if let Some(dir) = Self::settings_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                                                    let _ = crate::app::editor::python::silent_command("explorer.exe").arg(&dir).spawn();
                                                    self.settings_status_msg = Some(("Opened config folder in Explorer.".to_string(), false));
                                                }
                                            }
                                            if draw_icon_action(ui, "about_copy_diag", "Copy Diagnostics", 144.0, subtle_btn_bg, card_border, text_primary, "copy") {
                                                let info = format!(
                                                    "Rusty Coder v0.0.1-beta\nTheme: {} (light={})\nAccent: {}\nFont: {}px / Terminal: {}px\nShell: {}\nProviders: {}\nSecurity score: {}/{}\n",
                                                    active_theme_name,
                                                    pal.is_light,
                                                    accent_name,
                                                    self.font_size,
                                                    self.term_font_size,
                                                    self.term_shell,
                                                    self.ai_config.models.len(),
                                                    sec_ok,
                                                    sec_tot
                                                );
                                                ui.ctx().copy_text(info);
                                                self.settings_status_msg = Some(("Copied non-secret diagnostics to clipboard.".to_string(), false));
                                            }
                                            let (rst_lbl, rst_fill, rst_stroke, rst_fg, rst_kind) = if self.confirm_reset_all {
                                                ("Confirm Reset All Settings", theme::ACCENT_RED, theme::ACCENT_RED, Color32::WHITE, "reset_hot")
                                            } else {
                                                ("Reset All Settings", subtle_btn_bg, card_border, theme::ACCENT_RED, "reset")
                                            };
                                            if draw_icon_action(ui, "about_reset_all", rst_lbl, if self.confirm_reset_all { 196.0 } else { 148.0 }, rst_fill, rst_stroke, rst_fg, rst_kind) {
                                                if self.confirm_reset_all {
                                                    self.reset_defaults();
                                                    self.confirm_reset_all = false;
                                                    self.settings_status_msg = Some(("Settings reset to defaults.".to_string(), false));
                                                } else {
                                                    self.confirm_reset_all = true;
                                                }
                                            }
                                        });
                                        if let Some((msg, is_err)) = &self.settings_status_msg {
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                                let mc = if *is_err { theme::ACCENT_RED } else { accent };
                                                icons::draw_check_icon(ui, ir.center(), mc);
                                                ui.label(RichText::new(msg).size(11.2).color(mc));
                                            });
                                        }
                                        ui.add_space(6.0);
                                    });
                            }

                            if searching && !any_section_shown {
                                ui.add_space(30.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("No matching settings found")
                                            .size(14.0)
                                            .strong()
                                            .color(text_bright),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Try searching for \"theme\", \"security\", \"tab\", \"shell\", or \"ollama\".")
                                            .size(11.8)
                                            .color(text_muted),
                                    );
                                });
                            }

                            ui.add_space(22.0);
                        });
                });
        });

        // Persist changes automatically once user finishes interacting (no per-drag disk spam).
        let sig = self.compute_settings_sig();
        if sig != self.last_saved_sig && !ui.ctx().input(|i| i.pointer.any_down()) {
            self.last_saved_sig = sig;
            self.save();
        }

        close_page
    }

}
