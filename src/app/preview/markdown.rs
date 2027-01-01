use crate::app::editor::languages::syntax;
use crate::app::ui::theme;
use eframe::egui::{
    self, text::LayoutJob, Color32, FontId, Frame, Margin, RichText, Rounding, Stroke, TextFormat,
    Vec2,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static BLOCK_UNSAFE_URLS: AtomicBool = AtomicBool::new(true);

pub fn set_block_unsafe_urls(block: bool) {
    BLOCK_UNSAFE_URLS.store(block, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum MdViewMode {
    #[default]
    Edit,
    Split,
    Preview,
}

fn lang_dummy_path(lang: &str) -> PathBuf {
    let ext = match lang.trim().to_ascii_lowercase().as_str() {
        "py" | "python" | "py3" => "py",
        "rs" | "rust" => "rs",
        "js" | "javascript" | "jsx" | "ts" | "typescript" | "tsx" | "mjs" => "js",
        "json" | "jsonc" => "json",
        "toml" | "yaml" | "yml" | "ini" | "env" => "toml",
        "html" | "htm" | "xml" | "svg" | "css" | "scss" => "html",
        "md" | "markdown" => "md",
        _ => "txt",
    };
    PathBuf::from(format!("preview.{ext}"))
}

fn is_hr_line(t: &str) -> bool {
    if t.len() < 3 {
        return false;
    }
    let ch = t.chars().next().unwrap_or(' ');
    if !matches!(ch, '-' | '*' | '_') {
        return false;
    }
    t.chars().all(|c| c == ch || c == ' ') && t.chars().filter(|&c| c == ch).count() >= 3
}

fn is_table_sep(t: &str) -> bool {
    let s = t.trim_matches('|').trim();
    if s.is_empty() || !s.contains('-') {
        return false;
    }
    s.split('|').all(|cell| {
        let c = cell.trim();
        !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')
    })
}

fn split_table_row(t: &str) -> Vec<String> {
    let mut s = t.trim();
    if let Some(rest) = s.strip_prefix('|') {
        s = rest;
    }
    if let Some(rest) = s.strip_suffix('|') {
        s = rest;
    }
    s.split('|').map(|c| c.trim().to_string()).collect()
}

/// Appends inline-formatted markdown (`**bold**`, `*italic*`, `` `code` ``, `~~strike~~`, `[label](url)`)
/// to a `LayoutJob`, returning any clickable URLs encountered.
fn append_inline(
    job: &mut LayoutJob,
    text: &str,
    size: f32,
    base_color: Color32,
    code_bg: Color32,
    link_color: Color32,
    bold_base: bool,
) -> Vec<(String, String)> {
    let mut links = Vec::new();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    let normal_fmt = |color: Color32, ital: bool, strike: bool, bg: Color32, mono: bool| {
        let font_id = if mono {
            FontId::monospace((size - 0.8).max(9.0))
        } else {
            FontId::proportional(size)
        };
        let mut fmt = TextFormat {
            font_id,
            color,
            italics: ital,
            background: bg,
            ..Default::default()
        };
        if strike {
            fmt.strikethrough = Stroke::new(1.0_f32, color);
        }
        fmt
    };
    let _ = bold_base;

    let mut plain_start = 0;
    let mut no_code_after: Option<usize> = None;
    let mut no_link_after: Option<usize> = None;
    let mut no_bold_after: Option<usize> = None;
    let mut no_strike_after: Option<usize> = None;
    let mut no_italic_after: Option<usize> = None;
    let flush_plain = |job: &mut LayoutJob, start: usize, end: usize| {
        if end > start {
            job.append(
                &text[start..end],
                0.0,
                normal_fmt(base_color, false, false, Color32::TRANSPARENT, false),
            );
        }
    };

    while i < len {
        // Inline code: `...`
        if bytes[i] == b'`' && no_code_after.is_none_or(|p| i < p) {
            if let Some(rel_end) = text[i + 1..].find('`') {
                flush_plain(job, plain_start, i);
                let code = &text[i + 1..i + 1 + rel_end];
                job.append(
                    &format!(" {code} "),
                    0.0,
                    normal_fmt(
                        if theme::palette().is_light {
                            Color32::from_rgb(180, 35, 24)
                        } else {
                            Color32::from_rgb(245, 194, 150)
                        },
                        false,
                        false,
                        code_bg,
                        true,
                    ),
                );
                i += rel_end + 2;
                plain_start = i;
                continue;
            } else {
                no_code_after = Some(i);
            }
        }
        // Link: [label](url)
        if bytes[i] == b'[' && no_link_after.is_none_or(|p| i < p) {
            if let Some(rb) = text[i + 1..].find("](") {
                let url_start = i + 1 + rb + 2;
                if let Some(rp) = text[url_start..].find(')') {
                    flush_plain(job, plain_start, i);
                    let label = &text[i + 1..i + 1 + rb];
                    let url = &text[url_start..url_start + rp];
                    let mut fmt = normal_fmt(link_color, false, false, Color32::TRANSPARENT, false);
                    fmt.underline = Stroke::new(1.0_f32, link_color);
                    job.append(label, 0.0, fmt);
                    links.push((label.to_string(), url.to_string()));
                    i = url_start + rp + 1;
                    plain_start = i;
                    continue;
                } else {
                    no_link_after = Some(i);
                }
            } else {
                no_link_after = Some(i);
            }
        }
        // Bold: **...**
        if bytes[i..].starts_with(b"**") && no_bold_after.is_none_or(|p| i < p) {
            if let Some(rel_end) = text[i + 2..].find("**") {
                if rel_end > 0 {
                    flush_plain(job, plain_start, i);
                    let inner = &text[i + 2..i + 2 + rel_end];
                    // Emulate bold crisply with brighter color & slightly larger size
                    let bright = if theme::palette().is_light {
                        Color32::from_rgb(17, 24, 39)
                    } else {
                        Color32::from_rgb(245, 245, 240)
                    };
                    let fmt = TextFormat {
                        font_id: FontId::proportional(size + 0.35),
                        color: bright,
                        ..Default::default()
                    };
                    job.append(inner, 0.0, fmt);
                    i += rel_end + 4;
                    plain_start = i;
                    continue;
                }
            } else {
                no_bold_after = Some(i);
            }
        }
        // Strikethrough: ~~...~~
        if bytes[i..].starts_with(b"~~") && no_strike_after.is_none_or(|p| i < p) {
            if let Some(rel_end) = text[i + 2..].find("~~") {
                if rel_end > 0 {
                    flush_plain(job, plain_start, i);
                    let inner = &text[i + 2..i + 2 + rel_end];
                    job.append(
                        inner,
                        0.0,
                        normal_fmt(base_color, false, true, Color32::TRANSPARENT, false),
                    );
                    i += rel_end + 4;
                    plain_start = i;
                    continue;
                }
            } else {
                no_strike_after = Some(i);
            }
        }
        // Italic: *...*
        if bytes[i] == b'*' && no_italic_after.is_none_or(|p| i < p) {
            if let Some(rel_end) = text[i + 1..].find('*') {
                if rel_end > 0 && !text[i + 1..].starts_with(' ') {
                    flush_plain(job, plain_start, i);
                    let inner = &text[i + 1..i + 1 + rel_end];
                    job.append(
                        inner,
                        0.0,
                        normal_fmt(base_color, true, false, Color32::TRANSPARENT, false),
                    );
                    i += rel_end + 2;
                    plain_start = i;
                    continue;
                }
            } else {
                no_italic_after = Some(i);
            }
        }
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    flush_plain(job, plain_start, len);
    links
}

fn is_safe_markdown_url(url: &str) -> bool {
    if !BLOCK_UNSAFE_URLS.load(Ordering::Relaxed) {
        return true;
    }
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:")
}

fn render_inline(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    base_color: Color32,
    code_bg: Color32,
    link_color: Color32,
    bold_base: bool,
) {
    let mut job = LayoutJob::default();
    let links = append_inline(
        &mut job, text, size, base_color, code_bg, link_color, bold_base,
    );
    let resp = ui.add(egui::Label::new(job).wrap().selectable(true));
    if !links.is_empty() {
        let safe_links: Vec<&(String, String)> = links
            .iter()
            .filter(|(_, u)| is_safe_markdown_url(u))
            .collect();
        if safe_links.len() == 1 {
            let (l, u) = safe_links[0];
            let resp = resp.on_hover_text(format!("{l}: {u}"));
            if resp.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(u.clone()));
            }
        } else if safe_links.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (l, u) in safe_links {
                    let lbl = if l.is_empty() { u.as_str() } else { l.as_str() };
                    ui.hyperlink_to(egui::RichText::new(lbl).size((size - 1.0).max(9.0)).color(link_color), u);
                }
            });
        }
    }
}

pub fn draw_markdown_preview(ui: &mut egui::Ui, markdown: &str, base_font_size: f32) {
    let pal = theme::palette();
    let text_col = pal.text_primary;
    let heading_col = if pal.is_light {
        Color32::from_rgb(17, 24, 39)
    } else {
        Color32::from_rgb(245, 245, 240)
    };
    let muted_col = pal.text_muted;
    let border_col = pal.border;
    let link_col = if pal.is_light {
        Color32::from_rgb(0, 95, 184)
    } else {
        Color32::from_rgb(86, 156, 214)
    };
    let code_block_bg = if pal.is_light {
        Color32::from_rgb(243, 244, 246)
    } else {
        Color32::from_rgb(28, 28, 24)
    };
    let inline_code_bg = if pal.is_light {
        Color32::from_rgb(229, 231, 235)
    } else {
        Color32::from_rgb(54, 54, 48)
    };
    let quote_bg = if pal.is_light {
        Color32::from_rgb(248, 250, 252)
    } else {
        Color32::from_rgb(36, 36, 31)
    };
    let table_stripe = if pal.is_light {
        Color32::from_rgb(245, 246, 248)
    } else {
        Color32::from_rgb(36, 36, 31)
    };

    let body_size = (base_font_size + 0.2).clamp(11.5, 20.0);

    egui::ScrollArea::vertical()
        .id_salt("md_preview_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::none()
                .inner_margin(Margin::symmetric(24.0, 18.0))
                .show(ui, |ui| {
                    let max_w = ui.available_width().min(860.0).max(200.0);
                    ui.set_max_width(max_w);
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

                    let lines: Vec<&str> = markdown.split('\n').collect();
                    let mut i = 0;

                    while i < lines.len() {
                        let raw = lines[i].trim_end_matches('\r');
                        let t = raw.trim_start();

                        // Blank line -> small vertical breathing room
                        if t.is_empty() {
                            ui.add_space(4.0);
                            i += 1;
                            continue;
                        }

                        // Fenced code block ```lang
                        if let Some(rest) = t.strip_prefix("```") {
                            let lang = rest.trim().to_string();
                            i += 1;
                            let mut code_lines = Vec::new();
                            while i < lines.len() {
                                let cl = lines[i].trim_end_matches('\r');
                                if cl.trim_start().starts_with("```") {
                                    i += 1;
                                    break;
                                }
                                code_lines.push(cl);
                                i += 1;
                            }
                            let code = code_lines.join("\n");
                            let dummy = lang_dummy_path(&lang);
                            ui.add_space(2.0);
                            Frame::none()
                                .fill(code_block_bg)
                                .stroke(Stroke::new(1.0_f32, border_col))
                                .rounding(Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    if !lang.is_empty() {
                                        ui.label(
                                            RichText::new(&lang)
                                                .size(10.0)
                                                .color(muted_col)
                                                .monospace(),
                                        );
                                        ui.add_space(2.0);
                                    }
                                    let job = syntax::highlight_code_for(
                                        &dummy,
                                        &code,
                                        (body_size - 1.0).max(10.5),
                                        ui.available_width(),
                                    );
                                    ui.add(egui::Label::new(job).selectable(true));
                                });
                            ui.add_space(4.0);
                            continue;
                        }

                        // Headings (# .. ######)
                        let hash_n = t.bytes().take_while(|&b| b == b'#').count();
                        if (1..=6).contains(&hash_n) && t.as_bytes().get(hash_n) == Some(&b' ') {
                            let content = t[hash_n + 1..].trim();
                            let h_size = match hash_n {
                                1 => body_size + 10.5,
                                2 => body_size + 6.5,
                                3 => body_size + 3.5,
                                4 => body_size + 1.5,
                                5 => body_size,
                                _ => body_size - 1.0,
                            };
                            ui.add_space(if hash_n <= 2 { 8.0 } else { 5.0 });
                            render_inline(
                                ui,
                                content,
                                h_size,
                                heading_col,
                                inline_code_bg,
                                link_col,
                                true,
                            );
                            if hash_n <= 2 {
                                let (r, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 2.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [r.left_center(), r.right_center()],
                                    Stroke::new(1.0_f32, border_col),
                                );
                            }
                            ui.add_space(2.0);
                            i += 1;
                            continue;
                        }

                        // Horizontal rule
                        if is_hr_line(t) {
                            ui.add_space(4.0);
                            let (r, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 6.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().line_segment(
                                [r.left_center(), r.right_center()],
                                Stroke::new(1.0_f32, border_col),
                            );
                            ui.add_space(4.0);
                            i += 1;
                            continue;
                        }

                        // Table
                        if t.contains('|')
                            && i + 1 < lines.len()
                            && is_table_sep(lines[i + 1].trim())
                        {
                            let headers = split_table_row(t);
                            i += 2;
                            let mut rows = Vec::new();
                            while i < lines.len() {
                                let rl = lines[i].trim_end_matches('\r').trim();
                                if rl.is_empty() || !rl.contains('|') {
                                    break;
                                }
                                rows.push(split_table_row(rl));
                                i += 1;
                            }
                            let cols = headers.len().max(1);
                            ui.add_space(3.0);
                            Frame::none()
                                .stroke(Stroke::new(1.0_f32, border_col))
                                .rounding(Rounding::same(5.0))
                                .show(ui, |ui| {
                                    egui::Grid::new(("md_table", i))
                                        .num_columns(cols)
                                        .striped(true)
                                        .spacing(Vec2::new(14.0, 6.0))
                                        .show(ui, |ui| {
                                            ui.visuals_mut().faint_bg_color = table_stripe;
                                            for h in &headers {
                                                ui.label(
                                                    RichText::new(h)
                                                        .size(body_size - 0.5)
                                                        .color(heading_col),
                                                );
                                            }
                                            ui.end_row();
                                            for row in &rows {
                                                for ci in 0..cols {
                                                    let cell = row
                                                        .get(ci)
                                                        .map(String::as_str)
                                                        .unwrap_or("");
                                                    render_inline(
                                                        ui,
                                                        cell,
                                                        body_size - 0.8,
                                                        text_col,
                                                        inline_code_bg,
                                                        link_col,
                                                        false,
                                                    );
                                                }
                                                ui.end_row();
                                            }
                                        });
                                });
                            ui.add_space(4.0);
                            continue;
                        }

                        // Blockquote (> ...)
                        if t.starts_with('>') {
                            let mut q_lines = Vec::new();
                            while i < lines.len() {
                                let qt = lines[i].trim_end_matches('\r').trim_start();
                                if let Some(rest) = qt.strip_prefix('>') {
                                    q_lines.push(rest.trim_start());
                                    i += 1;
                                } else {
                                    break;
                                }
                            }
                            let q_text = q_lines.join("\n");
                            let quote_resp = Frame::none()
                                .fill(quote_bg)
                                .inner_margin(Margin {
                                    left: 14.0,
                                    right: 12.0,
                                    top: 6.0,
                                    bottom: 6.0,
                                })
                                .show(ui, |ui| {
                                    render_inline(
                                        ui,
                                        &q_text,
                                        body_size - 0.3,
                                        muted_col,
                                        inline_code_bg,
                                        link_col,
                                        false,
                                    );
                                });
                            let qr = quote_resp.response.rect;
                            let bar = egui::Rect::from_min_max(
                                egui::Pos2::new(qr.left(), qr.top()),
                                egui::Pos2::new(qr.left() + 3.0, qr.bottom()),
                            );
                            ui.painter().rect_filled(bar, Rounding::same(1.5), link_col);
                            continue;
                        }

                        // Task list: - [x] / - [ ]
                        if let Some(rest) = t
                            .strip_prefix("- [x] ")
                            .or_else(|| t.strip_prefix("- [X] "))
                            .or_else(|| t.strip_prefix("* [x] "))
                        {
                            ui.horizontal_top(|ui| {
                                ui.add_space(10.0);
                                let (cb, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                                let cb = cb.translate(Vec2::new(0.0, 2.0));
                                ui.painter().rect_filled(cb, Rounding::same(3.0), link_col);
                                let c = cb.center();
                                let st = Stroke::new(1.5_f32, Color32::WHITE);
                                ui.painter().line_segment(
                                    [c + Vec2::new(-3.0, 0.0), c + Vec2::new(-0.6, 2.5)],
                                    st,
                                );
                                ui.painter().line_segment(
                                    [c + Vec2::new(-0.6, 2.5), c + Vec2::new(3.2, -2.5)],
                                    st,
                                );
                                render_inline(
                                    ui,
                                    rest,
                                    body_size,
                                    text_col,
                                    inline_code_bg,
                                    link_col,
                                    false,
                                );
                            });
                            i += 1;
                            continue;
                        }
                        if let Some(rest) = t
                            .strip_prefix("- [ ] ")
                            .or_else(|| t.strip_prefix("* [ ] "))
                        {
                            ui.horizontal_top(|ui| {
                                ui.add_space(10.0);
                                let (cb, _) =
                                    ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::hover());
                                let cb = cb.translate(Vec2::new(0.0, 2.0));
                                ui.painter().rect_stroke(
                                    cb,
                                    Rounding::same(3.0),
                                    Stroke::new(1.2_f32, muted_col),
                                );
                                render_inline(
                                    ui,
                                    rest,
                                    body_size,
                                    text_col,
                                    inline_code_bg,
                                    link_col,
                                    false,
                                );
                            });
                            i += 1;
                            continue;
                        }

                        // Unordered list (- , * , + )
                        if let Some(rest) = t
                            .strip_prefix("- ")
                            .or_else(|| t.strip_prefix("* "))
                            .or_else(|| t.strip_prefix("+ "))
                        {
                            let indent = ((raw.len() - t.len()) as f32 * 5.0).min(48.0);
                            ui.horizontal_top(|ui| {
                                ui.add_space(10.0 + indent);
                                ui.label(RichText::new("•").size(body_size).color(muted_col));
                                render_inline(
                                    ui,
                                    rest,
                                    body_size,
                                    text_col,
                                    inline_code_bg,
                                    link_col,
                                    false,
                                );
                            });
                            i += 1;
                            continue;
                        }

                        // Ordered list (1. , 2. , ...)
                        let num_len = t.bytes().take_while(|b| b.is_ascii_digit()).count();
                        if num_len > 0
                            && t.as_bytes().get(num_len) == Some(&b'.')
                            && t.as_bytes().get(num_len + 1) == Some(&b' ')
                        {
                            let num_lbl = &t[..=num_len];
                            let rest = &t[num_len + 2..];
                            let indent = ((raw.len() - t.len()) as f32 * 5.0).min(48.0);
                            ui.horizontal_top(|ui| {
                                ui.add_space(10.0 + indent);
                                ui.label(RichText::new(num_lbl).size(body_size).color(muted_col));
                                render_inline(
                                    ui,
                                    rest,
                                    body_size,
                                    text_col,
                                    inline_code_bg,
                                    link_col,
                                    false,
                                );
                            });
                            i += 1;
                            continue;
                        }

                        // Regular paragraph
                        render_inline(ui, t, body_size, text_col, inline_code_bg, link_col, false);
                        i += 1;
                    }
                    ui.add_space(80.0);
                });
        });
}
