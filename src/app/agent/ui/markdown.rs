use crate::app::ui::icons;
use crate::app::editor::languages::syntax;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Frame, Layout, Margin, Pos2, RichText,
    Rounding, ScrollArea, Sense, Stroke, Vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::app::agent::types::*;
use crate::app::agent::ui::*;
pub(in crate::app::agent) enum MdSpan {
    Text {
        text: String,
        bold: bool,
        italic: bool,
        strike: bool,
    },
    Code(String),
    Link {
        label: String,
        target: String,
    },
}

pub(in crate::app::agent) fn push_md_text(out: &mut Vec<MdSpan>, buf: &mut String, bold: bool, italic: bool, strike: bool) {
    if !buf.is_empty() {
        out.push(MdSpan::Text {
            text: std::mem::take(buf),
            bold,
            italic,
            strike,
        });
    }
}

pub(in crate::app::agent) fn parse_md_spans(input: &str) -> Vec<MdSpan> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut i = 0usize;
    let bytes = input.as_bytes();
    let len = bytes.len();

    while i < len {
        // Inline code: `...` or ``...``
        if bytes[i] == b'`' {
            let mut ticks = 0;
            while i + ticks < len && bytes[i + ticks] == b'`' {
                ticks += 1;
            }
            let delim = &input[i..i + ticks];
            if let Some(rel_end) = input[i + ticks..].find(delim) {
                push_md_text(&mut out, &mut buf, false, false, false);
                let code = &input[i + ticks..i + ticks + rel_end];
                out.push(MdSpan::Code(code.to_string()));
                i += ticks + rel_end + ticks;
                continue;
            }
        }

        // Link: [label](target)
        if bytes[i] == b'[' {
            if let Some(close_br) = input[i + 1..].find(']') {
                let after_br = i + 1 + close_br + 1;
                if bytes.get(after_br) == Some(&b'(') {
                    if let Some(close_paren) = input[after_br + 1..].find(')') {
                        let label = &input[i + 1..i + 1 + close_br];
                        let target = &input[after_br + 1..after_br + 1 + close_paren];
                        if !label.is_empty() && !target.trim().is_empty() {
                            push_md_text(&mut out, &mut buf, false, false, false);
                            out.push(MdSpan::Link {
                                label: label.to_string(),
                                target: target.trim().to_string(),
                            });
                            i = after_br + 1 + close_paren + 1;
                            continue;
                        }
                    }
                }
            }
        }

        // Bold + Italic: ***...***
        if input[i..].starts_with("***") {
            if let Some(rel_end) = input[i + 3..].find("***") {
                if rel_end > 0 {
                    push_md_text(&mut out, &mut buf, false, false, false);
                    out.push(MdSpan::Text {
                        text: input[i + 3..i + 3 + rel_end].to_string(),
                        bold: true,
                        italic: true,
                        strike: false,
                    });
                    i += 3 + rel_end + 3;
                    continue;
                }
            }
        }

        // Bold: **...** or __...__
        if input[i..].starts_with("**") || input[i..].starts_with("__") {
            let delim = &input[i..i + 2];
            if let Some(rel_end) = input[i + 2..].find(delim) {
                if rel_end > 0 && !input[i + 2..].starts_with(' ') {
                    push_md_text(&mut out, &mut buf, false, false, false);
                    let inner = &input[i + 2..i + 2 + rel_end];
                    // Support nested `code` inside **bold**
                    let inner_spans = parse_md_spans(inner);
                    for sp in inner_spans {
                        match sp {
                            MdSpan::Text {
                                text,
                                italic,
                                strike,
                                ..
                            } => out.push(MdSpan::Text {
                                text,
                                bold: true,
                                italic,
                                strike,
                            }),
                            other => out.push(other),
                        }
                    }
                    i += 2 + rel_end + 2;
                    continue;
                }
            }
        }

        // Strikethrough: ~~...~~
        if input[i..].starts_with("~~") {
            if let Some(rel_end) = input[i + 2..].find("~~") {
                if rel_end > 0 {
                    push_md_text(&mut out, &mut buf, false, false, false);
                    out.push(MdSpan::Text {
                        text: input[i + 2..i + 2 + rel_end].to_string(),
                        bold: false,
                        italic: false,
                        strike: true,
                    });
                    i += 2 + rel_end + 2;
                    continue;
                }
            }
        }

        // Italic: *...* or word-bounded _..._
        if bytes[i] == b'*' || bytes[i] == b'_' {
            let ch = bytes[i] as char;
            let prev_is_word = if i == 0 {
                false
            } else {
                input[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric())
            };
            let next_is_space = input[i + 1..].starts_with(' ') || input[i + 1..].is_empty();
            if !(ch == '_' && prev_is_word) && !next_is_space {
                if let Some(rel_end) = input[i + 1..].find(ch) {
                    let after_pos = i + 1 + rel_end + 1;
                    let next_after_is_word = input[after_pos..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphanumeric());
                    let inner = &input[i + 1..i + 1 + rel_end];
                    if rel_end > 0 && !inner.ends_with(' ') && !(ch == '_' && next_after_is_word) {
                        push_md_text(&mut out, &mut buf, false, false, false);
                        out.push(MdSpan::Text {
                            text: inner.to_string(),
                            bold: false,
                            italic: true,
                            strike: false,
                        });
                        i = after_pos;
                        continue;
                    }
                }
            }
        }

        let ch = input[i..].chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }

    push_md_text(&mut out, &mut buf, false, false, false);
    out
}

pub(in crate::app::agent) fn resolve_md_file_target_cached(
    raw: &str,
    root: Option<&Path>,
    cache: &mut HashMap<String, Option<PathBuf>>,
) -> Option<PathBuf> {
    if let Some(hit) = cache.get(raw) {
        return hit.clone();
    }
    let resolved = resolve_md_file_target(raw, root);
    if cache.len() > 256 {
        cache.clear();
    }
    cache.insert(raw.to_string(), resolved.clone());
    resolved
}

pub(in crate::app::agent) fn resolve_md_file_target(raw: &str, root: Option<&Path>) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed
        .strip_prefix("file:///")
        .or_else(|| trimmed.strip_prefix("file://"))
    {
        let without_frag = rest.split('#').next().unwrap_or(rest);
        let decoded = percent_decode_basic(without_frag);
        let p = PathBuf::from(&decoded);
        return if p.exists() { Some(p) } else { None };
    }
    // Check if an inline code path matches an existing file in the workspace
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('.') {
        if !trimmed.contains(' ')
            && !trimmed.starts_with("http://")
            && !trimmed.starts_with("https://")
        {
            let candidate = PathBuf::from(trimmed);
            if candidate.is_absolute() && candidate.exists() && candidate.is_file() {
                return Some(candidate);
            }
            if let Some(r) = root {
                let joined = r.join(trimmed);
                if joined.exists() && joined.is_file() {
                    return Some(joined);
                }
            }
        }
    }
    None
}

pub(in crate::app::agent) fn percent_decode_basic(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub(in crate::app::agent) fn render_md_inline(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    base_color: Color32,
    force_bold: bool,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    file_cache: &mut HashMap<String, Option<PathBuf>>,
    actions: &mut Vec<AgentAction>,
) {
    let spans = parse_md_spans(text);
    if spans.is_empty() {
        return;
    }

    let code_bg = if pal.is_light {
        Color32::from_rgb(230, 235, 242)
    } else {
        Color32::from_rgb(40, 42, 38)
    };
    let code_fg = if pal.is_light {
        Color32::from_rgb(30, 41, 59)
    } else {
        Color32::from_rgb(218, 224, 216)
    };
    let link_fg = if pal.is_light {
        Color32::from_rgb(29, 78, 216)
    } else {
        accent
    };

    let resolved_targets: Vec<Option<PathBuf>> = spans
        .iter()
        .map(|sp| match sp {
            MdSpan::Code(c) => resolve_md_file_target_cached(c, root, file_cache),
            MdSpan::Link { target, .. } => resolve_md_file_target_cached(target, root, file_cache),
            _ => None,
        })
        .collect();
    let has_interactive = spans
        .iter()
        .enumerate()
        .any(|(i, sp)| matches!(sp, MdSpan::Link { .. }) || resolved_targets[i].is_some());

    if !has_interactive {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width().max(20.0);
        for sp in spans {
            match sp {
                MdSpan::Text {
                    text,
                    bold,
                    italic,
                    strike,
                } => {
                    let is_bold = bold || force_bold;
                    let col = if is_bold { pal.text_bright } else { base_color };
                    let mut fmt = egui::TextFormat {
                        font_id: FontId::new(size, FontFamily::Proportional),
                        color: col,
                        italics: italic,
                        ..Default::default()
                    };
                    if strike {
                        fmt.strikethrough = Stroke::new(1.0_f32, col);
                    }
                    job.append(&text, 0.0, fmt);
                }
                MdSpan::Code(code) => {
                    let fmt = egui::TextFormat {
                        font_id: FontId::new((size - 0.8).max(10.0), FontFamily::Monospace),
                        color: code_fg,
                        background: code_bg,
                        ..Default::default()
                    };
                    job.append(&format!(" {code} "), 0.0, fmt);
                }
                MdSpan::Link { label, .. } => {
                    let fmt = egui::TextFormat {
                        font_id: FontId::new(size, FontFamily::Proportional),
                        color: link_fg,
                        underline: Stroke::new(0.8_f32, link_fg),
                        ..Default::default()
                    };
                    job.append(&label, 0.0, fmt);
                }
            }
        }
        ui.label(job);
        return;
    }

    // Interactive path: wraps text chunks, inline code pills, and clickable file/web links.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
        for (i, sp) in spans.into_iter().enumerate() {
            match sp {
                MdSpan::Text {
                    text,
                    bold,
                    italic,
                    strike,
                } => {
                    let is_bold = bold || force_bold;
                    let col = if is_bold { pal.text_bright } else { base_color };
                    let mut rt = RichText::new(text).size(size).color(col);
                    if is_bold {
                        rt = rt.strong();
                    }
                    if italic {
                        rt = rt.italics();
                    }
                    if strike {
                        rt = rt.strikethrough();
                    }
                    ui.label(rt);
                }
                MdSpan::Code(code) => {
                    if let Some(fp) = resolved_targets[i].clone() {
                        let resp = Frame::none()
                            .fill(code_bg)
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(5.0, 1.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                    let (ir, _) = ui
                                        .allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
                                    icons::draw_file_type_icon(ui, ir.center(), &fp);
                                    ui.label(
                                        RichText::new(&code)
                                            .size((size - 0.8).max(10.0))
                                            .monospace()
                                            .color(link_fg),
                                    );
                                });
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_text(format!("Open {}", fp.display()));
                        if resp.clicked() {
                            actions.push(AgentAction::OpenFile(fp));
                        }
                    } else {
                        Frame::none()
                            .fill(code_bg)
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(4.5, 1.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&code)
                                        .size((size - 0.8).max(10.0))
                                        .monospace()
                                        .color(code_fg),
                                );
                            });
                    }
                }
                MdSpan::Link { label, target } => {
                    if let Some(fp) = resolved_targets[i].clone() {
                        let resp = ui
                            .horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::new(11.5, 11.5), Sense::hover());
                                icons::draw_file_type_icon(ui, ir.center(), &fp);
                                ui.label(RichText::new(&label).size(size).color(link_fg));
                            })
                            .response
                            .interact(Sense::click())
                            .on_hover_text(format!("Open {}", fp.display()));
                        if resp.clicked() {
                            actions.push(AgentAction::OpenFile(fp));
                        }
                    } else {
                        let resp = ui
                            .add(
                                egui::Label::new(
                                    RichText::new(&label).size(size).color(link_fg).underline(),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_text(&target);
                        if resp.clicked()
                            && (target.starts_with("http://") || target.starts_with("https://"))
                        {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(target));
                        }
                    }
                }
            }
        }
    });
}

pub(in crate::app::agent) fn parse_ordered_list_item(trimmed: &str) -> Option<(&str, &str)> {
    let dot_pos = trimmed.find(". ")?;
    let num = &trimmed[..dot_pos];
    if !num.is_empty() && num.len() <= 4 && num.bytes().all(|b| b.is_ascii_digit()) {
        Some((num, &trimmed[dot_pos + 2..]))
    } else {
        None
    }
}

pub(in crate::app::agent) fn is_md_hr(trimmed: &str) -> bool {
    let mut count = 0usize;
    let mut kind = 0u8;
    for b in trimmed.bytes() {
        if b == b' ' {
            continue;
        }
        if !matches!(b, b'-' | b'*' | b'_') || (kind != 0 && kind != b) {
            return false;
        }
        kind = b;
        count += 1;
    }
    count >= 3
}

pub(in crate::app::agent) fn is_table_sep(line: &str) -> bool {
    let t = line.trim();
    if !t.contains('|') || !t.contains('-') {
        return false;
    }
    let inner = t.trim_matches('|').trim();
    !inner.is_empty()
        && inner.split('|').all(|cell| {
            let c = cell.trim().trim_matches(':');
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
}

pub(in crate::app::agent) fn split_table_row(line: &str) -> Vec<&str> {
    let t = line.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').map(|c| c.trim()).collect()
}

#[allow(clippy::too_many_arguments)]
pub(in crate::app::agent) fn draw_inline_markdown(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    pal: &theme::Palette,
    accent: Color32,
    root: Option<&Path>,
    active_file: Option<&Path>,
    block_badges: &HashMap<u64, crate::app::editor::review::BlockBadgeInfo>,
    msg_id: u64,
    t: f32,
    is_streaming_msg: bool,
    last_copied: &mut Option<(CopyTarget, Instant)>,
    collapsed_blocks: &mut HashMap<u64, bool>,
    file_cache: &mut HashMap<String, Option<PathBuf>>,
    code_hl_cache: &mut HashMap<(u64, u32, bool), egui::text::LayoutJob>,
) -> Vec<AgentAction> {
    let mut actions = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut idx = 0usize;
    let mut in_code = false;
    let mut in_xml_tool = false;
    let mut code_lang = String::new();
    let mut code_buf = Vec::new();
    let mut block_idx = 0usize;

    while idx < lines.len() {
        let raw = lines[idx];
        let trimmed = raw.trim_start();
        let indent_spaces = raw.len().saturating_sub(trimmed.len());
        let nested_level = (indent_spaces / 2).min(3);

        if !in_code {
            if in_xml_tool {
                if trimmed.contains("</tool_call>") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                    in_xml_tool = false;
                }
                idx += 1;
                continue;
            }
            if trimmed.starts_with("<tool_call>") {
                if trimmed.contains("</tool_call>") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                } else {
                    in_xml_tool = true;
                }
                idx += 1;
                continue;
            }
        }
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_code {
                in_code = true;
                code_lang = rest
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("txt")
                    .to_string();
                code_buf.clear();
            } else {
                let code = code_buf.join("\n");
                if code_lang.eq_ignore_ascii_case("tool") {
                    draw_live_tool_pill(ui, "Calling tool", t, pal, accent);
                } else {
                    let bid = crate::app::editor::review::stable_block_id(msg_id, &code);
                    let copied = last_copied
                        .as_ref()
                        .is_some_and(|(ct, _)| *ct == CopyTarget::CodeBlock(bid));
                    let egui_ctx = ui.ctx().clone();
                    let badge = block_badges.get(&bid);
                    draw_code_block_card(
                        ui,
                        &code,
                        &code_lang,
                        size - 0.8,
                        pal,
                        accent,
                        copied,
                        false,
                        bid,
                        block_idx,
                        active_file,
                        badge,
                        collapsed_blocks,
                        code_hl_cache,
                        || {
                            egui_ctx.copy_text(code.clone());
                            *last_copied = Some((CopyTarget::CodeBlock(bid), Instant::now()));
                        },
                        &mut actions,
                    );
                    block_idx += 1;
                }
                in_code = false;
                code_lang.clear();
                code_buf.clear();
            }
            idx += 1;
            continue;
        }
        if in_code {
            code_buf.push(raw);
            idx += 1;
            continue;
        }

        // Markdown table (stable Grid ID captured BEFORE loop, padded to header len)
        if trimmed.contains('|') && idx + 1 < lines.len() && is_table_sep(lines[idx + 1]) {
            let tbl_start = idx;
            let header = split_table_row(trimmed);
            let col_count = header.len();
            let mut rows = Vec::new();
            idx += 2;
            while idx < lines.len()
                && lines[idx].trim().contains('|')
                && !lines[idx].trim().is_empty()
            {
                rows.push(split_table_row(lines[idx]));
                idx += 1;
            }
            let tbl_border = pal.border;
            let hdr_bg = if pal.is_light {
                Color32::from_rgb(236, 240, 246)
            } else {
                pal.bg_input
            };
            let cell_size = (size - 0.5).max(10.5);
            let outer_w = ui.available_width().max(180.0);
            let col_gap = 10.0_f32;
            let cell_pad_x = 6.0_f32;
            let total_overhead =
                col_gap * col_count.saturating_sub(1) as f32 + cell_pad_x * 2.0 * col_count as f32 + 4.0;
            let avail_cols_w = (outer_w - total_overhead).max(80.0 * col_count.max(1) as f32);

            // Estimate natural width per column from longest content string (rough px/char)
            let char_px = (cell_size * 0.56).max(5.2);
            let mut nat_w: Vec<f32> = (0..col_count)
                .map(|c| {
                    let h_len = header.get(c).map(|s| s.chars().count()).unwrap_or(0);
                    let r_len = rows
                        .iter()
                        .map(|r| r.get(c).map(|s| s.chars().count()).unwrap_or(0))
                        .max()
                        .unwrap_or(0);
                    let chars = h_len.max(r_len);
                    (chars as f32 * char_px + 20.0).clamp(52.0, 520.0)
                })
                .collect();
            let sum_nat: f32 = nat_w.iter().sum();
            let col_widths: Vec<f32> = if col_count == 0 {
                Vec::new()
            } else if sum_nat <= avail_cols_w {
                // Table fits easily: keep natural widths and give any extra slack to the widest column
                let slack = avail_cols_w - sum_nat;
                if let Some((widest_i, _)) = nat_w
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                {
                    nat_w[widest_i] += slack;
                }
                nat_w
            } else {
                // Constrain wide columns so every cell wraps cleanly inside the panel width
                let min_w = (avail_cols_w / col_count as f32).min(110.0).max(52.0);
                let mut fixed = vec![false; col_count];
                let mut widths = vec![0.0_f32; col_count];
                let mut rem_budget = avail_cols_w;
                let max_cap = (avail_cols_w * 0.42).max(160.0);
                // Keep genuinely short columns compact (e.g. file paths, status, small labels)
                for _ in 0..col_count {
                    let mut changed = false;
                    let unfixed_cnt = fixed.iter().filter(|f| !**f).count().max(1);
                    let even_share = (rem_budget / unfixed_cnt as f32).max(min_w);
                    for c in 0..col_count {
                        if !fixed[c] && nat_w[c] <= even_share.min(max_cap) {
                            widths[c] = nat_w[c].max(min_w * 0.75);
                            rem_budget -= widths[c];
                            fixed[c] = true;
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                let rem_sum: f32 = (0..col_count)
                    .filter(|&c| !fixed[c])
                    .map(|c| nat_w[c])
                    .sum::<f32>()
                    .max(1.0);
                for c in 0..col_count {
                    if !fixed[c] {
                        widths[c] = ((nat_w[c] / rem_sum) * rem_budget).max(min_w * 0.75);
                    }
                }
                widths
            };

            // Only allow horizontal scrolling for very wide multi-column tables that still exceed outer_w
            let sum_final: f32 = col_widths.iter().sum::<f32>() + total_overhead;
            let needs_hscroll = sum_final > outer_w + 4.0;
            let mut render_grid = |ui: &mut egui::Ui| {
                egui::Grid::new(("agent_md_tbl", msg_id, tbl_start))
                    .striped(true)
                    .spacing(Vec2::new(col_gap, 5.0))
                    .min_col_width(40.0)
                    .show(ui, |ui| {
                        for (c, h) in header.iter().enumerate() {
                            let cw = col_widths.get(c).copied().unwrap_or(120.0);
                            Frame::none()
                                .fill(hdr_bg)
                                .inner_margin(Margin::symmetric(cell_pad_x, 4.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(cw);
                                    ui.set_max_width(cw);
                                    render_md_inline(
                                        ui,
                                        h,
                                        cell_size,
                                        pal.text_bright,
                                        true,
                                        pal,
                                        accent,
                                        root,
                                        file_cache,
                                        &mut actions,
                                    );
                                });
                        }
                        ui.end_row();
                        for row in &rows {
                            for c in 0..col_count {
                                let cell = row.get(c).copied().unwrap_or("");
                                let cw = col_widths.get(c).copied().unwrap_or(120.0);
                                Frame::none()
                                    .inner_margin(Margin::symmetric(cell_pad_x, 3.0))
                                    .show(ui, |ui| {
                                        ui.set_min_width(cw);
                                        ui.set_max_width(cw);
                                        ui.vertical(|ui| {
                                            ui.set_max_width(cw);
                                            render_md_inline(
                                                ui,
                                                cell,
                                                cell_size,
                                                pal.text_primary,
                                                false,
                                                pal,
                                                accent,
                                                root,
                                                file_cache,
                                                &mut actions,
                                            );
                                        });
                                    });
                            }
                            ui.end_row();
                        }
                    });
            };

            ui.add_space(4.0);
            Frame::none()
                .stroke(Stroke::new(0.8_f32, tbl_border))
                .rounding(Rounding::same(5.0))
                .show(ui, |ui| {
                    if needs_hscroll {
                        ScrollArea::horizontal()
                            .id_salt(("agent_md_tbl_h", msg_id, tbl_start))
                            .auto_shrink([false, true])
                            .show(ui, render_grid);
                    } else {
                        ui.set_max_width(outer_w);
                        render_grid(ui);
                    }
                });
            ui.add_space(4.0);
            continue;
        }

        if let Some(h) = trimmed.strip_prefix("#### ") {
            ui.add_space(4.0);
            render_md_inline(
                ui,
                h,
                size + 0.3,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                file_cache,
                &mut actions,
            );
            ui.add_space(2.0);
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            ui.add_space(6.0);
            render_md_inline(
                ui,
                h,
                size + 0.8,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                file_cache,
                &mut actions,
            );
            ui.add_space(2.0);
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            ui.add_space(7.0);
            render_md_inline(
                ui,
                h,
                size + 1.5,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                file_cache,
                &mut actions,
            );
            ui.add_space(3.0);
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ui.add_space(8.0);
            render_md_inline(
                ui,
                h,
                size + 2.5,
                pal.text_bright,
                true,
                pal,
                accent,
                root,
                file_cache,
                &mut actions,
            );
            ui.add_space(4.0);
        } else if is_md_hr(trimmed) {
            ui.add_space(5.0);
            let w = ui.available_width().max(20.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
            ui.painter().line_segment(
                [r.left_center(), r.right_center()],
                Stroke::new(1.0_f32, pal.border),
            );
            ui.add_space(5.0);
        } else if let Some(quote) = trimmed
            .strip_prefix("> ")
            .or_else(|| (trimmed == ">").then_some(""))
        {
            let q_rect = ui
                .horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        render_md_inline(
                            ui,
                            quote,
                            size,
                            pal.text_muted,
                            false,
                            pal,
                            accent,
                            root,
                            file_cache,
                            &mut actions,
                        );
                    });
                })
                .response
                .rect;
            ui.painter().line_segment(
                [
                    Pos2::new(q_rect.left() + 3.0, q_rect.top() + 1.0),
                    Pos2::new(q_rect.left() + 3.0, q_rect.bottom() - 1.0),
                ],
                Stroke::new(2.2_f32, blend_alpha(accent, 0.7)),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("+ "))
        {
            ui.horizontal(|ui| {
                ui.add_space(4.0 + nested_level as f32 * 12.0);
                let (br, _) = ui.allocate_exact_size(Vec2::new(10.0, size + 2.0), Sense::hover());
                let bc = Pos2::new(br.center().x, br.top() + size * 0.56);
                if nested_level == 0 {
                    ui.painter().circle_filled(bc, 2.0, pal.text_muted);
                } else {
                    ui.painter()
                        .circle_stroke(bc, 2.0, Stroke::new(1.0_f32, pal.text_dim));
                }
                ui.vertical(|ui| {
                    render_md_inline(
                        ui,
                        item,
                        size,
                        pal.text_primary,
                        false,
                        pal,
                        accent,
                        root,
                        file_cache,
                        &mut actions,
                    );
                });
            });
        } else if let Some((num, item)) = parse_ordered_list_item(trimmed) {
            ui.horizontal(|ui| {
                ui.add_space(2.0 + nested_level as f32 * 12.0);
                ui.label(
                    RichText::new(format!("{num}."))
                        .size(size)
                        .color(pal.text_muted),
                );
                ui.vertical(|ui| {
                    render_md_inline(
                        ui,
                        item,
                        size,
                        pal.text_primary,
                        false,
                        pal,
                        accent,
                        root,
                        file_cache,
                        &mut actions,
                    );
                });
            });
        } else if trimmed.is_empty() {
            ui.add_space(5.0);
        } else {
            render_md_inline(
                ui,
                raw,
                size,
                pal.text_primary,
                false,
                pal,
                accent,
                root,
                file_cache,
                &mut actions,
            );
        }

        idx += 1;
    }

    // Unclosed streaming code fence or XML tool call (unified card header prevents flicker!)
    if in_xml_tool {
        draw_live_tool_pill(ui, "Preparing tool call", t, pal, accent);
    }
    if in_code {
        if code_lang.eq_ignore_ascii_case("tool") {
            draw_live_tool_pill(ui, "Preparing tool call", t, pal, accent);
        } else if !code_buf.is_empty() {
            let code = code_buf.join("\n");
            let bid = crate::app::editor::review::stable_block_id(msg_id, &code);
            let egui_ctx = ui.ctx().clone();
            let copied = last_copied
                .as_ref()
                .is_some_and(|(ct, _)| *ct == CopyTarget::CodeBlock(bid));
            draw_code_block_card(
                ui,
                &code,
                &code_lang,
                size - 0.8,
                pal,
                accent,
                copied,
                is_streaming_msg,
                bid,
                block_idx,
                active_file,
                None,
                collapsed_blocks,
                code_hl_cache,
                || {
                    egui_ctx.copy_text(code.clone());
                    *last_copied = Some((CopyTarget::CodeBlock(bid), Instant::now()));
                },
                &mut actions,
            );
        }
    }
    actions
}

#[allow(clippy::too_many_arguments)]
pub(in crate::app::agent) fn draw_code_block_card(
    ui: &mut egui::Ui,
    code: &str,
    lang: &str,
    font_size: f32,
    pal: &theme::Palette,
    accent: Color32,
    copied: bool,
    is_streaming_block: bool,
    block_id: u64,
    block_idx: usize,
    active_file: Option<&Path>,
    badge: Option<&crate::app::editor::review::BlockBadgeInfo>,
    collapsed_blocks: &mut HashMap<u64, bool>,
    code_hl_cache: &mut HashMap<(u64, u32, bool), egui::text::LayoutJob>,
    on_copy: impl FnOnce(),
    actions: &mut Vec<AgentAction>,
) {
    let dummy = lang_to_path(lang);
    let line_count = code.lines().count().max(1);
    let is_tall = line_count > CODE_COLLAPSE_LINES && !is_streaming_block;
    let collapsed = is_tall
        && *collapsed_blocks
            .get(&block_id)
            .unwrap_or(&true);
    let fsize = font_size.max(10.0);
    let code_bg = if pal.is_light {
        Color32::from_rgb(243, 244, 246)
    } else {
        Color32::from_rgb(26, 26, 22)
    };
    let lang_disp = lang.to_ascii_uppercase();

    Frame::none()
        .fill(code_bg)
        .stroke(Stroke::new(0.8_f32, pal.border))
        .rounding(Rounding::same(6.0))
        .outer_margin(Margin::symmetric(0.0, 3.5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Frame::none()
                .fill(pal.bg_input)
                .rounding(Rounding {
                    nw: 6.0,
                    ne: 6.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(Margin::symmetric(8.0, 3.5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                        if is_tall {
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::click());
                            draw_chevron(ui, cr.center(), !collapsed, pal.text_dim);
                            if cresp.clicked() {
                                collapsed_blocks.insert(block_id, !collapsed);
                            }
                        }
                        Frame::none()
                            .fill(pal.bg_hover)
                            .rounding(Rounding::same(3.5))
                            .inner_margin(Margin::symmetric(5.0, 1.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&lang_disp).size(9.0).strong().color(pal.text_muted));
                            });
                        ui.label(
                            RichText::new(format!("{line_count} ln"))
                                .size(9.3)
                                .monospace()
                                .color(pal.text_dim),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                            if !is_streaming_block {
                                if let Some(b) = badge {
                                    let st_col = match b.status {
                                        crate::app::editor::review::BlockApplyStatus::Accepted => theme::ACCENT_GREEN,
                                        crate::app::editor::review::BlockApplyStatus::Rejected => theme::ACCENT_RED,
                                        crate::app::editor::review::BlockApplyStatus::PartlyAccepted => theme::ACCENT_YELLOW,
                                        _ => accent,
                                    };
                                    let lbl = format!(
                                        "{} | {} (+{}/-{})",
                                        b.status.label(),
                                        b.file_name,
                                        b.added,
                                        b.removed
                                    );
                                    if small_pill_btn(ui, &lbl, pal.bg_hover, st_col)
                                        .on_hover_text("Jump to first chunk in review")
                                        .clicked()
                                    {
                                        actions.push(AgentAction::JumpToReview(b.file_path.clone()));
                                    }
                                } else {
                                    let (ar, aresp) = ui.allocate_exact_size(Vec2::new(54.0, 18.0), Sense::click());
                                    ui.painter().rect_filled(ar, Rounding::same(4.0), pal.bg_hover);
                                    icons::draw_edit_pencil_icon(ui, Pos2::new(ar.left() + 10.0, ar.center().y), accent);
                                    ui.painter().text(
                                        Pos2::new(ar.left() + 19.0, ar.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        "Apply",
                                        FontId::proportional(9.8),
                                        accent,
                                    );
                                    if aresp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if aresp.on_hover_text("Apply snippet to active file").clicked() {
                                        if let Some(fp) = active_file {
                                            actions.push(AgentAction::ProposeEdit {
                                                path: fp.to_path_buf(),
                                                proposed: Some(code.to_string()),
                                                is_full_file: false,
                                                block_id: Some(block_id),
                                                label: format!(
                                                    "Apply snippet to {}",
                                                    fp.file_name()
                                                        .and_then(|n| n.to_str())
                                                        .unwrap_or("file")
                                                ),
                                                snapshot_mtime: None,
                                            });
                                        } else {
                                            actions.push(AgentAction::Notify(
                                                "Open a file first to apply code snippet".to_string(),
                                            ));
                                        }
                                    }
                                }
                            }
                            let c_col = if copied {
                                theme::ACCENT_GREEN
                            } else {
                                pal.text_primary
                            };
                            let cw = if copied { 60.0 } else { 50.0 };
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::new(cw, 18.0), Sense::click());
                            ui.painter().rect_filled(cr, Rounding::same(4.0), pal.bg_hover);
                            if copied {
                                icons::draw_check_icon(ui, Pos2::new(cr.left() + 10.0, cr.center().y), c_col);
                            } else {
                                icons::draw_copy_icon(ui, Pos2::new(cr.left() + 10.0, cr.center().y), c_col);
                            }
                            ui.painter().text(
                                Pos2::new(cr.left() + 19.0, cr.center().y),
                                egui::Align2::LEFT_CENTER,
                                if copied { "Copied" } else { "Copy" },
                                FontId::proportional(9.8),
                                c_col,
                            );
                            if cresp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if cresp.clicked() {
                                on_copy();
                            }
                        });
                    });
                });
            let preview_code: String;
            let shown_code = if collapsed {
                preview_code = code
                    .lines()
                    .take(CODE_COLLAPSE_LINES)
                    .collect::<Vec<_>>()
                    .join("\n");
                preview_code.as_str()
            } else {
                code
            };
            let job = if !is_streaming_block && !collapsed {
                let cache_key = (block_id, fsize.to_bits(), pal.is_light);
                if let Some(cached) = code_hl_cache.get(&cache_key) {
                    cached.clone()
                } else {
                    let built = syntax::highlight_code_for(&dummy, shown_code, fsize, f32::INFINITY);
                    if code_hl_cache.len() >= MAX_CODE_HL_CACHE {
                        code_hl_cache.clear();
                    }
                    code_hl_cache.insert(cache_key, built.clone());
                    built
                }
            } else {
                syntax::highlight_code_for(&dummy, shown_code, fsize, f32::INFINITY)
            };
            Frame::none()
                .inner_margin(Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ScrollArea::horizontal()
                        .id_salt(("cb_h", block_id, block_idx))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.label(job);
                        });
                });
            if is_tall {
                let bar_lbl = if collapsed {
                    format!("Show all {line_count} lines (+{} more)", line_count - CODE_COLLAPSE_LINES)
                } else {
                    "Collapse code".to_string()
                };
                let bar_resp = Frame::none()
                    .fill(pal.bg_input)
                    .rounding(Rounding {
                        nw: 0.0,
                        ne: 0.0,
                        sw: 6.0,
                        se: 6.0,
                    })
                    .inner_margin(Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(bar_lbl).size(9.5).color(accent));
                        });
                    })
                    .response
                    .interact(Sense::click());
                if bar_resp.clicked() {
                    collapsed_blocks.insert(block_id, !collapsed);
                }
            }
        });
}

pub(in crate::app::agent) fn lang_to_path(lang: &str) -> PathBuf {
    let ext = match lang.to_ascii_lowercase().as_str() {
        "py" | "python" | "pyi" => "py",
        "c" | "h" => "c",
        "cpp" | "c++" | "cc" | "cxx" | "hpp" | "hh" | "hxx" | "cuda" | "cu" => "cpp",
        "rs" | "rust" => "rs",
        "lua" | "luau" => "lua",
        "js" | "javascript" | "jsx" | "mjs" | "cjs" => "js",
        "ts" | "typescript" | "tsx" | "mts" | "cts" => "ts",
        "java" => "java",
        "rb" | "ruby" | "rake" => "rb",
        "go" | "golang" => "go",
        "cs" | "csharp" | "c#" => "cs",
        "zig" => "zig",
        "asm" | "s" | "nasm" | "assembly" | "x86" => "asm",
        "swift" => "swift",
        "kt" | "kotlin" => "kt",
        "dart" => "dart",
        "php" => "php",
        "sh" | "bash" | "zsh" | "shell" | "fish" => "sh",
        "ps1" | "powershell" | "pwsh" => "ps1",
        "bat" | "cmd" | "batch" => "bat",
        "sql" | "sqlite" | "postgres" | "postgresql" | "mysql" => "sql",
        "scala" => "scala",
        "hs" | "haskell" => "hs",
        "ex" | "exs" | "elixir" => "ex",
        "r" => "r",
        "pl" | "perl" => "pl",
        "glsl" | "hlsl" | "wgsl" | "vert" | "frag" | "shader" => "glsl",
        "css" | "scss" | "sass" | "less" => "css",
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => "html",
        "json" | "jsonc" | "json5" => "json",
        "toml" | "yaml" | "yml" | "ini" | "cfg" | "env" => "toml",
        "md" | "markdown" | "mdx" => "md",
        "dockerfile" | "docker" => "dockerfile",
        "makefile" | "make" | "mk" | "cmake" => "mk",
        "proto" | "protobuf" => "proto",
        "graphql" | "gql" => "graphql",
        "tf" | "terraform" | "hcl" => "tf",
        "nix" => "nix",
        "jl" | "julia" => "jl",
        "nim" => "nim",
        "odin" => "odin",
        "v" | "vlang" => "v",
        "sol" | "solidity" => "sol",
        "f90" | "f95" | "fortran" => "f90",
        "pas" | "pascal" => "pas",
        "matlab" | "m" => "m",
        "objc" | "objective-c" | "mm" => "mm",
        "groovy" | "gradle" => "groovy",
        "clj" | "clojure" => "clj",
        "erl" | "erlang" => "erl",
        "ml" | "ocaml" => "ml",
        "fs" | "fsharp" | "f#" => "fs",
        _ => "txt",
    };
    PathBuf::from(format!("agent.{ext}"))
}

pub(in crate::app::agent) fn is_likely_truncated(content: &str) -> bool {
    let t = content.trim();
    if t.len() < 40 {
        return false;
    }
    !(t.ends_with('.')
        || t.ends_with('?')
        || t.ends_with('!')
        || t.ends_with(':')
        || t.ends_with(';')
        || t.ends_with('}')
        || t.ends_with(')')
        || t.ends_with('"')
        || t.ends_with("```"))
}

