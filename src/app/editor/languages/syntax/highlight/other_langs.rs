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
    let fmt_func = make_fmt(pal.func);
    let fmt_str = make_fmt(pal.string);
    let fmt_num = make_fmt(pal.number);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_op = make_fmt(pal.op);
    let fmt_brackets = [
        make_fmt(pal.brackets[0]),
        make_fmt(pal.brackets[1]),
        make_fmt(pal.brackets[2]),
    ];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut depth = 0usize;
    let mut in_decl_val = false;
    while i < len {
        if bytes[i..].starts_with(b"/*") {
            let s = i;
            i += 2;
            while i + 1 < len && !bytes[i..].starts_with(b"*/") {
                i += 1;
            }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if bytes[i..].starts_with(b"//") {
            let s = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'"' || b == b'\'' {
            let s = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 1;
                    i += text[i..].chars().next().map_or(1, char::len_utf8);
                    continue;
                }
                if bytes[i] == b || bytes[i] == b'\n' {
                    if bytes[i] == b {
                        i += 1;
                    }
                    break;
                }
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if b == b'#' {
            let s = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
            {
                i += 1;
            }
            let fmt = if in_decl_val { &fmt_num } else { &fmt_builtin };
            job.append(&text[s..i], 0.0, fmt.clone());
            continue;
        }
        if b == b'@' {
            let s = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_kw.clone());
            continue;
        }
        if b == b'!' {
            let s = i;
            i += 1;
            while i < len && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let w = &text[s..i];
            if w.eq_ignore_ascii_case("!important") {
                job.append(w, 0.0, fmt_kw.clone());
            } else {
                job.append(w, 0.0, fmt_op.clone());
            }
            continue;
        }
        if b == b'$' {
            let s = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
            {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_prop.clone());
            continue;
        }
        if b == b':' {
            let s = i;
            if i + 1 < len && bytes[i + 1] == b':' {
                i += 2;
            } else {
                i += 1;
            }
            if !in_decl_val
                && i < len
                && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'-')
                && depth == 0
            {
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                    i += 1;
                }
                job.append(&text[s..i], 0.0, fmt_kw.clone());
            } else {
                if depth > 0 && !in_decl_val && s + 1 == i {
                    in_decl_val = true;
                }
                job.append(&text[s..i], 0.0, fmt_op.clone());
            }
            continue;
        }
        if b == b'.' && i + 1 < len && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'-')
        {
            let s = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
            {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_func.clone());
            continue;
        }
        if matches!(b, b'{' | b'(' | b'[') {
            job.append(&text[i..i + 1], 0.0, fmt_brackets[depth % 3].clone());
            depth += 1;
            if b == b'{' {
                in_decl_val = false;
            }
            i += 1;
            continue;
        }
        if matches!(b, b'}' | b')' | b']') {
            depth = depth.saturating_sub(1);
            job.append(&text[i..i + 1], 0.0, fmt_brackets[depth % 3].clone());
            if b == b'}' {
                in_decl_val = false;
            }
            i += 1;
            continue;
        }
        if b == b';' {
            in_decl_val = false;
            job.append(";", 0.0, fmt_op.clone());
            i += 1;
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let s = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'%')
            {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'-' || b == b'_' {
            let s = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
            {
                i += 1;
            }
            let w = &text[s..i];
            let next_is_paren = i < len && bytes[i] == b'(';
            let fmt = if w.starts_with("--") || lang_specs::CSS_PROPS.contains(&w) {
                &fmt_prop
            } else if next_is_paren {
                &fmt_func
            } else if spec.builtins.contains(&w) {
                &fmt_builtin
            } else if spec.decl_kw.contains(&w) {
                &fmt_val
            } else if depth == 0 {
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
        if bytes[i..].starts_with(b"/*") {
            let s = i;
            i += 2;
            while i + 1 < len && !bytes[i..].starts_with(b"*/") {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
            i = (i + 2).min(len);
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
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_num = make_fmt(pal.number);
    let fmt_op = make_fmt(pal.op);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut in_tag = false;
    let mut cur_tag_start = 0usize;
    let mut cur_tag_is_close = false;
    let mut cur_tag_name_end = 0usize;

    while i < len {
        if bytes[i..].starts_with(b"<!--") {
            let s = i;
            i += 4;
            while i < len && !bytes[i..].starts_with(b"-->") {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
            i = (i + 3).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if bytes[i..].starts_with(b"<![CDATA[") {
            let s = i;
            i += 9;
            while i < len && !bytes[i..].starts_with(b"]]>") {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
            i = (i + 3).min(len);
            job.append(&text[s..i], 0.0, fmt_builtin.clone());
            continue;
        }
        if !in_tag && i + 9 <= len && bytes[i..i + 9].eq_ignore_ascii_case(b"<!doctype") {
            let s = i;
            i += 9;
            while i < len && bytes[i] != b'>' {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
            if i < len {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_kw.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'<' {
            in_tag = true;
            cur_tag_start = i;
            let s = i;
            i += 1;
            cur_tag_is_close = i < len && bytes[i] == b'/';
            if cur_tag_is_close {
                i += 1;
            }
            let name_s = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'-'
                    || bytes[i] == b':'
                    || bytes[i] == b'!'
                    || bytes[i] == b'?')
            {
                i += 1;
            }
            cur_tag_name_end = i;
            let _ = name_s;
            job.append(&text[s..i], 0.0, fmt_tag.clone());
            continue;
        }
        if in_tag && bytes[i..].starts_with(b"/>") {
            in_tag = false;
            job.append("/>", 0.0, fmt_tag.clone());
            i += 2;
            continue;
        }
        if b == b'>' {
            let was_in_tag = in_tag;
            in_tag = false;
            job.append(">", 0.0, fmt_tag.clone());
            i += 1;
            // Highlight embedded <style> and <script> bodies with CSS / JS / JSON highlighters!
            if was_in_tag && !cur_tag_is_close {
                let open_slice = &text[cur_tag_start..i];
                let name_start = cur_tag_start + 1;
                if name_start < cur_tag_name_end && cur_tag_name_end <= len {
                    let tname = &bytes[name_start..cur_tag_name_end];
                    let is_style = tname.eq_ignore_ascii_case(b"style");
                    let is_script = tname.eq_ignore_ascii_case(b"script");
                    if is_style || is_script {
                        let needle: &[u8] = if is_style { b"</style" } else { b"</script" };
                        let mut k = i;
                        let mut quote: Option<u8> = None;
                        let mut found = None;
                        while k + needle.len() <= len {
                            let kb = bytes[k];
                            if let Some(q) = quote {
                                if kb == b'\\' {
                                    k += 1;
                                    if k < len {
                                        k += text[k..].chars().next().map_or(1, char::len_utf8);
                                    }
                                    continue;
                                }
                                if kb == q {
                                    quote = None;
                                }
                                k += text[k..].chars().next().map_or(1, char::len_utf8);
                                continue;
                            }
                            if kb == b'"' || kb == b'\'' || (is_script && kb == b'`') {
                                quote = Some(kb);
                                k += 1;
                                continue;
                            }
                            if kb == b'<'
                                && bytes[k..k + needle.len()].eq_ignore_ascii_case(needle)
                            {
                                let after = k + needle.len();
                                if after == len
                                    || matches!(
                                        bytes[after],
                                        b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n'
                                    )
                                {
                                    found = Some(k);
                                    break;
                                }
                            }
                            k += text[k..].chars().next().map_or(1, char::len_utf8);
                        }
                        let body_end = found.unwrap_or(len);
                        let body = &text[i..body_end];
                        if !body.is_empty() {
                            if is_style {
                                highlight_css(job, body, pal, make_fmt);
                            } else {
                                let open_low = open_slice.to_ascii_lowercase();
                                if open_low.contains("json")
                                    || open_low.contains("importmap")
                                    || open_low.contains("speculationrules")
                                {
                                    highlight_json(job, body, pal, make_fmt);
                                } else {
                                    super::core_langs::highlight_clike_lang(
                                        job,
                                        body,
                                        pal,
                                        make_fmt,
                                        Language::JavaScript,
                                    );
                                }
                            }
                        }
                        i = body_end;
                    }
                }
            }
            continue;
        }
        if in_tag && b == b'=' {
            job.append("=", 0.0, fmt_op.clone());
            i += 1;
            continue;
        }
        if in_tag && (b == b'"' || b == b'\'') {
            let s = i;
            i += 1;
            while i < len && bytes[i] != b && bytes[i] != b'\n' {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
            if i < len && bytes[i] == b {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if in_tag && (b.is_ascii_alphabetic() || b == b'-') {
            let s = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b':')
            {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_attr.clone());
            continue;
        }
        if !in_tag && b == b'&' {
            let s = i;
            let mut k = i + 1;
            while k < len && k - s <= 12 && (bytes[k].is_ascii_alphanumeric() || bytes[k] == b'#') {
                k += 1;
            }
            if k < len && k > s + 1 && bytes[k] == b';' {
                i = k + 1;
                job.append(&text[s..i], 0.0, fmt_num.clone());
                continue;
            }
        }
        // Coalesce contiguous plain-text runs instead of allocating 1 LayoutSection per character.
        let s = i;
        while i < len {
            let nb = bytes[i];
            if nb == b'<' || nb == b'>' || (!in_tag && nb == b'&') {
                break;
            }
            if in_tag && (nb == b'=' || nb == b'"' || nb == b'\'' || nb.is_ascii_alphabetic() || nb == b'-' || bytes[i..].starts_with(b"/>")) {
                break;
            }
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
        if i == s {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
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

