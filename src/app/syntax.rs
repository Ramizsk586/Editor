use eframe::egui::{
    text::{LayoutJob, TextFormat},
    Color32, FontId,
};

const COLOR_TEXT: Color32 = Color32::from_rgb(212, 212, 206);
const COLOR_VAR: Color32 = Color32::from_rgb(156, 220, 254);
const COLOR_KEYWORD: Color32 = Color32::from_rgb(197, 134, 192);
const COLOR_DECL_KW: Color32 = Color32::from_rgb(86, 156, 214);
const COLOR_BUILTIN: Color32 = Color32::from_rgb(78, 201, 176);
const COLOR_STRING: Color32 = Color32::from_rgb(206, 145, 120);
const COLOR_COMMENT: Color32 = Color32::from_rgb(106, 153, 85);
const COLOR_NUMBER: Color32 = Color32::from_rgb(181, 206, 168);
const COLOR_FUNC: Color32 = Color32::from_rgb(220, 220, 170);
const COLOR_DECORATOR: Color32 = Color32::from_rgb(220, 220, 170);
const COLOR_OP: Color32 = Color32::from_rgb(208, 208, 200);
const BRACKET_COLORS: [Color32; 3] = [
    Color32::from_rgb(255, 215, 0),
    Color32::from_rgb(218, 112, 214),
    Color32::from_rgb(86, 156, 214),
];

pub const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
    "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
    "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try",
    "while", "with", "yield", "match", "case",
];

pub const PYTHON_BUILTINS: &[&str] = &[
    "abs", "all", "any", "ascii", "bin", "bool", "breakpoint", "bytearray", "bytes", "callable",
    "chr", "classmethod", "compile", "complex", "delattr", "dict", "dir", "divmod", "enumerate",
    "eval", "exec", "filter", "float", "format", "frozenset", "getattr", "globals", "hasattr",
    "hash", "help", "hex", "id", "input", "int", "isinstance", "issubclass", "iter", "len", "list",
    "locals", "map", "max", "memoryview", "min", "next", "object", "oct", "open", "ord", "pow",
    "print", "property", "range", "repr", "reversed", "round", "set", "setattr", "slice",
    "sorted", "staticmethod", "str", "sum", "super", "tuple", "type", "vars", "zip",
    "__import__", "Exception", "ValueError", "TypeError", "KeyError", "IndexError",
    "RuntimeError", "AttributeError", "ImportError", "ZeroDivisionError", "FileNotFoundError",
];

pub const PYTHON_METHODS: &[&str] = &[
    "append", "clear", "copy", "count", "extend", "index", "insert", "pop", "remove", "reverse",
    "sort", "split", "rsplit", "splitlines", "join", "strip", "lstrip", "rstrip", "replace",
    "lower", "upper", "title", "capitalize", "startswith", "endswith", "find", "rfind", "format",
    "encode", "decode", "isdigit", "isalpha", "isalnum", "isspace", "keys", "values", "items",
    "get", "update", "setdefault", "add", "discard", "union", "intersection", "difference",
    "read", "readline", "readlines", "write", "writelines", "close", "__init__", "__str__",
    "__repr__", "__len__", "__add__", "__iter__", "__next__", "__enter__", "__exit__",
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
    pub line: usize,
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
    for s in extract_symbols(current_text) {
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
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("py"))
            {
                visited += 1;
                if let Ok(txt) = std::fs::read_to_string(&p) {
                    for s in extract_symbols(&txt) {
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

pub fn extract_symbols(text: &str) -> Vec<SymbolInfo> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("def ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.push(SymbolInfo {
                    name,
                    kind: "fn",
                    line: idx + 1,
                });
            }
        } else if let Some(rest) = trimmed.strip_prefix("async def ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.push(SymbolInfo {
                    name,
                    kind: "fn",
                    line: idx + 1,
                });
            }
        } else if let Some(rest) = trimmed.strip_prefix("class ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.push(SymbolInfo {
                    name,
                    kind: "class",
                    line: idx + 1,
                });
            }
        }
    }
    out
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
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(font_size);

    let make_fmt = |color: Color32| TextFormat {
        font_id: font.clone(),
        color,
        line_height: Some(font_size * 1.48),
        ..Default::default()
    };

    let fmt_text = make_fmt(COLOR_TEXT);
    let fmt_var = make_fmt(COLOR_VAR);
    let fmt_kw = make_fmt(COLOR_KEYWORD);
    let fmt_decl = make_fmt(COLOR_DECL_KW);
    let fmt_builtin = make_fmt(COLOR_BUILTIN);
    let fmt_str = make_fmt(COLOR_STRING);
    let fmt_comment = make_fmt(COLOR_COMMENT);
    let fmt_num = make_fmt(COLOR_NUMBER);
    let fmt_func = make_fmt(COLOR_FUNC);
    let fmt_dec = make_fmt(COLOR_DECORATOR);
    let fmt_op = make_fmt(COLOR_OP);
    let fmt_brackets = [
        make_fmt(BRACKET_COLORS[0]),
        make_fmt(BRACKET_COLORS[1]),
        make_fmt(BRACKET_COLORS[2]),
    ];

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut bracket_depth: usize = 0;
    let mut prev_word = "";

    while i < len {
        let b = bytes[i];

        // Python # comment
        if b == b'#' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_comment.clone());
            continue;
        }

        // Decorator @name
        if b == b'@' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_dec.clone());
            continue;
        }

        // String prefixes: f"", r"", b"", u"", fr""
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

        // Strings (single/double/triple)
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

        // Numbers (dec/hex/bin/oct/float)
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

        // Identifiers, keywords, builtins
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

        // Bracket pair colorization
        if matches!(b, b'(' | b'[' | b'{') {
            let fmt = &fmt_brackets[bracket_depth % BRACKET_COLORS.len()];
            bracket_depth += 1;
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }
        if matches!(b, b')' | b']' | b'}') {
            bracket_depth = bracket_depth.saturating_sub(1);
            let fmt = &fmt_brackets[bracket_depth % BRACKET_COLORS.len()];
            job.append(&text[i..i + 1], 0.0, fmt.clone());
            i += 1;
            prev_word = "";
            continue;
        }

        // Whitespace (batch contiguous spaces/newlines to reduce layout sections!)
        if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
            let start = i;
            while i < len && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, fmt_text.clone());
            continue;
        }

        // Operators / punctuation
        let ch = text[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        job.append(&text[i..i + ch_len], 0.0, fmt_op.clone());
        i += ch_len;
        if !matches!(b, b'.') {
            prev_word = "";
        }
    }

    job
}
