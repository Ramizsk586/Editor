use super::theme;
use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontId,
};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Python,
    Rust,
    JavaScript,
    Json,
    Toml,
    HtmlCss,
    Markdown,
    Plain,
}

pub fn detect_language(path: &Path) -> Language {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "py" | "pyi" | "pyw" => Language::Python,
        "rs" => Language::Rust,
        "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" => Language::JavaScript,
        "json" | "jsonc" => Language::Json,
        "toml" | "ini" | "cfg" | "env" | "yaml" | "yml" => Language::Toml,
        "html" | "htm" | "xml" | "svg" | "css" | "scss" => Language::HtmlCss,
        "md" | "markdown" => Language::Markdown,
        _ => Language::Plain,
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
        // High-contrast VS Code Light+ inspired palette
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
        // Exact existing Dark Mode palette (unchanged)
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

pub const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield", "match", "case",
];

pub const PYTHON_BUILTINS: &[&str] = &[
    "abs",
    "all",
    "any",
    "ascii",
    "bin",
    "bool",
    "breakpoint",
    "bytearray",
    "bytes",
    "callable",
    "chr",
    "classmethod",
    "compile",
    "complex",
    "delattr",
    "dict",
    "dir",
    "divmod",
    "enumerate",
    "eval",
    "exec",
    "filter",
    "float",
    "format",
    "frozenset",
    "getattr",
    "globals",
    "hasattr",
    "hash",
    "help",
    "hex",
    "id",
    "input",
    "int",
    "isinstance",
    "issubclass",
    "iter",
    "len",
    "list",
    "locals",
    "map",
    "max",
    "memoryview",
    "min",
    "next",
    "object",
    "oct",
    "open",
    "ord",
    "pow",
    "print",
    "property",
    "range",
    "repr",
    "reversed",
    "round",
    "set",
    "setattr",
    "slice",
    "sorted",
    "staticmethod",
    "str",
    "sum",
    "super",
    "tuple",
    "type",
    "vars",
    "zip",
    "__import__",
    "Exception",
    "ValueError",
    "TypeError",
    "KeyError",
    "IndexError",
    "RuntimeError",
    "AttributeError",
    "ImportError",
    "ZeroDivisionError",
    "FileNotFoundError",
];

pub const PYTHON_METHODS: &[&str] = &[
    "append",
    "clear",
    "copy",
    "count",
    "extend",
    "index",
    "insert",
    "pop",
    "remove",
    "reverse",
    "sort",
    "split",
    "rsplit",
    "splitlines",
    "join",
    "strip",
    "lstrip",
    "rstrip",
    "replace",
    "lower",
    "upper",
    "title",
    "capitalize",
    "startswith",
    "endswith",
    "find",
    "rfind",
    "format",
    "encode",
    "decode",
    "isdigit",
    "isalpha",
    "isalnum",
    "isspace",
    "keys",
    "values",
    "items",
    "get",
    "update",
    "setdefault",
    "add",
    "discard",
    "union",
    "intersection",
    "difference",
    "read",
    "readline",
    "readlines",
    "write",
    "writelines",
    "close",
    "__init__",
    "__str__",
    "__repr__",
    "__len__",
    "__add__",
    "__iter__",
    "__next__",
    "__enter__",
    "__exit__",
];

const RUST_CONTROL_KW: &[&str] = &[
    "if", "else", "match", "for", "while", "loop", "break", "continue", "return", "async", "await",
    "in", "as", "use", "where", "move", "ref", "mut", "unsafe", "dyn", "extern",
];

const RUST_DECL_KW: &[&str] = &[
    "fn", "let", "const", "static", "struct", "enum", "trait", "impl", "type", "mod", "pub",
    "crate", "super", "self", "Self", "true", "false",
];

const RUST_TYPES: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "bool", "char", "str", "String", "Vec", "Option", "Result", "Box", "Rc", "Arc",
    "HashMap", "HashSet", "BTreeMap", "BTreeSet", "Path", "PathBuf", "Some", "None", "Ok", "Err",
];

const JS_CONTROL_KW: &[&str] = &[
    "if",
    "else",
    "switch",
    "case",
    "default",
    "for",
    "while",
    "do",
    "break",
    "continue",
    "return",
    "try",
    "catch",
    "finally",
    "throw",
    "import",
    "export",
    "from",
    "as",
    "async",
    "await",
    "yield",
    "of",
    "in",
    "new",
    "typeof",
    "instanceof",
    "void",
    "delete",
];

const JS_DECL_KW: &[&str] = &[
    "function",
    "class",
    "const",
    "let",
    "var",
    "extends",
    "implements",
    "interface",
    "type",
    "enum",
    "this",
    "super",
    "true",
    "false",
    "null",
    "undefined",
    "static",
    "readonly",
    "public",
    "private",
    "protected",
];

const JS_BUILTINS: &[&str] = &[
    "console",
    "window",
    "document",
    "Math",
    "JSON",
    "Object",
    "Array",
    "String",
    "Number",
    "Boolean",
    "Promise",
    "Map",
    "Set",
    "Date",
    "RegExp",
    "Error",
    "fetch",
    "parseInt",
    "parseFloat",
    "setTimeout",
    "setInterval",
];

fn is_control_kw(word: &str) -> bool {
    matches!(
        word,
        "import"
            | "from"
            | "as"
            | "if"
            | "elif"
            | "else"
            | "for"
            | "while"
            | "break"
            | "continue"
            | "return"
            | "yield"
            | "try"
            | "except"
            | "finally"
            | "raise"
            | "with"
            | "assert"
            | "pass"
            | "del"
            | "match"
            | "case"
            | "async"
            | "await"
    )
}

fn is_decl_kw(word: &str) -> bool {
    matches!(
        word,
        "def"
            | "class"
            | "lambda"
            | "global"
            | "nonlocal"
            | "and"
            | "or"
            | "not"
            | "in"
            | "is"
            | "True"
            | "False"
            | "None"
            | "self"
            | "cls"
    )
}

pub struct SymbolInfo {
    pub name: String,
    pub kind: &'static str,
    pub line: usize, // 1-indexed
}

pub fn find_definition(
    symbol: &str,
    current_text: &str,
    current_path: &std::path::Path,
    root: Option<&std::path::Path>,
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
    while let Some(dir) = stack.pop() {
        if visited > 400 {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !matches!(
                    name.as_str(),
                    ".git" | ".venv" | "venv" | "__pycache__" | "node_modules" | "target"
                ) {
                    stack.push(p);
                }
            } else if p != current_path
                && matches!(
                    detect_language(&p),
                    Language::Python | Language::Rust | Language::JavaScript
                )
            {
                visited += 1;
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

pub fn hover_doc(symbol: &str, current_text: &str) -> Option<String> {
    if symbol.is_empty() {
        return None;
    }
    let lines: Vec<&str> = current_text.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let is_def = trimmed
            .strip_prefix("def ")
            .or_else(|| trimmed.strip_prefix("async def "))
            .or_else(|| trimmed.strip_prefix("class "));
        if let Some(rest) = is_def {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if name == symbol {
                let mut doc = format!("Line {}: {}", idx + 1, trimmed.trim_end_matches(':'));
                if let Some(next) = lines.get(idx + 1).map(|l| l.trim()) {
                    if next.starts_with("\"\"\"") || next.starts_with("'''") {
                        let q = &next[..3];
                        let clean = next.trim_start_matches(q).trim_end_matches(q).trim();
                        if !clean.is_empty() {
                            doc.push_str(&format!("\n{clean}"));
                        }
                    }
                }
                return Some(doc);
            }
        }
    }
    let builtin = match symbol {
        "print" => "print(*values, sep=' ', end='\\n', file=None, flush=False)\nPrints values to a stream, or to sys.stdout by default.",
        "len" => "len(obj) -> int\nReturn the number of items in a container.",
        "range" => "range(start, stop[, step]) -> range\nReturn an object that produces a sequence of integers.",
        "enumerate" => "enumerate(iterable, start=0)\nYields (index, value) pairs from an iterable.",
        "zip" => "zip(*iterables, strict=False)\nIterate over several iterables in parallel.",
        "sorted" => "sorted(iterable, key=None, reverse=False) -> list\nReturn a new sorted list from the items in iterable.",
        "open" => "open(file, mode='r', encoding=None)\nOpen file and return a corresponding file object.",
        "isinstance" => "isinstance(obj, class_or_tuple) -> bool\nReturn whether an object is an instance of a class.",
        "input" => "input(prompt='') -> str\nRead a string from standard input.",
        "sum" => "sum(iterable, start=0)\nReturn the sum of a 'start' value plus an iterable of numbers.",
        "min" => "min(iterable, *[, key, default])\nReturn the smallest item in an iterable.",
        "max" => "max(iterable, *[, key, default])\nReturn the largest item in an iterable.",
        "int" => "int(x=0, base=10) -> int\nConvert a number or string to an integer.",
        "str" => "str(object='') -> str\nCreate a new string object from the given object.",
        "list" => "list(iterable=()) -> list\nBuilt-in mutable sequence.",
        "dict" => "dict(**kwargs) -> dict\nBuilt-in mapping (key -> value).",
        "set" => "set(iterable=()) -> set\nBuilt-in unordered collection of unique elements.",
        "tuple" => "tuple(iterable=()) -> tuple\nBuilt-in immutable sequence.",
        "type" => "type(object) -> type\nReturn the type of an object.",
        _ => return None,
    };
    Some(builtin.to_string())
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

/// Inserts a Python import statement cleanly at the top of `text` (below shebang,
/// encoding comment, module docstring, and existing `__future__` imports).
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

pub fn extract_symbols(text: &str) -> Vec<SymbolInfo> {
    extract_symbols_lang(text, Language::Python)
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
        match lang {
            Language::Python => {
                if let Some(rest) = trimmed
                    .strip_prefix("def ")
                    .or_else(|| trimmed.strip_prefix("async def "))
                {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "fn",
                            line: idx + 1,
                        });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("class ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "class",
                            line: idx + 1,
                        });
                    }
                }
            }
            Language::Rust => {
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
                        out.push(SymbolInfo {
                            name,
                            kind: "fn",
                            line: idx + 1,
                        });
                    }
                } else if let Some(rest) = s.strip_prefix("struct ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "struct",
                            line: idx + 1,
                        });
                    }
                } else if let Some(rest) = s.strip_prefix("enum ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "enum",
                            line: idx + 1,
                        });
                    }
                } else if let Some(rest) = s.strip_prefix("trait ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "trait",
                            line: idx + 1,
                        });
                    }
                } else if let Some(rest) = s.strip_prefix("impl ") {
                    let label = rest.split('{').next().unwrap_or(rest).trim().to_string();
                    if !label.is_empty() {
                        out.push(SymbolInfo {
                            name: format!("impl {label}"),
                            kind: "impl",
                            line: idx + 1,
                        });
                    }
                }
            }
            Language::JavaScript => {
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
                        out.push(SymbolInfo {
                            name,
                            kind: "fn",
                            line: idx + 1,
                        });
                    }
                } else if let Some(rest) = s.strip_prefix("class ") {
                    let name = take_ident(rest);
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "class",
                            line: idx + 1,
                        });
                    }
                }
            }
            Language::Markdown => {
                let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
                if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
                    let name = trimmed[hashes + 1..].trim().to_string();
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "h",
                            line: idx + 1,
                        });
                    }
                }
            }
            Language::Toml => {
                if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
                    let name = trimmed[1..trimmed.len() - 1]
                        .trim_matches(|c| c == '[' || c == ']' || c == ' ')
                        .to_string();
                    if !name.is_empty() {
                        out.push(SymbolInfo {
                            name,
                            kind: "sec",
                            line: idx + 1,
                        });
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

    if lang == Language::Python {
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
            let starts_block = t.ends_with(':')
                && [
                    "def ",
                    "async def ",
                    "class ",
                    "if ",
                    "elif ",
                    "else:",
                    "for ",
                    "async for ",
                    "while ",
                    "try:",
                    "except",
                    "finally:",
                    "with ",
                    "async with ",
                    "match ",
                    "case ",
                ]
                .iter()
                .any(|p| t.starts_with(p));
            if starts_block {
                let base = indent_of(line);
                let mut end = i;
                for j in (i + 1)..lines.len() {
                    let tj = lines[j].trim();
                    if tj.is_empty() {
                        continue;
                    }
                    if indent_of(lines[j]) > base {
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
    } else if matches!(
        lang,
        Language::Rust | Language::JavaScript | Language::Json | Language::HtmlCss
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

pub fn collect_identifiers(text: &str, prefix: &str, exclude_exact: bool) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let w = &text[start..i];
            if w.len() >= 2
                && w.starts_with(prefix)
                && (!exclude_exact || w != prefix)
                && !PYTHON_KEYWORDS.contains(&w)
                && !PYTHON_BUILTINS.contains(&w)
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

pub fn highlight_code(text: &str, font_size: f32, wrap_width: f32) -> LayoutJob {
    highlight_code_sized(
        text,
        font_size,
        font_size * 1.48,
        wrap_width,
        Language::Python,
    )
}

pub fn highlight_code_for(path: &Path, text: &str, font_size: f32, wrap_width: f32) -> LayoutJob {
    highlight_code_sized(
        text,
        font_size,
        font_size * 1.48,
        wrap_width,
        detect_language(path),
    )
}

pub fn highlight_code_minimap_for(
    path: &Path,
    text: &str,
    font_size: f32,
    line_height: f32,
) -> LayoutJob {
    highlight_code_sized(
        text,
        font_size,
        line_height,
        f32::INFINITY,
        detect_language(path),
    )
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
        Language::Rust => highlight_clike(&mut job, text, &pal, &make_fmt, true),
        Language::JavaScript => highlight_clike(&mut job, text, &pal, &make_fmt, false),
        Language::Json => highlight_json(&mut job, text, &pal, &make_fmt),
        Language::Toml => highlight_toml(&mut job, text, &pal, &make_fmt),
        Language::HtmlCss => highlight_markup(&mut job, text, &pal, &make_fmt),
        Language::Markdown => highlight_markdown(&mut job, text, &pal, &make_fmt),
        Language::Plain => {
            job.append(text, 0.0, make_fmt(pal.text));
        }
    }
    job
}

fn highlight_python(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
) {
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
    let fmt_brackets = [
        make_fmt(pal.brackets[0]),
        make_fmt(pal.brackets[1]),
        make_fmt(pal.brackets[2]),
    ];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut bracket_depth: usize = 0;
    let mut prev_word = "";

    while i < len {
        let b = bytes[i];
        if b == b'#' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        if b == b'@' {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            continue;
        }
        if matches!(b, b'f' | b'r' | b'b' | b'u' | b'F' | b'R' | b'B' | b'U') {
            let next = if i + 1 < len { bytes[i + 1] } else { 0 };
            let next2 = if i + 2 < len { bytes[i + 2] } else { 0 };
            let is_str_prefix = next == b'"'
                || next == b'\''
                || (matches!(next, b'f' | b'r' | b'b' | b'F' | b'R' | b'B')
                    && (next2 == b'"' || next2 == b'\''));
            if is_str_prefix {
                let start = i;
                while i < len && bytes[i] != b'"' && bytes[i] != b'\'' {
                    i += 1;
                }
                let q = bytes[i];
                let triple = i + 2 < len && bytes[i + 1] == q && bytes[i + 2] == q;
                i += if triple { 3 } else { 1 };
                while i < len {
                    if bytes[i] == b'\\' && i + 1 < len {
                        i += 2;
                        continue;
                    }
                    if triple {
                        if i + 2 < len && bytes[i] == q && bytes[i + 1] == q && bytes[i + 2] == q {
                            i += 3;
                            break;
                        }
                    } else if bytes[i] == q || bytes[i] == b'\n' {
                        if bytes[i] == q {
                            i += 1;
                        }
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
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if triple {
                    if i + 2 < len && bytes[i] == b && bytes[i + 1] == b && bytes[i + 2] == b {
                        i += 3;
                        break;
                    }
                } else if bytes[i] == b || bytes[i] == b'\n' {
                    if bytes[i] == b {
                        i += 1;
                    }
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
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_num.clone());
            prev_word = "";
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let next_is_paren = i < len && bytes[i] == b'(';
            let fmt = if prev_word == "class" {
                &fmt_builtin
            } else if prev_word == "def" {
                &fmt_func
            } else if is_control_kw(word) {
                &fmt_kw
            } else if is_decl_kw(word) {
                &fmt_decl
            } else if PYTHON_BUILTINS.contains(&word) {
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
            let fmt = &fmt_brackets[bracket_depth % fmt_brackets.len()];
            bracket_depth += 1;
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            bracket_depth = bracket_depth.saturating_sub(1);
            let fmt = &fmt_brackets[bracket_depth % fmt_brackets.len()];
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
            let start = i;
            while i < len && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_text.clone());
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        job.append(&text[i..i + ch_len], 0.0, fmt_op.clone());
        i += ch_len;
        if !matches!(b, b'.') {
            prev_word = "";
        }
    }
}

fn highlight_clike(
    job: &mut LayoutJob,
    text: &str,
    pal: &SyntaxColors,
    make_fmt: &dyn Fn(Color32) -> TextFormat,
    is_rust: bool,
) {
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
    let fmt_brackets = [
        make_fmt(pal.brackets[0]),
        make_fmt(pal.brackets[1]),
        make_fmt(pal.brackets[2]),
    ];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut bracket_depth: usize = 0;
    let mut prev_word = "";

    while i < len {
        let b = bytes[i];
        // Line comment //
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        // Block comment /* */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }
        // Rust attributes #[...] or #![...]
        if is_rust && b == b'#' && i + 1 < len && (bytes[i + 1] == b'[' || bytes[i + 1] == b'!') {
            let start = i;
            let mut depth = 0usize;
            while i < len {
                if bytes[i] == b'[' {
                    depth += 1;
                } else if bytes[i] == b']' {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                } else if bytes[i] == b'\n' && depth == 0 {
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            continue;
        }
        // JS decorator @name
        if !is_rust && b == b'@' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            continue;
        }
        // Strings and template literals
        if b == b'"' || (!is_rust && (b == b'\'' || b == b'`')) {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == b {
                    i += 1;
                    break;
                }
                if b != b'`' && bytes[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_str.clone());
            prev_word = "";
            continue;
        }
        // Rust char literal vs lifetime
        if is_rust && b == b'\'' {
            let start = i;
            if i + 2 < len && bytes[i + 1] == b'\\' {
                i += 3;
                while i < len && bytes[i] != b'\'' && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < len && bytes[i] == b'\'' {
                    i += 1;
                }
                job.append(&text[start..i], 0.0, fmt_str.clone());
                continue;
            } else if i + 2 < len && bytes[i + 2] == b'\'' {
                i += 3;
                job.append(&text[start..i], 0.0, fmt_str.clone());
                continue;
            } else {
                i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                job.append(&text[start..i], 0.0, fmt_kw.clone());
                continue;
            }
        }
        if b.is_ascii_digit() {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_num.clone());
            prev_word = "";
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            let next_is_bang = is_rust && i < len && bytes[i] == b'!';
            let next_is_paren = i < len && bytes[i] == b'(';
            let fmt = if is_rust {
                if matches!(prev_word, "struct" | "enum" | "trait") {
                    &fmt_builtin
                } else if prev_word == "fn" {
                    &fmt_func
                } else if RUST_CONTROL_KW.contains(&word) {
                    &fmt_kw
                } else if RUST_DECL_KW.contains(&word) {
                    &fmt_decl
                } else if RUST_TYPES.contains(&word)
                    || word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                {
                    &fmt_builtin
                } else if next_is_bang {
                    &fmt_dec
                } else if next_is_paren {
                    &fmt_func
                } else {
                    &fmt_var
                }
            } else if prev_word == "class" {
                &fmt_builtin
            } else if prev_word == "function" {
                &fmt_func
            } else if JS_CONTROL_KW.contains(&word) {
                &fmt_kw
            } else if JS_DECL_KW.contains(&word) {
                &fmt_decl
            } else if JS_BUILTINS.contains(&word) {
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
            let fmt = &fmt_brackets[bracket_depth % fmt_brackets.len()];
            bracket_depth += 1;
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            bracket_depth = bracket_depth.saturating_sub(1);
            let fmt = &fmt_brackets[bracket_depth % fmt_brackets.len()];
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
            let start = i;
            while i < len && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_text.clone());
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        job.append(&text[i..i + ch_len], 0.0, fmt_op.clone());
        i += ch_len;
        if b != b'.' {
            prev_word = "";
        }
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
    let fmt_brackets = [
        make_fmt(pal.brackets[0]),
        make_fmt(pal.brackets[1]),
        make_fmt(pal.brackets[2]),
    ];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut depth = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            let s = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if b == b'"' {
            let s = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                if bytes[i] == b'\n' {
                    break;
                }
                i += 1;
            }
            let mut k = i;
            while k < len && matches!(bytes[k], b' ' | b'\t') {
                k += 1;
            }
            let fmt = if k < len && bytes[k] == b':' {
                &fmt_key
            } else {
                &fmt_str
            };
            job.append(&text[s..i], 0.0, fmt.clone());
            continue;
        }
        if b.is_ascii_digit() || (b == b'-' && i + 1 < len && bytes[i + 1].is_ascii_digit()) {
            let s = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'.'
                    || bytes[i] == b'-'
                    || bytes[i] == b'+')
            {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_num.clone());
            continue;
        }
        if b.is_ascii_alphabetic() {
            let s = i;
            while i < len && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let w = &text[s..i];
            let fmt = if matches!(w, "true" | "false" | "null") {
                &fmt_kw
            } else {
                &fmt_text
            };
            job.append(w, 0.0, fmt.clone());
            continue;
        }
        if matches!(b, b'{' | b'[') {
            let fmt = &fmt_brackets[depth % fmt_brackets.len()];
            depth += 1;
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            continue;
        }
        if matches!(b, b'}' | b']') {
            depth = depth.saturating_sub(1);
            let fmt = &fmt_brackets[depth % fmt_brackets.len()];
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        job.append(&text[i..i + ch_len], 0.0, fmt_text.clone());
        i += ch_len;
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
        if li > 0 {
            job.append("\n", 0.0, fmt_text.clone());
        }
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        if lead > 0 {
            job.append(&line[..lead], 0.0, fmt_text.clone());
        }
        if trimmed.starts_with('#') {
            job.append(trimmed, 0.0, fmt_comment.clone());
            continue;
        }
        if trimmed.starts_with('[') {
            job.append(trimmed, 0.0, fmt_sec.clone());
            continue;
        }
        let sep_idx = trimmed.find('=').or_else(|| trimmed.find(':'));
        if let Some(pos) = sep_idx {
            job.append(&trimmed[..pos], 0.0, fmt_key.clone());
            job.append(&trimmed[pos..pos + 1], 0.0, fmt_text.clone());
            let rest = &trimmed[pos + 1..];
            let mut j = 0;
            let rb = rest.as_bytes();
            while j < rb.len() {
                let b = rb[j];
                if b == b'#' {
                    job.append(&rest[j..], 0.0, fmt_comment.clone());
                    break;
                }
                if b == b'"' || b == b'\'' {
                    let s = j;
                    j += 1;
                    while j < rb.len() {
                        if rb[j] == b'\\' && j + 1 < rb.len() {
                            j += 2;
                            continue;
                        }
                        if rb[j] == b {
                            j += 1;
                            break;
                        }
                        j += 1;
                    }
                    job.append(&rest[s..j], 0.0, fmt_str.clone());
                    continue;
                }
                if b.is_ascii_digit() {
                    let s = j;
                    while j < rb.len()
                        && (rb[j].is_ascii_alphanumeric() || rb[j] == b'.' || rb[j] == b'_')
                    {
                        j += 1;
                    }
                    job.append(&rest[s..j], 0.0, fmt_num.clone());
                    continue;
                }
                if b.is_ascii_alphabetic() {
                    let s = j;
                    while j < rb.len() && (rb[j].is_ascii_alphanumeric() || rb[j] == b'_') {
                        j += 1;
                    }
                    let w = &rest[s..j];
                    let fmt = if matches!(w, "true" | "false" | "null" | "yes" | "no") {
                        &fmt_kw
                    } else {
                        &fmt_text
                    };
                    job.append(w, 0.0, fmt.clone());
                    continue;
                }
                let ch = rest[j..].chars().next().unwrap();
                let cl = ch.len_utf8();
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
            let s = i;
            i += 4;
            while i < len && !bytes[i..].starts_with(b"-->") {
                i += 1;
            }
            i = (i + 3).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let s = i;
            i += 2;
            while i < len && !bytes[i..].starts_with(b"*/") {
                i += 1;
            }
            i = (i + 2).min(len);
            job.append(&text[s..i], 0.0, fmt_comment.clone());
            continue;
        }
        let b = bytes[i];
        if b == b'<' {
            in_tag = true;
            let s = i;
            i += 1;
            if i < len && bytes[i] == b'/' {
                i += 1;
            }
            while i < len
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'-'
                    || bytes[i] == b':'
                    || bytes[i] == b'!')
            {
                i += 1;
            }
            job.append(&text[s..i], 0.0, fmt_tag.clone());
            continue;
        }
        if b == b'>' {
            in_tag = false;
            job.append(">", 0.0, fmt_tag.clone());
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            let s = i;
            i += 1;
            while i < len && bytes[i] != b && bytes[i] != b'\n' {
                i += 1;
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
        let ch = text[i..].chars().next().unwrap();
        let cl = ch.len_utf8();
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
        if li > 0 {
            job.append("\n", 0.0, fmt_text.clone());
        }
        let t = line.trim_start();
        if t.starts_with("```") {
            in_fence = !in_fence;
            job.append(line, 0.0, fmt_fence.clone());
            continue;
        }
        if in_fence {
            job.append(line, 0.0, fmt_code.clone());
            continue;
        }
        if t.starts_with('#') {
            job.append(line, 0.0, fmt_head.clone());
            continue;
        }
        let mut i = 0;
        let bytes = line.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'`' {
                let s = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'`' {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                job.append(&line[s..i], 0.0, fmt_code.clone());
                continue;
            }
            if bytes[i] == b'*' {
                let s = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'*' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i] == b'*' {
                    i += 1;
                }
                job.append(&line[s..i], 0.0, fmt_emph.clone());
                continue;
            }
            if i == 0 && (t.starts_with("- ") || t.starts_with("* ")) {
                let end = (line.len() - t.len() + 2).min(line.len());
                job.append(&line[..end], 0.0, fmt_bullet.clone());
                i = end;
                continue;
            }
            let ch = line[i..].chars().next().unwrap();
            let cl = ch.len_utf8();
            job.append(&line[i..i + cl], 0.0, fmt_text.clone());
            i += cl;
        }
    }
}
