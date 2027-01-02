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

/// Max bytes passed through full token highlighting; tail renders in 1 plain section
/// so multi-MB / minified files stay instantaneous without exhausting epaint.
const MAX_HIGHLIGHT_BYTES: usize = 262_144;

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

    let (hl_text, tail_text) = if text.len() > MAX_HIGHLIGHT_BYTES {
        let mut cut = MAX_HIGHLIGHT_BYTES;
        while cut > 0 && !text.is_char_boundary(cut) {
            cut -= 1;
        }
        (&text[..cut], &text[cut..])
    } else {
        (text, "")
    };

    match lang {
        Language::Python => highlight_python(&mut job, hl_text, &pal, &make_fmt),
        Language::Lua => highlight_lua(&mut job, hl_text, &pal, &make_fmt),
        Language::Ruby => highlight_ruby(&mut job, hl_text, &pal, &make_fmt),
        Language::Assembly => highlight_asm(&mut job, hl_text, &pal, &make_fmt),
        Language::Sql => highlight_sql(&mut job, hl_text, &pal, &make_fmt),
        Language::Batch => highlight_batch(&mut job, hl_text, &pal, &make_fmt),
        Language::Shell
        | Language::PowerShell
        | Language::Elixir
        | Language::R
        | Language::Perl
        | Language::Julia
        | Language::Nim
        | Language::Nix
        | Language::Dockerfile
        | Language::Makefile => highlight_hash_lang(&mut job, hl_text, &pal, &make_fmt, lang),
        Language::Haskell | Language::OCaml | Language::FSharp | Language::Erlang | Language::Clojure => {
            highlight_functional(&mut job, hl_text, &pal, &make_fmt, lang)
        }
        Language::Css => highlight_css(&mut job, hl_text, &pal, &make_fmt),
        Language::HtmlXml => highlight_markup(&mut job, hl_text, &pal, &make_fmt),
        Language::Json => highlight_json(&mut job, hl_text, &pal, &make_fmt),
        Language::TomlYaml => highlight_toml(&mut job, hl_text, &pal, &make_fmt),
        Language::Markdown => highlight_markdown(&mut job, hl_text, &pal, &make_fmt),
        Language::Plain => job.append(hl_text, 0.0, make_fmt(pal.text)),
        // All C-family / brace-family languages using exact per-language spec tables
        _ => highlight_clike_lang(&mut job, hl_text, &pal, &make_fmt, lang),
    }
    if !tail_text.is_empty() {
        job.append(tail_text, 0.0, make_fmt(pal.text));
    }
    coalesce_layout_job(&mut job);
    job
}

