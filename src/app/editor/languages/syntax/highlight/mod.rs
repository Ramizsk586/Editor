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

    match lang {
        Language::Python => highlight_python(&mut job, text, &pal, &make_fmt),
        Language::Lua => highlight_lua(&mut job, text, &pal, &make_fmt),
        Language::Ruby => highlight_ruby(&mut job, text, &pal, &make_fmt),
        Language::Assembly => highlight_asm(&mut job, text, &pal, &make_fmt),
        Language::Sql => highlight_sql(&mut job, text, &pal, &make_fmt),
        Language::Batch => highlight_batch(&mut job, text, &pal, &make_fmt),
        Language::Shell
        | Language::PowerShell
        | Language::Elixir
        | Language::R
        | Language::Perl
        | Language::Julia
        | Language::Nim
        | Language::Nix
        | Language::Dockerfile
        | Language::Makefile => highlight_hash_lang(&mut job, text, &pal, &make_fmt, lang),
        Language::Haskell | Language::OCaml | Language::FSharp | Language::Erlang | Language::Clojure => {
            highlight_functional(&mut job, text, &pal, &make_fmt, lang)
        }
        Language::Css => highlight_css(&mut job, text, &pal, &make_fmt),
        Language::HtmlXml => highlight_markup(&mut job, text, &pal, &make_fmt),
        Language::Json => highlight_json(&mut job, text, &pal, &make_fmt),
        Language::TomlYaml => highlight_toml(&mut job, text, &pal, &make_fmt),
        Language::Markdown => highlight_markdown(&mut job, text, &pal, &make_fmt),
        Language::Plain => job.append(text, 0.0, make_fmt(pal.text)),
        // All C-family / brace-family languages using exact per-language spec tables
        _ => highlight_clike_lang(&mut job, text, &pal, &make_fmt, lang),
    }
    job
}

