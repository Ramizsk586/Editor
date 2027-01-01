use crate::app::editor::languages::specs::{self as lang_specs, spec_for, LangSpec};
pub use crate::app::editor::languages::specs::Language;
use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32,
};

use super::super::*;
pub(in crate::app::editor::languages::syntax) fn highlight_python(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::PYTHON_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_var = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_func = make_fmt(pal.func);
    let fmt_dec = make_fmt(pal.decorator);
    let fmt_op = make_fmt(pal.op);
    let fmt_brackets = [make_fmt(pal.brackets[0]), make_fmt(pal.brackets[1]), make_fmt(pal.brackets[2])];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut bracket_depth: usize = 0;
    let mut prev_word = "";

    while i < len {
        let b = bytes[i];
        if b == b'#' {
            let start = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        if b == b'@' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.') { i += 1; }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            continue;
        }
        if matches!(b, b'f' | b'r' | b'b' | b'u' | b'F' | b'R' | b'B' | b'U') {
            let next = if i + 1 < len { bytes[i + 1] } else { 0 };
            let next2 = if i + 2 < len { bytes[i + 2] } else { 0 };
            if next == b'"' || next == b'\'' || (matches!(next, b'f' | b'r' | b'b' | b'F' | b'R' | b'B') && (next2 == b'"' || next2 == b'\'')) {
                let start = i;
                while i < len && bytes[i] != b'"' && bytes[i] != b'\'' { i += 1; }
                let q = bytes[i];
                let triple = i + 2 < len && bytes[i + 1] == q && bytes[i + 2] == q;
                i += if triple { 3 } else { 1 };
                while i < len {
                    if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                    if triple {
                        if i + 2 < len && bytes[i] == q && bytes[i + 1] == q && bytes[i + 2] == q { i += 3; break; }
                    } else if bytes[i] == q || bytes[i] == b'\n' {
                        if bytes[i] == q { i += 1; }
                        break;
                    }
                    i += 1;
                }
                job.append(&text[start..i], 0.0, fmt_str.clone());
                prev_word = "";
                continue;
            }
        }
        if b == b'"' || b == b'\'' {
            let start = i;
            let triple = i + 2 < len && bytes[i + 1] == b && bytes[i + 2] == b;
            i += if triple { 3 } else { 1 };
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                if triple {
                    if i + 2 < len && bytes[i] == b && bytes[i + 1] == b && bytes[i + 2] == b { i += 3; break; }
                } else if bytes[i] == b || bytes[i] == b'\n' {
                    if bytes[i] == b { i += 1; }
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_str.clone());
            prev_word = "";
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_') { i += 1; }
            job.append(&text[start..i], 0.0, fmt_num.clone());
            prev_word = "";
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let word = &text[start..i];
            let next_is_paren = i < len && bytes[i] == b'(';
            let fmt = if prev_word == "class" {
                &fmt_builtin
            } else if prev_word == "def" {
                &fmt_func
            } else if spec.control_kw.contains(&word) {
                &fmt_kw
            } else if spec.decl_kw.contains(&word) {
                &fmt_decl
            } else if spec.builtins.contains(&word) {
                &fmt_builtin
            } else if next_is_paren {
                &fmt_func
            } else {
                &fmt_var
            };
            job.append(word, 0.0, fmt.clone());
            prev_word = word;
            continue;
        }
        if matches!(b, b'(' | b'[' | b'{') {
            let fmt = &fmt_brackets[bracket_depth % 3];
            bracket_depth += 1;
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            bracket_depth = bracket_depth.saturating_sub(1);
            let fmt = &fmt_brackets[bracket_depth % 3];
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if b.is_ascii_whitespace() {
            let start = i;
            while i < len && bytes[i].is_ascii_whitespace() { i += 1; }
            job.append(&text[start..i], 0.0, fmt_text.clone());
            continue;
        }
        let ch_len = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + ch_len], 0.0, fmt_op.clone());
        i += ch_len;
        if b != b'.' { prev_word = ""; }
    }
}

/// Unified high-precision highlighter for C, C++, Rust, JS, TS, Java, C#, Go, Zig,
/// Swift, Kotlin, Dart, PHP, Scala, Groovy, Shader, Solidity, Odin, V, Objective-C,
/// Protobuf, GraphQL, HCL, Fortran, Pascal, MATLAB.
pub(in crate::app::editor::languages::syntax) fn highlight_clike_lang(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
    lang: Language,
) {
    let spec: &LangSpec = spec_for(lang);
    let fmt_text = make_fmt(pal.text);
    let fmt_var = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_func = make_fmt(pal.func);
    let fmt_dec = make_fmt(pal.decorator);
    let fmt_op = make_fmt(pal.op);
    let fmt_brackets = [make_fmt(pal.brackets[0]), make_fmt(pal.brackets[1]), make_fmt(pal.brackets[2])];

    let is_rust = lang == Language::Rust;
    let is_preproc_lang = matches!(
        lang,
        Language::C | Language::Cpp | Language::ObjectiveC | Language::CSharp | Language::Shader | Language::Odin | Language::Swift
    );
    let is_hash_comment = matches!(lang, Language::Php | Language::Hcl | Language::Graphql);
    let is_percent_comment = lang == Language::Matlab;
    let is_bang_comment = lang == Language::Fortran;
    let allow_backtick_str = matches!(lang, Language::JavaScript | Language::TypeScript | Language::Go | Language::Kotlin);
    let allow_single_str = !is_rust;
    let allow_dollar_var = lang == Language::Php;

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut bracket_depth: usize = 0;
    let mut prev_word = "";

    while i < len {
        let b = bytes[i];
        // Line comment // (not in Fortran where // is string concatenation, nor MATLAB)
        if !is_bang_comment && !is_percent_comment && b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        // Block comment /* */ (not in Fortran or MATLAB)
        if !is_bang_comment && !is_percent_comment && b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') { i += 1; }
            i = (i + 2).min(len);
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        // % or ! line comments (MATLAB / Fortran)
        if (is_percent_comment && b == b'%') || (is_bang_comment && b == b'!') {
            let start = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        // Rust attributes #[...] / #![...]
        if is_rust && b == b'#' && i + 1 < len && (bytes[i + 1] == b'[' || bytes[i + 1] == b'!') {
            let start = i;
            let mut depth = 0usize;
            while i < len {
                if bytes[i] == b'[' { depth += 1; }
                else if bytes[i] == b']' { depth = depth.saturating_sub(1); if depth == 0 { i += 1; break; } }
                else if bytes[i] == b'\n' && depth == 0 { break; }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            continue;
        }
        // C/C++/ObjC/C#/Shader preprocessor directives (#include, #define, #pragma, etc.)
        if is_preproc_lang && b == b'#' {
            let start = i;
            i += 1;
            while i < len && (bytes[i] == b' ' || bytes[i] == b'\t') { i += 1; }
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            job.append(&text[start..i], 0.0, fmt_kw.clone());
            // Highlight <header.h> after #include / #import
            let kw_txt = text[start..i].trim();
            if kw_txt.ends_with("include") || kw_txt.ends_with("import") {
                let sp = i;
                while i < len && (bytes[i] == b' ' || bytes[i] == b'\t') { i += 1; }
                if i > sp { job.append(&text[sp..i], 0.0, fmt_text.clone()); }
                if i < len && bytes[i] == b'<' {
                    let hs = i;
                    while i < len && bytes[i] != b'>' && bytes[i] != b'\n' { i += 1; }
                    if i < len && bytes[i] == b'>' { i += 1; }
                    job.append(&text[hs..i], 0.0, fmt_str.clone());
                }
            }
            prev_word = "";
            continue;
        }
        if is_hash_comment && b == b'#' {
            let start = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        // Decorators / annotations / Zig @builtins / Objective-C @keywords
        if b == b'@' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            prev_word = "";
            continue;
        }
        // PHP $variable
        if allow_dollar_var && b == b'$' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            job.append(&text[start..i], 0.0, fmt_var.clone());
            prev_word = "";
            continue;
        }
        // Strings & template literals
        if b == b'"' || (allow_single_str && b == b'\'') || (allow_backtick_str && b == b'`') {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                if bytes[i] == b { i += 1; break; }
                if b != b'`' && bytes[i] == b'\n' { break; }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_str.clone());
            prev_word = "";
            continue;
        }
        // Rust char literal vs lifetime (supports multi-byte UTF-8 char literals)
        if is_rust && b == b'\'' {
            let start = i;
            if i + 2 < len && bytes[i + 1] == b'\\' {
                i += 3;
                while i < len && bytes[i] != b'\'' && bytes[i] != b'\n' { i += 1; }
                if i < len && bytes[i] == b'\'' { i += 1; }
                job.append(&text[start..i], 0.0, fmt_str.clone());
            } else if let Some(ch) = text[i + 1..].chars().next() {
                let end_pos = i + 1 + ch.len_utf8();
                if end_pos < len && bytes[end_pos] == b'\'' && ch != '\n' {
                    i = end_pos + 1;
                    job.append(&text[start..i], 0.0, fmt_str.clone());
                } else {
                    i += 1;
                    while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                    job.append(&text[start..i], 0.0, fmt_kw.clone());
                }
            } else {
                i += 1;
                job.append(&text[start..i], 0.0, fmt_kw.clone());
            }
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_') { i += 1; }
            job.append(&text[start..i], 0.0, fmt_num.clone());
            prev_word = "";
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let word = &text[start..i];
            let next_is_bang = (is_rust || lang == Language::V)
                && i < len
                && bytes[i] == b'!'
                && bytes.get(i + 1) != Some(&b'=');
            let next_is_paren = i < len && bytes[i] == b'(';
            let fmt = if matches!(prev_word, "struct" | "enum" | "trait" | "class" | "interface" | "union") {
                &fmt_builtin
            } else if matches!(prev_word, "fn" | "function" | "func" | "fun" | "proc") {
                &fmt_func
            } else if contains_word(spec.control_kw, word, spec.case_insensitive) {
                &fmt_kw
            } else if contains_word(spec.decl_kw, word, spec.case_insensitive) {
                &fmt_decl
            } else if contains_word(spec.types, word, spec.case_insensitive) {
                &fmt_builtin
            } else if contains_word(spec.builtins, word, spec.case_insensitive) {
                &fmt_builtin
            } else if next_is_bang {
                &fmt_dec
            } else if next_is_paren {
                &fmt_func
            } else if is_rust && word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                &fmt_builtin
            } else {
                &fmt_var
            };
            job.append(word, 0.0, fmt.clone());
            prev_word = word;
            continue;
        }
        if matches!(b, b'(' | b'[' | b'{') {
            let fmt = &fmt_brackets[bracket_depth % 3];
            bracket_depth += 1;
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            bracket_depth = bracket_depth.saturating_sub(1);
            let fmt = &fmt_brackets[bracket_depth % 3];
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if b.is_ascii_whitespace() {
            let start = i;
            while i < len && bytes[i].is_ascii_whitespace() { i += 1; }
            job.append(&text[start..i], 0.0, fmt_text.clone());
            continue;
        }
        let ch_len = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + ch_len], 0.0, fmt_op.clone());
        i += ch_len;
        if b != b'.' && b != b':' { prev_word = ""; }
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_lua(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::LUA_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_var = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_func = make_fmt(pal.func);
    let fmt_op = make_fmt(pal.op);
    let fmt_brackets = [make_fmt(pal.brackets[0]), make_fmt(pal.brackets[1]), make_fmt(pal.brackets[2])];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut depth = 0usize;
    let mut prev_word = "";

    while i < len {
        let b = bytes[i];
        // --[[ ]] block comment & -- line comment
        if bytes[i..].starts_with(b"--[[") {
            let s = i;
            i += 4;
            while i + 1 < len && !bytes[i..].starts_with(b"]]") { i += 1; }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if bytes[i..].starts_with(b"--") {
            let s = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        // [[ long string ]]
        if bytes[i..].starts_with(b"[[") {
            let s = i;
            i += 2;
            while i + 1 < len && !bytes[i..].starts_with(b"]]") { i += 1; }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if b == b'"' || b == b'\'' {
            let s = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                if bytes[i] == b { i += 1; break; }
                if bytes[i] == b'\n' { break; }
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            prev_word = "";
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
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let w = &text[s..i];
            let next_is_paren = i < len && bytes[i] == b'(';
            let fmt = if prev_word == "function" {
                &fmt_func
            } else if spec.control_kw.contains(&w) {
                &fmt_kw
            } else if spec.decl_kw.contains(&w) {
                &fmt_decl
            } else if spec.builtins.contains(&w) {
                &fmt_builtin
            } else if next_is_paren {
                &fmt_func
            } else {
                &fmt_var
            };
            job.append(w, 0.0, fmt.clone());
            prev_word = w;
            continue;
        }
        if matches!(b, b'(' | b'[' | b'{') {
            job.append(&text[i..i + 1], 0.0, fmt_brackets[depth % 3].clone());
            depth += 1; i += 1; prev_word = ""; continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            depth = depth.saturating_sub(1);
            job.append(&text[i..i + 1], 0.0, fmt_brackets[depth % 3].clone());
            i += 1; prev_word = ""; continue;
        }
        if b.is_ascii_whitespace() {
            let s = i;
            while i < len && bytes[i].is_ascii_whitespace() { i += 1; }
            job.append(&text[s..i], 0.0, fmt_text.clone());
            continue;
        }
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, fmt_op.clone());
        i += cl;
        if b != b'.' && b != b':' { prev_word = ""; }
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_ruby(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
    let spec = &lang_specs::RUBY_SPEC;
    let fmt_text = make_fmt(pal.text);
    let fmt_var = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_func = make_fmt(pal.func);
    let fmt_sym = make_fmt(pal.decorator);
    let fmt_op = make_fmt(pal.op);

    let mut in_block = false;
    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt_text.clone()); }
        let t = line.trim_start();
        if t.starts_with("=begin") { in_block = true; job.append(line, 0.0, fmt_comment.clone()); continue; }
        if in_block {
            job.append(line, 0.0, fmt_comment.clone());
            if t.starts_with("=end") { in_block = false; }
            continue;
        }
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        let mut prev_word = "";
        while i < len {
            let b = bytes[i];
            if b == b'#' {
                job.append(&line[i..], 0.0, fmt_comment.clone());
                break;
            }
            if b == b'"' || b == b'\'' {
                let s = i; i += 1;
                while i < len {
                    if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                    if bytes[i] == b { i += 1; break; }
                    i += 1;
                }
                job.append(&line[s..i], 0.0, fmt_str.clone());
                prev_word = "";
                continue;
            }
            if b == b':' && i + 1 < len && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_') {
                let s = i; i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                job.append(&line[s..i], 0.0, fmt_sym.clone());
                continue;
            }
            if (b == b'@' || b == b'$') && i + 1 < len {
                let s = i; i += 1;
                if b == b'@' && i < len && bytes[i] == b'@' { i += 1; }
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
                job.append(&line[s..i], 0.0, fmt_var.clone());
                continue;
            }
            if b.is_ascii_digit() {
                let s = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_') { i += 1; }
                job.append(&line[s..i], 0.0, fmt_num.clone());
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let s = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'?' || bytes[i] == b'!') { i += 1; }
                let w = &line[s..i];
                let next_is_paren = i < len && bytes[i] == b'(';
                let fmt = if matches!(prev_word, "class" | "module") {
                    &fmt_builtin
                } else if prev_word == "def" {
                    &fmt_func
                } else if spec.control_kw.contains(&w) {
                    &fmt_kw
                } else if spec.decl_kw.contains(&w) {
                    &fmt_decl
                } else if spec.types.contains(&w) || spec.builtins.contains(&w) {
                    &fmt_builtin
                } else if next_is_paren {
                    &fmt_func
                } else {
                    &fmt_var
                };
                job.append(w, 0.0, fmt.clone());
                prev_word = w;
                continue;
            }
            if b.is_ascii_whitespace() {
                let s = i;
                while i < len && bytes[i].is_ascii_whitespace() { i += 1; }
                job.append(&line[s..i], 0.0, fmt_text.clone());
                continue;
            }
            let cl = line[i..].chars().next().unwrap().len_utf8();
            job.append(&line[i..i + cl], 0.0, fmt_op.clone());
            i += cl;
            if b != b'.' { prev_word = ""; }
        }
    }
}

pub(in crate::app::editor::languages::syntax) fn highlight_hash_lang(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
    lang: Language,
) {
    let spec = spec_for(lang);
    let fmt_text = make_fmt(pal.text);
    let fmt_var = make_fmt(pal.var);
    let fmt_kw = make_fmt(pal.keyword);
    let fmt_decl = make_fmt(pal.decl_kw);
    let fmt_builtin = make_fmt(pal.builtin);
    let fmt_str = make_fmt(pal.string);
    let fmt_comment = make_fmt(pal.comment);
    let fmt_num = make_fmt(pal.number);
    let fmt_op = make_fmt(pal.op);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        // PowerShell block comment <# ... #>
        if lang == Language::PowerShell && bytes[i..].starts_with(b"<#") {
            let s = i; i += 2;
            while i + 1 < len && !bytes[i..].starts_with(b"#>") { i += 1; }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'#' {
            let s = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if b == b'"' || b == b'\'' || b == b'`' {
            let s = i; i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len { i += 2; continue; }
                if bytes[i] == b { i += 1; break; }
                if bytes[i] == b'\n' { break; }
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_str.clone());
            continue;
        }
        if b == b'$' {
            let s = i; i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'{' || bytes[i] == b'}') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_var.clone());
            continue;
        }
        if b.is_ascii_digit() {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_') { i += 1; }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let s = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || (matches!(lang, Language::PowerShell | Language::Shell) && bytes[i] == b'-')) { i += 1; }
            let w = &text[s..i];
            let fmt = if contains_word(spec.control_kw, w, spec.case_insensitive) {
                &fmt_kw
            } else if contains_word(spec.decl_kw, w, spec.case_insensitive) {
                &fmt_decl
            } else if contains_word(spec.types, w, spec.case_insensitive)
                || contains_word(spec.builtins, w, spec.case_insensitive)
            {
                &fmt_builtin
            } else {
                &fmt_text
            };
            job.append(w, 0.0, fmt.clone());
            continue;
        }
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, if b.is_ascii_whitespace() { fmt_text.clone() } else { fmt_op.clone() });
        i += cl;
    }
}

