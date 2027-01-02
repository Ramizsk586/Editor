use crate::app::editor::languages::specs::{self as lang_specs, spec_for};
pub use crate::app::editor::languages::specs::Language;
use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32,
};

use super::super::*;
pub(in crate::app::editor::languages::syntax) fn highlight_asm(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::ASM_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_reg = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_dir = make_fmt(pal.decl_kw);
    let fmt_inst = make_fmt(pal.func);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_label = make_fmt(pal.builtin);

    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt_text.clone()); }
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        while i < len {
            let b = bytes[i];
            if b == b';' || b == b'#' || (b == b'/' && i + 1 < len && bytes[i + 1] == b'/') {
                job.append(&line[i..], 0.0, fmt_comment.clone());
                break;
            }
            if b == b'"' || b == b'\'' {
                let s = i; i += 1;
                while i < len && bytes[i] != b { i += 1; }
                if i < len { i += 1; }
                job.append(&line[s..i], 0.0, fmt_str.clone());
                continue;
            }
            if b == b'.' || b == b'%' {
                let s = i; i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                job.append(&line[s..i], 0.0, fmt_dir.clone());
                continue;
            }
            if b.is_ascii_digit() {
                let s = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                job.append(&line[s..i], 0.0, fmt_num.clone());
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let s = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                let w = &line[s..i];
                let fmt = if i < len && bytes[i] == b':' {
                    &fmt_label
                } else if contains_word(spec.control_kw, w, true) {
                    &fmt_kw
                } else if contains_word(spec.decl_kw, w, true) {
                    &fmt_dir
                } else if contains_word(spec.types, w, true) {
                    &fmt_reg
                } else if contains_word(spec.builtins, w, true) {
                    &fmt_inst
                } else {
                    &fmt_text
                };
                job.append(w, 0.0, fmt.clone());
                continue;
            }
            let cl = line[i..].chars().next().unwrap().len_utf8();
            job.append(&line[i..i + cl], 0.0, fmt_text.clone());
            i += cl;
        }
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_batch(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::BATCH_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_var = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_cmd = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);

    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt_text.clone()); }
        let t = line.trim_start();
        if t.starts_with("::") || t.to_ascii_lowercase().starts_with("rem ") {
            job.append(line, 0.0, fmt_comment.clone());
            continue;
        }
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        while i < len {
            let b = bytes[i];
            if b == b'"' {
                let s = i; i += 1;
                while i < len && bytes[i] != b'"' { i += 1; }
                if i < len { i += 1; }
                job.append(&line[s..i], 0.0, fmt_str.clone());
                continue;
            }
            if b == b'%' || b == b'!' {
                let s = i; i += 1;
                while i < len && bytes[i] != b && bytes[i] != b' ' { i += 1; }
                if i < len && bytes[i] == b { i += 1; }
                job.append(&line[s..i], 0.0, fmt_var.clone());
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'@' {
                let s = i; i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                let w = &line[s..i];
                let clean = w.trim_start_matches('@');
                let fmt = if contains_word(spec.control_kw, clean, true) {
                    &fmt_kw
                } else if contains_word(spec.decl_kw, clean, true) {
                    &fmt_decl
                } else if contains_word(spec.builtins, clean, true) {
                    &fmt_cmd
                } else {
                    &fmt_text
                };
                job.append(w, 0.0, fmt.clone());
                continue;
            }
            let cl = line[i..].chars().next().unwrap().len_utf8();
            job.append(&line[i..i + cl], 0.0, fmt_text.clone());
            i += cl;
        }
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_sql(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::SQL_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_type = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if bytes[i..].starts_with(b"--") {
            let s = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let s = i; i += 2;
            while i + 1 < len && !bytes[i..].starts_with(b"*/") { i += 1; }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'\'' || b == b'"' {
            let s = i; i += 1;
            while i < len && bytes[i] != b { i += 1; }
            if i < len { i += 1; }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if b.is_ascii_digit() {
            let s = i;
            while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let w = &text[s..i];
            let fmt = if contains_word(spec.control_kw, w, true) {
                &fmt_kw
            } else if contains_word(spec.decl_kw, w, true) {
                &fmt_decl
            } else if contains_word(spec.types, w, true) || contains_word(spec.builtins, w, true) {
                &fmt_type
            } else {
                &fmt_text
            };
            job.append(w, 0.0, fmt.clone());
            continue;
        }
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, fmt_text.clone());
        i += cl;
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_functional(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
    lang: Language,
) {
    let spec = spec_for(lang);
    let fmt_text = make_fmt(pal.text);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_var = make_fmt(pal.var);

    let line_comment: &[u8] = match lang {
        Language::Haskell => b"--",
        Language::Erlang => b"%",
        Language::Clojure => b";",
        Language::FSharp => b"//",
        _ => b"",
    };

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if !line_comment.is_empty() && bytes[i..].starts_with(line_comment) {
            let s = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if lang == Language::Haskell && bytes[i..].starts_with(b"{-") {
            let s = i; i += 2;
            let mut depth = 1usize;
            while i + 1 < len && depth > 0 {
                if bytes[i..].starts_with(b"{-") { depth += 1; i += 2; }
                else if bytes[i..].starts_with(b"-}") { depth -= 1; i += 2; }
                else { i += 1; }
            }
            job.append(&text[s..i.min(len)], 0.0, fmt_comment.clone());
            continue;
        }
        if matches!(lang, Language::OCaml | Language::FSharp) && bytes[i..].starts_with(b"(*") {
            let s = i; i += 2;
            let mut depth = 1usize;
            while i + 1 < len && depth > 0 {
                if bytes[i..].starts_with(b"(*") { depth += 1; i += 2; }
                else if bytes[i..].starts_with(b"*)") { depth -= 1; i += 2; }
                else { i += 1; }
            }
            job.append(&text[s..i.min(len)], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'"' {
            let s = i; i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                if bytes[i] == b'"' { i += 1; break; }
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if b.is_ascii_digit() {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-' || bytes[i] == b'!' || bytes[i] == b'?') { i += 1; }
            let w = &text[s..i];
            let fmt = if spec.control_kw.contains(&w) {
                &fmt_kw
            } else if spec.decl_kw.contains(&w) {
                &fmt_decl
            } else if spec.types.contains(&w) || spec.builtins.contains(&w) {
                &fmt_builtin
            } else {
                &fmt_var
            };
            job.append(w, 0.0, fmt.clone());
            continue;
        }
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, fmt_text.clone());
        i += cl;
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_css(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::CSS_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_prop = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_val = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_num = make_fmt(pal.number);
    let fmt_comment = make_fmt(pal.comment);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if bytes[i..].starts_with(b"/*") {
            let s = i; i += 2;
            while i + 1 < len && !bytes[i..].starts_with(b"*/") { i += 1; }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            let s = i; i += 1;
            while i < len && bytes[i] != b && bytes[i] != b'\n' { i += 1; }
            if i < len && bytes[i] == b { i += 1; }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if b == b'#' {
            let s = i; i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b == b'@' {
            let s = i; i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_kw.clone());
            continue;
        }
        if b.is_ascii_digit() {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'%') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'-' {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_') { i += 1; }
            let w = &text[s..i];
            let fmt = if lang_specs::CSS_PROPS.contains(&w) {
                &fmt_prop
            } else if spec.builtins.contains(&w) {
                &fmt_builtin
            } else if spec.decl_kw.contains(&w) {
                &fmt_val
            } else {
                &fmt_text
            };
            job.append(w, 0.0, fmt.clone());
            continue;
        }
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, fmt_text.clone());
        i += cl;
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_json(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let fmt_text = make_fmt(pal.text);
    let fmt_key = make_fmt(pal.var);
    let fmt_str = make_fmt(pal.string);
    let fmt_num = make_fmt(pal.number);
    let fmt_kw = make_fmt(pal.decl_kw);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_brackets = [make_fmt(pal.brackets[0]), make_fmt(pal.brackets[1]), make_fmt(pal.brackets[2])];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut depth = 0usize;
    while i < len {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let s = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if b == b'"' {
            let s = i; i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                if bytes[i] == b'"' { i += 1; break; }
                if bytes[i] == b'\n' { break; }
                i += 1;
            }
            let mut k = i;
            while k < len && matches!(bytes[k], b' ' | b'\t') { k += 1; }
            job.append(&text[s..i], 0.0, if k < len && bytes[k] == b':' { fmt_key.clone() } else { fmt_str.clone() });
            continue;
        }
        if b.is_ascii_digit() || (b == b'-' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let s = i; i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'-' || bytes[i] == b'+') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() {
            let s = i;
            while i < len && bytes[i].is_ascii_alphabetic() { i += 1; }
            let w = &text[s..i];
            job.append(w, 0.0, if matches!(w, "true" | "false" | "null") { fmt_kw.clone() } else { fmt_text.clone() });
            continue;
        }
        if matches!(b, b'{' | b'[') {
            job.append(&text[i..i + 1], 0.0, fmt_brackets[depth % 3].clone());
            depth += 1; i += 1; continue;
        }
        if matches!(b, b'}' | b']') {
            depth = depth.saturating_sub(1);
            job.append(&text[i..i + 1], 0.0, fmt_brackets[depth % 3].clone());
            i += 1; continue;
        }
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, fmt_text.clone());
        i += cl;
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_toml(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let fmt_text = make_fmt(pal.text);
    let fmt_key = make_fmt(pal.var);
    let fmt_sec = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_num = make_fmt(pal.number);
    let fmt_kw = make_fmt(pal.decl_kw);
    let fmt_comment = make_fmt(pal.comment);

    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt_text.clone()); }
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        if lead > 0 { job.append(&line[..lead], 0.0, fmt_text.clone()); }
        if trimmed.starts_with('#') { job.append(trimmed, 0.0, fmt_comment.clone()); continue; }
        if trimmed.starts_with('[') && trimmed.trim_end().ends_with(']') && !trimmed.contains(',') {
            job.append(trimmed, 0.0, fmt_sec.clone());
            continue;
        }
        let sep_idx = match (trimmed.find('='), trimmed.find(':')) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        if let Some(pos) = sep_idx {
            job.append(&trimmed[..pos], 0.0, fmt_key.clone());
            job.append(&trimmed[pos..pos + 1], 0.0, fmt_text.clone());
            let rest = &trimmed[pos + 1..];
            let rb = rest.as_bytes();
            let mut j = 0;
            while j < rb.len() {
                let b = rb[j];
                if b == b'#' { job.append(&rest[j..], 0.0, fmt_comment.clone()); break; }
                if b == b'"' || b == b'\'' {
                    let s = j; j += 1;
                    while j < rb.len() {
                        if rb[j] == b'\\' && j + 1 < rb.len() { j += 2; continue; }
                        if rb[j] == b { j += 1; break; }
                        j += 1;
                    }
                    job.append(&rest[s..j], 0.0, fmt_str.clone());
                    continue;
                }
                if b.is_ascii_digit() {
                    let s = j;
                    while j < rb.len() && (rb[j].is_ascii_alphanumeric() || rb[j] == b'.' || rb[j] == b'_') { j += 1; }
                    job.append(&rest[s..j], 0.0, fmt_num.clone());
                    continue;
                }
                if b.is_ascii_alphabetic() {
                    let s = j;
                    while j < rb.len() && (rb[j].is_ascii_alphanumeric() || rb[j] == b'_') { j += 1; }
                    let w = &rest[s..j];
                    job.append(w, 0.0, if matches!(w, "true" | "false" | "null" | "yes" | "no") { fmt_kw.clone() } else { fmt_text.clone() });
                    continue;
                }
                let cl = rest[j..].chars().next().unwrap().len_utf8();
                job.append(&rest[j..j + cl], 0.0, fmt_text.clone());
                j += cl;
            }
        } else {
            job.append(trimmed, 0.0, fmt_text.clone());
        }
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_markup(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let fmt_text = make_fmt(pal.text);
    let fmt_tag = make_fmt(pal.decl_kw);
    let fmt_attr = make_fmt(pal.var);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut in_tag = false;
    while i < len {
        if bytes[i..].starts_with(b"<!--") {
            let s = i; i += 4;
            while i < len && !bytes[i..].starts_with(b"-->") { i += 1; }
            i = (i + 3).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'<' {
            in_tag = true;
            let s = i; i += 1;
            if i < len && bytes[i] == b'/' { i += 1; }
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b':' || bytes[i] == b'!') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_tag.clone());
            continue;
        }
        if b == b'>' { in_tag = false; job.append(">", 0.0, fmt_tag.clone()); i += 1; continue; }
        if b == b'"' || b == b'\'' {
            let s = i; i += 1;
            while i < len && bytes[i] != b && bytes[i] != b'\n' { i += 1; }
            if i < len && bytes[i] == b { i += 1; }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if in_tag && (b.is_ascii_alphabetic() || b == b'-') {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b':') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_attr.clone());
            continue;
        }
        // Coalesce contiguous plain-text runs instead of allocating 1 LayoutSection per character.
        let s = i;
        while i < len {
            let nb = bytes[i];
            if nb == b'<' || nb == b'>' || nb == b'"' || nb == b'\'' {
                break;
            }
            if in_tag && (nb.is_ascii_alphabetic() || nb == b'-') {
                break;
            }
            i += text[i..].chars().next().unwrap().len_utf8();
        }
        job.append(&text[s..i], 0.0, fmt_text.clone());
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_markdown(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let fmt_text = make_fmt(pal.text);
    let fmt_head = make_fmt(pal.decl_kw);
    let fmt_code = make_fmt(pal.string);
    let fmt_emph = make_fmt(pal.keyword);
    let fmt_bullet = make_fmt(pal.builtin);
    let fmt_fence = make_fmt(pal.comment);

    let mut in_fence = false;
    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt_text.clone()); }
        let t = line.trim_start();
        if t.starts_with("```") {
            if !in_fence && t[3..].contains("```") {
                job.append(line, 0.0, fmt_code.clone());
                continue;
            }
            in_fence = !in_fence;
            job.append(line, 0.0, fmt_fence.clone());
            continue;
        }
        if in_fence { job.append(line, 0.0, fmt_code.clone()); continue; }
        if t.starts_with('#') { job.append(line, 0.0, fmt_head.clone()); continue; }
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'`' {
                let s = i; i += 1;
                while i < bytes.len() && bytes[i] != b'`' { i += 1; }
                if i < bytes.len() { i += 1; }
                job.append(&line[s..i], 0.0, fmt_code.clone());
                continue;
            }
            if bytes[i] == b'*' {
                let s = i;
                while i < bytes.len() && bytes[i] == b'*' { i += 1; }
                while i < bytes.len() && bytes[i] != b'*' { i += 1; }
                while i < bytes.len() && bytes[i] == b'*' { i += 1; }
                job.append(&line[s..i], 0.0, fmt_emph.clone());
                continue;
            }
            if i == 0 && (t.starts_with("- ") || t.starts_with("* ")) {
                let end = (line.len() - t.len() + 2).min(line.len());
                job.append(&line[..end], 0.0, fmt_bullet.clone());
                i = end;
                continue;
            }
            let cl = line[i..].chars().next().unwrap().len_utf8();
            job.append(&line[i..i + cl], 0.0, fmt_text.clone());
            i += cl;
        }
    }
}

