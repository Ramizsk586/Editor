use crate::app::ui::icons;
use crate::app::editor::languages::syntax;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align, Color32, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, Vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::app::agent::types::*;
use crate::app::agent::tools::*;
use crate::app::agent::ui::*;
pub(in crate::app::agent) fn group_action_verb(tools: &[ToolCallItem]) -> &'static str {
    if tools.iter().any(|t| t.status == ToolStatus::Running) {
        "Performing"
    } else if tools.iter().any(|t| t.status == ToolStatus::Generating) {
        "Generating"
    } else if tools
        .iter()
        .any(|t| t.status == ToolStatus::PendingApproval)
    {
        "Pending"
    } else if tools.iter().any(|t| t.status == ToolStatus::Done) {
        "Performed"
    } else {
        "Attempted"
    }
}

pub(in crate::app::agent) fn format_elapsed(secs: f32) -> String {
    if secs < 60.0 {
        format!("{secs:.1}s")
    } else {
        let s = secs.round() as u32;
        format!("{}m {}s", s / 60, s % 60)
    }
}

pub(in crate::app::agent) fn parse_grep_hit(line: &str) -> Option<(&str, usize, &str)> {
    let start_scan = if line.as_bytes().get(1) == Some(&b':') { 2 } else { 0 };
    let first_colon = line[start_scan..].find(':')? + start_scan;
    let rest = &line[first_colon + 1..];
    let second_colon = rest.find(':')?;
    let line_no: usize = rest[..second_colon].trim().parse().ok()?;
    let snippet = rest[second_colon + 1..].trim_start();
    Some((&line[..first_colon], line_no, snippet))
}

pub(in crate::app::agent) fn draw_diff_lines(ui: &mut egui::Ui, text: &str, pal: &theme::Palette) {
    let add_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(34, 197, 94, 28)
    } else {
        Color32::from_rgba_unmultiplied(34, 197, 94, 34)
    };
    let del_bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(239, 68, 68, 28)
    } else {
        Color32::from_rgba_unmultiplied(239, 68, 68, 34)
    };
    for line in text.lines().take(250) {
        let (fg, bg) = if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff --git") || line.starts_with("index ") {
            (pal.text_muted, Color32::TRANSPARENT)
        } else if line.starts_with("@@") {
            (theme::ACCENT_BLUE, Color32::TRANSPARENT)
        } else if line.starts_with('+') {
            (theme::ACCENT_GREEN, add_bg)
        } else if line.starts_with('-') {
            (theme::ACCENT_RED, del_bg)
        } else {
            (pal.text_primary, Color32::TRANSPARENT)
        };
        Frame::none()
            .fill(bg)
            .inner_margin(Margin::symmetric(3.0, 0.5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(line).monospace().size(10.0).color(fg));
            });
    }
}

pub(in crate::app::agent) fn tool_display_label(name: &str) -> &str {
    match name {
        "create_new_file" => "Write file",
        "edit_existing_file" | "single_find_and_replace" => "Edit file",
        "create_folder" => "Create directory",
        "delete_file" => "Delete file",
        "delete_folder" => "Delete folder",
        "rename_path" => "Rename path",
        "grep_search" => "Search files",
        "file_glob_search" => "Find files",
        "ls" => "List directory",
        "read_file" | "read_file_range" | "read_currently_open_file" => "Read file",
        "run_terminal_command" => "Run shell command",
        "view_diff" => "View diff",
        "todo_update" => "Update task list",
        other => other,
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::app::agent) fn draw_tool_call_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tc: &mut ToolCallItem,
    msg_id: u64,
    t: f32,
    dt: f32,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    anim_expand: &mut HashMap<u64, f32>,
    last_copied: &mut Option<(CopyTarget, Instant)>,
    action_approve: &mut Option<(u64, u64)>,
    action_reject: &mut Option<(u64, u64)>,
    action_undo: &mut Option<(u64, u64)>,
    pending_actions: &mut Vec<AgentAction>,
) {
    let live_secs = if tc.status == ToolStatus::Running {
        tc.started_at.map(|s| s.elapsed().as_secs_f32())
    } else {
        tc.elapsed_secs
    };
    let (state_lbl, state_col) = match tc.status {
        ToolStatus::Generating => ("Preparing".to_string(), pal.text_muted),
        ToolStatus::PendingApproval => ("Approval requested".to_string(), theme::ACCENT_YELLOW),
        ToolStatus::Running => (
            live_secs
                .map(|s| format!("Running {}", format_elapsed(s)))
                .unwrap_or_else(|| "Running".to_string()),
            pal.text_muted,
        ),
        ToolStatus::Done => (
            live_secs
                .filter(|s| *s >= 0.2)
                .map(|s| format!("Completed · {}", format_elapsed(s)))
                .unwrap_or_else(|| "Completed".to_string()),
            pal.text_dim,
        ),
        ToolStatus::Errored => ("Failed".to_string(), theme::ACCENT_RED),
        ToolStatus::Canceled => ("Denied".to_string(), pal.text_dim),
    };
    let card_border = match tc.status {
        ToolStatus::PendingApproval => blend_alpha(theme::ACCENT_YELLOW, 0.55),
        ToolStatus::Errored => blend_alpha(theme::ACCENT_RED, 0.48),
        _ => blend_alpha(pal.border, 0.55),
    };
    let can_expand = !tc.output.is_empty() || tc.status == ToolStatus::PendingApproval;
    let expand_key = tc.id.wrapping_mul(43) ^ 19;
    let open_t = animate_terax_reveal(ctx, anim_expand, expand_key, tc.expanded && can_expand, dt);
    let icon_col = if tc.status == ToolStatus::Errored
        || (tc.status == ToolStatus::PendingApproval
            && matches!(tc.name.as_str(), "delete_folder" | "delete_file"))
    {
        theme::ACCENT_RED
    } else {
        pal.text_muted
    };

    let _fr = Frame::none()
        .fill(blend_alpha(pal.bg_input, 0.62))
        .stroke(Stroke::new(0.8_f32, card_border))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .outer_margin(Margin::symmetric(0.0, 2.0))
        .show(ui, |ui| {
            let full_w = ui.available_width();
            ui.set_width(full_w);
            // Strictly split header into non-overlapping left & right rects so long
            // commands/paths NEVER collide with Reject/Accept or Running status text.
            let right_w = if tc.status == ToolStatus::PendingApproval {
                108.0_f32
            } else if matches!(tc.status, ToolStatus::Generating | ToolStatus::Running) {
                104.0_f32
            } else if tc.undo.is_some() {
                114.0_f32
            } else {
                84.0_f32
            }
            .min((full_w * 0.48).max(76.0));
            let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, 20.0), Sense::hover());
            let left_max_x = (hdr_rect.right() - right_w - 6.0).max(hdr_rect.left() + 40.0);
            let left_rect = Rect::from_min_max(hdr_rect.min, Pos2::new(left_max_x, hdr_rect.bottom()));
            let right_rect = Rect::from_min_max(Pos2::new(left_max_x + 6.0, hdr_rect.top()), hdr_rect.max);

            // Register row toggle BEFORE nested widgets so child buttons (file chip, command pill)
            // receive click hit-test priority instead of being swallowed by the row overlay.
            let row = ui.interact(
                left_rect,
                Id::new(("tool_row_toggle", msg_id, tc.id)),
                Sense::click(),
            );
            let mut child_clicked = false;

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                    if can_expand {
                        let (cr, _) = ui.allocate_exact_size(Vec2::new(10.0, 12.0), Sense::hover());
                        draw_rotating_chevron(ui, cr.center(), open_t, pal.text_dim);
                    } else if matches!(tc.status, ToolStatus::Generating | ToolStatus::Running) {
                        let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 12.0), Sense::hover());
                        draw_spinner(ui, sr.center(), 4.0, pal.text_muted, t);
                    }

                    let (tr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                    draw_tool_kind_icon(ui, tr.center(), &tc.name, icon_col);

                    ui.label(
                        RichText::new(tool_display_label(&tc.name))
                            .size(10.5)
                            .color(pal.text_primary),
                    );

                    // Target chip (clamped cleanly inside left_rect)
                    let rem_w = (left_rect.right() - ui.cursor().left() - 4.0).max(0.0);
                    if rem_w > 24.0 {
                        if tc.name == "rename_path" {
                            let o = tc.args.get("old_path").map(|s| s.as_str()).unwrap_or("");
                            let n = tc.args.get("new_path").map(|s| s.as_str()).unwrap_or("");
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("{o} -> {n}"))
                                        .size(9.8)
                                        .monospace()
                                        .color(accent),
                                )
                                .truncate(),
                            );
                        } else if let Some(tp) = tc.target_path.clone() {
                            let label_s = make_rel(&tp, root);
                            let clickable = !tc.target_is_dir && tc.target_exists;
                            let chip = ui
                                .horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    let (fr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                    if tc.target_is_dir {
                                        icons::draw_folder_icon(ui, fr.center(), accent);
                                    } else {
                                        icons::draw_file_type_icon(ui, fr.center(), &tp);
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&label_s).size(10.0).color(
                                                if clickable || tc.target_is_dir {
                                                    accent
                                                } else {
                                                    pal.text_dim
                                                },
                                            ),
                                        )
                                        .truncate(),
                                    );
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_text(if tc.target_is_dir {
                                    "Folder path (click to copy)"
                                } else if !tc.target_exists {
                                    "File not on disk"
                                } else {
                                    "Open file"
                                });
                            if chip.clicked() {
                                child_clicked = true;
                                if clickable {
                                    pending_actions.push(AgentAction::OpenFile(tp));
                                } else if tc.target_is_dir {
                                    ui.ctx().copy_text(tp.to_string_lossy().to_string());
                                }
                            }
                        } else if tc.name == "ls" {
                            ui.label(RichText::new(".").size(10.0).monospace().color(accent));
                        }

                        if tc.name == "grep_search" {
                            if let Some(q) = tc.args.get("query") {
                                let max_q = ((rem_w - 16.0) / 6.0).floor().max(4.0) as usize;
                                Frame::none()
                                    .fill(pal.bg_hover)
                                    .rounding(Rounding::same(3.5))
                                    .inner_margin(Margin::symmetric(4.0, 0.5))
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!("\"{}\"", clip_chars(q, max_q)))
                                                    .size(9.5)
                                                    .monospace()
                                                    .color(pal.text_primary),
                                            )
                                            .truncate(),
                                        );
                                    });
                            }
                        }

                        if tc.name == "run_terminal_command" {
                            let full_cmd = tc
                                .args
                                .get("command")
                                .map(String::as_str)
                                .unwrap_or(&tc.summary);
                            let avail_cmd_w = (left_rect.right() - ui.cursor().left() - 6.0).max(0.0);
                            if avail_cmd_w > 28.0 {
                                let max_chars = ((avail_cmd_w - 10.0) / 5.7).floor().max(4.0) as usize;
                                let shown = clip_chars(full_cmd, max_chars);
                                let popup_id = ui.make_persistent_id(("tool_cmd_popup", msg_id, tc.id));
                                let resp = ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(shown)
                                                .size(9.5)
                                                .monospace()
                                                .color(pal.text_muted),
                                        )
                                        .fill(pal.bg_hover)
                                        .rounding(Rounding::same(3.5))
                                        .stroke(Stroke::NONE)
                                        .min_size(Vec2::new(0.0, 16.0))
                                        .truncate(),
                                    )
                                    .on_hover_text("Click to view full command");
                                if resp.clicked() {
                                    child_clicked = true;
                                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                                }
                                egui::popup_below_widget(
                                    ui,
                                    popup_id,
                                    &resp,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        ui.set_max_width(380.0);
                                        ui.label(
                                            RichText::new(full_cmd)
                                                .size(10.6)
                                                .monospace()
                                                .color(pal.text_primary),
                                        );
                                        ui.add_space(4.0);
                                        if small_pill_btn(ui, "Copy command", pal.bg_hover, accent).clicked() {
                                            ui.ctx().copy_text(full_cmd.to_string());
                                        }
                                    },
                                );
                            }
                        }
                    }
                });
            });

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect), |ui| {
                ui.set_clip_rect(right_rect.intersect(ui.clip_rect()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                    if tc.status == ToolStatus::PendingApproval {
                        if small_pill_btn(ui, "Accept", accent, theme::contrast_fg(accent)).clicked() {
                            *action_approve = Some((msg_id, tc.id));
                        }
                        if small_pill_btn(ui, "Reject", pal.bg_hover, pal.text_primary).clicked() {
                            *action_reject = Some((msg_id, tc.id));
                        }
                    } else {
                        if matches!(tc.status, ToolStatus::Generating | ToolStatus::Running) {
                            let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                            draw_spinner(ui, sr.center(), 3.8, pal.text_muted, t);
                            draw_shimmer_label(ui, &state_lbl, 9.6, pal.text_muted, pal.text_bright, t);
                        } else {
                            ui.label(RichText::new(&state_lbl).size(9.6).color(state_col));
                        }
                        if let Some(u) = &tc.undo {
                            if !u.undone
                                && small_pill_btn(ui, "Undo", pal.bg_hover, pal.text_primary)
                                    .clicked()
                            {
                                *action_undo = Some((msg_id, tc.id));
                            } else if u.undone {
                                ui.label(RichText::new("Undone").size(9.2).color(pal.text_dim));
                            }
                        }
                    }
                });
            });

            if can_expand && row.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if row.clicked() && can_expand && !child_clicked {
                tc.expanded = !tc.expanded;
            }
            if open_t > 0.015 && can_expand {
                ui.add_space(4.0);
                // Clean hairline divider matching terax-ai ToolRow
                let dw = ui.available_width();
                let (dl, _) = ui.allocate_exact_size(Vec2::new(dw, 1.0), Sense::hover());
                ui.painter().line_segment(
                    [dl.left_center(), dl.right_center()],
                    Stroke::new(0.7_f32, blend_alpha(pal.border, 0.5 * open_t)),
                );
                ui.add_space(3.0);
                let prev_alpha = ui.opacity();
                ui.set_opacity(prev_alpha * open_t);
                // Show pending args preview before approval
                if tc.output.is_empty() && tc.status == ToolStatus::PendingApproval {
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(0.7_f32, pal.border))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 5.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let preview = if let Some(cmd) = tc.args.get("command") {
                                format!("Command:\n{cmd}")
                            } else if let (Some(o), Some(n)) = (tc.args.get("old_string"), tc.args.get("new_string")) {
                                format!("- {}\n+ {}", clip_chars(o, 600), clip_chars(n, 600))
                            } else if let Some(c) = tc.args.get("contents").or_else(|| tc.args.get("content")) {
                                clip_chars(c, 1200)
                            } else {
                                clip_chars(&tc.args_json, 800)
                            };
                            ui.label(
                                RichText::new(preview)
                                    .monospace()
                                    .size(10.0)
                                    .color(pal.text_primary),
                            );
                        });
                } else if tc.status == ToolStatus::Errored {
                    Frame::none()
                        .fill(if pal.is_light {
                            Color32::from_rgb(254, 242, 242)
                        } else {
                            Color32::from_rgb(56, 32, 30)
                        })
                        .stroke(Stroke::new(0.8_f32, theme::ACCENT_RED))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (er, _) = ui.allocate_exact_size(Vec2::new(13.0, 13.0), Sense::hover());
                                icons::draw_error_icon(ui, er.center(), theme::ACCENT_RED);
                                ui.label(
                                    RichText::new(clip_chars(&tc.output, 2000))
                                        .monospace()
                                        .size(10.0)
                                        .color(theme::ACCENT_RED),
                                );
                            });
                        });
                } else {
                    let out_lines = tc.output.lines().count();
                    let out_chars = tc.output.len();
                    let is_copied = last_copied
                        .as_ref()
                        .is_some_and(|(ct, _)| *ct == CopyTarget::ToolOut(msg_id, tc.id));
                    Frame::none()
                        .fill(pal.bg_popup)
                        .stroke(Stroke::new(0.7_f32, pal.border))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{out_lines} ln | {out_chars} ch"))
                                        .size(9.0)
                                        .monospace()
                                        .color(pal.text_dim),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_btn_state(
                                        ui,
                                        if is_copied { AgentIcon::Check } else { AgentIcon::Copy },
                                        if is_copied { "Copied" } else { "Copy output" },
                                        if is_copied { theme::ACCENT_GREEN } else { pal.text_dim },
                                        pal.bg_hover,
                                        false,
                                        accent,
                                    )
                                    .clicked()
                                    {
                                        ui.ctx().copy_text(tc.output.clone());
                                        *last_copied = Some((CopyTarget::ToolOut(msg_id, tc.id), Instant::now()));
                                    }
                                });
                            });
                            ScrollArea::vertical()
                                .id_salt(("tool_out_scroll", msg_id, tc.id))
                                .max_height(240.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| match tc.name.as_str() {
                                    "view_diff" => draw_diff_lines(ui, &tc.output, pal),
                                    "grep_search" => {
                                        for line in tc.output.lines().take(100) {
                                            if let Some((rel, ln, snip)) = parse_grep_hit(line) {
                                                let abs = resolve_path(rel, root);
                                                let r = ui
                                                    .horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                                        let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                        icons::draw_file_type_icon(ui, ir.center(), &abs);
                                                        ui.label(RichText::new(rel).monospace().size(9.8).color(accent));
                                                        ui.label(RichText::new(format!(":{ln}")).monospace().size(9.8).color(theme::ACCENT_YELLOW));
                                                        ui.add(egui::Label::new(RichText::new(snip).monospace().size(9.6).color(pal.text_primary)).truncate());
                                                    })
                                                    .response
                                                    .interact(Sense::click())
                                                    .on_hover_text(format!("Jump to {rel}:{ln}"));
                                                if r.clicked() {
                                                    pending_actions.push(AgentAction::OpenFileAtLine(abs, ln));
                                                }
                                            } else {
                                                ui.label(RichText::new(line).monospace().size(10.0).color(pal.text_muted));
                                            }
                                        }
                                    }
                                    "ls" => {
                                        let base = tc.target_path.as_deref().or(root);
                                        for line in tc.output.lines().take(120) {
                                            let is_dir = line.ends_with('/');
                                            let clean = line.trim_end_matches('/');
                                            let abs = resolve_path(clean, base);
                                            let r = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                                    let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    if is_dir {
                                                        icons::draw_folder_icon(ui, ir.center(), accent);
                                                    } else {
                                                        icons::draw_file_type_icon(ui, ir.center(), &abs);
                                                    }
                                                    ui.label(RichText::new(line).monospace().size(9.9).color(if is_dir { pal.text_primary } else { accent }));
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if r.clicked() && !is_dir {
                                                pending_actions.push(AgentAction::OpenFile(abs));
                                            }
                                        }
                                    }
                                    "file_glob_search" => {
                                        for line in tc.output.lines().take(120) {
                                            if line == "No matching files found." {
                                                ui.label(RichText::new(line).size(10.0).color(pal.text_dim));
                                                continue;
                                            }
                                            let abs = resolve_path(line, root);
                                            let r = ui
                                                .horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                                    let (ir, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                                    icons::draw_file_type_icon(ui, ir.center(), &abs);
                                                    ui.label(RichText::new(line).monospace().size(9.9).color(accent));
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if r.clicked() {
                                                pending_actions.push(AgentAction::OpenFile(abs));
                                            }
                                        }
                                    }
                                    "read_file" | "read_file_range" | "read_currently_open_file" => {
                                        let code_path = tc
                                            .target_path
                                            .clone()
                                            .unwrap_or_else(|| PathBuf::from("file.txt"));
                                        let job = syntax::highlight_code_for(
                                            &code_path,
                                            &clip_chars(&tc.output, 3500),
                                            10.0,
                                            f32::INFINITY,
                                        );
                                        ScrollArea::horizontal()
                                            .id_salt(("tool_hl_h", msg_id, tc.id))
                                            .auto_shrink([false, true])
                                            .show(ui, |ui| {
                                                ui.label(job);
                                            });
                                    }
                                    _ => {
                                        let warn_prefix = tc.output.starts_with("Command timed out")
                                            || tc.output.starts_with("Blocked by Strict Workspace Sandbox");
                                        ui.label(
                                            RichText::new(clip_chars(&tc.output, 2500))
                                                .monospace()
                                                .size(10.0)
                                                .color(if warn_prefix {
                                                    theme::ACCENT_YELLOW
                                                } else {
                                                    pal.text_primary
                                                }),
                                        );
                                    }
                                });
                        });
                }
                ui.set_opacity(prev_alpha);
            }
        });
}

pub(in crate::app::agent) fn draw_tool_kind_icon(ui: &egui::Ui, c: Pos2, name: &str, color: Color32) {
    match name {
        "run_terminal_command" => icons::draw_terax_terminal_icon(ui, c, color),
        "grep_search" | "file_glob_search" => icons::draw_terax_filter_icon(ui, c, color),
        "ls" | "create_folder" => icons::draw_terax_folder_add_icon(ui, c, color),
        "delete_folder" | "delete_file" => icons::draw_toolbar_delete(ui, c, color),
        "create_new_file" => icons::draw_terax_file_plus_icon(ui, c, color),
        "edit_existing_file" | "single_find_and_replace" | "read_file" | "read_file_range"
        | "read_currently_open_file" => icons::draw_terax_file_edit_icon(ui, c, color),
        "rename_path" => icons::draw_arrow_right_small(ui, c, color),
        _ => icons::draw_terax_tools_icon(ui, c, color),
    }
}

pub(in crate::app::agent) fn draw_live_tool_pill(
    ui: &mut egui::Ui,
    label: &str,
    t: f32,
    pal: &theme::Palette,
    _accent: Color32,
) {
    Frame::none()
        .fill(blend_alpha(pal.bg_input, 0.62))
        .stroke(Stroke::new(0.8_f32, blend_alpha(pal.border, 0.55)))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .outer_margin(Margin::symmetric(0.0, 2.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                draw_spinner(ui, sr.center(), 4.0, pal.text_muted, t);
                draw_shimmer_label(ui, label, 10.6, pal.text_muted, pal.text_bright, t);
            });
        });
}

