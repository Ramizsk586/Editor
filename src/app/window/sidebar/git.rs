use crate::app::ui::{icons, theme};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use std::path::PathBuf;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_git_body(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let warm_btn_bg = Color32::from_rgb(93, 91, 78);
        let warm_btn_text = Color32::from_rgb(240, 240, 234);

        let Some(root) = self.root_folder.clone() else {
            Frame::none()
                .inner_margin(Margin::symmetric(14.0, 6.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Open a folder to use Source Control.")
                            .size(12.2)
                            .color(theme::TEXT_MUTED),
                    );
                });
            return;
        };

        // No Git repository state (exact Image 2 clone!)
        if !self.git.has_repo {
            Frame::none()
                .inner_margin(Margin::symmetric(14.0, 4.0))
                .show(ui, |ui| {
                    if self.git.busy {
                        ui.label(
                            RichText::new("Checking repository...")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                        return;
                    }
                    ui.label(
                        RichText::new(
                            "The folder currently open doesn't have a Git repository. You can initialize a repository which will enable source control features powered by Git.",
                        )
                        .size(12.2)
                        .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(12.0);
                    let init_btn = egui::Button::new(
                        RichText::new("Initialize Repository")
                            .size(12.5)
                            .color(warm_btn_text),
                    )
                    .fill(warm_btn_bg)
                    .rounding(Rounding::same(3.0));
                    if ui
                        .add_sized([ui.available_width(), 28.0], init_btn)
                        .clicked()
                    {
                        self.run_git_action(
                            ctx,
                            vec![vec!["init".to_string()]],
                            "Initialized Git repository".to_string(),
                        );
                    }
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(
                            "To learn more about how to use Git and source control, check the official Git docs.",
                        )
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "You can directly publish this folder to a GitHub repository. Once published, you'll have access to source control features powered by Git and GitHub.",
                        )
                        .size(12.0)
                        .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(12.0);
                    let (pb_rect, pb_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 28.0),
                        Sense::click(),
                    );
                    ui.painter().rect_filled(
                        pb_rect,
                        Rounding::same(3.0),
                        if pb_resp.hovered() {
                            Color32::from_rgb(108, 106, 92)
                        } else {
                            warm_btn_bg
                        },
                    );
                    icons::draw_github_icon(
                        ui,
                        Pos2::new(pb_rect.center().x - 56.0, pb_rect.center().y),
                        warm_btn_text,
                    );
                    ui.painter().text(
                        Pos2::new(pb_rect.center().x + 8.0, pb_rect.center().y),
                        Align2::CENTER_CENTER,
                        "Publish to GitHub",
                        FontId::proportional(12.3),
                        warm_btn_text,
                    );
                    if pb_resp.clicked() {
                        self.show_toast("Initialize a repo first or run `gh repo create` in Terminal");
                    }
                });
            return;
        }

        // Active Git Repository state — strictly disjoint clipped rects + resizable Graph!
        let avail_rect = ui.available_rect_before_wrap();
        let min_changes_h = 185.0_f32;
        let max_graph_h = (avail_rect.height() - min_changes_h).max(24.0);
        let graph_h = if self.git.graph_open {
            self.git
                .graph_height
                .clamp(80.0, max_graph_h)
                .min(avail_rect.height() - 24.0)
        } else {
            24.0
        };
        let split_y = (avail_rect.bottom() - graph_h).max(avail_rect.top() + 24.0);
        let top_rect = Rect::from_min_max(
            avail_rect.left_top(),
            Pos2::new(avail_rect.right(), split_y),
        );
        let graph_rect = Rect::from_min_max(
            Pos2::new(avail_rect.left(), split_y),
            avail_rect.right_bottom(),
        );

        // Top disjoint region: Changes + empty commit input + Commit + nested Changes (N)
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(top_rect), |ui| {
            ui.set_clip_rect(top_rect);
            // 'v Changes' outer section
            let (ch_r, ch_resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
            if ch_resp.hovered() {
                ui.painter()
                    .rect_filled(ch_r, Rounding::ZERO, theme::BG_HOVER);
            }
            icons::draw_chevron(
                ui,
                Pos2::new(ch_r.left() + 12.0, ch_r.center().y),
                self.git.changes_open,
                theme::TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(ch_r.left() + 24.0, ch_r.center().y),
                Align2::LEFT_CENTER,
                "Changes",
                FontId::proportional(12.2),
                theme::TEXT_BRIGHT,
            );
            if ch_resp.clicked() {
                self.git.changes_open = !self.git.changes_open;
            }

            if self.git.changes_open {
                let box_w = (top_rect.width() - 20.0).max(60.0);
                Frame::none()
                    .inner_margin(Margin::symmetric(10.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_max_width(box_w);
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 6.0);

                        // Clean vertically-centered empty commit message box (fixed width, clipped text!)
                        let commit_box_id = Id::new("git_commit_msg_box");
                        let c_has_focus = ui.memory(|m| m.has_focus(commit_box_id));
                        let (c_rect, _) =
                            ui.allocate_exact_size(Vec2::new(box_w, 28.0), Sense::hover());
                        ui.painter()
                            .rect_filled(c_rect, Rounding::same(4.0), theme::BG_INPUT);
                        ui.painter().rect_stroke(
                            c_rect,
                            Rounding::same(4.0),
                            Stroke::new(
                                1.0_f32,
                                if c_has_focus {
                                    theme::ACCENT_BLUE
                                } else {
                                    theme::BORDER_STRONG
                                },
                            ),
                        );
                        let inner_c = Rect::from_min_max(
                            Pos2::new(c_rect.left() + 8.0, c_rect.top() + 2.0),
                            Pos2::new(c_rect.right() - 30.0, c_rect.bottom() - 2.0),
                        );
                        let mut sub_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(inner_c)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        sub_ui.set_clip_rect(inner_c);
                        let msg_resp = sub_ui.add_sized(
                            [inner_c.width().max(20.0), 18.0],
                            egui::TextEdit::singleline(&mut self.git.commit_msg)
                                .id(commit_box_id)
                                .desired_width(inner_c.width().max(20.0))
                                .clip_text(true)
                                .frame(false),
                        );
                        let ctrl_enter = msg_resp.has_focus()
                            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Enter));

                        // AI Generate Commit button (or rotating circular loader while generating)
                        let ai_r = Rect::from_center_size(
                            Pos2::new(c_rect.right() - 14.0, c_rect.center().y),
                            Vec2::splat(22.0),
                        );
                        if self.git.ai_generating {
                            let t = ctx.input(|i| i.time) as f32;
                            ui.painter().rect_filled(
                                ai_r,
                                Rounding::same(4.0),
                                Color32::from_rgb(60, 60, 52),
                            );
                            icons::draw_spinner(
                                ui,
                                ai_r.center(),
                                6.0,
                                t * 5.2,
                                self.settings.accent_color(),
                            );
                            ctx.request_repaint();
                        } else {
                            let ai_resp = ui.interact(
                                ai_r,
                                Id::new("git_ai_generate_commit"),
                                Sense::click(),
                            );
                            ui.painter().rect_filled(
                                ai_r,
                                Rounding::same(4.0),
                                if ai_resp.hovered() {
                                    Color32::from_rgb(88, 88, 76)
                                } else {
                                    Color32::from_rgb(66, 66, 57)
                                },
                            );
                            icons::draw_sparkle_icon(
                                ui,
                                ai_r.center(),
                                if ai_resp.hovered() {
                                    theme::TEXT_BRIGHT
                                } else {
                                    theme::TEXT_PRIMARY
                                },
                            );
                            if ai_resp
                                .on_hover_text("Generate Commit Message with AI")
                                .clicked()
                            {
                                self.generate_commit_msg(ctx);
                            }
                        }

                        let (cb_rect, cb_resp) =
                            ui.allocate_exact_size(Vec2::new(box_w, 28.0), Sense::click());
                        ui.painter().rect_filled(
                            cb_rect,
                            Rounding::same(3.0),
                            if cb_resp.hovered() {
                                Color32::from_rgb(108, 106, 92)
                            } else {
                                warm_btn_bg
                            },
                        );
                        icons::draw_check_icon(
                            ui,
                            Pos2::new(cb_rect.center().x - 28.0, cb_rect.center().y),
                            warm_btn_text,
                        );
                        ui.painter().text(
                            Pos2::new(cb_rect.center().x + 6.0, cb_rect.center().y),
                            Align2::CENTER_CENTER,
                            "Commit",
                            FontId::proportional(12.5),
                            warm_btn_text,
                        );
                        if (cb_resp.clicked() || ctrl_enter)
                            && !self.git.commit_msg.trim().is_empty()
                        {
                            let msg = self.git.commit_msg.trim().to_string();
                            let has_staged = self.git.entries.iter().any(|e| e.staged);
                            self.git.commit_msg.clear();
                            let cmds = if has_staged {
                                vec![vec!["commit".to_string(), "-m".to_string(), msg]]
                            } else {
                                vec![
                                    vec!["add".to_string(), "-A".to_string()],
                                    vec!["commit".to_string(), "-m".to_string(), msg],
                                ]
                            };
                            self.run_git_action(
                                ctx,
                                cmds,
                                if has_staged {
                                    "Committed staged changes".to_string()
                                } else {
                                    "Committed changes".to_string()
                                },
                            );
                        }
                        ui.add_space(6.0);

                        let staged_files: Vec<(String, String)> = self
                            .git
                            .entries
                            .iter()
                            .filter(|e| e.staged)
                            .map(|e| (e.code.clone(), e.file.clone()))
                            .collect();
                        let unstaged_files: Vec<(String, String)> = self
                            .git
                            .entries
                            .iter()
                            .filter(|e| !e.staged)
                            .map(|e| (e.code.clone(), e.file.clone()))
                            .collect();

                        let mut stage_file: Option<String> = None;
                        let mut unstage_file: Option<String> = None;
                        let mut stage_all = false;
                        let mut unstage_all = false;
                        let mut discard_file: Option<String> = None;
                        let mut diff_file: Option<(String, String, bool)> = None;
                        let mut open_editor_file: Option<PathBuf> = None;

                        egui::ScrollArea::vertical()
                            .id_salt("git_entries")
                            .show(ui, |ui| {
                                // VS Code-style 'v Staged Changes (N)' section
                                if !staged_files.is_empty() {
                                    let (sc_r, sc_resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 22.0),
                                        Sense::click(),
                                    );
                                    let sc_hovered =
                                        sc_resp.hovered() || ui.rect_contains_pointer(sc_r);
                                    if sc_hovered {
                                        ui.painter().rect_filled(
                                            sc_r,
                                            Rounding::same(3.0),
                                            theme::BG_HOVER,
                                        );
                                    }
                                    icons::draw_chevron(
                                        ui,
                                        Pos2::new(sc_r.left() + 8.0, sc_r.center().y),
                                        self.git.staged_open,
                                        theme::TEXT_MUTED,
                                    );
                                    ui.painter().text(
                                        Pos2::new(sc_r.left() + 20.0, sc_r.center().y),
                                        Align2::LEFT_CENTER,
                                        "Staged Changes",
                                        FontId::proportional(12.0),
                                        theme::TEXT_PRIMARY,
                                    );
                                    let sbadge_r = Rect::from_center_size(
                                        Pos2::new(sc_r.right() - 12.0, sc_r.center().y),
                                        Vec2::new(20.0, 16.0),
                                    );
                                    ui.painter().rect_filled(
                                        sbadge_r,
                                        Rounding::same(8.0),
                                        Color32::from_rgb(66, 66, 56),
                                    );
                                    ui.painter().text(
                                        sbadge_r.center(),
                                        Align2::CENTER_CENTER,
                                        staged_files.len().to_string(),
                                        FontId::proportional(10.0),
                                        theme::TEXT_BRIGHT,
                                    );
                                    let mut hdr_act = false;
                                    if sc_hovered {
                                        let ua_r = Rect::from_center_size(
                                            Pos2::new(sc_r.right() - 32.0, sc_r.center().y),
                                            Vec2::splat(16.0),
                                        );
                                        let ua_resp = ui.interact(
                                            ua_r,
                                            Id::new("git_unstage_all"),
                                            Sense::click(),
                                        );
                                        icons::draw_minimize(
                                            ui,
                                            ua_r.center(),
                                            if ua_resp.hovered() {
                                                theme::TEXT_BRIGHT
                                            } else {
                                                theme::TEXT_MUTED
                                            },
                                        );
                                        if ua_resp.on_hover_text("Unstage All Changes").clicked() {
                                            unstage_all = true;
                                            hdr_act = true;
                                        }
                                    }
                                    if sc_resp.clicked() && !hdr_act {
                                        self.git.staged_open = !self.git.staged_open;
                                    }

                                    if self.git.staged_open {
                                        for (code, file) in staged_files {
                                            let badge_col = match code.as_str() {
                                                "M" => theme::ACCENT_YELLOW,
                                                "A" | "R" | "C" => theme::ACCENT_GREEN,
                                                "D" => theme::ACCENT_RED,
                                                _ => theme::TEXT_MUTED,
                                            };
                                            let p = root.join(&file);
                                            let fname = p
                                                .file_name()
                                                .map(|n| n.to_string_lossy().to_string())
                                                .unwrap_or_else(|| file.clone());
                                            let parent = p
                                                .parent()
                                                .and_then(|pr| pr.strip_prefix(&root).ok())
                                                .map(|pr| pr.to_string_lossy().to_string())
                                                .unwrap_or_default();

                                            let (r, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 22.0),
                                                Sense::click(),
                                            );
                                            let row_hovered =
                                                resp.hovered() || ui.rect_contains_pointer(r);
                                            if row_hovered {
                                                ui.painter().rect_filled(
                                                    r,
                                                    Rounding::same(3.0),
                                                    theme::BG_HOVER,
                                                );
                                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            let text_right = if row_hovered {
                                                r.right() - 42.0
                                            } else {
                                                r.right() - 24.0
                                            };
                                            let text_clip = Rect::from_min_max(
                                                r.left_top(),
                                                Pos2::new(
                                                    text_right.max(r.left() + 40.0),
                                                    r.bottom(),
                                                ),
                                            )
                                            .intersect(ui.clip_rect());

                                            icons::draw_file_type_icon(
                                                ui,
                                                Pos2::new(r.left() + 18.0, r.center().y),
                                                &p,
                                            );
                                            let name_galley = ui.painter().layout_no_wrap(
                                                fname.clone(),
                                                FontId::proportional(12.2),
                                                theme::TEXT_PRIMARY,
                                            );
                                            let name_w = name_galley.size().x;
                                            ui.painter().with_clip_rect(text_clip).galley(
                                                Pos2::new(
                                                    r.left() + 31.0,
                                                    r.center().y - name_galley.size().y * 0.5,
                                                ),
                                                name_galley,
                                                theme::TEXT_PRIMARY,
                                            );
                                            if !parent.is_empty() {
                                                let off = 37.0 + name_w;
                                                ui.painter().with_clip_rect(text_clip).text(
                                                    Pos2::new(r.left() + off, r.center().y),
                                                    Align2::LEFT_CENTER,
                                                    &parent,
                                                    FontId::proportional(10.8),
                                                    theme::TEXT_DIM,
                                                );
                                            }
                                            ui.painter().text(
                                                Pos2::new(r.right() - 10.0, r.center().y),
                                                Align2::CENTER_CENTER,
                                                &code,
                                                FontId::proportional(11.0),
                                                badge_col,
                                            );
                                            let mut action_clicked = false;
                                            if row_hovered {
                                                let us_r = Rect::from_center_size(
                                                    Pos2::new(r.right() - 28.0, r.center().y),
                                                    Vec2::splat(16.0),
                                                );
                                                let us_resp = ui.interact(
                                                    us_r,
                                                    Id::new(("git_unstage", &file)),
                                                    Sense::click(),
                                                );
                                                icons::draw_minimize(
                                                    ui,
                                                    us_r.center(),
                                                    if us_resp.hovered() {
                                                        theme::TEXT_BRIGHT
                                                    } else {
                                                        theme::TEXT_MUTED
                                                    },
                                                );
                                                if us_resp.on_hover_text("Unstage Changes").clicked() {
                                                    unstage_file = Some(file.clone());
                                                    action_clicked = true;
                                                }
                                            }
                                            let row_clicked = resp.clicked();
                                            resp.context_menu(|ui| {
                                                ui.set_min_width(145.0);
                                                if ui.button("Open Staged Diff").clicked() {
                                                    diff_file = Some((file.clone(), code.clone(), true));
                                                    ui.close_menu();
                                                }
                                                if p.is_file() && ui.button("Open File").clicked() {
                                                    open_editor_file = Some(p.clone());
                                                    ui.close_menu();
                                                }
                                                ui.separator();
                                                if ui.button("Unstage Changes").clicked() {
                                                    unstage_file = Some(file.clone());
                                                    ui.close_menu();
                                                }
                                            });
                                            if row_clicked && !action_clicked {
                                                diff_file = Some((file.clone(), code.clone(), true));
                                            }
                                        }
                                    }
                                    ui.add_space(4.0);
                                }

                                // Nested 'v Changes (N)' row
                                let (nc_r, nc_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0),
                                    Sense::click(),
                                );
                                let nc_hovered =
                                    nc_resp.hovered() || ui.rect_contains_pointer(nc_r);
                                if nc_hovered {
                                    ui.painter()
                                        .rect_filled(nc_r, Rounding::same(3.0), theme::BG_HOVER);
                                }
                                icons::draw_chevron(
                                    ui,
                                    Pos2::new(nc_r.left() + 8.0, nc_r.center().y),
                                    self.git.nested_changes_open,
                                    theme::TEXT_MUTED,
                                );
                                ui.painter().text(
                                    Pos2::new(nc_r.left() + 20.0, nc_r.center().y),
                                    Align2::LEFT_CENTER,
                                    "Changes",
                                    FontId::proportional(12.0),
                                    theme::TEXT_PRIMARY,
                                );
                                let badge_r = Rect::from_center_size(
                                    Pos2::new(nc_r.right() - 12.0, nc_r.center().y),
                                    Vec2::new(20.0, 16.0),
                                );
                                ui.painter().rect_filled(
                                    badge_r,
                                    Rounding::same(8.0),
                                    Color32::from_rgb(66, 66, 56),
                                );
                                ui.painter().text(
                                    badge_r.center(),
                                    Align2::CENTER_CENTER,
                                    unstaged_files.len().to_string(),
                                    FontId::proportional(10.0),
                                    theme::TEXT_BRIGHT,
                                );
                                let mut nc_act = false;
                                if nc_hovered && !unstaged_files.is_empty() {
                                    let sa_r = Rect::from_center_size(
                                        Pos2::new(nc_r.right() - 32.0, nc_r.center().y),
                                        Vec2::splat(16.0),
                                    );
                                    let sa_resp = ui.interact(
                                        sa_r,
                                        Id::new("git_stage_all"),
                                        Sense::click(),
                                    );
                                    icons::draw_plus_icon(
                                        ui,
                                        sa_r.center(),
                                        if sa_resp.hovered() {
                                            theme::TEXT_BRIGHT
                                        } else {
                                            theme::TEXT_MUTED
                                        },
                                    );
                                    if sa_resp.on_hover_text("Stage All Changes").clicked() {
                                        stage_all = true;
                                        nc_act = true;
                                    }
                                }
                                if nc_resp.clicked() && !nc_act {
                                    self.git.nested_changes_open = !self.git.nested_changes_open;
                                }

                                if self.git.nested_changes_open {
                                    for (code, file) in unstaged_files {
                                        let badge_col = match code.as_str() {
                                            "M" => theme::ACCENT_YELLOW,
                                            "A" | "U" | "??" => theme::ACCENT_GREEN,
                                            "D" => theme::ACCENT_RED,
                                            _ => theme::TEXT_MUTED,
                                        };
                                        let p = root.join(&file);
                                        let fname = p
                                            .file_name()
                                            .map(|n| n.to_string_lossy().to_string())
                                            .unwrap_or_else(|| file.clone());
                                        let parent = p
                                            .parent()
                                            .and_then(|pr| pr.strip_prefix(&root).ok())
                                            .map(|pr| pr.to_string_lossy().to_string())
                                            .unwrap_or_default();

                                        let (r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 22.0),
                                            Sense::click(),
                                        );
                                        let row_hovered =
                                            resp.hovered() || ui.rect_contains_pointer(r);
                                        if row_hovered {
                                            ui.painter().rect_filled(
                                                r,
                                                Rounding::same(3.0),
                                                theme::BG_HOVER,
                                            );
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let text_right = if row_hovered {
                                            r.right() - 62.0
                                        } else {
                                            r.right() - 24.0
                                        };
                                        let text_clip = Rect::from_min_max(
                                            r.left_top(),
                                            Pos2::new(text_right.max(r.left() + 40.0), r.bottom()),
                                        )
                                        .intersect(ui.clip_rect());

                                        icons::draw_file_type_icon(
                                            ui,
                                            Pos2::new(r.left() + 18.0, r.center().y),
                                            &p,
                                        );
                                        let name_galley = ui.painter().layout_no_wrap(
                                            fname.clone(),
                                            FontId::proportional(12.2),
                                            theme::TEXT_PRIMARY,
                                        );
                                        let name_w = name_galley.size().x;
                                        ui.painter().with_clip_rect(text_clip).galley(
                                            Pos2::new(
                                                r.left() + 31.0,
                                                r.center().y - name_galley.size().y * 0.5,
                                            ),
                                            name_galley,
                                            theme::TEXT_PRIMARY,
                                        );
                                        if !parent.is_empty() {
                                            let off = 37.0 + name_w;
                                            ui.painter().with_clip_rect(text_clip).text(
                                                Pos2::new(r.left() + off, r.center().y),
                                                Align2::LEFT_CENTER,
                                                &parent,
                                                FontId::proportional(10.8),
                                                theme::TEXT_DIM,
                                            );
                                        }
                                        ui.painter().text(
                                            Pos2::new(r.right() - 10.0, r.center().y),
                                            Align2::CENTER_CENTER,
                                            &code,
                                            FontId::proportional(11.0),
                                            badge_col,
                                        );
                                        let mut action_clicked = false;
                                        if row_hovered {
                                            let st_r = Rect::from_center_size(
                                                Pos2::new(r.right() - 28.0, r.center().y),
                                                Vec2::splat(16.0),
                                            );
                                            let st_resp = ui.interact(
                                                st_r,
                                                Id::new(("git_stage", &file)),
                                                Sense::click(),
                                            );
                                            icons::draw_plus_icon(
                                                ui,
                                                st_r.center(),
                                                if st_resp.hovered() {
                                                    theme::TEXT_BRIGHT
                                                } else {
                                                    theme::TEXT_MUTED
                                                },
                                            );
                                            if st_resp.on_hover_text("Stage Changes").clicked() {
                                                stage_file = Some(file.clone());
                                                action_clicked = true;
                                            }
                                            let dc_r = Rect::from_center_size(
                                                Pos2::new(r.right() - 48.0, r.center().y),
                                                Vec2::splat(16.0),
                                            );
                                            let dc_resp = ui.interact(
                                                dc_r,
                                                Id::new(("git_disc", &file)),
                                                Sense::click(),
                                            );
                                            icons::draw_undo_icon(
                                                ui,
                                                dc_r.center(),
                                                if dc_resp.hovered() {
                                                    theme::ACCENT_RED
                                                } else {
                                                    theme::TEXT_MUTED
                                                },
                                            );
                                            if dc_resp.on_hover_text("Discard Changes").clicked() {
                                                discard_file = Some(file.clone());
                                                action_clicked = true;
                                            }
                                        }
                                        let row_clicked = resp.clicked();
                                        resp.context_menu(|ui| {
                                            ui.set_min_width(145.0);
                                            if ui.button("Open Changes").clicked() {
                                                diff_file = Some((file.clone(), code.clone(), false));
                                                ui.close_menu();
                                            }
                                            if p.is_file() && ui.button("Open File").clicked() {
                                                open_editor_file = Some(p.clone());
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            if ui.button("Stage Changes").clicked() {
                                                stage_file = Some(file.clone());
                                                ui.close_menu();
                                            }
                                            if ui.button("Discard Changes").clicked() {
                                                discard_file = Some(file.clone());
                                                ui.close_menu();
                                            }
                                        });
                                        if row_clicked && !action_clicked {
                                            diff_file = Some((file.clone(), code.clone(), false));
                                        }
                                    }
                                }
                            });

                        if let Some((f, st, is_staged)) = diff_file {
                            self.open_working_diff(ctx, f, st, is_staged);
                        }
                        if let Some(p) = open_editor_file {
                            self.load_file(&p);
                        }
                        if stage_all {
                            self.run_git_action(
                                ctx,
                                vec![vec!["add".to_string(), "-A".to_string()]],
                                "Staged all changes".to_string(),
                            );
                        }
                        if unstage_all {
                            self.run_git_action(
                                ctx,
                                vec![vec!["reset".to_string()]],
                                "Unstaged all changes".to_string(),
                            );
                        }
                        if let Some(f) = stage_file {
                            self.run_git_action(
                                ctx,
                                vec![vec!["add".to_string(), "--".to_string(), f]],
                                "Staged file".to_string(),
                            );
                        }
                        if let Some(f) = unstage_file {
                            self.run_git_action(
                                ctx,
                                vec![vec!["reset".to_string(), "--".to_string(), f]],
                                "Unstaged file".to_string(),
                            );
                        }
                        if let Some(f) = discard_file {
                            self.run_git_action(
                                ctx,
                                vec![vec!["restore".to_string(), "--".to_string(), f]],
                                "Discarded changes".to_string(),
                            );
                        }
                    });
            }
        });

        // Bottom disjoint region: resizable Graph section (cannot overlap Commit or Changes!)
        if self.git.graph_open {
            let drag_bar = Rect::from_min_max(
                Pos2::new(graph_rect.left(), graph_rect.top() - 3.0),
                Pos2::new(graph_rect.right(), graph_rect.top() + 3.0),
            );
            let drag_resp = ui.interact(drag_bar, Id::new("git_graph_resize"), Sense::drag());
            if drag_resp.hovered() || drag_resp.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if drag_resp.dragged() {
                let dy = drag_resp.drag_delta().y;
                self.git.graph_height = (self.git.graph_height - dy).clamp(80.0, max_graph_h);
            }
        }

        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(graph_rect), |ui| {
            ui.set_clip_rect(graph_rect);
            let (gr, gresp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 26.0),
                Sense::click(),
            );
            draw_single_border_line(ui.painter(), gr.left_top(), gr.right_top(), theme::BORDER);
            if gresp.hovered() {
                ui.painter().rect_filled(
                    gr,
                    if self.git.graph_open {
                        Rounding::ZERO
                    } else {
                        Rounding {
                            nw: 0.0,
                            ne: 0.0,
                            sw: 7.0,
                            se: 7.0,
                        }
                    },
                    theme::BG_HOVER,
                );
            }
            icons::draw_chevron(
                ui,
                Pos2::new(gr.left() + 12.0, gr.center().y),
                self.git.graph_open,
                theme::TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(gr.left() + 24.0, gr.center().y),
                Align2::LEFT_CENTER,
                "Graph",
                FontId::proportional(12.2),
                theme::TEXT_BRIGHT,
            );
            let ref_r = Rect::from_center_size(
                Pos2::new(gr.right() - 16.0, gr.center().y),
                Vec2::splat(18.0),
            );
            let ref_resp = ui.interact(ref_r, Id::new("git_graph_refresh"), Sense::click());
            if ref_resp.hovered() {
                ui.painter()
                    .rect_filled(ref_r, Rounding::same(3.0), theme::BG_SELECTED);
            }
            icons::draw_toolbar_refresh(
                ui,
                ref_r.center(),
                if ref_resp.hovered() {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_MUTED
                },
            );
            let mut do_refresh = false;
            if ref_resp.on_hover_text("Refresh Graph").clicked() {
                do_refresh = true;
            }
            if let Some(br) = &self.git.branch {
                let br_x = gr.right() - 32.0;
                let br_gal = ui.painter().layout_no_wrap(
                    br.clone(),
                    FontId::proportional(11.0),
                    theme::TEXT_DIM,
                );
                let br_w = br_gal.size().x;
                ui.painter().galley(
                    Pos2::new(br_x - br_w, gr.center().y - br_gal.size().y * 0.5),
                    br_gal,
                    theme::TEXT_DIM,
                );
                icons::draw_branch_target_icon(
                    ui,
                    Pos2::new(br_x - br_w - 9.0, gr.center().y),
                    theme::TEXT_DIM,
                );
            }
            if do_refresh {
                self.refresh_git(ctx);
            } else if gresp.clicked() {
                self.git.graph_open = !self.git.graph_open;
            }

            if self.git.graph_open {
                let mut toggle_commit: Option<String> = None;
                let mut copy_hash: Option<String> = None;
                let mut open_commit_diff: Option<(String, String, String)> = None;
                let commit_count = self.git.commits.len();
                let lane_x_offset = 14.0_f32;
                let branch_pill_bg = Color32::from_rgb(76, 154, 240);
                let branch_pill_fg = Color32::from_rgb(20, 26, 36);
                let graph_blue = Color32::from_rgb(92, 168, 250);

                Frame::none()
                    .inner_margin(Margin {
                        left: 4.0,
                        right: 6.0,
                        top: 4.0,
                        bottom: 6.0,
                    })
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("git_graph_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if commit_count == 0 {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(
                                                "The selected source control provider does not have any source control history items.",
                                            )
                                            .size(11.6)
                                            .color(theme::TEXT_MUTED),
                                        );
                                    });
                                } else {
                                    for (idx, c) in self.git.commits.iter().enumerate() {
                                        let is_expanded =
                                            self.git.expanded_commits.contains(&c.hash);
                                        let has_prev = idx > 0;
                                        let has_next = idx + 1 < commit_count;
                                        let row_w = ui.available_width();
                                        let (rr, resp) = ui.allocate_exact_size(
                                            Vec2::new(row_w, 24.0),
                                            Sense::click(),
                                        );
                                        let row_hovered =
                                            resp.hovered() || ui.rect_contains_pointer(rr);
                                        if row_hovered {
                                            ui.painter().rect_filled(
                                                rr,
                                                Rounding::same(3.0),
                                                Color32::from_rgb(72, 71, 56),
                                            );
                                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        } else if is_expanded {
                                            ui.painter().rect_filled(
                                                rr,
                                                Rounding::same(3.0),
                                                Color32::from_rgba_unmultiplied(92, 168, 250, 22),
                                            );
                                        }

                                        // Graph vertical line + ring node
                                        let nx = rr.left() + lane_x_offset;
                                        let ny = rr.center().y;
                                        if has_prev {
                                            ui.painter().line_segment(
                                                [Pos2::new(nx, rr.top()), Pos2::new(nx, ny - 5.0)],
                                                Stroke::new(1.5_f32, graph_blue),
                                            );
                                        }
                                        if has_next || is_expanded {
                                            ui.painter().line_segment(
                                                [
                                                    Pos2::new(nx, ny + 5.0),
                                                    Pos2::new(nx, rr.bottom()),
                                                ],
                                                Stroke::new(1.5_f32, graph_blue),
                                            );
                                        }
                                        if idx == 0 {
                                            ui.painter().circle_filled(
                                                Pos2::new(nx, ny),
                                                4.8,
                                                graph_blue,
                                            );
                                            ui.painter().circle_filled(
                                                Pos2::new(nx, ny),
                                                2.2,
                                                Color32::from_rgb(200, 228, 255),
                                            );
                                        } else {
                                            ui.painter().circle_filled(
                                                Pos2::new(nx, ny),
                                                4.0,
                                                theme::BG_SIDEBAR,
                                            );
                                            ui.painter().circle_stroke(
                                                Pos2::new(nx, ny),
                                                4.0,
                                                Stroke::new(1.6_f32, graph_blue),
                                            );
                                        }

                                        // Right-aligned copy icon (on hover) + branch pill
                                        let mut right_edge = rr.right() - 4.0;
                                        let mut copy_clicked = false;
                                        if row_hovered {
                                            let cp_r = Rect::from_center_size(
                                                Pos2::new(right_edge - 9.0, ny),
                                                Vec2::splat(16.0),
                                            );
                                            let cp_resp = ui.interact(
                                                cp_r,
                                                Id::new(("git_cp_hash", &c.hash)),
                                                Sense::click(),
                                            );
                                            if cp_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    cp_r,
                                                    Rounding::same(3.0),
                                                    theme::BG_SELECTED,
                                                );
                                            }
                                            icons::draw_copy_icon(
                                                ui,
                                                cp_r.center(),
                                                if cp_resp.hovered() {
                                                    theme::TEXT_BRIGHT
                                                } else {
                                                    theme::TEXT_PRIMARY
                                                },
                                            );
                                            if cp_resp.on_hover_text("Copy Commit Hash").clicked() {
                                                copy_hash = Some(c.hash.clone());
                                                copy_clicked = true;
                                            }
                                            right_edge -= 22.0;
                                        }
                                        if let Some(first_ref) = c.refs.first() {
                                            let ref_gal = ui.painter().layout_no_wrap(
                                                first_ref.clone(),
                                                FontId::proportional(10.6),
                                                branch_pill_fg,
                                            );
                                            let pill_w = (ref_gal.size().x + 22.0).max(40.0);
                                            let pill_r = Rect::from_min_max(
                                                Pos2::new(right_edge - pill_w, ny - 8.5),
                                                Pos2::new(right_edge, ny + 8.5),
                                            );
                                            ui.painter().rect_filled(
                                                pill_r,
                                                Rounding::same(8.5),
                                                branch_pill_bg,
                                            );
                                            icons::draw_branch_target_icon(
                                                ui,
                                                Pos2::new(pill_r.left() + 9.0, pill_r.center().y),
                                                branch_pill_fg,
                                            );
                                            ui.painter().galley(
                                                Pos2::new(
                                                    pill_r.left() + 17.0,
                                                    pill_r.center().y - ref_gal.size().y * 0.5,
                                                ),
                                                ref_gal,
                                                branch_pill_fg,
                                            );
                                            right_edge = pill_r.left() - 6.0;
                                        }

                                        // Commit message + muted author clipped before branch pill
                                        let text_clip = Rect::from_min_max(
                                            Pos2::new(nx + 10.0, rr.top()),
                                            Pos2::new(right_edge.max(nx + 20.0), rr.bottom()),
                                        )
                                        .intersect(ui.clip_rect());
                                        let msg_gal = ui.painter().layout_no_wrap(
                                            c.message.clone(),
                                            FontId::proportional(11.8),
                                            theme::TEXT_BRIGHT,
                                        );
                                        let msg_w = msg_gal.size().x;
                                        ui.painter().with_clip_rect(text_clip).galley(
                                            Pos2::new(
                                                nx + 11.0,
                                                ny - msg_gal.size().y * 0.5,
                                            ),
                                            msg_gal,
                                            theme::TEXT_BRIGHT,
                                        );
                                        if !c.author.is_empty() {
                                            ui.painter().with_clip_rect(text_clip).text(
                                                Pos2::new(nx + 18.0 + msg_w, ny),
                                                Align2::LEFT_CENTER,
                                                &c.author,
                                                FontId::proportional(11.2),
                                                if row_hovered {
                                                    theme::TEXT_PRIMARY
                                                } else {
                                                    theme::TEXT_MUTED
                                                },
                                            );
                                        }

                                        let row_clicked = resp.clicked();

                                        // Rich VS Code-style commit hover tooltip card
                                        let tip_author = c.author.clone();
                                        let tip_rel = c.rel_time.clone();
                                        let tip_date = c.full_date.clone();
                                        let tip_msg = c.message.clone();
                                        let tip_stat = c.stat.clone();
                                        let tip_refs = c.refs.clone();
                                        let tip_hash = c.hash.clone();
                                        let resp = resp.on_hover_ui(|ui| {
                                            ui.set_min_width(250.0);
                                            ui.set_max_width(360.0);
                                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

                                            ui.horizontal_wrapped(|ui| {
                                                let (ir, _) = ui.allocate_exact_size(
                                                    Vec2::splat(13.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_user_icon(
                                                    ui,
                                                    ir.center(),
                                                    theme::TEXT_MUTED,
                                                );
                                                ui.label(
                                                    RichText::new(format!("{tip_author},"))
                                                        .size(11.6)
                                                        .strong()
                                                        .color(graph_blue),
                                                );
                                                let (cr, _) = ui.allocate_exact_size(
                                                    Vec2::splat(12.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_clock_icon(
                                                    ui,
                                                    cr.center(),
                                                    theme::TEXT_MUTED,
                                                );
                                                let when = if tip_date.is_empty() {
                                                    tip_rel.clone()
                                                } else {
                                                    format!("{tip_rel} ({tip_date})")
                                                };
                                                ui.label(
                                                    RichText::new(when)
                                                        .size(11.2)
                                                        .color(theme::TEXT_PRIMARY),
                                                );
                                            });
                                            ui.label(
                                                RichText::new(&tip_msg)
                                                    .size(11.8)
                                                    .color(theme::TEXT_BRIGHT),
                                            );
                                            if !tip_stat.is_empty() {
                                                ui.separator();
                                                ui.horizontal_wrapped(|ui| {
                                                    for (si, seg) in
                                                        tip_stat.split(", ").enumerate()
                                                    {
                                                        if si > 0 {
                                                            ui.label(
                                                                RichText::new(",")
                                                                    .size(11.2)
                                                                    .color(theme::TEXT_MUTED),
                                                            );
                                                        }
                                                        let col = if seg.contains("insertion") {
                                                            theme::ACCENT_GREEN
                                                        } else if seg.contains("deletion") {
                                                            theme::ACCENT_RED
                                                        } else {
                                                            theme::TEXT_PRIMARY
                                                        };
                                                        ui.label(
                                                            RichText::new(seg)
                                                                .size(11.2)
                                                                .color(col),
                                                        );
                                                    }
                                                });
                                            }
                                            if !tip_refs.is_empty() {
                                                ui.separator();
                                                ui.horizontal_wrapped(|ui| {
                                                    for rf in &tip_refs {
                                                        let g = ui.painter().layout_no_wrap(
                                                            rf.clone(),
                                                            FontId::proportional(10.6),
                                                            branch_pill_fg,
                                                        );
                                                        let pw = (g.size().x + 22.0).max(40.0);
                                                        let (pr, _) = ui.allocate_exact_size(
                                                            Vec2::new(pw, 17.5),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().rect_filled(
                                                            pr,
                                                            Rounding::same(8.5),
                                                            branch_pill_bg,
                                                        );
                                                        icons::draw_branch_target_icon(
                                                            ui,
                                                            Pos2::new(pr.left() + 9.0, pr.center().y),
                                                            branch_pill_fg,
                                                        );
                                                        ui.painter().galley(
                                                            Pos2::new(
                                                                pr.left() + 17.0,
                                                                pr.center().y - g.size().y * 0.5,
                                                            ),
                                                            g,
                                                            branch_pill_fg,
                                                        );
                                                    }
                                                });
                                            }
                                            ui.separator();
                                            ui.horizontal(|ui| {
                                                let (cm_r, _) = ui.allocate_exact_size(
                                                    Vec2::splat(13.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_commit_icon(
                                                    ui,
                                                    cm_r.center(),
                                                    graph_blue,
                                                );
                                                ui.label(
                                                    RichText::new(&tip_hash)
                                                        .size(11.4)
                                                        .monospace()
                                                        .color(graph_blue),
                                                );
                                                let (cpr, _) = ui.allocate_exact_size(
                                                    Vec2::splat(12.0),
                                                    Sense::hover(),
                                                );
                                                icons::draw_copy_icon(
                                                    ui,
                                                    cpr.center(),
                                                    theme::TEXT_MUTED,
                                                );
                                            });
                                        });
                                        resp.context_menu(|ui| {
                                            ui.set_min_width(140.0);
                                            if ui
                                                .button(if is_expanded {
                                                    "Collapse Files"
                                                } else {
                                                    "Show Changed Files"
                                                })
                                                .clicked()
                                            {
                                                toggle_commit = Some(c.hash.clone());
                                                ui.close_menu();
                                            }
                                            if ui.button("Copy Commit Hash").clicked() {
                                                copy_hash = Some(c.hash.clone());
                                                ui.close_menu();
                                            }
                                        });

                                        if row_clicked && !copy_clicked {
                                            toggle_commit = Some(c.hash.clone());
                                        }

                                        // Expanded changed files underneath commit (with vertical guide line)
                                        if is_expanded {
                                            for (fstat, fpath) in &c.files {
                                                let fp = root.join(fpath);
                                                let fname = fp
                                                    .file_name()
                                                    .map(|n| n.to_string_lossy().to_string())
                                                    .unwrap_or_else(|| fpath.clone());
                                                let parent = fp
                                                    .parent()
                                                    .and_then(|pr| pr.strip_prefix(&root).ok())
                                                    .map(|pr| pr.to_string_lossy().to_string())
                                                    .unwrap_or_default();
                                                let (fr, fresp) = ui.allocate_exact_size(
                                                    Vec2::new(row_w, 21.0),
                                                    Sense::click(),
                                                );
                                                let fx_line = fr.left() + lane_x_offset;
                                                if has_next {
                                                    ui.painter().line_segment(
                                                        [
                                                            Pos2::new(fx_line, fr.top()),
                                                            Pos2::new(fx_line, fr.bottom()),
                                                        ],
                                                        Stroke::new(1.5_f32, graph_blue),
                                                    );
                                                } else {
                                                    ui.painter().line_segment(
                                                        [
                                                            Pos2::new(fx_line, fr.top()),
                                                            Pos2::new(fx_line, fr.bottom()),
                                                        ],
                                                        Stroke::new(1.0_f32, theme::BORDER_STRONG),
                                                    );
                                                }
                                                if fresp.hovered() {
                                                    ui.painter().rect_filled(
                                                        Rect::from_min_max(
                                                            Pos2::new(fx_line + 4.0, fr.top()),
                                                            fr.right_bottom(),
                                                        ),
                                                        Rounding::same(3.0),
                                                        theme::BG_HOVER,
                                                    );
                                                    ctx.set_cursor_icon(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                }
                                                icons::draw_file_type_icon(
                                                    ui,
                                                    Pos2::new(fx_line + 14.0, fr.center().y),
                                                    &fp,
                                                );
                                                let f_clip = Rect::from_min_max(
                                                    Pos2::new(fx_line + 23.0, fr.top()),
                                                    Pos2::new(
                                                        (fr.right() - 22.0).max(fx_line + 30.0),
                                                        fr.bottom(),
                                                    ),
                                                )
                                                .intersect(ui.clip_rect());
                                                let ng = ui.painter().layout_no_wrap(
                                                    fname.clone(),
                                                    FontId::proportional(11.8),
                                                    theme::TEXT_PRIMARY,
                                                );
                                                let nw = ng.size().x;
                                                ui.painter().with_clip_rect(f_clip).galley(
                                                    Pos2::new(
                                                        fx_line + 25.0,
                                                        fr.center().y - ng.size().y * 0.5,
                                                    ),
                                                    ng,
                                                    theme::TEXT_PRIMARY,
                                                );
                                                if !parent.is_empty() {
                                                    ui.painter().with_clip_rect(f_clip).text(
                                                        Pos2::new(fx_line + 31.0 + nw, fr.center().y),
                                                        Align2::LEFT_CENTER,
                                                        &parent,
                                                        FontId::proportional(10.6),
                                                        theme::TEXT_DIM,
                                                    );
                                                }
                                                let scol = match fstat.as_str() {
                                                    "A" => theme::ACCENT_GREEN,
                                                    "M" => theme::ACCENT_YELLOW,
                                                    "D" => theme::ACCENT_RED,
                                                    "R" => theme::ACCENT_BLUE,
                                                    _ => theme::TEXT_MUTED,
                                                };
                                                ui.painter().text(
                                                    Pos2::new(fr.right() - 8.0, fr.center().y),
                                                    Align2::CENTER_CENTER,
                                                    fstat,
                                                    FontId::proportional(10.8),
                                                    scol,
                                                );
                                                if fresp.clicked() {
                                                    open_commit_diff = Some((
                                                        c.hash.clone(),
                                                        fpath.clone(),
                                                        fstat.clone(),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                }
                            });
                    });

                if let Some(h) = toggle_commit {
                    if !self.git.expanded_commits.remove(&h) {
                        self.git.expanded_commits.insert(h);
                    }
                }
                if let Some(h) = copy_hash {
                    ctx.copy_text(h.clone());
                    self.show_toast(format!("Copied commit {h}"));
                }
                if let Some((h, f, st)) = open_commit_diff {
                    self.open_commit_file_diff(ctx, h, f, st);
                }
            }
        });
    }

}
