use crate::app::ai;
use crate::app::editor::diagnostics::Severity;
use crate::app::editor::languages::syntax;
use crate::app::settings::SettingsCategory;
use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self};
use std::time::Instant;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_empty_welcome(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let logo_center = Pos2::new(rect.center().x, rect.center().y - 54.0);
        icons::draw_watermark_logo(ui, logo_center, 168.0, theme::BG_EDITOR, theme::WATERMARK);

        let rows: [(&str, &str, [&str; 2]); 4] = [
            ("Open Folder", "open_folder", ["Ctrl", "O"]),
            ("Open File", "open_file", ["Ctrl+Alt", "O"]),
            ("Show All Commands", "palette", ["Ctrl+Shift", "P"]),
            ("Toggle Terminal", "terminal", ["Ctrl", "`"]),
        ];

        let table_w = 320.0;
        let start_y = logo_center.y + 114.0;
        let table_rect = Rect::from_min_size(
            Pos2::new(rect.center().x - table_w * 0.5, start_y),
            Vec2::new(table_w, 140.0),
        );

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(table_rect), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 8.0);
            for (label, action, keys) in rows {
                let (row_rect, resp) =
                    ui.allocate_exact_size(Vec2::new(table_w, 26.0), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(row_rect, Rounding::same(4.0), theme::BG_HOVER);
                }
                let ic = Pos2::new(row_rect.left() + 14.0, row_rect.center().y);
                let ic_col = if resp.hovered() {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_MUTED
                };
                match action {
                    "open_folder" => icons::draw_folder_icon(ui, ic, ic_col),
                    "open_file" => icons::draw_explorer_icon(ui, ic, ic_col),
                    "palette" => icons::draw_command_icon(ui, ic, ic_col),
                    _ => icons::draw_panel_toggle_icon(ui, ic, false, ic_col),
                }
                ui.painter().text(
                    Pos2::new(row_rect.left() + 34.0, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(13.0),
                    if resp.hovered() {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_MUTED
                    },
                );

                // Keycap badges aligned right
                let mut rx = row_rect.right() - 6.0;
                for (i, k) in keys.iter().rev().enumerate() {
                    let kw = (k.len() as f32 * 6.8 + 12.0).max(22.0);
                    let kr = Rect::from_min_max(
                        Pos2::new(rx - kw, row_rect.center().y - 9.5),
                        Pos2::new(rx, row_rect.center().y + 9.5),
                    );
                    ui.painter()
                        .rect_filled(kr, Rounding::same(3.0), theme::KEYCAP_BG);
                    ui.painter().rect_stroke(
                        kr,
                        Rounding::same(3.0),
                        Stroke::new(1.0_f32, theme::KEYCAP_BORDER),
                    );
                    ui.painter().text(
                        kr.center(),
                        Align2::CENTER_CENTER,
                        k,
                        FontId::proportional(10.5),
                        theme::TEXT_PRIMARY,
                    );
                    rx = kr.left() - 4.0;
                    if i == 0 {
                        ui.painter().text(
                            Pos2::new(rx - 3.0, row_rect.center().y),
                            Align2::CENTER_CENTER,
                            "+",
                            FontId::proportional(10.0),
                            theme::TEXT_DIM,
                        );
                        rx -= 10.0;
                    }
                }

                if resp.clicked() {
                    match action {
                        "open_folder" => self.open_folder_dialog(ctx),
                        "open_file" => self.open_file_dialog(),
                        "palette" => {
                            self.palette_open = true;
                            self.palette_query.clear();
                        }
                        "terminal" => self.terminal.open = !self.terminal.open,
                        _ => {}
                    }
                }
            }
        });
    }

    pub(in crate::app::window) fn draw_editor_area(&mut self, ctx: &egui::Context) {
        let right_gap = if self.terminal.open { 3.0 } else { 6.0 };
        let left_gap = if self.sidebar_open { 3.0 } else { 2.0 };
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(theme::palette().bg_title_bar)
                    .inner_margin(Margin {
                        left: left_gap,
                        right: right_gap,
                        top: 2.0,
                        bottom: 2.0,
                    }),
            )
            .show(ctx, |ui| {
                let bubble_rect = ui.available_rect_before_wrap();
                ui.painter()
                    .rect_filled(bubble_rect, Rounding::same(8.0), theme::palette().bg_editor);
                ui.painter().rect_stroke(
                    bubble_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                let inner_rect = bubble_rect.shrink(1.0);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                ui.set_clip_rect(inner_rect);
                if self.settings_open {
                    if self.settings.draw_page(ui) {
                        self.settings_open = false;
                    }
                    if self.settings_open
            && !self.settings.model_modal_open
            && !self.palette_open
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.settings_open = false;
        }
        self.font_size = self.settings.font_size;
                    self.auto_save = self.settings.auto_save;
                    return;
                }
                if self.diff_view.is_some() {
                    let (close_diff, open_path) = {
                        let dv = self.diff_view.as_ref().unwrap();
                        let (c, o) =
                            dv.draw(ui, self.settings.font_size, self.root_folder.as_deref());
                        (c, if o { Some(dv.path.clone()) } else { None })
                    };
                    if let Some(p) = open_path {
                        self.load_file(&p);
                    } else if close_diff {
                        self.diff_view = None;
                    }
                    return;
                }
                if self.open_tabs.is_empty() && !self.agent_settings_open {
                    self.draw_empty_welcome(ctx, ui);
                    return;
                }

                // 1. Flush VS Code Tab Bar (35px) with right-aligned action buttons
                let mut select_idx: Option<usize> = None;
                let mut close_idx: Option<usize> = None;
                let mut select_agent_settings = false;
                let mut close_agent_settings = false;
                let mut run_clicked = false;
                let mut format_clicked = false;
                let mut toggle_split = false;
                let mut toggle_web_preview = false;
                let mut unfold_all = false;
                let mut next_md_mode: Option<crate::app::preview::markdown::MdViewMode> = None;
                let mut btn_changed = false;
                let (mut show_split, mut show_md_edit, mut show_md_split, mut show_md_prev, mut show_run, mut show_debug) = (
                    self.settings.show_btn_split,
                    self.settings.show_btn_md_edit,
                    self.settings.show_btn_md_split,
                    self.settings.show_btn_md_preview,
                    self.settings.show_btn_run,
                    self.settings.show_btn_debug,
                );
                let draw_tb_menu = |ui: &mut egui::Ui,
                                    ss: &mut bool,
                                    me: &mut bool,
                                    ms: &mut bool,
                                    mp: &mut bool,
                                    rn: &mut bool,
                                    db: &mut bool,
                                    changed: &mut bool| {
                    ui.set_min_width(175.0);
                    ui.label(
                        RichText::new("Toolbar Buttons")
                            .size(10.5)
                            .color(theme::TEXT_DIM),
                    );
                    ui.separator();
                    *changed |= ui.checkbox(me, "Markdown Edit").changed();
                    *changed |= ui.checkbox(ms, "Markdown Split").changed();
                    *changed |= ui.checkbox(mp, "Markdown Preview").changed();
                    ui.separator();
                    *changed |= ui.checkbox(ss, "Split Editor").changed();
                    *changed |= ui.checkbox(rn, "Run (Play)").changed();
                    *changed |= ui.checkbox(db, "Debug").changed();
                    ui.separator();
                    if ui.button("Show All Buttons").clicked() {
                        *ss = true;
                        *me = true;
                        *ms = true;
                        *mp = true;
                        *rn = true;
                        *db = true;
                        *changed = true;
                        ui.close_menu();
                    }
                };
                let bar_rect = Rect::from_min_size(
                    ui.cursor().left_top(),
                    Vec2::new(ui.available_width(), 35.0),
                );
                let top_round = Rounding {
                    nw: 7.0,
                    ne: 7.0,
                    sw: 0.0,
                    se: 0.0,
                };
                ui.painter()
                    .rect_filled(bar_rect, top_round, theme::palette().bg_tab_bar);
                draw_single_border_line(
                    ui.painter(),
                    bar_rect.left_bottom(),
                    bar_rect.right_bottom(),
                    theme::BORDER,
                );

                // Reserve VS Code-style action buttons zone on the right of the tab bar
                let show_file_actions = !self.agent_settings_active && self.active_tab_idx.is_some();
                let actions_zone_w = if show_file_actions {
                    self.active_tab_idx
                        .and_then(|i| self.open_tabs.get(i))
                        .map(|tab| {
                            let ext_low = tab
                                .path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            let is_py = ext_low == "py";
                            let is_md = ext_low == "md" || ext_low == "markdown";
                            let is_bat = ext_low == "bat" || ext_low == "cmd";
                            let is_html = ext_low == "html" || ext_low == "htm";
                            let is_buildable = !is_py
                                && !is_bat
                                && matches!(
                                    ext_low.as_str(),
                                    "c" | "cpp" | "cc" | "cxx" | "rs" | "go" | "java" | "js" | "mjs" | "ts"
                                );
                            let has_folds = !tab.folded_lines.is_empty();
                            let has_cells = is_py && tab.content.contains("# %%");
                            let is_test_file = is_py
                                && tab
                                    .path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| {
                                        let l = n.to_lowercase();
                                        (l.starts_with("test_") && l.ends_with(".py"))
                                            || l.ends_with("_test.py")
                                    });
                            let is_formattable =
                                crate::app::editor::formatter::is_formattable_ext(&ext_low)
                                    || is_py;
                            let mut w = 0.0_f32;
                            if is_formattable { w += 25.0; }
                            if is_html { w += 25.0; }
                            if show_split { w += 25.0; }
                            if has_folds { w += 25.0; }
                            if is_md {
                                if show_md_prev { w += 25.0; }
                                if show_md_split { w += 25.0; }
                                if show_md_edit { w += 25.0; }
                            }
                            if is_bat && show_run { w += 25.0; }
                            if is_buildable && show_run { w += 25.0; }
                            if is_py {
                                if show_run { w += 25.0; }
                                if show_debug { w += 25.0; }
                                if has_cells { w += 60.0; }
                                if is_test_file { w += 42.0; }
                            }
                            if w > 0.0 { w + 14.0 } else { 0.0 }
                        })
                        .unwrap_or(0.0)
                } else {
                    0.0_f32
                };
                let tabs_rect = Rect::from_min_max(
                    bar_rect.min,
                    Pos2::new((bar_rect.right() - actions_zone_w).max(bar_rect.left() + 80.0), bar_rect.bottom()),
                );
                let actions_rect = Rect::from_min_max(
                    Pos2::new(tabs_rect.right(), bar_rect.top()),
                    bar_rect.max,
                );
                if actions_zone_w > 0.0 {
                    draw_single_border_line(
                        ui.painter(),
                        Pos2::new(actions_rect.left(), actions_rect.top() + 7.0),
                        Pos2::new(actions_rect.left(), actions_rect.bottom() - 7.0),
                        theme::BORDER,
                    );
                }

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(tabs_rect), |ui| {
                    ui.set_clip_rect(tabs_rect);
                    egui::ScrollArea::horizontal()
                        .id_salt("tabs_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (idx, tab) in self.open_tabs.iter().enumerate() {
                                    let is_active = !self.agent_settings_active && self.active_tab_idx == Some(idx);
                                    let name = tab
                                        .path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_default();
                                    let tab_w = (name.len() as f32 * 7.4 + 58.0).clamp(96.0, 220.0);
                                    let (tr, tresp) = ui.allocate_exact_size(
                                        Vec2::new(tab_w, 35.0),
                                        Sense::click(),
                                    );
                                    let bg = if is_active {
                                        theme::palette().bg_editor
                                    } else if tresp.hovered() {
                                        theme::BG_HOVER
                                    } else {
                                        theme::BG_TAB_INACTIVE
                                    };
                                    let tab_round = if idx == 0 {
                                        Rounding {
                                            nw: 7.0,
                                            ne: 0.0,
                                            sw: 0.0,
                                            se: 0.0,
                                        }
                                    } else {
                                        Rounding::ZERO
                                    };
                                    ui.painter().rect_filled(tr, tab_round, bg);
                                    if is_active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(tr.left(), tr.bottom() - 1.0),
                                                Pos2::new(tr.right(), tr.bottom() + 1.0),
                                            ),
                                            Rounding::ZERO,
                                            theme::palette().bg_editor,
                                        );
                                    }
                                    draw_single_border_line(
                                        ui.painter(),
                                        tr.right_top(),
                                        tr.right_bottom(),
                                        theme::BORDER,
                                    );
                                    icons::draw_file_type_icon(
                                        ui,
                                        Pos2::new(tr.left() + 14.0, tr.center().y),
                                        &tab.path,
                                    );
                                    let (tab_errs, tab_warns) =
                                        self.diagnostics.counts_for(Some(&tab.path));
                                    let tab_name_col = if tab_errs > 0 {
                                        theme::ACCENT_RED
                                    } else if tab_warns > 0 {
                                        theme::ACCENT_YELLOW
                                    } else if is_active {
                                        theme::TEXT_BRIGHT
                                    } else {
                                        theme::TEXT_MUTED
                                    };
                                    ui.painter().text(
                                        Pos2::new(tr.left() + 26.0, tr.center().y),
                                        Align2::LEFT_CENTER,
                                        &name,
                                        FontId::proportional(12.5),
                                        tab_name_col,
                                    );

                                    let x_rect = Rect::from_center_size(
                                        Pos2::new(tr.right() - 14.0, tr.center().y),
                                        Vec2::splat(18.0),
                                    );
                                    let x_resp = ui.interact(
                                        x_rect,
                                        Id::new(("tab_x", idx)),
                                        Sense::click(),
                                    );
                                    if tab.dirty && !x_resp.hovered() {
                                        ui.painter().circle_filled(
                                            x_rect.center(),
                                            3.6,
                                            theme::TEXT_PRIMARY,
                                        );
                                    } else if is_active || tresp.hovered() || x_resp.hovered() {
                                        if x_resp.hovered() {
                                            ui.painter().rect_filled(
                                                x_rect,
                                                Rounding::same(3.0),
                                                theme::BG_SELECTED,
                                            );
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
                                    }
                                    if x_resp.clicked() {
                                        close_idx = Some(idx);
                                    } else if tresp.clicked() {
                                        select_idx = Some(idx);
                                    }
                                }

                                // Standalone Agent Settings tab (opened from Agent panel gear icon)
                                if self.agent_settings_open {
                                    let is_active = self.agent_settings_active;
                                    let (tr, tresp) = ui.allocate_exact_size(
                                        Vec2::new(146.0, 35.0),
                                        Sense::click(),
                                    );
                                    let bg = if is_active {
                                        theme::palette().bg_editor
                                    } else if tresp.hovered() {
                                        theme::BG_HOVER
                                    } else {
                                        theme::BG_TAB_INACTIVE
                                    };
                                    let tab_round = if self.open_tabs.is_empty() {
                                        Rounding { nw: 7.0, ne: 0.0, sw: 0.0, se: 0.0 }
                                    } else {
                                        Rounding::ZERO
                                    };
                                    ui.painter().rect_filled(tr, tab_round, bg);
                                    if is_active {
                                        ui.painter().rect_filled(
                                            Rect::from_min_max(
                                                Pos2::new(tr.left(), tr.bottom() - 1.0),
                                                Pos2::new(tr.right(), tr.bottom() + 1.0),
                                            ),
                                            Rounding::ZERO,
                                            theme::palette().bg_editor,
                                        );
                                    }
                                    draw_single_border_line(
                                        ui.painter(),
                                        tr.right_top(),
                                        tr.right_bottom(),
                                        theme::BORDER,
                                    );
                                    icons::draw_agent_mode_icon(
                                        ui,
                                        Pos2::new(tr.left() + 15.0, tr.center().y),
                                        if is_active { self.settings.accent_color() } else { theme::TEXT_MUTED },
                                    );
                                    ui.painter().text(
                                        Pos2::new(tr.left() + 27.0, tr.center().y),
                                        Align2::LEFT_CENTER,
                                        "Agent Settings",
                                        FontId::proportional(12.2),
                                        if is_active { theme::TEXT_BRIGHT } else { theme::TEXT_MUTED },
                                    );
                                    let x_rect = Rect::from_center_size(
                                        Pos2::new(tr.right() - 14.0, tr.center().y),
                                        Vec2::splat(18.0),
                                    );
                                    let x_resp = ui.interact(
                                        x_rect,
                                        Id::new("agent_settings_tab_x"),
                                        Sense::click(),
                                    );
                                    if x_resp.hovered() {
                                        ui.painter().rect_filled(
                                            x_rect,
                                            Rounding::same(3.0),
                                            theme::BG_SELECTED,
                                        );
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
                                        close_agent_settings = true;
                                    } else if tresp.clicked() {
                                        select_agent_settings = true;
                                    }
                                }
                            });
                        });
                });

                // VS Code-style Run / Debug / Split / Markdown buttons inside the tab bar right side
                if show_file_actions {
                    if let Some(aidx) = self.active_tab_idx {
                        if let Some(tab) = self.open_tabs.get(aidx) {
                            let has_folds = !tab.folded_lines.is_empty();
                            let ext_low = tab
                                .path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            let is_py = ext_low == "py";
                            let is_md = ext_low == "md" || ext_low == "markdown";
                            let is_bat = ext_low == "bat" || ext_low == "cmd";
                            let is_html = ext_low == "html" || ext_low == "htm";
                            let is_buildable = !is_py
                                && !is_bat
                                && matches!(
                                    ext_low.as_str(),
                                    "c" | "cpp" | "cc" | "cxx" | "rs" | "go" | "java" | "js" | "mjs" | "ts"
                                );
                            let has_cells = is_py && tab.content.contains("# %%");
                            let is_test_file = is_py
                                && tab
                                    .path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| {
                                        let l = n.to_lowercase();
                                        (l.starts_with("test_") && l.ends_with(".py"))
                                            || l.ends_with("_test.py")
                                    });
                            let is_formattable =
                                crate::app::editor::formatter::is_formattable_ext(&ext_low)
                                    || is_py;
                            let tab_md_mode = tab.md_mode;
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(actions_rect), |ui| {
                                ui.set_clip_rect(actions_rect);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(8.0);
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    if is_html
                                        && Self::toolbar_icon_btn(
                                            ui,
                                            "Web Preview (Ctrl+Shift+W)",
                                            self.web_preview_open,
                                            Self::draw_md_split_icon,
                                        )
                                        .clicked()
                                    {
                                        toggle_web_preview = true;
                                    }
                                    if show_split {
                                        let r = Self::toolbar_icon_btn(
                                            ui,
                                            "Toggle Split Editor (Ctrl+\\)",
                                            false,
                                            |u, c, col| {
                                                let p = u.painter();
                                                let st = Stroke::new(1.15_f32, col);
                                                let r = Rect::from_center_size(c, Vec2::new(12.0, 10.0));
                                                p.rect_stroke(r, Rounding::same(1.5), st);
                                                p.line_segment(
                                                    [Pos2::new(c.x, r.top()), Pos2::new(c.x, r.bottom())],
                                                    st,
                                                );
                                            },
                                        );
                                        if r.clicked() {
                                            toggle_split = true;
                                        }
                                        r.context_menu(|ui| {
                                            draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed);
                                        });
                                    }
                                    if has_folds
                                        && Self::toolbar_icon_btn(
                                            ui,
                                            "Unfold All",
                                            false,
                                            |u, c, col| {
                                                let p = u.painter();
                                                let st = Stroke::new(1.25_f32, col);
                                                p.line_segment([c + Vec2::new(-3.6, -1.6), c + Vec2::new(0.0, -4.8)], st);
                                                p.line_segment([c + Vec2::new(0.0, -4.8), c + Vec2::new(3.6, -1.6)], st);
                                                p.line_segment([c + Vec2::new(-3.6, 1.6), c + Vec2::new(0.0, 4.8)], st);
                                                p.line_segment([c + Vec2::new(0.0, 4.8), c + Vec2::new(3.6, 1.6)], st);
                                            },
                                        )
                                        .clicked()
                                    {
                                        unfold_all = true;
                                    }
                                    if is_md {
                                        if show_md_prev {
                                            let r = Self::toolbar_icon_btn(ui, "Markdown Preview", tab_md_mode == crate::app::preview::markdown::MdViewMode::Preview, Self::draw_md_preview_icon);
                                            if r.clicked() { next_md_mode = Some(crate::app::preview::markdown::MdViewMode::Preview); }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if show_md_split {
                                            let r = Self::toolbar_icon_btn(ui, "Markdown Split Preview", tab_md_mode == crate::app::preview::markdown::MdViewMode::Split, Self::draw_md_split_icon);
                                            if r.clicked() { next_md_mode = Some(crate::app::preview::markdown::MdViewMode::Split); }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if show_md_edit {
                                            let r = Self::toolbar_icon_btn(ui, "Markdown Edit", tab_md_mode == crate::app::preview::markdown::MdViewMode::Edit, Self::draw_md_edit_icon);
                                            if r.clicked() { next_md_mode = Some(crate::app::preview::markdown::MdViewMode::Edit); }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                    }
                                    if is_bat && show_run {
                                        let r = Self::toolbar_icon_btn(ui, "Run Batch File in Terminal", false, icons::draw_play_icon);
                                        if r.clicked() { ctx.data_mut(|d| d.insert_temp(Id::new("trigger_run_bat"), true)); }
                                        r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                    }
                                    if is_buildable && show_run {
                                        let r = Self::toolbar_icon_btn(ui, "Build & Run File in Terminal", false, icons::draw_play_icon);
                                        if r.clicked() { ctx.data_mut(|d| d.insert_temp(Id::new("trigger_build_run"), true)); }
                                        r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                    }
                                    if is_py {
                                        if show_run {
                                            let r = Self::toolbar_icon_btn(ui, "Run Python File in Terminal", false, icons::draw_play_icon);
                                            if r.clicked() { run_clicked = true; }
                                            r.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if show_debug {
                                            let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                            if dresp.hovered() {
                                                ui.painter().rect_filled(dr, Rounding::same(4.0), theme::BG_HOVER);
                                            }
                                            let dcol = if dresp.hovered() { theme::TEXT_BRIGHT } else { theme::ACCENT_YELLOW };
                                            let c = dr.center();
                                            let p = ui.painter();
                                            let s = Stroke::new(1.15_f32, dcol);
                                            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(6.2, 7.6)), Rounding::same(3.0), s);
                                            p.line_segment([c + Vec2::new(-3.0, -3.0), c + Vec2::new(-4.8, -5.0)], s);
                                            p.line_segment([c + Vec2::new(3.0, -3.0), c + Vec2::new(4.8, -5.0)], s);
                                            p.line_segment([c + Vec2::new(-3.2, 0.5), c + Vec2::new(-5.5, 0.5)], s);
                                            p.line_segment([c + Vec2::new(3.2, 0.5), c + Vec2::new(5.5, 0.5)], s);
                                            p.line_segment([c + Vec2::new(-3.0, 3.2), c + Vec2::new(-5.0, 4.6)], s);
                                            p.line_segment([c + Vec2::new(3.0, 3.2), c + Vec2::new(5.0, 4.6)], s);
                                            let dresp = dresp.on_hover_text("Debug Python File (pdb)");
                                            if dresp.clicked() {
                                                run_clicked = false;
                                                ctx.data_mut(|d| d.insert_temp(Id::new("trigger_debug_py"), true));
                                            }
                                            dresp.context_menu(|ui| draw_tb_menu(ui, &mut show_split, &mut show_md_edit, &mut show_md_split, &mut show_md_prev, &mut show_run, &mut show_debug, &mut btn_changed));
                                        }
                                        if has_cells
                                            && ui
                                                .add(egui::Button::new(RichText::new("Run Cell").size(10.5).color(theme::ACCENT_GREEN)).fill(theme::BG_HOVER).rounding(Rounding::same(3.0)))
                                                .on_hover_text("Run current # %% cell in Terminal")
                                                .clicked()
                                        {
                                            ctx.data_mut(|d| d.insert_temp(Id::new("trigger_run_cell"), true));
                                        }
                                        if is_test_file
                                            && ui
                                                .add(egui::Button::new(RichText::new("Test").size(10.5).color(theme::ACCENT_BLUE)).fill(theme::BG_HOVER).rounding(Rounding::same(3.0)))
                                                .on_hover_text("Run pytest on this file")
                                                .clicked()
                                        {
                                            ctx.data_mut(|d| d.insert_temp(Id::new("trigger_pytest"), true));
                                        }
                                    }
                                    // Format / Beautify icon positioned right before the Play/Action buttons
                                    if is_formattable
                                        && Self::toolbar_icon_btn(
                                            ui,
                                            "Format / Beautify Document (Shift+Alt+F)",
                                            false,
                                            |u, c, col| {
                                                let p = u.painter();
                                                let st = Stroke::new(1.3_f32, col);
                                                p.line_segment([c + Vec2::new(-5.0, -4.0), c + Vec2::new(5.0, -4.0)], st);
                                                p.line_segment([c + Vec2::new(-2.0, -1.3), c + Vec2::new(5.0, -1.3)], st);
                                                p.line_segment([c + Vec2::new(-2.0, 1.4), c + Vec2::new(3.5, 1.4)], st);
                                                p.line_segment([c + Vec2::new(-5.0, 4.1), c + Vec2::new(5.0, 4.1)], st);
                                            },
                                        )
                                        .clicked()
                                    {
                                        format_clicked = true;
                                    }
                                });
                            });
                        }
                    }
                }

                if let Some(idx) = select_idx {
                    self.active_tab_idx = Some(idx);
                    self.agent_settings_active = false;
                    self.ai_inline_open = false;
                    self.ai_inline_rx = None;
                    self.ai_inline_loading = false;
                }
                if let Some(idx) = close_idx {
                    self.close_tab(idx);
                }
                if select_agent_settings {
                    self.agent_settings_active = true;
                }
                if close_agent_settings {
                    self.agent_settings_open = false;
                    self.agent_settings_active = false;
                }
                if self.agent_settings_active && self.agent_settings_open {
                    let accent = self.settings.accent_color();
                    let open_ai = self
                        .agent
                        .draw_settings_tab(ui, &mut self.settings.ai_config, accent);
                    if open_ai {
                        self.settings_open = true;
                        self.settings.category = SettingsCategory::AIProviders;
                    }
                    return;
                }

                let Some(active_idx) = self.active_tab_idx else {
                    return;
                };

                // 2. Clean Breadcrumb Path Bar (25px) + symbol trail + optional quick-fix button
                let mut apply_quick_fix: Option<String> = None;
                let mut jump_sym_line: Option<usize> = None;
                let active_quick_fix: Option<String> = self
                    .diagnostics
                    .items_for(&self.open_tabs[active_idx].path)
                    .find_map(|d| d.quick_fix_import.clone());
                {
                    let tab = &mut self.open_tabs[active_idx];
                    let bc_rect = Rect::from_min_size(
                        ui.cursor().left_top(),
                        Vec2::new(ui.available_width(), 25.0),
                    );
                    ui.painter()
                        .rect_filled(bc_rect, Rounding::ZERO, theme::palette().bg_editor);
                    let bc_bg_resp = ui.interact(
                        bc_rect,
                        Id::new("breadcrumb_toolbar_bg_ctx"),
                        Sense::click(),
                    );
                    bc_bg_resp.context_menu(|ui| {
                        draw_tb_menu(
                            ui,
                            &mut show_split,
                            &mut show_md_edit,
                            &mut show_md_split,
                            &mut show_md_prev,
                            &mut show_run,
                            &mut show_debug,
                            &mut btn_changed,
                        );
                    });
                    let tab_sig = content_sig(&tab.content);
                    if tab.cached_symbols.0 != tab_sig {
                        let syms = if tab.media.is_some() || tab.large.is_some() || tab.content.len() > 1_500_000 {
                            Vec::new()
                        } else {
                            syntax::extract_symbols_for(&tab.path, &tab.content)
                        };
                        tab.cached_symbols = (tab_sig, syms);
                    }
                    let current_sym = tab
                        .cached_symbols
                        .1
                        .iter()
                        .rev()
                        .find(|s| s.line <= tab.cursor_line)
                        .map(|s| s.name.clone());
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bc_rect), |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.add_space(12.0);
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                            let rel_path = if let Some(root) = &self.root_folder {
                                let root_name = root
                                    .file_name()
                                    .map(PathBuf::from)
                                    .unwrap_or_default();
                                match tab.path.strip_prefix(root) {
                                    Ok(r) => root_name.join(r),
                                    Err(_) => tab.path.clone(),
                                }
                            } else {
                                tab.path.clone()
                            };
                            let parts: Vec<String> = rel_path
                                .components()
                                .map(|c| c.as_os_str().to_string_lossy().to_string())
                                .collect();
                            for (i, part) in parts.iter().enumerate() {
                                if i > 0 {
                                    let (cr, _) =
                                        ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                    icons::draw_chevron(ui, cr.center(), false, theme::TEXT_DIM);
                                }
                                if i + 1 == parts.len() {
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    icons::draw_file_type_icon(ui, ir.center(), &tab.path);
                                }
                                ui.label(
                                    RichText::new(part)
                                        .size(11.8)
                                        .color(if i + 1 == parts.len() {
                                            theme::TEXT_PRIMARY
                                        } else {
                                            theme::TEXT_MUTED
                                        }),
                                );
                            }
                            if let Some(sym_label) = current_sym {
                                let (cr, _) =
                                    ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                icons::draw_chevron(ui, cr.center(), false, theme::TEXT_DIM);
                                ui.menu_button(
                                    RichText::new(sym_label)
                                        .size(11.5)
                                        .color(theme::ACCENT_BLUE),
                                    |ui| {
                                        ui.set_min_width(180.0);
                                        for s in &tab.cached_symbols.1 {
                                            let lbl = format!("{}  {}  (Ln {})", s.kind, s.name, s.line);
                                            if ui.button(lbl).clicked() {
                                                jump_sym_line = Some(s.line);
                                                ui.close_menu();
                                            }
                                        }
                                    },
                                );
                            }
                            if let Some(ref stmt) = active_quick_fix {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(10.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!("Fix: {stmt}"))
                                                    .size(10.8)
                                                    .color(theme::ACCENT_YELLOW),
                                            )
                                            .fill(theme::BG_HOVER)
                                            .rounding(Rounding::same(3.0)),
                                        )
                                        .on_hover_text("Insert missing import at top of file")
                                        .clicked()
                                    {
                                        apply_quick_fix = Some(stmt.clone());
                                    }
                                });
                            }
                        });
                    });
                }
                if btn_changed {
                    self.settings.show_btn_split = show_split;
                    self.settings.show_btn_md_edit = show_md_edit;
                    self.settings.show_btn_md_split = show_md_split;
                    self.settings.show_btn_md_preview = show_md_prev;
                    self.settings.show_btn_run = show_run;
                    self.settings.show_btn_debug = show_debug;
                    self.settings.save();
                }
                if let Some(m) = next_md_mode {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.md_mode = m;
                    }
                }
                if let Some(ln) = jump_sym_line {
                    self.pending_jump_line = Some(ln);
                }
                if toggle_split {
                    if self.split_tab_idx.is_some() {
                        self.split_tab_idx = None;
                    } else if let Some(a) = self.active_tab_idx {
                        self.split_tab_idx = Some(if self.open_tabs.len() > 1 {
                            (a + 1) % self.open_tabs.len()
                        } else {
                            a
                        });
                    }
                }
                if toggle_web_preview {
                    self.web_preview_open = !self.web_preview_open;
                    self.split_tab_idx = None;
                }
                if unfold_all {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.folded_lines.clear();
                    }
                }
                if let Some(stmt) = apply_quick_fix {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.content = syntax::insert_python_import(&tab.content, &stmt);
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                        tab.dirty = true;
                        tab.last_edit = Some(Instant::now());
                        tab.diag_pending = true;
                        tab.recompute_git_diffs();
                        let instant = crate::app::editor::diagnostics::fast_static_check(&tab.path, &tab.content);
                        self.diagnostics.items.retain(|d| d.path != tab.path);
                        self.diagnostics.items.extend(instant);
                        self.show_toast(format!("Added `{stmt}`"));
                    }
                }
                if self.open_tabs[active_idx].disk_conflict {
                    let mut do_reload = false;
                    let mut do_keep = false;
                    Frame::none()
                        .fill(if theme::palette().is_light {
                            Color32::from_rgb(254, 243, 199)
                        } else {
                            Color32::from_rgb(66, 54, 26)
                        })
                        .inner_margin(Margin::symmetric(12.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("This file was modified on disk while you have unsaved edits.")
                                        .size(11.5)
                                        .color(theme::ACCENT_YELLOW),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button(RichText::new("Keep Mine").size(11.0)).clicked() {
                                        do_keep = true;
                                    }
                                    if ui.button(RichText::new("Reload from Disk").size(11.0)).clicked() {
                                        do_reload = true;
                                    }
                                });
                            });
                        });
                    if do_reload {
                        if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                            if let Ok(txt) = fs::read_to_string(&tab.path) {
                                tab.content = txt.replace("\r\n", "\n");
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                                tab.dirty = false;
                                tab.last_edit = None;
                                tab.diag_pending = true;
                                tab.recompute_git_diffs();
                            }
                            tab.disk_mtime = fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                            tab.disk_conflict = false;
                        }
                    } else if do_keep {
                        if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                            tab.disk_mtime = fs::metadata(&tab.path).and_then(|m| m.modified()).ok();
                            tab.disk_conflict = false;
                        }
                    }
                }
                if format_clicked {
                    if let Some(aidx) = self.active_tab_idx {
                        let (path_c, orig_lines, formatted_opt) = {
                            let t = &self.open_tabs[aidx];
                            let ol = t.cached_line_count;
                            let res = if t.media.is_none() && t.large.is_none() {
                                crate::app::editor::formatter::beautify_file(&t.path, &t.content)
                            } else {
                                None
                            };
                            (t.path.clone(), ol, res)
                        };
                        if let Some(new_txt) = formatted_opt {
                            let t = &mut self.open_tabs[aidx];
                            t.content = new_txt;
                            t.dirty = true;
                            t.last_edit = Some(Instant::now());
                            t.diag_pending = true;
                            t.cached_galley = None;
                            t.cached_mm_galley = None;
                            t.ensure_line_index();
                            t.recompute_git_diffs();
                            let new_lines = t.cached_line_count;
                            self.show_toast(format!("Formatted ({orig_lines} -> {new_lines} lines)"));
                        } else if path_c.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("py")) {
                            self.format_active_tab();
                        } else {
                            self.show_toast("Already formatted");
                        }
                    }
                }
                if run_clicked {
                    self.run_active_python_file(ctx);
                } else if ctx
                    .data(|d| d.get_temp::<bool>(Id::new("trigger_run_bat")).unwrap_or(false))
                {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_run_bat")));
                    self.run_active_bat_file(ctx);
                } else if ctx
                    .data(|d| d.get_temp::<bool>(Id::new("trigger_build_run")).unwrap_or(false))
                {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_build_run")));
                    self.run_active_compiled_file(ctx);
                } else if ctx.data(|d| d.get_temp::<bool>(Id::new("trigger_debug_py")).unwrap_or(false)) {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_debug_py")));
                    self.terminal_width = self.terminal_width.max(420.0);
                    self.save_active_tab();
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                        let path = tab.path.clone();
                        let bps: Vec<usize> = self
                            .breakpoints
                            .get(&path)
                            .map(|s| s.iter().copied().collect())
                            .unwrap_or_default();
                        let py_exe = self
                            .terminal
                            .activated_env
                            .as_ref()
                            .map(|e| e.join("Scripts").join("python.exe"))
                            .filter(|p| p.is_file())
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| "python".to_string());
                        if self.settings.term_clear_on_run {
                            self.terminal.output.clear();
                        }
                        self.terminal.debug_python_file(ctx, &py_exe, &path, &bps);
                    }
                } else if ctx.data(|d| d.get_temp::<bool>(Id::new("trigger_run_cell")).unwrap_or(false)) {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_run_cell")));
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                        let lines: Vec<&str> = tab.content.split('\n').collect();
                        let cur = tab.cursor_line.saturating_sub(1).min(lines.len().saturating_sub(1));
                        let mut start = 0usize;
                        for i in (0..=cur).rev() {
                            if lines[i].trim_start().starts_with("# %%") {
                                start = i + 1;
                                break;
                            }
                        }
                        let mut end = lines.len();
                        for i in (cur + 1)..lines.len() {
                            if lines[i].trim_start().starts_with("# %%") {
                                end = i;
                                break;
                            }
                        }
                        let cell_code = lines[start..end].join("\n");
                        let tmp_cell = std::env::temp_dir().join("editor_cell_run.py");
                        if fs::write(&tmp_cell, cell_code).is_ok() {
                            let py_exe = self
                                .terminal
                                .activated_env
                                .as_ref()
                                .map(|e| e.join("Scripts").join("python.exe"))
                                .filter(|p| p.is_file())
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_else(|| "python".to_string());
                            if self.settings.term_clear_on_run {
                                self.terminal.output.clear();
                            }
                            self.terminal.run_python_file(ctx, &py_exe, &tmp_cell);
                        }
                    }
                } else if ctx.data(|d| d.get_temp::<bool>(Id::new("trigger_pytest")).unwrap_or(false)) {
                    ctx.data_mut(|d| d.remove::<bool>(Id::new("trigger_pytest")));
                    self.save_active_tab();
                    if let Some(tab) = self.active_tab_idx.and_then(|i| self.open_tabs.get(i)) {
                        let path = tab.path.clone();
                        let py_exe = self.resolve_python_exe(Some(&path));
                        self.terminal.open = true;
                        self.terminal.show_problems = false;
                        let cmd = if self.settings.term_shell.eq_ignore_ascii_case("cmd") {
                            format!("\"{py_exe}\" -m pytest \"{}\" -v", path.display())
                        } else {
                            let py_q = py_exe.replace('\'', "''");
                            let path_q = path.display().to_string().replace('\'', "''");
                            format!("& '{py_q}' -m pytest '{path_q}' -v")
                        };
                        self.terminal.run_raw(ctx, cmd);
                    }
                }

                // 3. Code Editor Surface (Indent guides + Matching brackets + Line numbers + Find bar)
                let font_size = self.settings.font_size;
                let line_height = font_size * 1.48;
                let show_ln = self.settings.show_line_numbers;
                let show_guides = self.settings.show_indent_guides;
                let tab_size = self.settings.tab_size;
                let auto_pairs_on = self.settings.auto_pairs;
                let match_brackets_on = self.settings.match_brackets;
                let word_wrap_on = self.settings.word_wrap;
                let diag_enabled = self.settings.diagnostics_enabled;
                let hover_docs_on = self.settings.show_hover_docs;
                let tab = &mut self.open_tabs[active_idx];
                let tab_lang = syntax::detect_language(&tab.path);
                let is_html_active = matches!(tab.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str(), "html" | "htm");
                let tab_sig = tab.ensure_line_index();
                if tab.cached_folds.0 != tab_sig {
                    let folds = if tab.media.is_some() || tab.large.is_some() || tab.content.len() > 1_500_000 {
                        HashMap::new()
                    } else {
                        syntax::fold_ranges(&tab.content, tab_lang).into_iter().collect()
                    };
                    tab.cached_folds = (tab_sig, folds);
                }
                let gutter_w = if show_ln {
                    (tab.cached_line_count.to_string().len().max(2) as f32 * 8.5 + 36.0).max(58.0)
                } else {
                    28.0
                };

                // Intercept Tab / Up / Down before TextEdit eats them when autocomplete is likely active
                let popup_id = Id::new("py_ac_active");
                let ac_was_open = ctx.data(|d| d.get_temp::<bool>(popup_id).unwrap_or(false));
                let mut ac_tab_pressed = false;
                let mut ac_esc_pressed = false;
                if ac_was_open {
                    ctx.input_mut(|i| {
                        if i.consume_key(egui::Modifiers::NONE, Key::Tab) {
                            ac_tab_pressed = true;
                        }
                        if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                            ac_esc_pressed = true;
                        }
                        if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                            self.ac_index = self.ac_index.saturating_add(1);
                        }
                        if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                            self.ac_index = self.ac_index.saturating_sub(1);
                        }
                    });
                }

                let mut ac_now_open = false;
                let mut goto_def_target: Option<(PathBuf, usize)> = None;
                let mut mm_scroll_target: Option<f32> = None;
                let mut gutter_quick_fix: Option<String> = None;
                let full_body_rect = Rect::from_min_max(
                    ui.cursor().left_top(),
                    Pos2::new(inner_rect.right(), (inner_rect.bottom() - 6.0).max(ui.cursor().top() + 40.0)),
                );
                let is_md_active = tab_lang == syntax::Language::Markdown;
                let md_mode_active = tab.md_mode;
                if tab.large.is_some() {
                    let show_mm = self.settings.show_minimap;
                    let tab = &mut self.open_tabs[active_idx];
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full_body_rect), |ui| {
                        ui.set_clip_rect(full_body_rect);
                        if let Some(lf) = tab.large.as_mut() {
                            lf.draw(ctx, ui, font_size, show_mm);
                        }
                    });
                    return;
                }
                if tab.media.is_some() {
                    let tab = &mut self.open_tabs[active_idx];
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full_body_rect), |ui| {
                        ui.set_clip_rect(full_body_rect);
                        if let Some(media) = tab.media.as_mut() {
                            media.draw(ctx, ui);
                        }
                    });
                    return;
                }
                if tab.notebook.is_some() {
                    let nb_path = tab.path.clone();
                    let py_exe = self.resolve_python_exe(Some(&nb_path));
                    let nb_cwd = nb_path
                        .parent()
                        .map(Path::to_path_buf)
                        .or_else(|| self.root_folder.clone());
                    let tab = &mut self.open_tabs[active_idx];
                    let mut nb_dirty = false;
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full_body_rect), |ui| {
                        ui.set_clip_rect(full_body_rect);
                        if let Some(nb) = tab.notebook.as_mut() {
                            nb_dirty = crate::app::editor::python::notebook::draw_notebook_view(
                                ui,
                                nb,
                                &py_exe,
                                nb_cwd.as_deref(),
                                font_size,
                            );
                        }
                    });
                    if nb_dirty {
                        if let Some(nb) = tab.notebook.as_ref() {
                            tab.content = nb.to_ipynb_json();
                            tab.dirty = true;
                            tab.last_edit = Some(Instant::now());
                        }
                    }
                    return;
                }
                if is_md_active && md_mode_active == crate::app::preview::markdown::MdViewMode::Preview {
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(full_body_rect), |ui| {
                        ui.set_clip_rect(full_body_rect);
                        crate::app::preview::markdown::draw_markdown_preview(ui, &tab.content, font_size);
                    });
                    return;
                }
                let show_web_preview = self.web_preview_open && is_html_active;
                let md_preview_rect = if (is_md_active && md_mode_active == crate::app::preview::markdown::MdViewMode::Split) || show_web_preview {
                    let ratio = if show_web_preview { self.split_ratio.clamp(0.25, 0.75) } else { 0.5 };
                    let div_x = full_body_rect.left() + full_body_rect.width() * ratio;
                    if show_web_preview {
                        let divider = Rect::from_center_size(Pos2::new(div_x, full_body_rect.center().y), Vec2::new(7.0, full_body_rect.height()));
                        let response = ui.interact(divider, Id::new("web_preview_divider"), Sense::drag());
                        if response.hovered() || response.dragged() { ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
                        if response.dragged() { if let Some(pos) = response.interact_pointer_pos() { self.split_ratio = ((pos.x - full_body_rect.left()) / full_body_rect.width()).clamp(0.25, 0.75); } }
                    }
                    ui.painter().line_segment(
                        [Pos2::new(div_x, full_body_rect.top()), Pos2::new(div_x, full_body_rect.bottom())],
                        Stroke::new(1.0_f32, theme::BORDER),
                    );
                    Some(Rect::from_min_max(
                        Pos2::new(div_x + 1.0, full_body_rect.top()),
                        full_body_rect.right_bottom(),
                    ))
                } else {
                    None
                };
                let split_active = md_preview_rect.is_none() && self.split_tab_idx.is_some();
                let body_rect = if let Some(pr) = md_preview_rect {
                    Rect::from_min_max(full_body_rect.left_top(), Pos2::new(pr.left() - 1.0, full_body_rect.bottom()))
                } else if split_active {
                    let div_x = full_body_rect.left()
                        + (full_body_rect.width() * self.split_ratio.clamp(0.25, 0.75));
                    Rect::from_min_max(full_body_rect.left_top(), Pos2::new(div_x - 2.0, full_body_rect.bottom()))
                } else {
                    full_body_rect
                };
                let right_split_rect = if split_active {
                    let div_x = body_rect.right();
                    let div_rect = Rect::from_min_max(
                        Pos2::new(div_x, full_body_rect.top()),
                        Pos2::new(div_x + 4.0, full_body_rect.bottom()),
                    );
                    let div_resp = ui.interact(div_rect, Id::new("split_editor_divider"), Sense::drag());
                    if div_resp.hovered() || div_resp.dragged() {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                    if div_resp.dragged() && full_body_rect.width() > 100.0 {
                        self.split_ratio = (self.split_ratio
                            + div_resp.drag_delta().x / full_body_rect.width())
                        .clamp(0.25, 0.75);
                    }
                    ui.painter().line_segment(
                        [Pos2::new(div_x + 2.0, full_body_rect.top()), Pos2::new(div_x + 2.0, full_body_rect.bottom())],
                        Stroke::new(1.0_f32, theme::BORDER),
                    );
                    Some(Rect::from_min_max(
                        Pos2::new(div_x + 4.0, full_body_rect.top()),
                        full_body_rect.right_bottom(),
                    ))
                } else {
                    None
                };
                let show_mm = self.settings.show_minimap && body_rect.width() > 340.0;
                let mm_col_w = if show_mm { 70.0_f32 } else { 0.0_f32 };
                let sb_col_w = 10.0_f32;
                let right_cols_w = mm_col_w + sb_col_w;
                let code_area_rect = Rect::from_min_max(
                    body_rect.left_top(),
                    Pos2::new((body_rect.right() - right_cols_w).max(body_rect.left() + 180.0), body_rect.bottom()),
                );
                let mm_rect = Rect::from_min_max(
                    Pos2::new(code_area_rect.right(), body_rect.top()),
                    Pos2::new((code_area_rect.right() + mm_col_w).min(body_rect.right()), body_rect.bottom()),
                );
                let sb_rect = Rect::from_min_max(
                    Pos2::new(mm_rect.right(), body_rect.top()),
                    body_rect.right_bottom(),
                );
                // Ctrl+MouseWheel zoom inside the code editor area
                if ui.rect_contains_pointer(code_area_rect) {
                    let (ctrl, scroll_y) = ctx.input(|i| {
                        (i.modifiers.ctrl || i.modifiers.command, i.raw_scroll_delta.y)
                    });
                    if ctrl && scroll_y.abs() > 0.5 {
                        let step = if scroll_y > 0.0 { 1.0 } else { -1.0 };
                        self.settings.font_size = (self.settings.font_size + step).clamp(10.0, 24.0);
                        self.font_size = self.settings.font_size;
                        ctx.data_mut(|d| d.insert_temp(Id::new("wheel_zoom_consumed"), true));
                    }
                }

                let mut review_ui_actions = Vec::new();
                let cur_review_path = tab.path.clone();
                let scroll_metrics = if let Some(mut rev_clone) = self
                    .review_mgr
                    .reviews
                    .iter()
                    .find(|r| r.path == cur_review_path && r.phase != crate::app::editor::review::ReviewPhase::Resolved)
                    .cloned()
                {
                    let acts = ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(code_area_rect),
                        |ui| {
                            ui.set_clip_rect(code_area_rect);
                            let a = crate::app::editor::review::ui::draw_editor_review(
                                ui,
                                &mut rev_clone,
                                &self.review_mgr,
                                code_area_rect,
                                gutter_w,
                                line_height,
                                font_size,
                                show_ln,
                                self.settings.diff_highlight_intensity,
                                self.settings.accent_color(),
                            );
                            a
                        },
                    ).inner;
                    if let Some(target) = self.review_mgr.reviews.iter_mut().find(|r| r.path == cur_review_path && r.phase != crate::app::editor::review::ReviewPhase::Resolved) {
                        target.anim_user_scrolled = rev_clone.anim_user_scrolled;
                        target.anim_scroll_target_line = rev_clone.anim_scroll_target_line;
                        target.active_chunk_idx = rev_clone.active_chunk_idx;
                    }
                    review_ui_actions = acts;
                    (0.0_f32, code_area_rect.height(), code_area_rect.height(), false, false, false)
                } else {
                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(code_area_rect),
                    |ui| {
                        ui.set_clip_rect(code_area_rect);
                        let mut scroll = egui::ScrollArea::both()
                            .id_salt("code_scroll")
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .auto_shrink([false, false]);
                        if let Some(sy) = self.pending_scroll_y.take() {
                            scroll = scroll.vertical_scroll_offset(sy);
                        }
                        let mut ai_accept_inline = false;
                        let mut ai_close_inline = false;
                        let mut ai_submit_inline = false;
                        // When Inline AI is open, spread the space right between two lines and dock
                        // the chat/diff panel strictly inside the code column (never over breadcrumb,
                        // line numbers, minimap, or code lines).
                        let scroll_out = if self.ai_inline_open {
                            let model_name = self
                                .settings
                                .ai_config
                                .active_model()
                                .map(|m| m.model.clone())
                                .unwrap_or_else(|| "No AI model".to_string());
                            let base_src = if self.ai_inline_review {
                                self.ai_inline_orig_content.as_str()
                            } else {
                                tab.content.as_str()
                            };
                            let anchor_line = self
                                .ai_inline_range
                                .map(|(lo, _)| {
                                    base_src.chars().take(lo).filter(|&c| c == '\n').count() + 1
                                })
                                .unwrap_or(tab.cursor_line)
                                .max(1);
                            let lines: Vec<&str> = base_src.split('\n').collect();
                            let split_idx = anchor_line.min(lines.len());
                            let pal = theme::palette();
                            let panel_bg = if pal.is_light {
                                Color32::from_rgb(241, 245, 249)
                            } else {
                                Color32::from_rgb(38, 38, 34)
                            };
                            let diff_bg = if pal.is_light {
                                Color32::from_rgb(248, 250, 252)
                            } else {
                                Color32::from_rgb(28, 28, 24)
                            };
                            let panel_w = (code_area_rect.width() - gutter_w - 22.0).max(200.0);

                            scroll.show(ui, |ui| {
                                let render_code_line =
                                    |ui: &mut egui::Ui, idx: usize, text: &str| {
                                        let ln = idx + 1;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                                            let (gr, _) = ui.allocate_exact_size(
                                                Vec2::new(gutter_w, line_height),
                                                Sense::hover(),
                                            );
                                            if show_ln {
                                                ui.painter().text(
                                                    Pos2::new(gr.right() - 22.0, gr.center().y),
                                                    Align2::RIGHT_CENTER,
                                                    ln.to_string(),
                                                    FontId::monospace(font_size - 0.8),
                                                    theme::TEXT_DIM,
                                                );
                                            }
                                            if let Some((_, kind)) =
                                                tab.git_line_diffs.iter().find(|(l, _)| *l == ln)
                                            {
                                                let gc = match kind {
                                                    LineDiffKind::Added => theme::ACCENT_GREEN,
                                                    LineDiffKind::Modified => theme::ACCENT_BLUE,
                                                    LineDiffKind::Deleted => theme::ACCENT_RED,
                                                };
                                                ui.painter().rect_filled(
                                                    Rect::from_min_size(
                                                        Pos2::new(gr.right() - 4.0, gr.top()),
                                                        Vec2::new(2.5, line_height),
                                                    ),
                                                    Rounding::same(1.0),
                                                    gc,
                                                );
                                            }
                                            ui.add_space(6.0);
                                            let job = syntax::highlight_code_for(
                                                &tab.path,
                                                text,
                                                font_size,
                                                f32::INFINITY,
                                            );
                                            ui.label(job);
                                        });
                                    };

                                // 1. Lines above the spread gap
                                for (idx, line) in lines[..split_idx].iter().enumerate() {
                                    render_code_line(ui, idx, line);
                                }

                                // 2. Embedded Inline AI panel inside the spread gap
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    ui.allocate_exact_size(
                                        Vec2::new(gutter_w + 6.0, 1.0),
                                        Sense::hover(),
                                    );
                                    let frame_resp = Frame::none()
                                        .fill(panel_bg)
                                        .stroke(Stroke::new(1.0_f32, theme::ACCENT_BLUE))
                                        .rounding(Rounding::same(6.0))
                                        .inner_margin(Margin::symmetric(12.0, 8.0))
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                            ui.set_width((panel_w - 24.0).max(160.0));
                                            if !self.ai_inline_review {
                                                ui.horizontal(|ui| {
                                                    let hint = if self
                                                        .ai_inline_selected
                                                        .trim()
                                                        .is_empty()
                                                    {
                                                        "Generate code..."
                                                    } else {
                                                        "Modify selected code..."
                                                    };
                                                    let input_w = (panel_w - 92.0).max(100.0);
                                                    let resp = ui.add_sized(
                                                        [input_w, 22.0],
                                                        egui::TextEdit::singleline(
                                                            &mut self.ai_inline_prompt,
                                                        )
                                                        .id(Id::new("inline_ai_docked_input"))
                                                        .hint_text(hint)
                                                        .frame(false),
                                                    );
                                                    if !self.ai_inline_loading
                                                        && !resp.has_focus()
                                                        && !ui.ctx().input(|i| i.pointer.any_down())
                                                    {
                                                        resp.request_focus();
                                                    }
                                                    if resp.lost_focus()
                                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                                    {
                                                        ai_submit_inline = true;
                                                    }
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing =
                                                                Vec2::new(6.0, 0.0);
                                                            if Self::toolbar_icon_btn(
                                                                ui,
                                                                "Close (Esc)",
                                                                false,
                                                                |u, c, col| {
                                                                    icons::draw_close_x(
                                                                        u, c, 3.8, col,
                                                                    );
                                                                },
                                                            )
                                                            .clicked()
                                                            {
                                                                ai_close_inline = true;
                                                            }
                                                            if self.ai_inline_loading {
                                                                let (sr, _) = ui
                                                                    .allocate_exact_size(
                                                                        Vec2::splat(22.0),
                                                                        Sense::hover(),
                                                                    );
                                                                ui.allocate_new_ui(
                                                                    egui::UiBuilder::new()
                                                                        .max_rect(sr),
                                                                    |ui| {
                                                                        ui.centered_and_justified(
                                                                            |ui| {
                                                                                ui.add(
                                                                                    egui::Spinner::new()
                                                                                        .size(13.0)
                                                                                        .color(theme::ACCENT_BLUE),
                                                                                );
                                                                            },
                                                                        );
                                                                    },
                                                                );
                                                            } else if Self::toolbar_icon_btn(
                                                                ui,
                                                                "Submit (Enter)",
                                                                false,
                                                                |u, c, col| {
                                                                    let p = u.painter();
                                                                    let st =
                                                                        Stroke::new(1.4_f32, col);
                                                                    p.line_segment(
                                                                        [
                                                                            c + Vec2::new(0.0, 4.5),
                                                                            c + Vec2::new(0.0, -4.5),
                                                                        ],
                                                                        st,
                                                                    );
                                                                    p.line_segment(
                                                                        [
                                                                            c + Vec2::new(-3.6, -1.0),
                                                                            c + Vec2::new(0.0, -4.5),
                                                                        ],
                                                                        st,
                                                                    );
                                                                    p.line_segment(
                                                                        [
                                                                            c + Vec2::new(3.6, -1.0),
                                                                            c + Vec2::new(0.0, -4.5),
                                                                        ],
                                                                        st,
                                                                    );
                                                                },
                                                            )
                                                            .clicked()
                                                            {
                                                                ai_submit_inline = true;
                                                            }
                                                        },
                                                    );
                                                });
                                            } else {
                                                let new_sel = self
                                                    .ai_inline_pending_text
                                                    .as_deref()
                                                    .unwrap_or("");
                                                let total_chars = new_sel.chars().count();
                                                let typing =
                                                    self.ai_inline_shown_chars < total_chars;
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(if typing {
                                                            "Applying AI changes..."
                                                        } else {
                                                            "Keep AI changes?"
                                                        })
                                                        .size(11.8)
                                                        .color(theme::TEXT_BRIGHT),
                                                    );
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing =
                                                                Vec2::new(6.0, 0.0);
                                                            // Undo icon button (vector curved arrow)
                                                            let (ur, uresp) = ui.allocate_exact_size(
                                                                Vec2::splat(22.0),
                                                                Sense::click(),
                                                            );
                                                            ui.painter().rect_filled(
                                                                ur,
                                                                Rounding::same(4.0),
                                                                blend_srgb(
                                                                    panel_bg,
                                                                    theme::ACCENT_RED,
                                                                    if uresp.hovered() { 0.30 } else { 0.16 },
                                                                ),
                                                            );
                                                            icons::draw_undo_icon(
                                                                ui,
                                                                ur.center(),
                                                                theme::ACCENT_RED,
                                                            );
                                                            if uresp.on_hover_text("Undo changes").clicked() {
                                                                ai_close_inline = true;
                                                            }

                                                            // Accept icon button (vector checkmark)
                                                            let (ar, aresp) = ui.allocate_exact_size(
                                                                Vec2::splat(22.0),
                                                                Sense::click(),
                                                            );
                                                            ui.painter().rect_filled(
                                                                ar,
                                                                Rounding::same(4.0),
                                                                blend_srgb(
                                                                    panel_bg,
                                                                    theme::ACCENT_GREEN,
                                                                    if aresp.hovered() { 0.30 } else { 0.16 },
                                                                ),
                                                            );
                                                            let ac = ar.center();
                                                            let cst = Stroke::new(1.6_f32, theme::ACCENT_GREEN);
                                                            ui.painter().line_segment(
                                                                [ac + Vec2::new(-4.0, 0.2), ac + Vec2::new(-1.0, 3.4)],
                                                                cst,
                                                            );
                                                            ui.painter().line_segment(
                                                                [ac + Vec2::new(-1.0, 3.4), ac + Vec2::new(4.4, -3.2)],
                                                                cst,
                                                            );
                                                            if aresp.on_hover_text("Accept changes").clicked() {
                                                                ai_accept_inline = true;
                                                            }
                                                        },
                                                    );
                                                });
                                            }
                                            ui.add_space(4.0);
                                            ui.horizontal(|ui| {
                                                if self.ai_inline_loading {
                                                    ui.label(
                                                        RichText::new("Generating...")
                                                            .size(10.8)
                                                            .color(theme::ACCENT_BLUE),
                                                    );
                                                } else {
                                                    ui.label(
                                                        RichText::new("Inline AI")
                                                            .size(10.5)
                                                            .color(theme::TEXT_DIM),
                                                    );
                                                }
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(model_name)
                                                                .size(10.5)
                                                                .color(theme::TEXT_MUTED),
                                                        );
                                                    },
                                                );
                                            });
                                            });
                                        });
                                    let _ = frame_resp;
                                });
                                ui.add_space(6.0);

                                // 3. When reviewing, write the diff/typewriter code directly in the editor area (not inside the chat box).
                                let after_idx = if self.ai_inline_review {
                                    let orig_sel = &self.ai_inline_selected;
                                    let new_sel = self
                                        .ai_inline_pending_text
                                        .as_deref()
                                        .unwrap_or("");
                                    let sel_line_count = if orig_sel.is_empty() {
                                        0usize
                                    } else {
                                        orig_sel.split('\n').count()
                                    };
                                    let edit_w_bg = (code_area_rect.width() - gutter_w - 16.0).max(160.0);
                                    if !orig_sel.is_empty() {
                                        for (off, line) in orig_sel.split('\n').enumerate() {
                                            let ln = split_idx + off + 1;
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                                let (gr, _) = ui.allocate_exact_size(
                                                    Vec2::new(gutter_w, line_height),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    Rect::from_min_size(Pos2::new(gr.right() + 6.0, gr.top()), Vec2::new(edit_w_bg, line_height)),
                                                    Rounding::ZERO,
                                                    blend_srgb(pal.bg_editor, theme::ACCENT_RED, 0.16),
                                                );
                                                if show_ln {
                                                    ui.painter().text(
                                                        Pos2::new(gr.right() - 22.0, gr.center().y),
                                                        Align2::RIGHT_CENTER,
                                                        ln.to_string(),
                                                        FontId::monospace(font_size - 0.8),
                                                        theme::ACCENT_RED,
                                                    );
                                                }
                                                ui.painter().rect_filled(
                                                    Rect::from_min_size(Pos2::new(gr.right() - 4.0, gr.top()), Vec2::new(2.5, line_height)),
                                                    Rounding::same(1.0),
                                                    theme::ACCENT_RED,
                                                );
                                                ui.add_space(6.0);
                                                ui.label(
                                                    RichText::new(line)
                                                        .font(FontId::monospace(font_size))
                                                        .color(theme::ACCENT_RED),
                                                );
                                            });
                                        }
                                    }
                                    let partial: String = new_sel
                                        .chars()
                                        .take(self.ai_inline_shown_chars)
                                        .collect();
                                    for line in partial.split('\n') {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                                            let (gr, _) = ui.allocate_exact_size(
                                                Vec2::new(gutter_w, line_height),
                                                Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(Pos2::new(gr.right() + 6.0, gr.top()), Vec2::new(edit_w_bg, line_height)),
                                                Rounding::ZERO,
                                                blend_srgb(pal.bg_editor, theme::ACCENT_GREEN, 0.16),
                                            );
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(Pos2::new(gr.right() - 4.0, gr.top()), Vec2::new(2.5, line_height)),
                                                Rounding::same(1.0),
                                                theme::ACCENT_GREEN,
                                            );
                                            ui.add_space(6.0);
                                            let job = syntax::highlight_code_for(&tab.path, line, font_size, f32::INFINITY);
                                            ui.label(job);
                                        });
                                    }
                                    let _ = diff_bg;
                                    (split_idx + sel_line_count).min(lines.len())
                                } else {
                                    split_idx
                                };

                                // 4. Remaining lines below (pushed down cleanly, never covered)
                                for (off, line) in lines[after_idx..].iter().enumerate() {
                                    render_code_line(ui, after_idx + off, line);
                                }
                                ui.add_space(120.0);
                            })
                        } else if !tab.folded_lines.is_empty() {
                            scroll.show(ui, |ui| {
                                let lines: Vec<&str> = tab.content.split('\n').collect();
                                let mut i = 0usize;
                                let mut unfold_pick: Option<usize> = None;
                                while i < lines.len() {
                                    let ln = i + 1;
                                    let folded_end = if tab.folded_lines.contains(&ln) {
                                        tab.cached_folds.1.get(&ln).copied()
                                    } else {
                                        None
                                    };
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                                        let (gr, gresp) = ui.allocate_exact_size(
                                            Vec2::new(gutter_w, line_height),
                                            Sense::click(),
                                        );
                                        if show_ln {
                                            ui.painter().text(
                                                Pos2::new(gr.right() - 22.0, gr.center().y),
                                                Align2::RIGHT_CENTER,
                                                ln.to_string(),
                                                FontId::monospace(font_size - 0.8),
                                                theme::TEXT_DIM,
                                            );
                                        }
                                        if tab.cached_folds.1.contains_key(&ln) {
                                            let chevron_x = gr.right() - 12.0;
                                            let is_f = folded_end.is_some();
                                            icons::draw_chevron(
                                                ui,
                                                Pos2::new(chevron_x, gr.center().y),
                                                !is_f,
                                                if is_f { theme::ACCENT_BLUE } else { theme::TEXT_DIM },
                                            );
                                            if gresp.clicked() {
                                                if !tab.folded_lines.remove(&ln) {
                                                    tab.folded_lines.insert(ln);
                                                }
                                            }
                                        }
                                        if let Some((_, kind)) = tab.git_line_diffs.iter().find(|(l, _)| *l == ln) {
                                            let gc = match kind {
                                                LineDiffKind::Added => theme::ACCENT_GREEN,
                                                LineDiffKind::Modified => theme::ACCENT_BLUE,
                                                LineDiffKind::Deleted => theme::ACCENT_RED,
                                            };
                                            ui.painter().rect_filled(
                                                Rect::from_min_size(Pos2::new(gr.right() - 4.0, gr.top()), Vec2::new(2.5, line_height)),
                                                Rounding::same(1.0),
                                                gc,
                                            );
                                        }
                                        ui.add_space(6.0);
                                        let job = syntax::highlight_code_for(&tab.path, lines[i], font_size, f32::INFINITY);
                                        let lr = ui.label(job);
                                        if lr.double_clicked() {
                                            tab.folded_lines.clear();
                                        }
                                        if let Some(end_ln) = folded_end {
                                            let hidden = end_ln.saturating_sub(ln);
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!("⋯ {hidden} lines"))
                                                            .size(10.5)
                                                            .color(theme::TEXT_MUTED),
                                                    )
                                                    .fill(theme::BG_HOVER)
                                                    .rounding(Rounding::same(3.0)),
                                                )
                                                .on_hover_text("Click to unfold block")
                                                .clicked()
                                            {
                                                unfold_pick = Some(ln);
                                            }
                                        }
                                    });
                                    if let Some(end_ln) = folded_end {
                                        i = end_ln;
                                    } else {
                                        i += 1;
                                    }
                                }
                                if let Some(ln) = unfold_pick {
                                    tab.folded_lines.remove(&ln);
                                }
                                ui.add_space(120.0);
                            })
                        } else {
                        let scroll_out = scroll.show(ui, |ui| {
                        let start_pos = ui.cursor().left_top();
                        let total_w = ui.available_width();
                        let edit_w = (total_w - gutter_w - 12.0).max(200.0);

                        // Reserve gutter space on the left
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            let total_h =
                                (tab.cached_line_count as f32 * line_height + 240.0).max(400.0);
                            let (gutter_rect, gutter_resp) =
                                ui.allocate_exact_size(Vec2::new(gutter_w, total_h), Sense::click());
                            if gutter_resp.clicked() {
                                if let Some(pos) = gutter_resp.interact_pointer_pos() {
                                    let clicked_ln = (((pos.y - start_pos.y) / line_height).floor() as usize) + 1;
                                    if clicked_ln >= 1 && clicked_ln <= tab.cached_line_count {
                                        // Clicking near the fold chevron toggles fold; otherwise toggles breakpoint
                                        if pos.x >= gutter_rect.right() - 20.0 && tab.cached_folds.1.contains_key(&clicked_ln) {
                                            if !tab.folded_lines.remove(&clicked_ln) {
                                                tab.folded_lines.insert(clicked_ln);
                                            }
                                        } else {
                                            let set = self.breakpoints.entry(tab.path.clone()).or_default();
                                            if !set.remove(&clicked_ln) {
                                                set.insert(clicked_ln);
                                            }
                                        }
                                    }
                                }
                            }

                            // Reserve paint slots BEHIND TextEdit for active line highlight & find match highlights.
                            let edit_id = ui.make_persistent_id(("code_editor", &tab.path));
                            let editor_has_focus = ui.memory(|m| m.has_focus(edit_id));
                            let hl_code_x = gutter_rect.right() + 6.0;
                            let hl_right = (code_area_rect.right() - 8.0).max(hl_code_x + 40.0);
                            let hl_slot = ui.painter().add(egui::Shape::Noop);
                            let indent_guide_slot = ui.painter().add(egui::Shape::Noop);
                            let find_hl_slot = ui.painter().add(egui::Shape::Noop);
                            let galley_dy_id = edit_id.with("galley_dy");
                            let galley_dy = ctx
                                .data(|d| d.get_temp::<f32>(galley_dy_id))
                                .unwrap_or(0.0);
                            let glyph_h =
                                ui.fonts(|f| f.row_height(&FontId::monospace(font_size)));

                            // Paint ONLY visible line numbers, git diff bars, fold chevrons & diagnostic dots
                            let active_diags: Vec<(usize, usize, Severity, String, Option<String>)> = self
                                .diagnostics
                                .items_for(&tab.path)
                                .map(|d| (d.line, d.col, d.severity, d.message.clone(), d.quick_fix_import.clone()))
                                .collect();
                            let clip = ui.clip_rect();
                            let first_vis =
                                (((clip.top() - start_pos.y) / line_height).floor() as i64).max(0)
                                    as usize;
                            let last_vis = (((clip.bottom() - start_pos.y) / line_height).ceil()
                                as usize)
                                .min(tab.cached_line_count);
                            for ln in first_vis..last_vis {
                                let line_no = ln + 1;
                                // Cline-style activeLine & fadedOverlay sweep decorations
                                if let Some(anim) = &self.edit_anim {
                                    if anim.tab_path == tab.path {
                                        let line_top = start_pos.y + galley_dy + ln as f32 * line_height;
                                        let line_rect = Rect::from_min_size(
                                            Pos2::new(gutter_rect.right(), line_top),
                                            Vec2::new((code_area_rect.right() - gutter_rect.right()).max(100.0), line_height),
                                        );
                                        if ln == anim.active_line {
                                            ui.painter().rect(
                                                line_rect,
                                                Rounding::ZERO,
                                                Color32::from_rgba_unmultiplied(255, 255, 0, 48),
                                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 0, 128)),
                                            );
                                        } else if ln > anim.active_line {
                                            ui.painter().rect_filled(
                                                line_rect,
                                                Rounding::ZERO,
                                                Color32::from_rgba_unmultiplied(255, 255, 0, 18),
                                            );
                                        }
                                    }
                                }
                                // Center line numbers, breakpoint dots, and diagnostic dots on the actual glyph band.
                                let y = start_pos.y
                                    + galley_dy
                                    + ln as f32 * line_height
                                    + glyph_h * 0.5;
                                // Git diff gutter indicator bar (green = added, blue = modified, red = deleted)
                                if let Some((_, kind)) = tab.git_line_diffs.iter().find(|(l, _)| *l == line_no) {
                                    let gc = match kind {
                                        LineDiffKind::Added => theme::ACCENT_GREEN,
                                        LineDiffKind::Modified => theme::ACCENT_BLUE,
                                        LineDiffKind::Deleted => theme::ACCENT_RED,
                                    };
                                    let bar_h = if *kind == LineDiffKind::Deleted { 3.5 } else { line_height };
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(
                                            Pos2::new(gutter_rect.right() - 4.0, y - bar_h * 0.5),
                                            Vec2::new(2.5, bar_h),
                                        ),
                                        Rounding::same(1.0),
                                        gc,
                                    );
                                }
                                if tab.cached_folds.1.contains_key(&line_no) {
                                    icons::draw_chevron(
                                        ui,
                                        Pos2::new(gutter_rect.right() - 12.0, y),
                                        true,
                                        theme::TEXT_DIM,
                                    );
                                }
                                if self
                                    .breakpoints
                                    .get(&tab.path)
                                    .is_some_and(|s| s.contains(&line_no))
                                {
                                    ui.painter().circle_filled(
                                        Pos2::new(gutter_rect.left() + 8.0, y),
                                        4.2,
                                        theme::ACCENT_RED,
                                    );
                                }
                                let line_diag = active_diags.iter().find(|d| d.0 == line_no);
                                if let Some((_, _, sev, msg, qf)) = line_diag {
                                    let dcol = match sev {
                                        Severity::Error => theme::ACCENT_RED,
                                        Severity::Warning => theme::ACCENT_YELLOW,
                                    };
                                    // Inline error/warning underline (squiggle indicator)
                                    let uy = start_pos.y
                                        + galley_dy
                                        + ln as f32 * line_height
                                        + glyph_h;
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(gutter_rect.right() + 6.0, uy),
                                            Pos2::new(gutter_rect.right() + 180.0, uy),
                                        ],
                                        Stroke::new(1.5_f32, dcol),
                                    );
                                    let dot_pos = Pos2::new(gutter_rect.left() + 8.0, y);
                                    ui.painter().circle_filled(dot_pos, 3.2, dcol);
                                    let dot_hit = Rect::from_center_size(
                                        dot_pos,
                                        Vec2::new(14.0, line_height),
                                    );
                                    let dresp = ui.interact(
                                        dot_hit,
                                        Id::new(("diag_dot", line_no)),
                                        if qf.is_some() { Sense::click() } else { Sense::hover() },
                                    );
                                    if let Some(stmt) = qf {
                                        if dresp
                                            .on_hover_text(format!("{msg}\n(Click dot to apply `{stmt}`)"))
                                            .clicked()
                                        {
                                            gutter_quick_fix = Some(stmt.clone());
                                        }
                                    } else {
                                        dresp.on_hover_text(msg);
                                    }
                                }
                                let col = if line_diag.map(|d| d.2) == Some(Severity::Error) {
                                    theme::ACCENT_RED
                                } else if line_no == tab.cursor_line {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_DIM
                                };
                                if show_ln {
                                    ui.painter().text(
                                        Pos2::new(gutter_rect.right() - 22.0, y),
                                        Align2::RIGHT_CENTER,
                                        line_no.to_string(),
                                        FontId::monospace(font_size - 0.8),
                                        col,
                                    );
                                }
                            }

                            ui.add_space(6.0);

                            let wrap_w = if word_wrap_on {
                                (clip.width() - gutter_w - 18.0).max(160.0)
                            } else {
                                f32::INFINITY
                            };
                            let glyph_w = ui
                                .fonts(|f| f.glyph_width(&FontId::monospace(font_size), 'M'))
                                .max(font_size * 0.55);

                            let prev_range = egui::TextEdit::load_state(ctx, edit_id)
                                .and_then(|s| s.cursor.char_range());
                            let (typed_text, pressed_bs, pressed_enter, pressed_tab, shift_tab) =
                                ctx.input(|i| {
                                    let mut txt = None;
                                    for ev in &i.events {
                                        if let egui::Event::Text(s) = ev {
                                            if s != "\n" && s != "\r" && s != "\r\n" {
                                                txt = Some(s.clone());
                                            }
                                        }
                                    }
                                    (
                                        txt,
                                        i.key_pressed(Key::Backspace),
                                        i.key_pressed(Key::Enter),
                                        i.key_pressed(Key::Tab) && !i.modifiers.shift,
                                        i.key_pressed(Key::Tab) && i.modifiers.shift,
                                    )
                                });
                            // Zero-allocation fast path: ONLY clone prev_content when actually typing/backspacing
                            // on a normal-sized file (< 2 MB). Idle/scroll frames allocate 0 bytes!
                            let prev_content = if auto_pairs_on
                                && (typed_text.is_some() || pressed_bs)
                                && tab.content.len() <= 2_000_000
                            {
                                tab.content.clone()
                            } else {
                                String::new()
                            };

                            // Cached Galley layouter: O(1) Arc clone when content/font/wrap/theme are unchanged!
                            let is_light_now = theme::palette().is_light;
                            let cached_galley_ref = &mut tab.cached_galley;
                            let t_path_for_lay = tab.path.clone();
                            let f_bits = font_size.to_bits();
                            let w_bits = wrap_w.to_bits();
                            let mut layouter = |ui: &egui::Ui, string: &str, _wrap_width: f32| {
                                let sig = content_sig(string);
                                if let Some((cs, cf, cw, cl, ref g)) = *cached_galley_ref {
                                    if cs == sig && cf == f_bits && cw == w_bits && cl == is_light_now {
                                        return std::sync::Arc::clone(g);
                                    }
                                }
                                let job = syntax::highlight_code_for(&t_path_for_lay, string, font_size, wrap_w);
                                let g = ui.fonts(|f| f.layout_job(job));
                                *cached_galley_ref = Some((sig, f_bits, w_bits, is_light_now, std::sync::Arc::clone(&g)));
                                g
                            };

                            // Hide egui's default cursor (which unconditionally expands +1.5px top & bottom
                            // beyond `line_height`, poking outside the active line highlight box) and draw
                            // our own pixel-aligned blinking cursor strictly inside the line highlight.
                            let saved_cursor_stroke = ui.visuals().text_cursor.stroke;
                            ui.visuals_mut().text_cursor.stroke =
                                Stroke::new(saved_cursor_stroke.width, Color32::TRANSPARENT);

                            let mut output = egui::TextEdit::multiline(&mut tab.content)
                                .id(edit_id)
                                .font(FontId::monospace(font_size))
                                .code_editor()
                                .frame(false)
                                .desired_width(edit_w)
                                .desired_rows(28)
                                .layouter(&mut layouter)
                                .show(ui);

                            ui.visuals_mut().text_cursor.stroke = saved_cursor_stroke;
                            // Bottom breathing room so the final line is always cleanly scrollable into view
                            ui.add_space(glyph_h * 2.5);
                            ctx.data_mut(|d| {
                                d.insert_temp(galley_dy_id, output.galley_pos.y - start_pos.y)
                            });
                            // VS Code-style bracket-connecting vertical indent guides (drawn behind text)
                            if show_guides {
                                let ts = tab_size.max(1);
                                let space_w = ui
                                    .fonts(|f| f.glyph_width(&FontId::monospace(font_size), ' '))
                                    .max(font_size * 0.52);
                                let line_indent_cols = |s: &str| -> usize {
                                    let mut cols = 0usize;
                                    for ch in s.chars() {
                                        match ch {
                                            ' ' => cols += 1,
                                            '\t' => cols += ts - (cols % ts),
                                            _ => break,
                                        }
                                    }
                                    cols
                                };
                                let _cur_sig = tab.ensure_line_index();
                                let n_lines = tab.line_starts.1.len();
                                if n_lines > 0 {
                                    let vis_lo = first_vis.min(n_lines.saturating_sub(1));
                                    let vis_hi = last_vis.min(n_lines);
                                    let pal = theme::palette();
                                    let guide_col = blend_srgb(pal.bg_editor, pal.border_strong, 0.78);
                                    let active_guide_col = blend_srgb(pal.bg_editor, pal.text_muted, 0.45);
                                    let cur_idx = tab.cursor_line.saturating_sub(1).min(n_lines.saturating_sub(1));
                                    let cur_line_s = tab.line_slice(cur_idx);
                                    let cur_ind = if cur_line_s.trim().is_empty() {
                                        let mut prev = 0usize;
                                        for k in (cur_idx.saturating_sub(64)..cur_idx).rev() {
                                            let s = tab.line_slice(k);
                                            if !s.trim().is_empty() {
                                                prev = line_indent_cols(s);
                                                break;
                                            }
                                        }
                                        prev
                                    } else {
                                        line_indent_cols(cur_line_s)
                                    };
                                    let active_col = if cur_ind >= ts {
                                        let cur_is_closer = cur_line_s.trim_start().starts_with(['}', ']', ')']);
                                        if cur_is_closer {
                                            Some((cur_ind / ts) * ts)
                                        } else {
                                            Some(((cur_ind / ts).saturating_sub(1)) * ts)
                                        }
                                    } else {
                                        None
                                    };
                                    let mut guide_shapes: Vec<egui::Shape> = Vec::new();
                                    let mut next_nonblank_ind = vec![0usize; vis_hi.saturating_sub(vis_lo)];
                                    let mut seed_next = 0usize;
                                    for k in vis_hi..(vis_hi + 64).min(n_lines) {
                                        let s = tab.line_slice(k);
                                        if !s.trim().is_empty() {
                                            seed_next = line_indent_cols(s);
                                            break;
                                        }
                                    }
                                    for i in (vis_lo..vis_hi).rev() {
                                        let ls = tab.line_slice(i);
                                        if !ls.trim().is_empty() {
                                            seed_next = line_indent_cols(ls);
                                        }
                                        next_nonblank_ind[i - vis_lo] = seed_next;
                                    }
                                    let mut prev_nonblank_ind = 0usize;
                                    for k in (vis_lo.saturating_sub(64)..vis_lo).rev() {
                                        let s = tab.line_slice(k);
                                        if !s.trim().is_empty() {
                                            prev_nonblank_ind = line_indent_cols(s);
                                            break;
                                        }
                                    }
                                    for i in vis_lo..vis_hi {
                                        let ls = tab.line_slice(i);
                                        let eff_ind = if ls.trim().is_empty() {
                                            prev_nonblank_ind.min(next_nonblank_ind[i - vis_lo])
                                        } else {
                                            let ind = line_indent_cols(ls);
                                            prev_nonblank_ind = ind;
                                            ind
                                        };
                                        let levels = (eff_ind / ts).min(32);
                                        if levels == 0 {
                                            continue;
                                        }
                                        let y0 = output.galley_pos.y + i as f32 * glyph_h;
                                        let y1 = y0 + glyph_h;
                                        for lv in 0..levels {
                                            let col = lv * ts;
                                            let x = (output.galley_pos.x + col as f32 * space_w).floor() + 0.5;
                                            let is_act = active_col == Some(col);
                                            guide_shapes.push(egui::Shape::line_segment(
                                                [Pos2::new(x, y0), Pos2::new(x, y1)],
                                                Stroke::new(
                                                    1.0_f32,
                                                    if is_act { active_guide_col } else { guide_col },
                                                ),
                                            ));
                                        }
                                    }
                                    if !guide_shapes.is_empty() {
                                        ui.painter().set(indent_guide_slot, egui::Shape::Vec(guide_shapes));
                                    }
                                }
                            }
                            // Inline Find match highlights (cached per content_sig + query!)
                            if self.find_open && !self.find_query.is_empty() {
                                let cur_sig = content_sig(&tab.content);
                                if tab.cached_find.0 != cur_sig
                                    || tab.cached_find.1 != self.find_query
                                    || tab.cached_find.2 != self.find_case_sensitive
                                    || tab.cached_find.3 != self.find_whole_word
                                    || tab.cached_find.4 != self.find_regex
                                {
                                    let fm = find_matches_in_text(
                                        &tab.content,
                                        &self.find_query,
                                        self.find_case_sensitive,
                                        self.find_whole_word,
                                        self.find_regex,
                                    );
                                    tab.cached_find = (
                                        cur_sig,
                                        self.find_query.clone(),
                                        self.find_case_sensitive,
                                        self.find_whole_word,
                                        self.find_regex,
                                        fm,
                                    );
                                }
                                let fmatches = &tab.cached_find.5;
                                let mut shapes = Vec::new();
                                for (mi, &(cs, ce, ln)) in fmatches.iter().enumerate() {
                                    if ln < first_vis + 1 || ln > last_vis {
                                        continue;
                                    }
                                    let p0 = output
                                        .galley
                                        .pos_from_cursor(&output.galley.from_ccursor(egui::text::CCursor::new(cs)))
                                        .translate(output.galley_pos.to_vec2());
                                    let p1 = output
                                        .galley
                                        .pos_from_cursor(&output.galley.from_ccursor(egui::text::CCursor::new(ce)))
                                        .translate(output.galley_pos.to_vec2());
                                    let is_cur = mi == self.find_match_idx;
                                    let r = Rect::from_min_max(
                                        Pos2::new(p0.min.x - 1.0, p0.min.y),
                                        Pos2::new(p1.min.x.max(p0.min.x + 4.0) + 1.0, p0.min.y + glyph_h),
                                    );
                                    let fill = if is_cur {
                                        blend_srgb(theme::palette().bg_editor, Color32::from_rgb(245, 158, 11), 0.45)
                                    } else {
                                        blend_srgb(theme::palette().bg_editor, Color32::from_rgb(245, 158, 11), 0.22)
                                    };
                                    shapes.push(egui::Shape::rect_filled(r, Rounding::same(2.0), fill));
                                }
                                if !shapes.is_empty() {
                                    ui.painter().set(find_hl_slot, egui::Shape::Vec(shapes));
                                }
                            }
                            if editor_has_focus {
                                if let Some(range) = output.state.cursor.char_range() {
                                    let cr = output
                                        .galley
                                        .pos_from_cursor(
                                            &output.galley.from_ccursor(range.primary),
                                        )
                                        .translate(output.galley_pos.to_vec2());
                                    // epaint aligns glyphs to the top of `line_height`, leaving extra leading below.
                                    // Center the highlight box and cursor symmetrically on the actual glyph band.
                                    let glyph_center_y = cr.min.y + glyph_h * 0.5;
                                    let hl_h = line_height;
                                    let hl_top = glyph_center_y - hl_h * 0.5;
                                    let hl_bot = glyph_center_y + hl_h * 0.5;

                                    // Fill the reserved background slot centered on the actual glyph band.
                                    let pal = theme::palette();
                                    let t = self.settings.line_highlight_alpha.clamp(0.0, 0.30);
                                    if t > 0.001 {
                                        let target = if pal.is_light {
                                            Color32::from_rgb(15, 23, 42)
                                        } else {
                                            Color32::from_rgb(255, 255, 255)
                                        };
                                        let hl_fill = blend_srgb(pal.bg_editor, target, t);
                                        let highlight_rect = Rect::from_min_max(
                                            Pos2::new(hl_code_x, hl_top),
                                            Pos2::new(hl_right, hl_bot),
                                        );
                                        ui.painter().set(
                                            hl_slot,
                                            egui::epaint::RectShape::filled(
                                                highlight_rect,
                                                Rounding::same(4.0),
                                                hl_fill,
                                            ),
                                        );
                                    }

                                    // Draw custom blinking cursor strictly centered on the glyph band inside the highlight box.
                                    if ctx.input(|i| i.focused) {
                                        let now = ctx.input(|i| i.time);
                                        let blink_id = edit_id.with("custom_cursor_blink");
                                        let cur_idx = range.primary.index;
                                        let (prev_idx, last_t) = ctx
                                            .data(|d| d.get_temp::<(usize, f64)>(blink_id))
                                            .unwrap_or((cur_idx, now));
                                        let last_t = if output.response.changed() || cur_idx != prev_idx {
                                            now
                                        } else {
                                            last_t
                                        };
                                        ctx.data_mut(|d| d.insert_temp(blink_id, (cur_idx, last_t)));

                                        let tc = &ui.visuals().text_cursor;
                                        let elapsed = (now - last_t).max(0.0);
                                        let visible = if tc.blink {
                                            let total = (tc.on_duration + tc.off_duration).max(0.1);
                                            let phase = (elapsed % (total as f64)) as f32;
                                            let wake = if phase < tc.on_duration {
                                                tc.on_duration - phase
                                            } else {
                                                total - phase
                                            };
                                            ctx.request_repaint_after_secs(wake);
                                            phase < tc.on_duration
                                        } else {
                                            true
                                        };

                                        if visible {
                                            let half_h = (hl_h * 0.5 - 2.0).max(4.0);
                                            let x = cr.min.x;
                                            let p_top = ui.painter().round_pos_to_pixel_center(
                                                Pos2::new(x, glyph_center_y - half_h),
                                            );
                                            let p_bot = ui.painter().round_pos_to_pixel_center(
                                                Pos2::new(x, glyph_center_y + half_h),
                                            );
                                            ui.painter().line_segment(
                                                [p_top, p_bot],
                                                (saved_cursor_stroke.width, saved_cursor_stroke.color),
                                            );
                                        }
                                    }
                                }
                            }

                            output.response.context_menu(|ui| {
                                ui.set_min_width(185.0);
                                let sel_range = output.state.cursor.char_range().map(|r| {
                                    let lo = r.primary.index.min(r.secondary.index);
                                    let hi = r.primary.index.max(r.secondary.index);
                                    (lo, hi)
                                });
                                let has_sel = sel_range.is_some_and(|(lo, hi)| lo < hi);
                                let label = if has_sel {
                                    "AI Suggestion"
                                } else {
                                    "AI Suggestion (Insert)"
                                };
                                if ui.button(label).clicked() {
                                    let (lo, hi) = sel_range.unwrap_or((0, 0));
                                    let sel_text: String = tab
                                        .content
                                        .chars()
                                        .skip(lo)
                                        .take(hi.saturating_sub(lo))
                                        .collect();
                                    self.ai_inline_open = true;
                                    self.ai_inline_prompt.clear();
                                    self.ai_inline_range = Some((lo, hi));
                                    self.ai_inline_selected = sel_text;
                                    ui.close_menu();
                                }
                                ui.separator();
                                let sel_text: String = if let Some((lo, hi)) = sel_range {
                                    tab.content
                                        .chars()
                                        .skip(lo)
                                        .take(hi.saturating_sub(lo))
                                        .collect()
                                } else {
                                    String::new()
                                };
                                if ui
                                    .add_enabled(has_sel, egui::Button::new("Cut").shortcut_text("Ctrl+X"))
                                    .clicked()
                                {
                                    if let Some((lo, hi)) = sel_range {
                                        ctx.copy_text(sel_text.clone());
                                        let b_lo = tab.content.char_indices().nth(lo).map(|(b, _)| b).unwrap_or(tab.content.len());
                                        let b_hi = tab.content.char_indices().nth(hi).map(|(b, _)| b).unwrap_or(tab.content.len());
                                        tab.content.replace_range(b_lo..b_hi, "");
                                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                                        tab.dirty = true;
                                    }
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(has_sel, egui::Button::new("Copy").shortcut_text("Ctrl+C"))
                                    .clicked()
                                {
                                    ctx.copy_text(sel_text.clone());
                                    ui.close_menu();
                                }
                                if ui.add(egui::Button::new("Paste").shortcut_text("Ctrl+V")).clicked() {
                                    output.response.request_focus();
                                    ctx.input_mut(|i| {
                                        i.events.push(egui::Event::Key {
                                            key: Key::V,
                                            physical_key: Some(Key::V),
                                            pressed: true,
                                            repeat: false,
                                            modifiers: egui::Modifiers::CTRL,
                                        });
                                    });
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.add(egui::Button::new("Select All").shortcut_text("Ctrl+A")).clicked() {
                                    let end_c = tab.content.chars().count();
                                    let mut st = output.state.clone();
                                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                        egui::text::CCursor::new(0),
                                        egui::text::CCursor::new(end_c),
                                    )));
                                    st.store(ctx, edit_id);
                                    output.response.request_focus();
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        self.settings.font_size < 24.0,
                                        egui::Button::new("Zoom In").shortcut_text("Ctrl+="),
                                    )
                                    .clicked()
                                {
                                    self.settings.font_size = (self.settings.font_size + 1.0).min(24.0);
                                    self.font_size = self.settings.font_size;
                                    ui.close_menu();
                                }
                                if ui
                                    .add_enabled(
                                        self.settings.font_size > 10.0,
                                        egui::Button::new("Zoom Out").shortcut_text("Ctrl+-"),
                                    )
                                    .clicked()
                                {
                                    self.settings.font_size = (self.settings.font_size - 1.0).max(10.0);
                                    self.font_size = self.settings.font_size;
                                    ui.close_menu();
                                }
                            });

                            // Jump to line when clicked in Problems tab
                            if let Some(target_ln) = self.pending_jump_line.take() {
                                let mut char_off = 0usize;
                                for (i, l) in tab.content.split('\n').enumerate() {
                                    if i + 1 >= target_ln {
                                        break;
                                    }
                                    char_off += l.chars().count() + 1;
                                }
                                let c = egui::text::CCursor::new(char_off);
                                output.state.cursor.set_char_range(Some(
                                    egui::text::CCursorRange::one(c),
                                ));
                                output.state.clone().store(ctx, edit_id);
                                output.response.request_focus();
                            }

                            let word_at_char = |text: &str, cidx: usize| -> String {
                                let chars: Vec<char> = text.chars().collect();
                                if chars.is_empty() {
                                    return String::new();
                                }
                                let mut i = cidx.min(chars.len().saturating_sub(1));
                                let is_id = |c: char| c.is_ascii_alphanumeric() || c == '_';
                                if !is_id(chars[i]) && i > 0 && is_id(chars[i - 1]) {
                                    i -= 1;
                                }
                                if !is_id(chars[i]) {
                                    return String::new();
                                }
                                let mut lo = i;
                                while lo > 0 && is_id(chars[lo - 1]) {
                                    lo -= 1;
                                }
                                let mut hi = i + 1;
                                while hi < chars.len() && is_id(chars[hi]) {
                                    hi += 1;
                                }
                                chars[lo..hi].iter().collect()
                            };

                            if output.response.hovered() {
                                if let Some(ptr) = ctx.input(|i| i.pointer.hover_pos()) {
                                    let rel = ptr - output.galley_pos;
                                    let cc = output.galley.cursor_from_pos(rel).ccursor;
                                    let w = word_at_char(&tab.content, cc.index);
                                    if !w.is_empty() {
                                        if hover_docs_on {
                                            // Only show hover docs when the call/format is not already complete
                                            let line_start = tab.content.chars().take(cc.index).collect::<String>()
                                                .rfind('\n').map(|i| i + 1).unwrap_or(0);
                                            let rest_of_line = tab.content.get(line_start..).unwrap_or("")
                                                .split('\n').next().unwrap_or("");
                                            let already_complete = rest_of_line.contains(&format!("{w}("))
                                                && rest_of_line.contains(')');
                                            if !already_complete {
                                                if let Some(doc) = syntax::hover_doc_for(&tab.path, &w, &tab.content) {
                                                    let (sig, desc) = doc.split_once('\n').unwrap_or((&doc, ""));
                                                    egui::show_tooltip(
                                                        ctx,
                                                        output.response.layer_id,
                                                        Id::new("py_hover_doc"),
                                                        |ui| {
                                                            ui.set_max_width(360.0);
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 0.0;
                                                                if let Some((fname, params)) = sig.split_once('(') {
                                                                    ui.label(RichText::new(fname).font(FontId::monospace(12.2)).color(theme::ACCENT_BLUE).strong());
                                                                    ui.label(RichText::new(format!("({params}")).font(FontId::monospace(12.0)).color(theme::ACCENT_YELLOW));
                                                                } else {
                                                                    ui.label(RichText::new(sig).font(FontId::monospace(12.0)).color(theme::ACCENT_BLUE));
                                                                }
                                                            });
                                                            if !desc.is_empty() {
                                                                ui.add_space(3.0);
                                                                ui.label(RichText::new(desc).size(11.4).color(theme::TEXT_MUTED));
                                                            }
                                                        },
                                                    );
                                                }
                                            }
                                        }
                                        if ctx.input(|i| i.modifiers.ctrl && i.pointer.primary_clicked()) {
                                            goto_def_target = syntax::find_definition(
                                                &w,
                                                &tab.content,
                                                &tab.path,
                                                self.root_folder.as_deref(),
                                            );
                                        }
                                    }
                                }
                            }
                            if goto_def_target.is_none()
                                && output.response.has_focus()
                                && ctx.input(|i| i.key_pressed(Key::F12))
                            {
                                if let Some(cr) = output.state.cursor.char_range() {
                                    let w = word_at_char(&tab.content, cr.primary.index);
                                    goto_def_target = syntax::find_definition(
                                        &w,
                                        &tab.content,
                                        &tab.path,
                                        self.root_folder.as_deref(),
                                    );
                                }
                            }

                            if output.response.changed() {
                                // Apply VS Code-style auto-closing pairs, wrap selection,
                                // smart skip-over, smart backspace, and Python auto-indent!
                                if let (Some(pr), Some(cur_r)) =
                                    (prev_range, output.state.cursor.char_range())
                                {
                                    let p_lo = pr.primary.index.min(pr.secondary.index);
                                    let p_hi = pr.primary.index.max(pr.secondary.index);
                                    let had_sel = p_lo != p_hi;
                                    let pair_for = |c: char| match c {
                                        '(' => Some(')'),
                                        '[' => Some(']'),
                                        '{' => Some('}'),
                                        '"' => Some('"'),
                                        '\'' => Some('\''),
                                        _ => None,
                                    };
                                    let char_to_byte = |s: &str, ci: usize| -> usize {
                                        s.char_indices()
                                            .nth(ci)
                                            .map(|(b, _)| b)
                                            .unwrap_or(s.len())
                                    };

                                    if let Some(ref ts) = typed_text {
                                        if ts.chars().count() == 1 {
                                            let ch = ts.chars().next().unwrap();
                                            let prev_after_ch = prev_content
                                                .chars()
                                                .nth(p_hi);

                                            if had_sel {
                                                if let Some(close) = pair_for(ch) {
                                                    let s_b = char_to_byte(&prev_content, p_lo);
                                                    let e_b = char_to_byte(&prev_content, p_hi);
                                                    let selected = &prev_content[s_b..e_b];
                                                    let mut next = String::with_capacity(
                                                        prev_content.len() + 2,
                                                    );
                                                    next.push_str(&prev_content[..s_b]);
                                                    next.push(ch);
                                                    next.push_str(selected);
                                                    next.push(close);
                                                    next.push_str(&prev_content[e_b..]);
                                                    tab.content = next;
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::two(
                                                            egui::text::CCursor::new(p_lo + 1),
                                                            egui::text::CCursor::new(p_hi + 1),
                                                        ),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            } else if matches!(ch, ')' | ']' | '}' | '"' | '\'')
                                                && prev_after_ch == Some(ch)
                                            {
                                                // Skip over existing closer instead of doubling it!
                                                let cur_ci = cur_r.primary.index;
                                                if cur_ci > 0 {
                                                    let b_del = char_to_byte(&tab.content, cur_ci - 1);
                                                    let b_end = char_to_byte(&tab.content, cur_ci);
                                                    tab.content.replace_range(b_del..b_end, "");
                                                    let c = egui::text::CCursor::new(cur_ci);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            } else if auto_pairs_on {
                                                if let Some(close) = pair_for(ch) {
                                                    // Auto-insert matching closing bracket/quote
                                                    let cur_ci = cur_r.primary.index;
                                                    let b_pos = char_to_byte(&tab.content, cur_ci);
                                                    tab.content.insert(b_pos, close);
                                                    let c = egui::text::CCursor::new(cur_ci);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            }
                                        }
                                    } else if pressed_bs && !had_sel && p_lo > 0 {
                                        // 1) Smart backspace: delete both chars of an empty pair
                                        let del_ch = prev_content.chars().nth(p_lo - 1);
                                        let nxt_ch = prev_content.chars().nth(p_lo);
                                        let mut deleted_pair = false;
                                        if let (Some(o), Some(c)) = (del_ch, nxt_ch) {
                                            if pair_for(o) == Some(c) {
                                                let cur_ci = cur_r.primary.index;
                                                let b_s = char_to_byte(&tab.content, cur_ci);
                                                let b_e = char_to_byte(&tab.content, cur_ci + 1);
                                                if b_s < b_e && b_e <= tab.content.len() {
                                                    tab.content.replace_range(b_s..b_e, "");
                                                    output.state.clone().store(ctx, edit_id);
                                                    deleted_pair = true;
                                                }
                                            }
                                        }
                                        // 2) Smart unindent: snap leading spaces back to previous 4-space stop
                                        if !deleted_pair {
                                            let cur_ci = cur_r.primary.index;
                                            let b_pos = char_to_byte(&tab.content, cur_ci);
                                            let line_start = tab.content[..b_pos]
                                                .rfind('\n')
                                                .map(|i| i + 1)
                                                .unwrap_or(0);
                                            let before_on_line = &tab.content[line_start..b_pos];
                                            if del_ch == Some(' ')
                                                && !before_on_line.is_empty()
                                                && before_on_line.bytes().all(|b| b == b' ')
                                            {
                                                let rem = before_on_line.len() % 4;
                                                if rem > 0 {
                                                    let del_from = b_pos - rem;
                                                    tab.content.replace_range(del_from..b_pos, "");
                                                    let c = egui::text::CCursor::new(cur_ci - rem);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            }
                                        }
                                    } else if pressed_enter && !had_sel {
                                        // Python auto-indent after newline:
                                        // - Keep previous line's indentation
                                        // - +4 spaces after ':' (ignoring trailing # comments) or after open '(', '[', '{'
                                        // - Split empty bracket pair across indented lines
                                        let cur_ci = cur_r.primary.index;
                                        let b_pos = char_to_byte(&tab.content, cur_ci);
                                        let before_cur = &tab.content[..b_pos];
                                        if let Some(nl_pos) = before_cur.rfind('\n') {
                                            let prev_line_slice = &before_cur[..nl_pos];
                                            let line_start = prev_line_slice
                                                .rfind('\n')
                                                .map(|i| i + 1)
                                                .unwrap_or(0);
                                            let prev_line = &prev_line_slice[line_start..];
                                            let base_indent: String = prev_line
                                                .chars()
                                                .take_while(|c| *c == ' ' || *c == '\t')
                                                .collect();
                                            let code_part = prev_line
                                                .split('#')
                                                .next()
                                                .unwrap_or(prev_line)
                                                .trim_end();
                                            let next_ch = tab.content[b_pos..].chars().next();
                                            let prev_last = code_part.chars().last();
                                            let open_pair = matches!(
                                                (prev_last, next_ch),
                                                (Some('('), Some(')'))
                                                    | (Some('['), Some(']'))
                                                    | (Some('{'), Some('}'))
                                            );
                                            let extra = code_part.ends_with(':')
                                                || matches!(prev_last, Some('(' | '[' | '{'));
                                            if open_pair {
                                                let insert =
                                                    format!("{base_indent}    \n{base_indent}");
                                                tab.content.insert_str(b_pos, &insert);
                                                let new_ci =
                                                    cur_ci + base_indent.chars().count() + 4;
                                                let c = egui::text::CCursor::new(new_ci);
                                                output.state.cursor.set_char_range(Some(
                                                    egui::text::CCursorRange::one(c),
                                                ));
                                                output.state.clone().store(ctx, edit_id);
                                            } else {
                                                let mut indent = base_indent;
                                                if extra {
                                                    indent.push_str("    ");
                                                }
                                                if !indent.is_empty() {
                                                    tab.content.insert_str(b_pos, &indent);
                                                    let new_ci = cur_ci + indent.chars().count();
                                                    let c = egui::text::CCursor::new(new_ci);
                                                    output.state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(c),
                                                    ));
                                                    output.state.clone().store(ctx, edit_id);
                                                }
                                            }
                                        }
                                    } else if pressed_tab && !ac_was_open && !had_sel {
                                        // Replace raw '\t' with 4 spaces (Python PEP 8 standard)
                                        let cur_ci = cur_r.primary.index;
                                        if cur_ci > 0
                                            && tab.content.chars().nth(cur_ci - 1) == Some('\t')
                                        {
                                            let b_del = char_to_byte(&tab.content, cur_ci - 1);
                                            let b_end = char_to_byte(&tab.content, cur_ci);
                                            tab.content.replace_range(b_del..b_end, "    ");
                                            let c = egui::text::CCursor::new(cur_ci + 3);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
                                            output.state.clone().store(ctx, edit_id);
                                        }
                                    } else if shift_tab && !had_sel {
                                        // Shift+Tab: dedent current line by up to 4 spaces
                                        let cur_ci = cur_r.primary.index;
                                        let b_pos = char_to_byte(&tab.content, cur_ci);
                                        let line_start = tab.content[..b_pos]
                                            .rfind('\n')
                                            .map(|i| i + 1)
                                            .unwrap_or(0);
                                        let remove_n = tab.content[line_start..]
                                            .bytes()
                                            .take(4)
                                            .take_while(|b| *b == b' ')
                                            .count();
                                        if remove_n > 0 {
                                            tab.content
                                                .replace_range(line_start..line_start + remove_n, "");
                                            let new_ci = cur_ci.saturating_sub(remove_n);
                                            let c = egui::text::CCursor::new(new_ci);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
                                            output.state.clone().store(ctx, edit_id);
                                        }
                                    }
                                }

                                tab.dirty = true;
                                tab.last_edit = Some(Instant::now());
                                tab.diag_pending = true;
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                                tab.recompute_git_diffs();
                                // Instant static feedback right while typing!
                                if diag_enabled
                                    && tab
                                        .path
                                        .extension()
                                        .and_then(|e| e.to_str())
                                        .map(|e| e.eq_ignore_ascii_case("py"))
                                        .unwrap_or(false)
                                {
                                    let instant =
                                        crate::app::editor::diagnostics::fast_static_check(&tab.path, &tab.content);
                                    self.diagnostics.items.retain(|d| d.path != tab.path);
                                    self.diagnostics.items.extend(instant);
                                }
                            }

                            // Highlight matching bracket pair under cursor (bounded so huge files stay instant)
                            if match_brackets_on && tab.content.len() <= 262_144 {
                                if let Some(range) = output.state.cursor.char_range() {
                                    if let Some((a, b)) = find_matching_bracket(
                                        &tab.content,
                                        range.primary.index,
                                    ) {
                                        let lo = a.min(b);
                                        let hi = a.max(b);
                                        let line_gap = tab
                                            .content
                                            .chars()
                                            .skip(lo)
                                            .take(hi - lo)
                                            .filter(|&c| c == '\n')
                                            .count();
                                        if line_gap >= 5 {
                                            let hi_col = if theme::palette().is_light {
                                                Color32::from_rgb(0, 95, 184)
                                            } else {
                                                Color32::WHITE
                                            };
                                            let b_fmt = egui::text::TextFormat {
                                                font_id: FontId::monospace(font_size),
                                                color: hi_col,
                                                line_height: Some(line_height),
                                                ..Default::default()
                                            };
                                            for ci in [a, b] {
                                                if let Some(ch) = tab.content.chars().nth(ci) {
                                                    let cr = egui::text::CCursor::new(ci);
                                                    let r = output
                                                        .galley
                                                        .pos_from_cursor(
                                                            &output.galley.from_ccursor(cr),
                                                        )
                                                        .translate(output.galley_pos.to_vec2());
                                                    let mut job = egui::text::LayoutJob::default();
                                                    job.append(
                                                        &ch.to_string(),
                                                        0.0,
                                                        b_fmt.clone(),
                                                    );
                                                    let g = ui.fonts(|f| f.layout_job(job));
                                                    ui.painter().galley(r.left_top(), g.clone(), hi_col);
                                                    ui.painter().galley(
                                                        r.left_top() + Vec2::new(0.55, 0.0),
                                                        g,
                                                        hi_col,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            let _ = glyph_w;

                            // Draw red/yellow wavy squiggly underlines for diagnostics
                            let code_left = gutter_rect.right() + 6.0;
                            let approx_cw = ui
                                .fonts(|f| f.glyph_width(&FontId::monospace(font_size), 'M'))
                                .max(font_size * 0.55);
                            for (ln, col, sev, msg, _) in &active_diags {
                                if *ln < first_vis + 1 || *ln > last_vis {
                                    continue;
                                }
                                let y_base =
                                    start_pos.y + galley_dy + (ln.saturating_sub(1) as f32) * line_height + glyph_h;
                                let line_text = tab
                                    .content
                                    .split('\n')
                                    .nth(ln.saturating_sub(1))
                                    .unwrap_or("");
                                let x_start =
                                    code_left + (col.saturating_sub(1) as f32) * approx_cw;
                                let line_end_x = code_left
                                    + (line_text.chars().count().max(*col) as f32) * approx_cw;
                                let x_end = (x_start + approx_cw * 4.0).max(line_end_x).max(x_start + 14.0);
                                let wave_col = match sev {
                                    Severity::Error => theme::ACCENT_RED,
                                    Severity::Warning => theme::ACCENT_YELLOW,
                                };
                                let step = 3.5_f32;
                                let mut x = x_start;
                                let mut up = true;
                                while x < x_end {
                                    let nx = (x + step).min(x_end);
                                    let y0 = if up { y_base } else { y_base - 2.2 };
                                    let y1 = if up { y_base - 2.2 } else { y_base };
                                    ui.painter().line_segment(
                                        [Pos2::new(x, y0), Pos2::new(nx, y1)],
                                        Stroke::new(1.1_f32, wave_col),
                                    );
                                    x = nx;
                                    up = !up;
                                }
                                let hit = Rect::from_min_max(
                                    Pos2::new(x_start, y_base - line_height),
                                    Pos2::new(x_end, y_base + 2.0),
                                );
                                ui.interact(hit, Id::new(("diag_wave", *ln, *col)), Sense::hover())
                                    .on_hover_text(msg);
                            }

                            // Update cursor Ln/Col from galley cursor_range
                            if let Some(range) = output.state.cursor.char_range() {
                                let cursor_char = range.primary.index;
                                let byte_idx = tab
                                    .content
                                    .char_indices()
                                    .nth(cursor_char)
                                    .map(|(b, _)| b)
                                    .unwrap_or(tab.content.len());
                                let before = &tab.content[..byte_idx];
                                let ln = before.matches('\n').count() + 1;
                                let col = before
                                    .rfind('\n')
                                    .map(|i| before[i + 1..].chars().count() + 1)
                                    .unwrap_or_else(|| before.chars().count() + 1);
                                tab.cursor_line = ln;
                                tab.cursor_col = col;

                                // Floating File-Type-Aware Autocomplete Bar (all languages)
                                if output.response.has_focus() && !ac_esc_pressed {
                                    let prefix_start = before
                                        .char_indices()
                                        .rfind(|&(_, c)| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
                                        .map(|(i, c)| i + c.len_utf8())
                                        .unwrap_or(0);
                                    // Keep `-` only inside CSS/HTML/Lisp-like files
                                    let active_lang = syntax::detect_language(&tab.path);
                                    let allow_dash = matches!(
                                        active_lang,
                                        syntax::Language::Css | syntax::Language::HtmlXml | syntax::Language::Clojure
                                    );
                                    let prefix_start = if allow_dash {
                                        prefix_start
                                    } else {
                                        before
                                            .char_indices()
                                            .rfind(|&(_, c)| !c.is_ascii_alphanumeric() && c != '_')
                                            .map(|(i, c)| i + c.len_utf8())
                                            .unwrap_or(0)
                                    };
                                    let prefix = &before[prefix_start..];
                                    let after_dot = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'.';
                                    let after_double_colon = prefix_start >= 2
                                        && before.as_bytes()[prefix_start - 1] == b':'
                                        && before.as_bytes()[prefix_start - 2] == b':';
                                    let after_arrow = prefix_start >= 2
                                        && before.as_bytes()[prefix_start - 1] == b'>'
                                        && before.as_bytes()[prefix_start - 2] == b'-';
                                    let after_hash = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'#';
                                    let after_at = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'@';
                                    let after_lt = prefix_start > 0
                                        && before.as_bytes()[prefix_start - 1] == b'<';

                                    let mut suggestions = syntax::suggest_completions_for(
                                        &tab.path,
                                        &tab.content,
                                        prefix,
                                        after_dot,
                                        after_double_colon,
                                        after_arrow,
                                        after_hash,
                                        after_at,
                                        after_lt,
                                    );

                                    if !suggestions.is_empty() {
                                        ac_now_open = true;
                                        suggestions.truncate(12);
                                        if self.ac_index >= suggestions.len() {
                                            self.ac_index = suggestions.len() - 1;
                                        }
                                        let mut chosen: Option<(String, &'static str)> = None;
                                        if ac_tab_pressed {
                                            chosen = Some(suggestions[self.ac_index].clone());
                                        }

                                        let cursor_pos = output
                                            .cursor_range
                                            .map(|cr| {
                                                output
                                                    .galley
                                                    .pos_from_cursor(&cr.primary)
                                                    .translate(output.galley_pos.to_vec2())
                                                    .left_bottom()
                                            })
                                            .unwrap_or(output.response.rect.left_top());

                                        egui::Area::new(Id::new("python_autocomplete"))
                                            .order(Order::Foreground)
                                            .fixed_pos(cursor_pos + Vec2::new(0.0, 2.0))
                                            .show(ctx, |ui| {
                                                Frame::none()
                                                    .fill(theme::BG_POPUP)
                                                    .stroke(Stroke::new(
                                                        1.0_f32,
                                                        theme::BORDER_STRONG,
                                                    ))
                                                    .rounding(Rounding::same(5.0))
                                                    .shadow(egui::Shadow {
                                                        offset: Vec2::new(0.0, 4.0),
                                                        blur: 14.0,
                                                        spread: 0.0,
                                                        color: Color32::from_black_alpha(120),
                                                    })
                                                    .inner_margin(Margin::same(3.0))
                                                    .show(ui, |ui| {
                                                        ui.set_min_width(280.0);
                                                        ui.spacing_mut().item_spacing =
                                                            Vec2::new(0.0, 1.0);
                                                        for (idx, (word, kind)) in
                                                            suggestions.iter().enumerate()
                                                        {
                                                            let sel = idx == self.ac_index;
                                                            let (rr, rr_resp) = ui
                                                                .allocate_exact_size(
                                                                    Vec2::new(280.0, 22.0),
                                                                    Sense::click(),
                                                                );
                                                            if sel {
                                                                ui.painter().rect_filled(
                                                                    rr,
                                                                    Rounding::same(3.0),
                                                                    theme::BG_SELECTED,
                                                                );
                                                            } else if rr_resp.hovered() {
                                                                ui.painter().rect_filled(
                                                                    rr,
                                                                    Rounding::same(3.0),
                                                                    theme::BG_HOVER,
                                                                );
                                                            }
                                                            icons::draw_autocomplete_kind_icon(
                                                                ui,
                                                                Pos2::new(
                                                                    rr.left() + 12.0,
                                                                    rr.center().y,
                                                                ),
                                                                kind,
                                                            );
                                                            ui.painter().text(
                                                                Pos2::new(
                                                                    rr.left() + 26.0,
                                                                    rr.center().y,
                                                                ),
                                                                Align2::LEFT_CENTER,
                                                                word,
                                                                FontId::monospace(12.2),
                                                                if sel {
                                                                    theme::TEXT_BRIGHT
                                                                } else {
                                                                    theme::TEXT_PRIMARY
                                                                },
                                                            );
                                                            ui.painter().text(
                                                                Pos2::new(
                                                                    rr.right() - 8.0,
                                                                    rr.center().y,
                                                                ),
                                                                Align2::RIGHT_CENTER,
                                                                if sel { "Tab" } else { *kind },
                                                                FontId::proportional(9.8),
                                                                theme::TEXT_DIM,
                                                            );
                                                            if rr_resp.clicked()
                                                                || (rr_resp.hovered()
                                                                    && ctx.input(|i| {
                                                                        i.pointer.primary_pressed()
                                                                    }))
                                                            {
                                                                chosen =
                                                                    Some((word.clone(), *kind));
                                                            }
                                                        }
                                                    });
                                            });

                                        if let Some((word, kind)) = chosen {
                                            let replace_start = if (after_hash && word.starts_with('#'))
                                                || (after_at && word.starts_with('@'))
                                            {
                                                prefix_start.saturating_sub(1)
                                            } else {
                                                prefix_start
                                            };
                                            let next_is_paren =
                                                tab.content[byte_idx..].starts_with('(');
                                            let add_parens = (kind == "method" || kind == "fn")
                                                && !word.ends_with('!')
                                                && !word.contains(' ')
                                                && !word.starts_with('#')
                                                && !word.starts_with('@')
                                                && !next_is_paren
                                                && !matches!(
                                                    active_lang,
                                                    syntax::Language::Haskell
                                                        | syntax::Language::OCaml
                                                        | syntax::Language::FSharp
                                                        | syntax::Language::Shell
                                                        | syntax::Language::Batch
                                                        | syntax::Language::PowerShell
                                                        | syntax::Language::Assembly
                                                );
                                            let insert_text = if add_parens {
                                                format!("{word}()")
                                            } else {
                                                word.clone()
                                            };
                                            let cursor_offset = if add_parens {
                                                word.len() + 1
                                            } else {
                                                word.len()
                                            };
                                            let mut new_content = String::with_capacity(
                                                tab.content.len() + insert_text.len(),
                                            );
                                            new_content.push_str(&tab.content[..replace_start]);
                                            new_content.push_str(&insert_text);
                                            new_content.push_str(&tab.content[byte_idx..]);
                                            tab.content = new_content;
                                            tab.dirty = true;
                                            tab.last_edit = Some(Instant::now());
                                            tab.cached_line_count =
                                                tab.content.split('\n').count().max(1);
                                            let new_char_idx =
                                                tab.content[..replace_start + cursor_offset]
                                                    .chars()
                                                    .count();
                                            let c = egui::text::CCursor::new(new_char_idx);
                                            output.state.cursor.set_char_range(Some(
                                                egui::text::CCursorRange::one(c),
                                            ));
                                            output.state.store(ctx, output.response.id);
                                            output.response.request_focus();
                                            self.ac_index = 0;
                                            ac_now_open = false;
                                        }
                                    }
                                }
                            }
                        });
                        });
                        scroll_out
                        };
                        (
                            scroll_out.state.offset.y,
                            scroll_out.inner_rect.height(),
                            scroll_out.content_size.y,
                            ai_accept_inline,
                            ai_close_inline,
                            ai_submit_inline,
                        )
                    },
                )
                .inner
                };

                // Right-side Minimap column + dedicated Custom Scrollbar lane
                // (separated by a hairline divider, matching VS Code reference style).
                let (cur_scroll_y, editor_view_h, editor_content_h, ai_accept_inline, ai_close_inline, ai_submit_inline) = scroll_metrics;
                let pal = theme::palette();
                let total_lines = tab.cached_line_count.max(1);
                let max_editor_scroll = (editor_content_h - editor_view_h).max(0.0);
                let scroll_frac = if max_editor_scroll > 0.0 {
                    (cur_scroll_y / max_editor_scroll).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let mm_diags: Vec<(usize, Severity)> = self
                    .diagnostics
                    .items_for(&tab.path)
                    .map(|d| (d.line, d.severity))
                    .collect();
                let tint = if pal.is_light {
                    Color32::from_rgb(15, 23, 42)
                } else {
                    Color32::from_rgb(255, 255, 255)
                };

                // Detect hover over either minimap or scrollbar so the viewport band highlights cleanly
                let ptr_pos = ctx.input(|i| i.pointer.hover_pos());
                let over_right_cols = ptr_pos.is_some_and(|hp| {
                    (show_mm && mm_rect.contains(hp)) || sb_rect.contains(hp)
                });

                if show_mm && mm_rect.width() > 24.0 && mm_rect.height() > 24.0 {
                    let mm_font_size = 1.6_f32;
                    let mm_line_h = 2.2_f32;
                    let mm_pad_x = 3.0_f32;
                    let mm_pad_y = 4.0_f32;
                    let mm_view_h = (mm_rect.height() - mm_pad_y * 2.0).max(20.0);
                    let mm_content_h = total_lines as f32 * mm_line_h;
                    let mm_max_scroll = (mm_content_h - mm_view_h).max(0.0);
                    let mm_offset_y = scroll_frac * mm_max_scroll;
                    let mm_start_line = (mm_offset_y / mm_line_h).floor() as usize;
                    let mm_sub_y = mm_offset_y - mm_start_line as f32 * mm_line_h;
                    let mm_max_vis_lines = (mm_view_h / mm_line_h).ceil() as usize;
                    let mm_end_line = (mm_start_line + mm_max_vis_lines + 2).min(total_lines);

                    let vis_editor_lines = (editor_view_h / line_height).max(1.0);
                    let chunk_h = (vis_editor_lines * mm_line_h).clamp(24.0, mm_view_h);

                    // Overscanned minimap cache: bucketed to 64-line chunks with 128 lines
                    // of headroom above and below so scrolling performs ZERO re-highlighting
                    // and ZERO font layout until crossing a chunk boundary!
                    let mm_sig = tab.ensure_line_index();
                    let cached_hit = tab.cached_mm_galley.as_ref().and_then(|(cs, s0, s1, cl, g)| {
                        if *cs == mm_sig
                            && *cl == pal.is_light
                            && mm_start_line >= *s0
                            && mm_end_line <= *s1
                        {
                            Some((*s0, std::sync::Arc::clone(g)))
                        } else {
                            None
                        }
                    });
                    let (mm_cache_start, mm_galley) = match cached_hit {
                        Some(pair) => pair,
                        None => {
                            let bucket = (mm_start_line / 64) * 64;
                            let cache_start = bucket.saturating_sub(128);
                            let cache_end = (mm_end_line + 128).min(cache_start + 600).min(total_lines);
                            let mut mm_slice = String::with_capacity(
                                cache_end.saturating_sub(cache_start) * 48,
                            );
                            for li in cache_start..cache_end {
                                if li > cache_start {
                                    mm_slice.push('\n');
                                }
                                let line = tab.line_slice(li);
                                if line.len() <= 120 {
                                    mm_slice.push_str(line);
                                } else {
                                    let mut end = 120;
                                    while end > 0 && !line.is_char_boundary(end) {
                                        end -= 1;
                                    }
                                    mm_slice.push_str(&line[..end]);
                                }
                            }
                            let base_lang = syntax::detect_language(&tab.path);
                            let mm_lang = if base_lang == syntax::Language::HtmlXml
                                && cache_start > 0
                                && !mm_slice.contains("<script")
                                && !mm_slice.contains("<style")
                            {
                                // Fast backward scan to detect if this minimap chunk sits
                                // inside an HTML <script> or <style> block.
                                let scan_lo = cache_start.saturating_sub(400);
                                let mut detected = base_lang;
                                for li in (scan_lo..cache_start).rev() {
                                    let l = tab.line_slice(li);
                                    if l.len() > 2048 {
                                        continue;
                                    }
                                    let low = l.to_ascii_lowercase();
                                    let cs_pos = low.rfind("</script");
                                    let os_pos = low.rfind("<script");
                                    let cy_pos = low.rfind("</style");
                                    let oy_pos = low.rfind("<style");
                                    let mut best: Option<(usize, syntax::Language)> = None;
                                    for (pos, lang_opt) in [
                                        (cs_pos, syntax::Language::HtmlXml),
                                        (cy_pos, syntax::Language::HtmlXml),
                                        (os_pos, syntax::Language::JavaScript),
                                        (oy_pos, syntax::Language::Css),
                                    ] {
                                        if let Some(p) = pos {
                                            if best.is_none_or(|(bp, _)| p > bp) {
                                                best = Some((p, lang_opt));
                                            }
                                        }
                                    }
                                    if let Some((_, l_choice)) = best {
                                        detected = l_choice;
                                        break;
                                    }
                                }
                                detected
                            } else {
                                base_lang
                            };
                            let mm_job = syntax::highlight_code_minimap_with_lang(
                                mm_lang,
                                &mm_slice,
                                mm_font_size,
                                mm_line_h,
                            );
                            let g = ui.fonts(|f| f.layout_job(mm_job));
                            tab.cached_mm_galley = Some((
                                mm_sig,
                                cache_start,
                                cache_end,
                                pal.is_light,
                                std::sync::Arc::clone(&g),
                            ));
                            (cache_start, g)
                        }
                    };

                    let ai_range = self.ai_inline_range;
                    let ai_review = self.ai_inline_review;
                    let ai_line_opt = if ai_review {
                        ai_range.map(|(lo, _)| {
                            tab.content.chars().take(lo).filter(|&c| c == '\n').count() + 1
                        })
                    } else {
                        None
                    };
                    let ai_span_lines = if ai_review {
                        self.ai_inline_pending_text
                            .as_deref()
                            .map(|t| t.lines().count().max(1))
                            .unwrap_or(1)
                    } else {
                        0
                    };

                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(mm_rect), |ui| {
                        ui.set_clip_rect(mm_rect);
                        let (r, mm_resp) =
                            ui.allocate_exact_size(mm_rect.size(), Sense::click_and_drag());
                        let p = ui.painter_at(r);
                        p.rect_filled(r, Rounding::ZERO, pal.bg_editor);

                        // Active viewport slider band (always visible; slightly brighter on hover/drag)
                        let vp_span = (mm_content_h.min(mm_view_h) - chunk_h).max(0.0);
                        let vp_y = r.top() + mm_pad_y + scroll_frac * vp_span;
                        let vp_rect = Rect::from_min_size(
                            Pos2::new(r.left() + 1.0, vp_y),
                            Vec2::new((r.width() - 2.0).max(8.0), chunk_h),
                        );
                        let vp_alpha = if over_right_cols || mm_resp.dragged() {
                            0.095
                        } else {
                            0.045
                        };
                        p.rect_filled(
                            vp_rect,
                            Rounding::same(5.0),
                            blend_srgb(pal.bg_editor, tint, vp_alpha),
                        );

                        // Real miniature syntax-highlighted code clipped cleanly inside right edge
                        let mm_text_clip = Rect::from_min_max(
                            Pos2::new(r.left() + mm_pad_x, r.top() + mm_pad_y),
                            Pos2::new(
                                (r.right() - 5.0).max(r.left() + mm_pad_x + 4.0),
                                (r.bottom() - mm_pad_y).max(r.top() + mm_pad_y + 4.0),
                            ),
                        );
                        let mm_draw_y = r.top()
                            + mm_pad_y
                            - ((mm_start_line - mm_cache_start) as f32 * mm_line_h + mm_sub_y);
                        ui.painter_at(mm_text_clip).galley(
                            Pos2::new(r.left() + mm_pad_x, mm_draw_y),
                            std::sync::Arc::clone(&mm_galley),
                            pal.text_primary,
                        );

                        // Git diff markers mirrored on left edge of minimap
                        for (g_line, kind) in &tab.git_line_diffs {
                            if *g_line > mm_start_line && *g_line <= mm_end_line {
                                let y = r.top()
                                    + mm_pad_y
                                    + (*g_line - 1 - mm_start_line) as f32 * mm_line_h
                                    - mm_sub_y;
                                let c = match kind {
                                    LineDiffKind::Added => theme::ACCENT_GREEN,
                                    LineDiffKind::Modified => theme::ACCENT_BLUE,
                                    LineDiffKind::Deleted => theme::ACCENT_RED,
                                };
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(r.left() + 1.0, y),
                                        Vec2::new(2.0, mm_line_h.max(2.0)),
                                    ),
                                    Rounding::same(0.5),
                                    c,
                                );
                            }
                        }

                        // Diagnostic markers (right edge) & AI edit markers (left edge)
                        for (d_line, sev) in &mm_diags {
                            if *d_line > mm_start_line && *d_line <= mm_end_line {
                                let y = r.top()
                                    + mm_pad_y
                                    + (*d_line - 1 - mm_start_line) as f32 * mm_line_h
                                    - mm_sub_y;
                                let c = match sev {
                                    Severity::Error => theme::ACCENT_RED,
                                    Severity::Warning => theme::ACCENT_YELLOW,
                                };
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(r.right() - 4.0, y),
                                        Vec2::new(3.0, mm_line_h.max(2.5)),
                                    ),
                                    Rounding::same(1.0),
                                    c,
                                );
                            }
                        }
                        if let Some(ai_ln) = ai_line_opt {
                            let ai_end = ai_ln + ai_span_lines.saturating_sub(1);
                            let vis_lo = ai_ln.max(mm_start_line + 1);
                            let vis_hi = ai_end.min(mm_end_line);
                            if vis_lo <= vis_hi {
                                let y0 = r.top()
                                    + mm_pad_y
                                    + (vis_lo - 1 - mm_start_line) as f32 * mm_line_h
                                    - mm_sub_y;
                                let h = ((vis_hi - vis_lo + 1) as f32 * mm_line_h).max(4.0);
                                p.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(r.left() + 2.0, y0),
                                        Vec2::new(2.5, h),
                                    ),
                                    Rounding::same(1.0),
                                    theme::ACCENT_GREEN,
                                );
                            }
                        }

                        // Clicking/dragging scrolls the chunk proportionally without moving cursor
                        if mm_resp.clicked() || mm_resp.dragged() {
                            if let Some(pos) = mm_resp.interact_pointer_pos() {
                                if max_editor_scroll > 0.0 && mm_content_h > chunk_h {
                                    let click_y = (pos.y - r.top() - mm_pad_y + mm_offset_y
                                        - chunk_h * 0.5)
                                        .max(0.0);
                                    let target_frac =
                                        (click_y / (mm_content_h - chunk_h)).clamp(0.0, 1.0);
                                    mm_scroll_target = Some(target_frac * max_editor_scroll);
                                }
                            }
                        }
                    });
                }

                // Dedicated slim custom vertical scrollbar lane to the right of the minimap
                if sb_rect.width() >= 8.0 && sb_rect.height() > 24.0 {
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(sb_rect), |ui| {
                        ui.set_clip_rect(sb_rect);
                        let (sr, sb_resp) =
                            ui.allocate_exact_size(sb_rect.size(), Sense::click_and_drag());
                        let sp = ui.painter_at(sr);
                        sp.rect_filled(sr, Rounding::ZERO, pal.bg_editor);
                        // Crisp 1px vertical hairline divider between minimap and scrollbar track
                        draw_single_border_line(
                            &sp,
                            sr.left_top(),
                            sr.left_bottom(),
                            pal.border,
                        );

                        let track_top = sr.top() + 2.0;
                        let track_h = (sr.height() - 4.0).max(20.0);
                        let vis_frac = if editor_content_h > 0.0 {
                            (editor_view_h / editor_content_h).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        let thumb_h = (vis_frac * track_h).clamp(24.0, track_h);
                        let thumb_travel = (track_h - thumb_h).max(0.0);
                        let thumb_y = track_top + scroll_frac * thumb_travel;
                        let thumb_rect = Rect::from_min_size(
                            Pos2::new(sr.left() + 2.0, thumb_y),
                            Vec2::new((sr.width() - 4.0).max(4.0), thumb_h),
                        );

                        // Rounded pill thumb (subtle when idle, prominent on hover/drag)
                        if max_editor_scroll > 0.0 {
                            let thumb_t = if sb_resp.dragged() {
                                0.36
                            } else if sb_resp.hovered() || over_right_cols {
                                0.25
                            } else {
                                0.14
                            };
                            sp.rect_filled(
                                thumb_rect,
                                Rounding::same(3.0),
                                blend_srgb(pal.bg_editor, tint, thumb_t),
                            );
                        }

                        // Overview ruler ticks on the scrollbar track (git, diagnostics, cursor line)
                        let line_to_sb_y = |ln: usize| -> f32 {
                            let frac = ((ln.saturating_sub(1)) as f32 / (total_lines.max(2) - 1) as f32)
                                .clamp(0.0, 1.0);
                            track_top + frac * (track_h - 2.0).max(0.0)
                        };
                        for (g_line, kind) in &tab.git_line_diffs {
                            let y = line_to_sb_y(*g_line);
                            let c = match kind {
                                LineDiffKind::Added => theme::ACCENT_GREEN,
                                LineDiffKind::Modified => theme::ACCENT_BLUE,
                                LineDiffKind::Deleted => theme::ACCENT_RED,
                            };
                            sp.rect_filled(
                                Rect::from_min_size(Pos2::new(sr.left() + 1.0, y), Vec2::new(2.0, 2.0)),
                                Rounding::same(0.5),
                                c,
                            );
                        }
                        for (d_line, sev) in &mm_diags {
                            let y = line_to_sb_y(*d_line);
                            let c = match sev {
                                Severity::Error => theme::ACCENT_RED,
                                Severity::Warning => theme::ACCENT_YELLOW,
                            };
                            sp.rect_filled(
                                Rect::from_min_size(Pos2::new(sr.right() - 3.5, y), Vec2::new(2.5, 2.0)),
                                Rounding::same(0.5),
                                c,
                            );
                        }
                        // Active cursor line horizontal tick (crisp subtle bar)
                        let cur_y = line_to_sb_y(tab.cursor_line);
                        sp.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sr.left() + 2.0, cur_y),
                                Vec2::new((sr.width() - 4.0).max(4.0), 1.5),
                            ),
                            Rounding::same(0.5),
                            blend_srgb(pal.bg_editor, pal.text_bright, 0.72),
                        );

                        // Smooth drag with grab offset (never jumps thumb on mousedown)
                        let grab_id = Id::new("editor_custom_sb_grab_y");
                        if max_editor_scroll > 0.0 && thumb_travel > 0.0 {
                            if sb_resp.drag_started() {
                                if let Some(pos) = sb_resp.interact_pointer_pos() {
                                    let grab = if thumb_rect.contains(pos) {
                                        pos.y - thumb_rect.top()
                                    } else {
                                        thumb_h * 0.5
                                    };
                                    ctx.data_mut(|d| d.insert_temp(grab_id, grab));
                                }
                            }
                            if sb_resp.clicked() || sb_resp.dragged() {
                                if let Some(pos) = sb_resp.interact_pointer_pos() {
                                    let grab = if sb_resp.dragged() {
                                        ctx.data(|d| d.get_temp::<f32>(grab_id).unwrap_or(thumb_h * 0.5))
                                    } else {
                                        thumb_h * 0.5
                                    };
                                    let target_frac = ((pos.y - track_top - grab) / thumb_travel).clamp(0.0, 1.0);
                                    mm_scroll_target = Some(target_frac * max_editor_scroll);
                                }
                            }
                            if sb_resp.drag_stopped() {
                                ctx.data_mut(|d| d.remove::<f32>(grab_id));
                            }
                        }
                    });
                }

                if !review_ui_actions.is_empty() {
                    self.handle_review_ui_actions(ctx, review_ui_actions);
                }
                if ai_accept_inline {
                    self.ai_inline_open = false;
                    self.ai_inline_loading = false;
                    self.ai_inline_review = false;
                    self.ai_inline_pending_text = None;
                    self.ai_inline_rx = None;
                    self.show_toast("AI changes accepted");
                } else if self.ai_inline_open
                    && (ai_close_inline || ctx.input(|i| i.key_pressed(Key::Escape)))
                {
                    if self.ai_inline_review {
                        if let Some(idx) = self.active_tab_idx {
                            if let Some(tab) = self.open_tabs.get_mut(idx) {
                                tab.content = self.ai_inline_orig_content.clone();
                                tab.cached_line_count = tab.content.split('\n').count().max(1);
                            }
                        }
                        self.show_toast("AI changes undone");
                    }
                    self.ai_inline_open = false;
                    self.ai_inline_loading = false;
                    self.ai_inline_review = false;
                    self.ai_inline_pending_text = None;
                    self.ai_inline_rx = None;
                } else if ai_submit_inline
                    && !self.ai_inline_loading
                    && !self.ai_inline_prompt.trim().is_empty()
                {
                    if let Some(model) = self.settings.ai_config.active_model().cloned() {
                        let instr = self.ai_inline_prompt.trim().to_string();
                        let sel = self.ai_inline_selected.clone();
                        let (tx, rx) = mpsc::channel();
                        self.ai_inline_rx = Some(rx);
                        self.ai_inline_loading = true;
                        let ctx_clone = ctx.clone();
                        std::thread::spawn(move || {
                            let res = ai::generate_code_edit(&model, &instr, &sel);
                            let _ = tx.send(res);
                            ctx_clone.request_repaint();
                        });
                    } else {
                        self.show_toast("Configure an AI model in Settings → AI Providers first");
                    }
                }

                if let Some(sy) = mm_scroll_target {
                    self.pending_scroll_y = Some(sy);
                }
                if let Some(stmt) = gutter_quick_fix {
                    if let Some(tab) = self.open_tabs.get_mut(active_idx) {
                        tab.content = syntax::insert_python_import(&tab.content, &stmt);
                        tab.cached_line_count = tab.content.split('\n').count().max(1);
                        tab.dirty = true;
                        tab.last_edit = Some(Instant::now());
                        tab.diag_pending = true;
                        tab.recompute_git_diffs();
                        let instant = crate::app::editor::diagnostics::fast_static_check(&tab.path, &tab.content);
                        self.diagnostics.items.retain(|d| d.path != tab.path);
                        self.diagnostics.items.extend(instant);
                        self.show_toast(format!("Added `{stmt}`"));
                    }
                }

                // Live formatted Markdown preview pane when in Split mode
                if let Some(pr) = md_preview_rect {
                    let preview_src = self.open_tabs[active_idx].content.clone();
                    let preview_path = self.open_tabs[active_idx].path.clone();
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(pr), |ui| {
                        ui.set_clip_rect(pr);
                        if show_web_preview {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Local HTML preview · static renderer").size(10.0).color(theme::TEXT_MUTED));
                            });
                            if !self.web_preview_state.status.is_empty() {
                                ui.label(RichText::new(&self.web_preview_state.status).size(10.0).color(theme::ACCENT_GREEN));
                            }
                            crate::app::preview::web::draw(ui, &preview_src, font_size, &preview_path, &mut self.web_preview_state);
                        } else {
                            crate::app::preview::markdown::draw_markdown_preview(ui, &preview_src, font_size);
                        }
                    });
                }

                // Optional Split Editor secondary pane (right half, independently selectable & editable)
                if let Some(r_rect) = right_split_rect {
                    if let Some(s_idx) = self.split_tab_idx {
                        if s_idx < self.open_tabs.len() {
                            let mut close_split = false;
                            let mut next_split_idx: Option<usize> = None;
                            let tab_names: Vec<(usize, String)> = self
                                .open_tabs
                                .iter()
                                .enumerate()
                                .map(|(i, t)| {
                                    (
                                        i,
                                        t.path
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_default(),
                                    )
                                })
                                .collect();
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(r_rect), |ui| {
                                ui.set_clip_rect(r_rect);
                                let hdr_rect = Rect::from_min_size(
                                    r_rect.left_top(),
                                    Vec2::new(r_rect.width(), 24.0),
                                );
                                ui.painter().rect_filled(hdr_rect, Rounding::ZERO, theme::palette().bg_tab_bar);
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(hdr_rect), |ui| {
                                    ui.horizontal_centered(|ui| {
                                        ui.add_space(8.0);
                                        let cur_label = tab_names
                                            .iter()
                                            .find(|(i, _)| *i == s_idx)
                                            .map(|(_, n)| n.clone())
                                            .unwrap_or_default();
                                        egui::ComboBox::from_id_salt("split_tab_picker")
                                            .selected_text(RichText::new(cur_label).size(11.5))
                                            .width((hdr_rect.width() - 60.0).clamp(80.0, 220.0))
                                            .show_ui(ui, |ui| {
                                                for (i, n) in &tab_names {
                                                    if ui.selectable_label(*i == s_idx, n).clicked() {
                                                        next_split_idx = Some(*i);
                                                    }
                                                }
                                            });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.add_space(6.0);
                                            if Self::small_icon_btn(ui, "Close Split View", |u, c, col| {
                                                icons::draw_close_x(u, c, 3.5, col);
                                            }) {
                                                close_split = true;
                                            }
                                        });
                                    });
                                });
                                let code_rect = Rect::from_min_max(
                                    Pos2::new(r_rect.left() + 8.0, hdr_rect.bottom() + 2.0),
                                    r_rect.right_bottom(),
                                );
                                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(code_rect), |ui| {
                                    egui::ScrollArea::both()
                                        .id_salt("split_code_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            let stab = &mut self.open_tabs[s_idx];
                                            let spath = stab.path.clone();
                                            let sw = (ui.available_width() - 8.0).max(160.0);
                                            let sw_arg = if word_wrap_on { sw } else { f32::INFINITY };
                                            let sf_bits = font_size.to_bits();
                                            let sw_bits = sw_arg.to_bits();
                                            let s_light = theme::palette().is_light;
                                            let scache = &mut stab.cached_galley;
                                            let mut slay = |ui: &egui::Ui, string: &str, _ww: f32| {
                                                let sig = content_sig(string);
                                                if let Some((cs, cf, cw, cl, ref g)) = *scache {
                                                    if cs == sig && cf == sf_bits && cw == sw_bits && cl == s_light {
                                                        return std::sync::Arc::clone(g);
                                                    }
                                                }
                                                let job = syntax::highlight_code_for(&spath, string, font_size, sw_arg);
                                                let g = ui.fonts(|f| f.layout_job(job));
                                                *scache = Some((sig, sf_bits, sw_bits, s_light, std::sync::Arc::clone(&g)));
                                                g
                                            };
                                            let resp = egui::TextEdit::multiline(&mut stab.content)
                                                .id(Id::new(("split_editor", &spath)))
                                                .font(FontId::monospace(font_size))
                                                .code_editor()
                                                .frame(false)
                                                .desired_width(sw)
                                                .layouter(&mut slay)
                                                .show(ui)
                                                .response;
                                            if resp.changed() {
                                                stab.dirty = true;
                                                stab.last_edit = Some(Instant::now());
                                                stab.diag_pending = true;
                                                stab.cached_line_count =
                                                    stab.content.split('\n').count().max(1);
                                                stab.recompute_git_diffs();
                                            }
                                        });
                                });
                            });
                            if let Some(ni) = next_split_idx {
                                self.split_tab_idx = Some(ni);
                            }
                            if close_split {
                                self.split_tab_idx = None;
                            }
                        }
                    }
                }

                ctx.data_mut(|d| d.insert_temp(popup_id, ac_now_open));
                if let Some((def_path, def_line)) = goto_def_target {
                    self.load_file(&def_path);
                    self.pending_jump_line = Some(def_line);
                }
                });
            });
    }

}
