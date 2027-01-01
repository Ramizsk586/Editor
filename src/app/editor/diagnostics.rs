use crate::app::editor::python::silent_command;
use crate::app::editor::languages::syntax;
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone)]
pub struct Diagnostic {
    pub path: PathBuf,
    pub line: usize, // 1-indexed
    pub col: usize,  // 1-indexed
    pub severity: Severity,
    pub message: String,
    pub quick_fix_import: Option<String>,
}

pub struct DiagnosticsState {
    pub items: Vec<Diagnostic>,
    in_flight_seq: u64,
    in_flight: HashMap<PathBuf, (u64, Receiver<(u64, PathBuf, Vec<Diagnostic>)>)>,
}

impl Default for DiagnosticsState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            in_flight_seq: 0,
            in_flight: HashMap::new(),
        }
    }
}

impl DiagnosticsState {
    pub fn counts_for(&self, path: Option<&PathBuf>) -> (usize, usize) {
        let mut errs = 0;
        let mut warns = 0;
        for d in &self.items {
            if path.map(|p| p == &d.path).unwrap_or(true) {
                match d.severity {
                    Severity::Error => errs += 1,
                    Severity::Warning => warns += 1,
                }
            }
        }
        (errs, warns)
    }

    pub fn items_for<'a>(&'a self, path: &'a PathBuf) -> impl Iterator<Item = &'a Diagnostic> {
        self.items.iter().filter(move |d| &d.path == path)
    }

    pub fn check_python(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        content: String,
        py_exe: String,
    ) {
        self.in_flight_seq += 1;
        let seq = self.in_flight_seq;

        // Fast instant static checks while real Python AST runs in background
        let instant = fast_static_check(&path, &content);
        self.items.retain(|d| d.path != path);
        self.items.extend(instant.iter().cloned());

        let (tx, rx) = mpsc::channel();
        self.in_flight.insert(path.clone(), (seq, rx));
        let ctx = ctx.clone();

        thread::spawn(move || {
            let mut diags = instant;

            // Real Python AST syntax check (handles every Python 3.x grammar rule accurately!)
            let script = "import ast, sys\nsrc = sys.stdin.buffer.read().decode('utf-8', 'replace')\ntry:\n    ast.parse(src)\nexcept (SyntaxError, ValueError) as e:\n    ln = getattr(e, 'lineno', None) or 1\n    col = getattr(e, 'offset', None) or 1\n    raw_msg = getattr(e, 'msg', None) or str(e) or 'SyntaxError'\n    msg = ' '.join(raw_msg.splitlines()).replace('|', '/')\n    print(f'{ln}|{col}|{type(e).__name__}: {msg}')\n";
            if let Ok(mut child) = silent_command(&py_exe)
                .env("PYTHONUTF8", "1")
                .env("PYTHONIOENCODING", "utf-8")
                .args(["-c", script])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let bytes = content.into_bytes();
                    thread::spawn(move || {
                        use std::io::Write;
                        let _ = stdin.write_all(&bytes);
                    });
                }
                if let Ok(out) = child.wait_with_output() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let trimmed = stdout.trim();
                    if !trimmed.is_empty() {
                        // Replace bracket/quote heuristic errors with authoritative Python AST error
                        diags.retain(|d| d.severity != Severity::Error);
                        for line in trimmed.lines() {
                            let mut parts = line.splitn(3, '|');
                            let ln = parts
                                .next()
                                .and_then(|s| s.parse::<usize>().ok())
                                .unwrap_or(1);
                            let col = parts
                                .next()
                                .and_then(|s| s.parse::<usize>().ok())
                                .unwrap_or(1);
                            let msg = parts.next().unwrap_or("SyntaxError").to_string();
                            diags.push(Diagnostic {
                                path: path.clone(),
                                line: ln,
                                col,
                                severity: Severity::Error,
                                message: msg,
                                quick_fix_import: None,
                            });
                        }
                    } else if out.status.success() {
                        // Valid Python syntax — clear any heuristic syntax error
                        diags.retain(|d| d.severity != Severity::Error);
                    }
                }
            }

            let _ = tx.send((seq, path, diags));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let mut completed = Vec::new();
        let mut remove_keys = Vec::new();
        for (key, (expected_seq, rx)) in &self.in_flight {
            match rx.try_recv() {
                Ok((seq, path, diags)) => {
                    if seq == *expected_seq {
                        completed.push((path, diags));
                    }
                    remove_keys.push(key.clone());
                }
                Err(TryRecvError::Disconnected) => {
                    remove_keys.push(key.clone());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        for key in remove_keys {
            self.in_flight.remove(&key);
        }
        for (path, diags) in completed {
            self.items.retain(|d| d.path != path);
            self.items.extend(diags);
        }
    }

    pub fn clear_path(&mut self, path: &PathBuf) {
        self.in_flight.remove(path);
        self.items.retain(|d| &d.path != path);
    }
}

/// Fast zero-latency bracket & string check for immediate feedback while typing.
pub fn fast_static_check(path: &PathBuf, text: &str) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let mut stack: Vec<(char, usize, usize)> = Vec::new();
    let mut in_triple: Option<char> = None;

    for (line_idx, line) in text.lines().enumerate() {
        let ln = line_idx + 1;
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        let mut in_str: Option<char> = None;

        while i < len {
            let b = bytes[i];
            if let Some(tq) = in_triple {
                if b as char == tq
                    && i + 2 < len
                    && bytes[i + 1] as char == tq
                    && bytes[i + 2] as char == tq
                {
                    in_triple = None;
                    i += 3;
                    continue;
                }
                i += 1;
                continue;
            }
            if let Some(sq) = in_str {
                if b == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b as char == sq {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            if b == b'#' {
                break;
            }
            if b == b'"' || b == b'\'' {
                let q = b as char;
                if i + 2 < len && bytes[i + 1] == b && bytes[i + 2] == b {
                    in_triple = Some(q);
                    i += 3;
                    continue;
                }
                in_str = Some(q);
                i += 1;
                continue;
            }
            match b {
                b'(' | b'[' | b'{' => stack.push((b as char, ln, i + 1)),
                b')' | b']' | b'}' => {
                    let close = b as char;
                    let expected = match close {
                        ')' => '(',
                        ']' => '[',
                        '}' => '{',
                        _ => '(',
                    };
                    match stack.last() {
                        Some(&(open, _, _)) if open == expected => {
                            stack.pop();
                        }
                        Some(&(open, _, _)) => {
                            diags.push(Diagnostic {
                                path: path.clone(),
                                line: ln,
                                col: i + 1,
                                severity: Severity::Error,
                                message: format!("Mismatched bracket: expected match for '{open}', found '{close}'"),
                                quick_fix_import: None,
                            });
                            stack.pop();
                        }
                        None => {
                            diags.push(Diagnostic {
                                path: path.clone(),
                                line: ln,
                                col: i + 1,
                                severity: Severity::Error,
                                message: format!("Unmatched closing bracket '{close}'"),
                                quick_fix_import: None,
                            });
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }

        if let Some(sq) = in_str {
            diags.push(Diagnostic {
                path: path.clone(),
                line: ln,
                col: len.max(1),
                severity: Severity::Error,
                message: format!("Unterminated string literal ({sq})"),
                quick_fix_import: None,
            });
        }
    }

    if let Some((open, ln, col)) = stack.first().copied() {
        diags.push(Diagnostic {
            path: path.clone(),
            line: ln,
            col,
            severity: Severity::Error,
            message: format!("Unclosed bracket '{open}'"),
            quick_fix_import: None,
        });
    }

    diags.extend(missing_import_warnings(path, text));
    diags
}

/// Detects common unimported Python symbols (e.g. `json`, `os`, `np`, `Path`)
/// and attaches one-click `quick_fix_import` suggestions via `syntax::smart_import_for`.
pub fn missing_import_warnings(path: &PathBuf, text: &str) -> Vec<Diagnostic> {
    let is_py = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("py") || e.eq_ignore_ascii_case("pyi"));
    if !is_py {
        return Vec::new();
    }

    // Collect already-imported aliases / names
    let mut imported: HashSet<String> = HashSet::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("import ") {
            for part in rest.split(',') {
                let p = part.trim();
                if let Some((_, alias)) = p.split_once(" as ") {
                    imported.insert(alias.trim().to_string());
                } else if let Some(first) = p.split('.').next() {
                    imported.insert(first.trim().to_string());
                }
            }
        } else if let Some(rest) = t.strip_prefix("from ") {
            if let Some((_, names)) = rest.split_once(" import ") {
                for part in names.split(',') {
                    let p = part.trim();
                    if let Some((_, alias)) = p.split_once(" as ") {
                        imported.insert(alias.trim().to_string());
                    } else {
                        let name = p
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect::<String>();
                        if !name.is_empty() {
                            imported.insert(name);
                        }
                    }
                }
            }
        }
    }

    let mut flagged: HashSet<&'static str> = HashSet::new();
    let mut out = Vec::new();
    let mut in_triple: Option<char> = None;

    for (line_idx, line) in text.lines().enumerate() {
        let ln = line_idx + 1;
        let t = line.trim_start();
        if in_triple.is_none()
            && (t.starts_with("import ")
                || t.starts_with("from ")
                || t.starts_with("def ")
                || t.starts_with("async def ")
                || t.starts_with("class "))
        {
            continue;
        }
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0;
        let mut in_str: Option<char> = None;
        let mut prev_non_space: u8 = 0;
        while i < len {
            let b = bytes[i];
            if let Some(tq) = in_triple {
                if b as char == tq
                    && i + 2 < len
                    && bytes[i + 1] as char == tq
                    && bytes[i + 2] as char == tq
                {
                    in_triple = None;
                    i += 3;
                    continue;
                }
                i += 1;
                continue;
            }
            if let Some(sq) = in_str {
                if b == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if b as char == sq {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            if b == b'#' {
                break;
            }
            if b == b'"' || b == b'\'' {
                let q = b as char;
                if i + 2 < len && bytes[i + 1] == b && bytes[i + 2] == b {
                    in_triple = Some(q);
                    i += 3;
                    continue;
                }
                in_str = Some(q);
                i += 1;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];
                let after_dot = prev_non_space == b'.';
                let next_byte = bytes[i..]
                    .iter()
                    .copied()
                    .find(|&c| c != b' ' && c != b'\t');
                let looks_used = matches!(next_byte, Some(b'.' | b'('));
                let is_assign_target = matches!(next_byte, Some(b'='));
                if !after_dot && looks_used && !is_assign_target && !imported.contains(word) {
                    if let Some(stmt) = syntax::smart_import_for(word) {
                        if flagged.insert(stmt) {
                            out.push(Diagnostic {
                                path: path.clone(),
                                line: ln,
                                col: start + 1,
                                severity: Severity::Warning,
                                message: format!("'{word}' is not imported — add `{stmt}`"),
                                quick_fix_import: Some(stmt.to_string()),
                            });
                        }
                    }
                }
                prev_non_space = bytes[i - 1];
                continue;
            }
            if b != b' ' && b != b'\t' {
                prev_non_space = b;
            }
            i += 1;
        }
    }
    out
}
