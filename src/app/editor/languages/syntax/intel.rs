use crate::app::editor::languages::specs::{self as lang_specs, builtin_hover_doc, spec_for};
pub use crate::app::editor::languages::specs::Language;
use std::collections::BTreeSet;
use std::path::Path;

use super::*;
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

pub(in crate::app::editor::languages::syntax) fn take_ident(rest: &str) -> String {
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

