use super::python::silent_command;
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    #[allow(dead_code)]
    Warning,
}

#[derive(Clone)]
pub struct Diagnostic {
    pub path: PathBuf,
    pub line: usize, // 1-indexed
    pub col: usize,  // 1-indexed
    pub severity: Severity,
    pub message: String,
}

pub struct DiagnosticsState {
    pub items: Vec<Diagnostic>,
    in_flight_seq: u64,
    in_flight_rx: Option<Receiver<(u64, PathBuf, Vec<Diagnostic>)>>,
}

impl Default for DiagnosticsState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            in_flight_seq: 0,
            in_flight_rx: None,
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

    pub fn check_python(&mut self, ctx: &egui::Context, path: PathBuf, content: String, py_exe: String) {
        self.in_flight_seq += 1;
        let seq = self.in_flight_seq;

        // Fast instant static checks while real Python AST runs in background
        let instant = fast_static_check(&path, &content);
        self.items.retain(|d| d.path != path);
        self.items.extend(instant);

        let (tx, rx) = mpsc::channel();
        self.in_flight_rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let mut diags = fast_static_check(&path, &content);

            // Real Python AST syntax check (handles every Python 3.x grammar rule accurately!)
            let script = "import ast, sys\nsrc = sys.stdin.buffer.read().decode('utf-8', 'replace')\ntry:\n    ast.parse(src)\nexcept SyntaxError as e:\n    ln = e.lineno or 1\n    col = e.offset or 1\n    msg = (e.msg or 'SyntaxError').replace('|', '/')\n    print(f'{ln}|{col}|{type(e).__name__}: {msg}')\n";
            if let Ok(mut child) = silent_command(&py_exe)
                .args(["-c", script])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    use std::io::Write;
                    let _ = stdin.write_all(content.as_bytes());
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
        if let Some(rx) = &self.in_flight_rx {
            if let Ok((seq, path, diags)) = rx.try_recv() {
                if seq == self.in_flight_seq {
                    self.items.retain(|d| d.path != path);
                    self.items.extend(diags);
                    self.in_flight_rx = None;
                }
            }
        }
    }

    pub fn clear_path(&mut self, path: &PathBuf) {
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
        });
    }

    diags
}
