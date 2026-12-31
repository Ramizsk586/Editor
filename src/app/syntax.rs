use super::lang_specs::{self, builtin_hover_doc, spec_for, LangSpec};
pub use super::lang_specs::Language;
use super::theme;
use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontId,
};
use std::collections::BTreeSet;
use std::path::Path;

pub fn detect_language(path: &Path) -> Language {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match fname.as_str() {
        "dockerfile" | "containerfile" => return Language::Dockerfile,
        "makefile" | "gnumakefile" | "cmakelists.txt" => return Language::Makefile,
        ".bashrc" | ".bash_profile" | ".zshrc" | ".profile" | ".shrc" => return Language::Shell,
        ".gitignore" | ".gitattributes" | ".editorconfig" | ".env" | ".env.local"
        | ".env.example" | ".env.production" | ".env.development" => return Language::TomlYaml,
        "gemfile" | "rakefile" | "podfile" | "vagrantfile" => return Language::Ruby,
        "justfile" => return Language::Makefile,
        _ => {}
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        // Python
        "py" | "pyi" | "pyw" | "pyx" | "pxd" => Language::Python,
        // C & headers
        "c" | "h" => Language::C,
        // C++ & CUDA / Arduino
        "cpp" | "cc" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "h++" | "ipp" | "tpp" | "ino"
        | "cu" | "cuh" => Language::Cpp,
        // Rust
        "rs" => Language::Rust,
        // Lua / Luau
        "lua" | "luau" => Language::Lua,
        // JavaScript
        "js" | "jsx" | "mjs" | "cjs" => Language::JavaScript,
        // TypeScript
        "ts" | "tsx" | "mts" | "cts" => Language::TypeScript,
        // Java
        "java" => Language::Java,
        // Ruby
        "rb" | "rake" | "gemspec" | "ru" | "erb" => Language::Ruby,
        // Go
        "go" => Language::Go,
        // C#
        "cs" | "csx" => Language::CSharp,
        // Zig
        "zig" | "zon" => Language::Zig,
        // Assembly
        "asm" | "s" | "nasm" | "inc" => Language::Assembly,
        // Swift
        "swift" => Language::Swift,
        // Kotlin
        "kt" | "kts" => Language::Kotlin,
        // Dart
        "dart" => Language::Dart,
        // PHP
        "php" | "phtml" | "php5" | "php8" => Language::Php,
        // Shell
        "sh" | "bash" | "zsh" | "fish" | "ksh" => Language::Shell,
        // PowerShell
        "ps1" | "psm1" | "psd1" => Language::PowerShell,
        // Batch / CMD
        "bat" | "cmd" => Language::Batch,
        // SQL
        "sql" | "sqlite" | "psql" | "ddl" | "dml" => Language::Sql,
        // Scala
        "scala" | "sc" | "sbt" => Language::Scala,
        // Haskell
        "hs" | "lhs" => Language::Haskell,
        // Elixir
        "ex" | "exs" | "heex" => Language::Elixir,
        // R
        "r" | "rmd" => Language::R,
        // Perl
        "pl" | "pm" | "pod" => Language::Perl,
        // Shaders
        "glsl" | "vert" | "frag" | "geom" | "comp" | "tesc" | "tese" | "hlsl" | "fx" | "wgsl" => {
            Language::Shader
        }
        // Styles
        "css" | "scss" | "sass" | "less" => Language::Css,
        // Markup
        "html" | "htm" | "xhtml" | "xml" | "svg" | "vue" | "svelte" | "astro" | "plist" => {
            Language::HtmlXml
        }
        // Data & Config
        "json" | "jsonc" | "json5" | "ipynb" => Language::Json,
        "toml" | "ini" | "cfg" | "conf" | "env" | "yaml" | "yml" | "properties" | "lock" => {
            Language::TomlYaml
        }
        // Docs
        "md" | "markdown" | "mdx" => Language::Markdown,
        // DevOps / Build / Schema
        "dockerfile" => Language::Dockerfile,
        "mk" | "cmake" => Language::Makefile,
        "proto" => Language::Protobuf,
        "graphql" | "gql" => Language::Graphql,
        "tf" | "tfvars" | "hcl" => Language::Hcl,
        "nix" => Language::Nix,
        // Additional popular languages
        "jl" => Language::Julia,
        "nim" | "nims" => Language::Nim,
        "odin" => Language::Odin,
        "v" | "vsh" => Language::V,
        "sol" => Language::Solidity,
        "f" | "f90" | "f95" | "f03" | "f08" | "for" => Language::Fortran,
        "pas" | "pp" | "dpr" => Language::Pascal,
        "m" | "mm" => {
            if ext == "mm" {
                Language::ObjectiveC
            } else {
                Language::Matlab
            }
        }
        "groovy" | "gradle" => Language::Groovy,
        "clj" | "cljs" | "cljc" | "edn" => Language::Clojure,
        "erl" | "hrl" => Language::Erlang,
        "ml" | "mli" => Language::OCaml,
        "fs" | "fsi" | "fsx" => Language::FSharp,
        _ => {
            if fname.starts_with("dockerfile.") {
                Language::Dockerfile
            } else if fname.ends_with(".cmake") {
                Language::Makefile
            } else {
                Language::Plain
            }
        }
    }
}

struct SyntaxColors {
    text: Color32,
    var: Color32,
    keyword: Color32,
    decl_kw: Color32,
    builtin: Color32,
    string: Color32,
    comment: Color32,
    number: Color32,
    func: Color32,
    decorator: Color32,
    op: Color32,
    brackets: [Color32; 3],
}

fn syntax_colors() -> SyntaxColors {
    if theme::palette().is_light {
        SyntaxColors {
            text: Color32::from_rgb(31, 41, 55),
            var: Color32::from_rgb(0, 16, 128),
            keyword: Color32::from_rgb(175, 0, 219),
            decl_kw: Color32::from_rgb(0, 0, 255),
            builtin: Color32::from_rgb(38, 127, 153),
            string: Color32::from_rgb(163, 21, 21),
            comment: Color32::from_rgb(0, 128, 0),
            number: Color32::from_rgb(9, 134, 88),
            func: Color32::from_rgb(121, 94, 38),
            decorator: Color32::from_rgb(121, 94, 38),
            op: Color32::from_rgb(55, 65, 81),
            brackets: [
                Color32::from_rgb(4, 49, 250),
                Color32::from_rgb(175, 0, 219),
                Color32::from_rgb(49, 147, 49),
            ],
        }
    } else {
        SyntaxColors {
            text: Color32::from_rgb(212, 212, 206),
            var: Color32::from_rgb(156, 220, 254),
            keyword: Color32::from_rgb(197, 134, 192),
            decl_kw: Color32::from_rgb(86, 156, 214),
            builtin: Color32::from_rgb(78, 201, 176),
            string: Color32::from_rgb(206, 145, 120),
            comment: Color32::from_rgb(106, 153, 85),
            number: Color32::from_rgb(181, 206, 168),
            func: Color32::from_rgb(220, 220, 170),
            decorator: Color32::from_rgb(220, 220, 170),
            op: Color32::from_rgb(208, 208, 200),
            brackets: [
                Color32::from_rgb(255, 215, 0),
                Color32::from_rgb(218, 112, 214),
                Color32::from_rgb(86, 156, 214),
            ],
        }
    }
}

fn contains_word(list: &[&str], word: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        list.iter().any(|w| w.eq_ignore_ascii_case(word))
    } else {
        list.contains(&word)
    }
}

pub struct SymbolInfo {
    pub name: String,
    pub kind: &'static str,
    pub line: usize, // 1-indexed
}

pub fn find_definition(
    symbol: &str,
    current_text: &str,
    current_path: &Path,
    root: Option<&Path>,
) -> Option<(std::path::PathBuf, usize)> {
    if symbol.is_empty() {
        return None;
    }
    for s in extract_symbols_for(current_path, current_text) {
        if s.name == symbol {
            return Some((current_path.to_path_buf(), s.line));
        }
    }
    let root = root?;
    let mut stack = vec![root.to_path_buf()];
    let mut visited = 0usize;
    let mut visited_dirs = 0usize;
    const MAX_DEF_FILE_BYTES: u64 = 2 * 1024 * 1024;
    while let Some(dir) = stack.pop() {
        if visited > 400 || visited_dirs > 400 {
            break;
        }
        visited_dirs += 1;
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if ft.is_dir() {
                if !matches!(
                    name.as_str(),
                    ".git" | ".venv" | "venv" | "__pycache__" | "node_modules" | "target" | "dist"
                        | "build"
                ) {
                    stack.push(p);
                }
            } else if p != current_path
                && !matches!(
                    detect_language(&p),
                    Language::Plain | Language::Json | Language::Markdown | Language::TomlYaml
                )
            {
                if entry.metadata().is_ok_and(|m| m.len() > MAX_DEF_FILE_BYTES) {
                    continue;
                }
                visited += 1;
                if visited > 400 {
                    break;
                }
                if let Ok(txt) = std::fs::read_to_string(&p) {
                    for s in extract_symbols_for(&p, &txt) {
                        if s.name == symbol {
                            return Some((p, s.line));
                        }
                    }
                }
            }
        }
    }
    None
}

/// Language-aware hover documentation (local symbol definition + doc comment + stdlib docs).
pub fn hover_doc_for(path: &Path, symbol: &str, current_text: &str) -> Option<String> {
    if symbol.is_empty() {
        return None;
    }
    let lang = detect_language(path);
    let lines: Vec<&str> = current_text.lines().collect();
    for s in extract_symbols_lang(current_text, lang) {
        if s.name == symbol {
            let idx = s.line.saturating_sub(1);
            if let Some(line) = lines.get(idx) {
                let mut doc = format!(
                    "Line {}: {}",
                    s.line,
                    line.trim().trim_end_matches('{').trim_end_matches(':').trim()
                );
                // Python docstring on next line
                if lang == Language::Python {
                    if let Some(next) = lines.get(idx + 1).map(|l| l.trim()) {
                        if next.starts_with("\"\"\"") || next.starts_with("'''") {
                            let q = &next[..3];
                            let clean = next.trim_start_matches(q).trim_end_matches(q).trim();
                            if !clean.is_empty() {
                                doc.push_str(&format!("\n{clean}"));
                            }
                        }
                    }
                } else if idx > 0 {
                    // Preceding doc comment (///, //, #, --)
                    let prev = lines[idx - 1].trim();
                    let comment = prev
                        .strip_prefix("///")
                        .or_else(|| prev.strip_prefix("//!"))
                        .or_else(|| prev.strip_prefix("//"))
                        .or_else(|| prev.strip_prefix("--"))
                        .or_else(|| prev.strip_prefix('#'))
                        .map(|c| c.trim());
                    if let Some(c) = comment {
                        if !c.is_empty() {
                            doc.push_str(&format!("\n{c}"));
                        }
                    }
                }
                return Some(doc);
            }
        }
    }
    builtin_hover_doc(lang, symbol).map(|s| s.to_string())
}

pub fn smart_import_for(ident: &str) -> Option<&'static str> {
    match ident {
        "np" => Some("import numpy as np"),
        "pd" => Some("import pandas as pd"),
        "plt" => Some("import matplotlib.pyplot as plt"),
        "os" => Some("import os"),
        "sys" => Some("import sys"),
        "json" => Some("import json"),
        "re" => Some("import re"),
        "math" => Some("import math"),
        "time" => Some("import time"),
        "datetime" => Some("import datetime"),
        "Path" => Some("from pathlib import Path"),
        "subprocess" => Some("import subprocess"),
        "threading" => Some("import threading"),
        "random" => Some("import random"),
        _ => None,
    }
}

pub fn insert_python_import(text: &str, import_stmt: &str) -> String {
    if text.lines().any(|l| l.trim() == import_stmt.trim()) {
        return text.to_string();
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let mut insert_at = 0usize;
    let mut in_doc: Option<&str> = None;
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if let Some(q) = in_doc {
            insert_at = i + 1;
            if t.contains(q) {
                in_doc = None;
            }
            continue;
        }
        if i == 0 && t.starts_with("#!") {
            insert_at = i + 1;
            continue;
        }
        if i <= 1 && (t.starts_with("# -*-") || t.starts_with("# coding")) {
            insert_at = i + 1;
            continue;
        }
        if insert_at == i && (t.starts_with("\"\"\"") || t.starts_with("'''")) {
            let q = &t[..3];
            insert_at = i + 1;
            let rest = &t[3..];
            if !rest.contains(q) {
                in_doc = Some(q);
            }
            continue;
        }
        if t.starts_with("from __future__ ") {
            insert_at = i + 1;
            continue;
        }
        if t.is_empty() && insert_at == i {
            insert_at = i + 1;
            continue;
        }
        break;
    }
    let mut out: Vec<String> = lines.iter().map(|s| (*s).to_string()).collect();
    let pos = insert_at.min(out.len());
    out.insert(pos, import_stmt.to_string());
    out.join("\n")
}

/// File-type-aware code completion suggestions.
/// Only suggests keywords, types, builtins, methods, macros/directives, and live buffer
/// identifiers appropriate for the file's detected language.
#[allow(clippy::too_many_arguments)]
pub fn suggest_completions_for(
    path: &Path,
    text: &str,
    prefix: &str,
    after_dot: bool,
    after_double_colon: bool,
    after_arrow: bool,
    after_hash: bool,
    after_at: bool,
    after_lt: bool,
) -> Vec<(String, &'static str)> {
    let lang = detect_language(path);
    let spec = spec_for(lang);
    let mut scored: Vec<(u8, String, &'static str)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    let mut push = |item: &str, kind: &'static str, pfx: &str| {
        if item == pfx {
            return;
        }
        let rank = if pfx.is_empty() {
            1u8
        } else if item.starts_with(pfx) {
            0u8
        } else if item
            .to_ascii_lowercase()
            .starts_with(&pfx.to_ascii_lowercase())
        {
            1u8
        } else {
            return;
        };
        if seen.insert(item.to_string()) {
            scored.push((rank, item.to_string(), kind));
        }
    };

    // HTML tag completion right after `<`
    if after_lt && lang == Language::HtmlXml {
        for &tag in lang_specs::HTML_TAGS {
            push(tag, "tag", prefix);
        }
        scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(&b.1)));
        scored.truncate(16);
        return scored.into_iter().map(|(_, w, k)| (w, k)).collect();
    }

    // Preprocessor / macro / decorator suggestions after `#` or `@`
    if after_hash {
        let q = format!("#{prefix}");
        for &m in spec.macros_or_preproc {
            if m.starts_with('#') {
                push(m, "preproc", &q);
            }
        }
        scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(&b.1)));
        scored.truncate(16);
        return scored.into_iter().map(|(_, w, k)| (w, k)).collect();
    }
    if after_at {
        let q = format!("@{prefix}");
        for &m in spec.macros_or_preproc {
            if m.starts_with('@') {
                push(m, "macro", &q);
            }
        }
        scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(&b.1)));
        scored.truncate(16);
        return scored.into_iter().map(|(_, w, k)| (w, k)).collect();
    }

    // Member / associated-item completion after `.`, `->`, or `::`
    if after_dot || after_arrow || after_double_colon {
        for &m in spec.methods {
            push(m, "method", prefix);
        }
        if after_double_colon {
            for &t in spec.types {
                push(t, "type", prefix);
            }
            for &b in spec.builtins {
                push(b, "fn", prefix);
            }
        }
        // Also offer identifiers from current file (e.g., struct fields in C/Rust/Go/etc.)
        if !prefix.is_empty() {
            for v in collect_identifiers_for(lang, text, prefix, true) {
                push(&v, "var", prefix);
            }
        }
        scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(&b.1)));
        scored.truncate(16);
        return scored.into_iter().map(|(_, w, k)| (w, k)).collect();
    }

    // General prefix completions strictly for the current file's language
    if prefix.is_empty() {
        return Vec::new();
    }

    if lang == Language::Css {
        for &prop in lang_specs::CSS_PROPS {
            push(prop, "prop", prefix);
        }
    }

    for &k in spec.control_kw {
        push(k, "kw", prefix);
    }
    for &k in spec.decl_kw {
        push(k, "kw", prefix);
    }
    for &t in spec.types {
        push(t, if lang == Language::Assembly { "reg" } else { "type" }, prefix);
    }
    for &b in spec.builtins {
        let kind = if matches!(lang, Language::Shell | Language::Batch | Language::PowerShell) {
            "cmd"
        } else {
            "fn"
        };
        push(b, kind, prefix);
    }
    for &m in spec.macros_or_preproc {
        let kind = if m.starts_with('#') {
            "preproc"
        } else if m.ends_with('!') || m.starts_with('@') {
            "macro"
        } else {
            "const"
        };
        push(m, kind, prefix);
    }
    // Always include live identifiers from the open file (excluding this language's keywords/builtins)
    for v in collect_identifiers_for(lang, text, prefix, true) {
        push(&v, "var", prefix);
    }

    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())).then_with(|| a.1.cmp(&b.1)));
    scored.truncate(16);
    scored.into_iter().map(|(_, w, k)| (w, k)).collect()
}

pub fn collect_identifiers_for(
    lang: Language,
    text: &str,
    prefix: &str,
    exclude_exact: bool,
) -> Vec<String> {
    let spec = spec_for(lang);
    let mut seen = BTreeSet::new();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let pfx_lower = prefix.to_ascii_lowercase();
    while i < len {
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let w = &text[start..i];
            let matches = w.starts_with(prefix)
                || (spec.case_insensitive && w.to_ascii_lowercase().starts_with(&pfx_lower));
            if w.len() >= 2
                && matches
                && (!exclude_exact || w != prefix)
                && !contains_word(spec.control_kw, w, spec.case_insensitive)
                && !contains_word(spec.decl_kw, w, spec.case_insensitive)
                && !contains_word(spec.types, w, spec.case_insensitive)
                && !contains_word(spec.builtins, w, spec.case_insensitive)
            {
                seen.insert(w.to_string());
                if seen.len() >= 24 {
                    break;
                }
            }
        } else {
            i += 1;
        }
    }
    seen.into_iter().collect()
}

pub fn extract_symbols_for(path: &Path, text: &str) -> Vec<SymbolInfo> {
    extract_symbols_lang(text, detect_language(path))
}

fn take_ident(rest: &str) -> String {
    rest.trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

pub fn extract_symbols_lang(text: &str, lang: Language) -> Vec<SymbolInfo> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        match lang {
            Language::Python => {
                if let Some(rest) = trimmed
                    .strip_prefix("def ")
                    .or_else(|| trimmed.strip_prefix("async def "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("class ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "class", line: idx + 1 });
                    }
                }
            }
            Language::Rust | Language::V => {
                let s = trimmed
                    .strip_prefix("pub(crate) ")
                    .or_else(|| trimmed.strip_prefix("pub(super) "))
                    .or_else(|| trimmed.strip_prefix("pub "))
                    .unwrap_or(trimmed);
                if let Some(rest) = s
                    .strip_prefix("async fn ")
                    .or_else(|| s.strip_prefix("unsafe fn "))
                    .or_else(|| s.strip_prefix("const fn "))
                    .or_else(|| s.strip_prefix("fn "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                } else if let Some(rest) = s.strip_prefix("struct ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "struct", line: idx + 1 });
                    }
                } else if let Some(rest) = s.strip_prefix("enum ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "enum", line: idx + 1 });
                    }
                } else if let Some(rest) = s.strip_prefix("trait ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "trait", line: idx + 1 });
                    }
                } else if let Some(rest) = s.strip_prefix("impl ") {
                    let label = rest.split('{').next().unwrap_or(rest).trim().to_string();
                    if !label.is_empty() {
                        out.push(SymbolInfo { name: format!("impl {label}"), kind: "impl", line: idx + 1 });
                    }
                }
            }
            Language::C | Language::Cpp | Language::ObjectiveC | Language::Shader => {
                if let Some(rest) = trimmed.strip_prefix("#define ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "macro", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed
                    .strip_prefix("struct ")
                    .or_else(|| trimmed.strip_prefix("typedef struct "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "struct", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("class ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "class", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("enum ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "enum", line: idx + 1 });
                    }
                } else if !trimmed.starts_with("//")
                    && !trimmed.starts_with('*')
                    && !trimmed.starts_with("if ")
                    && !trimmed.starts_with("if(")
                    && !trimmed.starts_with("for ")
                    && !trimmed.starts_with("for(")
                    && !trimmed.starts_with("while ")
                    && !trimmed.starts_with("while(")
                    && !trimmed.starts_with("switch ")
                    && !trimmed.starts_with("switch(")
                    && !trimmed.starts_with("return ")
                {
                    if let Some(paren_pos) = trimmed.find('(') {
                        let before = trimmed[..paren_pos].trim_end();
                        if before.contains(' ')
                            && (trimmed.contains('{') || trimmed.ends_with(')'))
                            && !trimmed.ends_with(';')
                        {
                            let ident_start = before
                                .char_indices()
                                .rfind(|&(_, c)| !c.is_ascii_alphanumeric() && c != '_' && c != ':')
                                .map(|(i, c)| i + c.len_utf8())
                                .unwrap_or(0);
                            let name = before[ident_start..].trim_start_matches(':').to_string();
                            if !name.is_empty() && !name.contains(' ') {
                                let short = name.rsplit("::").next().unwrap_or(&name).to_string();
                                out.push(SymbolInfo { name: short, kind: "fn", line: idx + 1 });
                            }
                        }
                    }
                }
            }
            Language::Lua => {
                let s = trimmed.strip_prefix("local ").unwrap_or(trimmed);
                if let Some(rest) = s.strip_prefix("function ") {
                    let name = rest
                        .split('(')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .rsplit(['.', ':'])
                        .next()
                        .unwrap_or("")
                        .to_string();
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                }
            }
            Language::Ruby => {
                if let Some(rest) = trimmed.strip_prefix("def ") {
                    let name = take_ident(rest.strip_prefix("self.").unwrap_or(rest));
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed
                    .strip_prefix("class ")
                    .or_else(|| trimmed.strip_prefix("module "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "class", line: idx + 1 });
                    }
                }
            }
            Language::Go => {
                if let Some(rest) = trimmed.strip_prefix("func ") {
                    let after_recv = if rest.starts_with('(') {
                        rest.find(')').map(|p| rest[p + 1..].trim_start()).unwrap_or(rest)
                    } else {
                        rest
                    };
                    let name = take_ident(after_recv);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("type ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "type", line: idx + 1 });
                    }
                }
            }
            Language::Zig => {
                let s = trimmed.strip_prefix("pub ").unwrap_or(trimmed);
                if let Some(rest) = s.strip_prefix("fn ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                }
            }
            Language::JavaScript | Language::TypeScript => {
                let s = trimmed
                    .strip_prefix("export default ")
                    .or_else(|| trimmed.strip_prefix("export "))
                    .unwrap_or(trimmed);
                if let Some(rest) = s
                    .strip_prefix("async function ")
                    .or_else(|| s.strip_prefix("function "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                } else if let Some(rest) = s
                    .strip_prefix("class ")
                    .or_else(|| s.strip_prefix("interface "))
                    .or_else(|| s.strip_prefix("type "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "class", line: idx + 1 });
                    }
                }
            }
            Language::Java | Language::CSharp | Language::Kotlin | Language::Swift | Language::Dart
            | Language::Scala | Language::Groovy | Language::Php | Language::Solidity => {
                for kw in ["class ", "interface ", "enum ", "record ", "struct ", "protocol ", "contract ", "trait ", "object "] {
                    if let Some(pos) = trimmed.find(kw) {
                        let name = take_ident(&trimmed[pos + kw.len()..]);
                        if !name.is_empty() {
                            out.push(SymbolInfo { name, kind: "class", line: idx + 1 });
                            break;
                        }
                    }
                }
                for kw in ["fun ", "func ", "def ", "function "] {
                    if let Some(pos) = trimmed.find(kw) {
                        let name = take_ident(&trimmed[pos + kw.len()..]);
                        if !name.is_empty() {
                            out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                            break;
                        }
                    }
                }
            }
            Language::Elixir => {
                if let Some(rest) = trimmed
                    .strip_prefix("def ")
                    .or_else(|| trimmed.strip_prefix("defp "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("defmodule ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "class", line: idx + 1 });
                    }
                }
            }
            Language::Shell | Language::PowerShell => {
                if let Some(rest) = trimmed.strip_prefix("function ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "fn", line: idx + 1 });
                    }
                }
            }
            Language::Assembly => {
                if let Some(lbl) = trimmed.strip_suffix(':') {
                    let name = lbl.trim();
                    if !name.is_empty() && !name.contains(' ') {
                        out.push(SymbolInfo { name: name.to_string(), kind: "fn", line: idx + 1 });
                    }
                }
            }
            Language::Markdown => {
                let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
                if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
                    let name = trimmed[hashes + 1..].trim().to_string();
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "h", line: idx + 1 });
                    }
                }
            }
            Language::TomlYaml => {
                if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
                    let name = trimmed[1..trimmed.len() - 1]
                        .trim_matches(|c| c == '[' || c == ']' || c == ' ')
                        .to_string();
                    if !name.is_empty() {
                        out.push(SymbolInfo { name, kind: "sec", line: idx + 1 });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Computes foldable line ranges `(start_line, end_line)` (1-indexed inclusive).
pub fn fold_ranges(text: &str, lang: Language) -> Vec<(usize, usize)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut ranges = Vec::new();
    let indent_of = |l: &str| -> usize {
        let mut n = 0;
        for ch in l.chars() {
            match ch {
                ' ' => n += 1,
                '\t' => n += 4,
                _ => break,
            }
        }
        n
    };

    if matches!(lang, Language::Python | Language::Nim) {
        let mut region_stack: Vec<usize> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim();
            if t.starts_with("# region") {
                region_stack.push(i + 1);
                continue;
            }
            if t.starts_with("# endregion") {
                if let Some(s) = region_stack.pop() {
                    if i + 1 > s {
                        ranges.push((s, i + 1));
                    }
                }
                continue;
            }
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if t.ends_with(':') {
                let base = indent_of(line);
                let mut end = i;
                for (j, lj) in lines.iter().enumerate().skip(i + 1) {
                    if lj.trim().is_empty() {
                        continue;
                    }
                    if indent_of(lj) > base {
                        end = j;
                    } else {
                        break;
                    }
                }
                if end > i {
                    ranges.push((i + 1, end + 1));
                }
            }
        }
    } else if matches!(lang, Language::Lua | Language::Ruby | Language::Elixir | Language::Julia) {
        let mut stack: Vec<usize> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim();
            if t.starts_with("--") || t.starts_with('#') {
                continue;
            }
            let first = t.split_whitespace().next().unwrap_or("");
            if matches!(
                first,
                "function" | "def" | "defp" | "defmodule" | "class" | "module" | "if" | "for"
                    | "while" | "unless" | "case" | "do" | "begin"
            ) || (first == "local" && t.starts_with("local function"))
            {
                if !t.contains(" end") && !t.ends_with("end") {
                    stack.push(i + 1);
                }
            } else if first == "end" {
                if let Some(s) = stack.pop() {
                    if i + 1 > s {
                        ranges.push((s, i + 1));
                    }
                }
            }
        }
    } else if matches!(
        lang,
        Language::C
            | Language::Cpp
            | Language::ObjectiveC
            | Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Java
            | Language::CSharp
            | Language::Go
            | Language::Zig
            | Language::Swift
            | Language::Kotlin
            | Language::Dart
            | Language::Php
            | Language::Scala
            | Language::Groovy
            | Language::Shader
            | Language::Solidity
            | Language::Odin
            | Language::V
            | Language::Protobuf
            | Language::Graphql
            | Language::Hcl
            | Language::Nix
            | Language::Css
            | Language::Json
            | Language::HtmlXml
    ) {
        let mut stack: Vec<usize> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let mut in_str: Option<u8> = None;
            let bytes = line.as_bytes();
            let mut j = 0;
            while j < bytes.len() {
                let b = bytes[j];
                if let Some(q) = in_str {
                    if b == b'\\' && j + 1 < bytes.len() {
                        j += 2;
                        continue;
                    }
                    if b == q {
                        in_str = None;
                    }
                    j += 1;
                    continue;
                }
                if b == b'/' && j + 1 < bytes.len() && bytes[j + 1] == b'/' {
                    break;
                }
                if b == b'"' || b == b'\'' {
                    in_str = Some(b);
                    j += 1;
                    continue;
                }
                if b == b'{' {
                    stack.push(i + 1);
                } else if b == b'}' {
                    if let Some(s) = stack.pop() {
                        if i + 1 > s {
                            ranges.push((s, i + 1));
                        }
                    }
                }
                j += 1;
            }
        }
    }
    ranges.sort_by_key(|&(s, e)| (s, std::cmp::Reverse(e)));
    ranges.dedup_by_key(|r| r.0);
    ranges
}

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

fn highlight_code_sized(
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

fn highlight_python(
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
fn highlight_clike_lang(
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

fn highlight_lua(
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

fn highlight_ruby(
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

fn highlight_hash_lang(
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

fn highlight_asm(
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

fn highlight_batch(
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

fn highlight_sql(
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

fn highlight_functional(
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

fn highlight_css(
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

fn highlight_json(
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

fn highlight_toml(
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

fn highlight_markup(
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
        let cl = text[i..].chars().next().unwrap().len_utf8();
        job.append(&text[i..i + cl], 0.0, fmt_text.clone());
        i += cl;
    }
}

fn highlight_markdown(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_requested_languages() {
        assert_eq!(detect_language(Path::new("Hello.c")), Language::C);
        assert_eq!(detect_language(Path::new("main.cpp")), Language::Cpp);
        assert_eq!(detect_language(Path::new("lib.rs")), Language::Rust);
        assert_eq!(detect_language(Path::new("script.lua")), Language::Lua);
        assert_eq!(detect_language(Path::new("app.js")), Language::JavaScript);
        assert_eq!(detect_language(Path::new("app.ts")), Language::TypeScript);
        assert_eq!(detect_language(Path::new("Main.java")), Language::Java);
        assert_eq!(detect_language(Path::new("run.rb")), Language::Ruby);
        assert_eq!(detect_language(Path::new("main.go")), Language::Go);
        assert_eq!(detect_language(Path::new("Program.cs")), Language::CSharp);
        assert_eq!(detect_language(Path::new("main.zig")), Language::Zig);
        assert_eq!(detect_language(Path::new("boot.asm")), Language::Assembly);
        assert_eq!(detect_language(Path::new("query.sql")), Language::Sql);
        assert_eq!(detect_language(Path::new("Dockerfile")), Language::Dockerfile);
        assert_eq!(detect_language(Path::new("Makefile")), Language::Makefile);
    }

    #[test]
    fn suggestions_are_scoped_to_file_type() {
        let c_hits: Vec<String> = suggest_completions_for(
            Path::new("Hello.c"),
            "",
            "pri",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(c_hits.contains(&"printf".to_string()));
        assert!(!c_hits.contains(&"println!".to_string()));

        let rs_hits: Vec<String> = suggest_completions_for(
            Path::new("main.rs"),
            "",
            "pri",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(rs_hits.contains(&"println!".to_string()));
        assert!(!rs_hits.contains(&"printf".to_string()));

        let rb_hits: Vec<String> = suggest_completions_for(
            Path::new("app.rb"),
            "",
            "pu",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(rb_hits.contains(&"puts".to_string()));

        let lua_hits: Vec<String> = suggest_completions_for(
            Path::new("init.lua"),
            "",
            "loc",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(lua_hits.contains(&"local".to_string()));

        let java_hits: Vec<String> = suggest_completions_for(
            Path::new("Main.java"),
            "",
            "Sys",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(java_hits.contains(&"System".to_string()));

        let c_inc: Vec<String> = suggest_completions_for(
            Path::new("Hello.c"),
            "",
            "inc",
            false,
            false,
            false,
            true,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(c_inc.iter().any(|s| s.starts_with("#include")));
    }

    #[test]
    fn c_hello_highlights_printf_and_string() {
        let job = highlight_code_for(Path::new("Hello.c"), "printf(\"Hello\")", 13.0, f32::INFINITY);
        assert!(job.sections.len() >= 3);
        let colors: Vec<Color32> = job.sections.iter().map(|s| s.format.color).collect();
        assert!(colors.iter().any(|c| *c != colors[0]));
    }
}
