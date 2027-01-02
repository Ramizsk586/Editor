mod core_langs;
mod other_langs;

use core_langs::*;
use other_langs::*;
pub use crate::app::editor::languages::specs::Language;
use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontId,
};
use std::path::Path;

use super::*;
pub fn highlight_code(text: &str, font_size: f32, wrap_width: f32) -> LayoutJob {
    highlight_code_sized(text, font_size, font_size * 1.48, wrap_width, Language::Python)
}

pub fn highlight_code_for(path: &Path, text: &str, font_size: f32, wrap_width: f32) -> LayoutJob {
    highlight_code_sized(text, font_size, font_size * 1.48, wrap_width, detect_language(path))
}

pub fn highlight_code_minimap_for(
    path: &Path,
    text: &str,
    font_size: f32,
    line_height: f32,
) -> LayoutJob {
    highlight_code_sized(text, font_size, line_height, f32::INFINITY, detect_language(path))
}

/// Highlights a minimap window slice that may start inside an HTML `<script>` or `<style>` block.
pub fn highlight_code_minimap_with_lang(
    lang: Language,
    text: &str,
    font_size: f32,
    line_height: f32,
) -> LayoutJob {
    highlight_code_sized(text, font_size, line_height, f32::INFINITY, lang)
}

/// Total budget for full token highlighting per file (raises old 256 KB cutoff so
/// multi-MB formatted HTML/JS/CSS files stay colorful top-to-bottom).
const MAX_HIGHLIGHT_BYTES: usize = 2 * 1024 * 1024;
/// Lines longer than this (e.g. giant base64 / encoded mesh buffers) only highlight
/// their first `GIANT_LINE_PREFIX_BYTES` so subsequent normal lines stay colorful
/// and epaint never stalls on a multi-MB single line.
const GIANT_LINE_THRESHOLD: usize = 16 * 1024;
const GIANT_LINE_PREFIX_BYTES: usize = 4 * 1024;

/// Merges adjacent `LayoutSection`s with identical `TextFormat` and contiguous byte ranges.
/// Cuts epaint shaping & section allocations by 10x-50x across all 35+ languages.
fn coalesce_layout_job(job: &mut LayoutJob) {
    if job.sections.len() <= 1 {
        return;
    }
    let mut write = 0usize;
    for read in 1..job.sections.len() {
        let can_merge = job.sections[write].byte_range.end == job.sections[read].byte_range.start
            && job.sections[write].format == job.sections[read].format
            && job.sections[write].leading_space == 0.0
            && job.sections[read].leading_space == 0.0;
        if can_merge {
            job.sections[write].byte_range.end = job.sections[read].byte_range.end;
        } else {
            write += 1;
            if write != read {
                job.sections.swap(write, read);
            }
        }
    }
    job.sections.truncate(write + 1);
}

#[inline]
fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn dispatch_highlight(
    job: &mut LayoutJob,
    hl_text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
    lang: Language,
) {
    match lang {
        Language::Python => highlight_python(job, hl_text, pal, make_fmt),
        Language::Lua => highlight_lua(job, hl_text, pal, make_fmt),
        Language::Ruby => highlight_ruby(job, hl_text, pal, make_fmt),
        Language::Assembly => highlight_asm(job, hl_text, pal, make_fmt),
        Language::Sql => highlight_sql(job, hl_text, pal, make_fmt),
        Language::Batch => highlight_batch(job, hl_text, pal, make_fmt),
        Language::Shell
        | Language::PowerShell
        | Language::Elixir
        | Language::R
        | Language::Perl
        | Language::Julia
        | Language::Nim
        | Language::Nix
        | Language::Dockerfile
        | Language::Makefile => highlight_hash_lang(job, hl_text, pal, make_fmt, lang),
        Language::Haskell | Language::OCaml | Language::FSharp | Language::Erlang | Language::Clojure => {
            highlight_functional(job, hl_text, pal, make_fmt, lang)
        }
        Language::Css => highlight_css(job, hl_text, pal, make_fmt),
        Language::HtmlXml => highlight_markup(job, hl_text, pal, make_fmt),
        Language::Json => highlight_json(job, hl_text, pal, make_fmt),
        Language::TomlYaml => highlight_toml(job, hl_text, pal, make_fmt),
        Language::Markdown => highlight_markdown(job, hl_text, pal, make_fmt),
        Language::Plain => job.append(hl_text, 0.0, make_fmt(pal.text)),
        // All C-family / brace-family languages using exact per-language spec tables
        _ => highlight_clike_lang(job, hl_text, pal, make_fmt, lang),
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_code_sized(
    text: &str,
    font_size: f32,
    line_height: f32,
    wrap_width: f32,
    lang: Language,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(font_size);
    let pal = syntax_colors();
    let make_fmt = |color: Color32| TextFormat {
        font_id: font.clone(),
        color,
        line_height: Some(line_height),
        ..Default::default()
    };

    // Fast path for normal files without giant single-line blobs.
    let has_giant_line = text.len() > GIANT_LINE_THRESHOLD
        && text.split('\n').any(|l| l.len() > GIANT_LINE_THRESHOLD);

    if !has_giant_line && text.len() <= MAX_HIGHLIGHT_BYTES {
        dispatch_highlight(&mut job, text, &pal, &make_fmt, lang);
        coalesce_layout_job(&mut job);
        return job;
    }

    if !has_giant_line {
        let cut = floor_char_boundary(text, MAX_HIGHLIGHT_BYTES);
        dispatch_highlight(&mut job, &text[..cut], &pal, &make_fmt, lang);
        if cut < text.len() {
            job.append(&text[cut..], 0.0, make_fmt(pal.text));
        }
        coalesce_layout_job(&mut job);
        return job;
    }

    // Smart per-chunk path for files containing giant minified/base64 lines:
    // keep highlighting every normal chunk cleanly, and only cap the tail of
    // individual giant lines (>16 KB) so the entire file stays colorful and fast.
    let plain_fmt = make_fmt(pal.text);
    let mut hl_budget = MAX_HIGHLIGHT_BYTES;
    let mut chunk_start = 0usize;
    let mut pos = 0usize;
    let bytes = text.as_bytes();

    while pos < bytes.len() {
        let nl = bytes[pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |off| pos + off);
        let line_len = nl - pos;
        if line_len > GIANT_LINE_THRESHOLD {
            // Flush accumulated normal lines before the giant line
            if chunk_start < pos {
                let seg = &text[chunk_start..pos];
                if hl_budget > 0 {
                    let take = seg.len().min(hl_budget);
                    let cut = floor_char_boundary(seg, take);
                    dispatch_highlight(&mut job, &seg[..cut], &pal, &make_fmt, lang);
                    if cut < seg.len() {
                        job.append(&seg[cut..], 0.0, plain_fmt.clone());
                    }
                    hl_budget = hl_budget.saturating_sub(cut);
                } else {
                    job.append(seg, 0.0, plain_fmt.clone());
                }
            }
            // Highlight prefix of giant line, leave the giant tail plain
            let line = &text[pos..nl];
            if hl_budget > 0 {
                let pfx = floor_char_boundary(line, GIANT_LINE_PREFIX_BYTES.min(hl_budget));
                dispatch_highlight(&mut job, &line[..pfx], &pal, &make_fmt, lang);
                if pfx < line.len() {
                    job.append(&line[pfx..], 0.0, plain_fmt.clone());
                }
                hl_budget = hl_budget.saturating_sub(pfx);
            } else {
                job.append(line, 0.0, plain_fmt.clone());
            }
            if nl < bytes.len() {
                job.append("\n", 0.0, plain_fmt.clone());
                pos = nl + 1;
            } else {
                pos = nl;
            }
            chunk_start = pos;
        } else {
            pos = if nl < bytes.len() { nl + 1 } else { nl };
        }
    }

    if chunk_start < text.len() {
        let seg = &text[chunk_start..];
        if hl_budget > 0 {
            let cut = floor_char_boundary(seg, seg.len().min(hl_budget));
            dispatch_highlight(&mut job, &seg[..cut], &pal, &make_fmt, lang);
            if cut < seg.len() {
                job.append(&seg[cut..], 0.0, plain_fmt);
            }
        } else {
            job.append(seg, 0.0, plain_fmt);
        }
    }

    coalesce_layout_job(&mut job);
    job
}
