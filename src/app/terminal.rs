use super::python::silent_command;
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Color32, FontId,
};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;

// VS Code PowerShell-inspired terminal colors
const C_TEXT: Color32 = Color32::from_rgb(212, 212, 206);
const C_CMD: Color32 = Color32::from_rgb(220, 220, 170); // yellow command
const C_FLAG: Color32 = Color32::from_rgb(156, 220, 254); // light blue flags
const C_STR: Color32 = Color32::from_rgb(206, 145, 120); // warm orange strings
const C_NUM: Color32 = Color32::from_rgb(181, 206, 168); // soft green numbers
const C_FILE: Color32 = Color32::from_rgb(78, 201, 176); // teal .py / file paths
const C_PROMPT_DIR: Color32 = Color32::from_rgb(138, 198, 242); // soft cyan prompt
const C_ENV: Color32 = Color32::from_rgb(106, 185, 114); // green (venv)
const C_ERR: Color32 = Color32::from_rgb(244, 112, 103); // warm red errors
const C_WARN: Color32 = Color32::from_rgb(225, 192, 92); // warm yellow warnings

pub struct TermSuggestion {
    pub insert: String,
    pub display: String,
    pub kind: &'static str, // "kw" (cmd/flag), "var" (file/dir), "fn" (module/pkg)
}

enum TermEvent {
    Output(String),
    Exited(Option<i32>),
}

const BASE_CMDS: &[&str] = &[
    "python", "py", "pip", "conda", "uv", "pytest", "git", "cd", "dir", "ls", "cls", "clear",
    "mkdir", "rmdir", "cat", "type", "echo", "where",
];

const PYTHON_FLAGS: &[&str] = &[
    "--version",
    "--help",
    "-m",
    "-c",
    "-u",
    "-i",
    "-O",
    "-B",
    "-V",
    "-s",
    "-E",
    "-W",
    "-X",
    "--check-hash-based-pycs",
];

const PYTHON_MODULES: &[&str] = &[
    "pip",
    "venv",
    "pytest",
    "http.server",
    "json.tool",
    "unittest",
    "timeit",
    "pdb",
    "doctest",
    "zipapp",
];

const PIP_CMDS: &[&str] = &[
    "install",
    "uninstall",
    "list",
    "freeze",
    "show",
    "check",
    "cache",
    "--version",
    "--help",
];

const PIP_INSTALL_ITEMS: &[&str] = &[
    "--upgrade",
    "-r",
    "--no-cache-dir",
    "-e",
    "numpy",
    "pandas",
    "matplotlib",
    "requests",
    "flask",
    "django",
    "pytest",
    "scipy",
    "pillow",
];

const CONDA_CMDS: &[&str] = &[
    "env list",
    "create -n",
    "activate",
    "deactivate",
    "remove -n",
    "install",
    "list",
    "--version",
    "--help",
];

const UV_CMDS: &[&str] = &[
    "venv",
    "pip install",
    "run",
    "init",
    "add",
    "sync",
    "--version",
    "--help",
];

const GIT_CMDS: &[&str] = &[
    "status",
    "add .",
    "commit -m",
    "push",
    "pull",
    "log",
    "branch",
    "checkout",
    "diff",
    "clone",
    "--version",
];

pub struct TerminalState {
    pub open: bool,
    pub show_problems: bool,
    pub cwd: PathBuf,
    pub input: String,
    pub output: String,
    pub activated_env: Option<PathBuf>,
    pub activating: bool,
    pub history: Vec<String>,
    pub history_idx: Option<usize>,
    pub running: bool,
    pub debugging: bool,
    pub ac_index: usize,
    pub ac_dismissed: bool,
    pub shell: String,
    cached_cwd: Option<PathBuf>,
    cached_entries: Vec<(String, bool)>,
    rx: Option<Receiver<TermEvent>>,
    activate_rx: Option<Receiver<Result<(PathBuf, String), String>>>,
    child_stdin: Option<ChildStdin>,
    child_handle: Option<Arc<Mutex<Child>>>,
}

impl Default for TerminalState {
    fn default() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("C:\\"));
        Self {
            open: false,
            show_problems: false,
            cwd,
            input: String::new(),
            output: String::new(),
            activated_env: None,
            activating: false,
            history: Vec::new(),
            history_idx: None,
            running: false,
            debugging: false,
            ac_index: 0,
            ac_dismissed: false,
            shell: "powershell".to_string(),
            cached_cwd: None,
            cached_entries: Vec::new(),
            rx: None,
            activate_rx: None,
            child_stdin: None,
            child_handle: None,
        }
    }
}

impl TerminalState {
    pub fn set_cwd(&mut self, dir: &Path) {
        if self.cwd != dir {
            self.kill_running();
            self.output.clear();
            self.cwd = dir.to_path_buf();
            self.cached_cwd = None;
        }
    }

    pub fn invalidate_cache(&mut self) {
        self.cached_cwd = None;
    }

    fn ensure_cwd_cache(&mut self) {
        if self.cached_cwd.as_deref() == Some(self.cwd.as_path()) {
            return;
        }
        let mut entries = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.cwd) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                entries.push((name, is_dir));
            }
        }
        entries.sort_by(|a, b| {
            let a_py = a.0.to_lowercase().ends_with(".py");
            let b_py = b.0.to_lowercase().ends_with(".py");
            b_py.cmp(&a_py)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        self.cached_entries = entries;
        self.cached_cwd = Some(self.cwd.clone());
    }

    pub fn get_suggestions(&mut self) -> (usize, Vec<TermSuggestion>) {
        if self.running {
            return (0, Vec::new());
        }
        let input = self.input.clone();
        if input.is_empty() {
            return (0, Vec::new());
        }

        let trimmed_start = input.len() - input.trim_start().len();
        let after_lead = &input[trimmed_start..];
        let ends_with_space = input.ends_with(|c: char| c.is_whitespace());

        let parts: Vec<&str> = after_lead.split_whitespace().collect();
        if parts.is_empty() {
            return (0, Vec::new());
        }

        let token_start = if ends_with_space {
            input.len()
        } else {
            input
                .char_indices()
                .rfind(|&(_, c)| c.is_whitespace())
                .map(|(i, c)| i + c.len_utf8())
                .unwrap_or(trimmed_start)
        };
        let current = if ends_with_space {
            ""
        } else {
            &input[token_start..]
        };
        let cur_low = current.to_lowercase();
        let cmd_low = parts[0].to_lowercase();

        let mut out = Vec::new();

        if parts.len() == 1 && !ends_with_space {
            for &cmd in BASE_CMDS {
                if cmd.starts_with(&cur_low) && cmd != cur_low {
                    out.push(TermSuggestion {
                        insert: cmd.to_string(),
                        display: cmd.to_string(),
                        kind: "kw",
                    });
                }
            }
            out.truncate(10);
            return (token_start, out);
        }

        self.ensure_cwd_cache();

        let prev = if ends_with_space {
            parts.last().copied().unwrap_or("")
        } else if parts.len() >= 2 {
            parts[parts.len() - 2]
        } else {
            ""
        };
        let prev_low = prev.to_lowercase();

        match cmd_low.as_str() {
            "python" | "python3" | "py" => {
                if prev_low == "-m" {
                    for &m in PYTHON_MODULES {
                        if cur_low.is_empty() || m.to_lowercase().starts_with(&cur_low) {
                            out.push(TermSuggestion {
                                insert: m.to_string(),
                                display: m.to_string(),
                                kind: "fn",
                            });
                        }
                    }
                } else {
                    let flag_first = cur_low.starts_with('-');
                    let push_flags = |out: &mut Vec<TermSuggestion>| {
                        for &f in PYTHON_FLAGS {
                            if (cur_low.is_empty() || f.to_lowercase().starts_with(&cur_low))
                                && f != current
                            {
                                out.push(TermSuggestion {
                                    insert: f.to_string(),
                                    display: f.to_string(),
                                    kind: "kw",
                                });
                            }
                        }
                    };
                    let push_files = |entries: &[(String, bool)], out: &mut Vec<TermSuggestion>| {
                        for (name, is_dir) in entries {
                            if name.starts_with('.') {
                                continue;
                            }
                            let low = name.to_lowercase();
                            if !is_dir && !low.ends_with(".py") {
                                continue;
                            }
                            if cur_low.is_empty() || low.starts_with(&cur_low) {
                                let insert = if name.contains(' ') {
                                    format!("\"{name}\"")
                                } else {
                                    name.clone()
                                };
                                out.push(TermSuggestion {
                                    insert,
                                    display: if *is_dir {
                                        format!("{name}/")
                                    } else {
                                        name.clone()
                                    },
                                    kind: "var",
                                });
                            }
                        }
                    };

                    if flag_first {
                        push_flags(&mut out);
                    } else {
                        push_files(&self.cached_entries, &mut out);
                        push_flags(&mut out);
                    }
                }
            }
            "pip" => {
                if parts.len() == 1 || (parts.len() == 2 && !ends_with_space) {
                    for &c in PIP_CMDS {
                        if cur_low.is_empty() || c.starts_with(&cur_low) {
                            out.push(TermSuggestion {
                                insert: c.to_string(),
                                display: c.to_string(),
                                kind: "kw",
                            });
                        }
                    }
                } else if prev_low == "-r" {
                    for (name, is_dir) in &self.cached_entries {
                        if !is_dir
                            && (cur_low.is_empty() || name.to_lowercase().starts_with(&cur_low))
                        {
                            out.push(TermSuggestion {
                                insert: name.clone(),
                                display: name.clone(),
                                kind: "var",
                            });
                        }
                    }
                } else if parts.len() >= 2 && parts[1].eq_ignore_ascii_case("install") {
                    for &item in PIP_INSTALL_ITEMS {
                        if cur_low.is_empty() || item.to_lowercase().starts_with(&cur_low) {
                            out.push(TermSuggestion {
                                insert: item.to_string(),
                                display: item.to_string(),
                                kind: if item.starts_with('-') { "kw" } else { "fn" },
                            });
                        }
                    }
                }
            }
            "conda" => {
                for &c in CONDA_CMDS {
                    if cur_low.is_empty() || c.starts_with(&cur_low) {
                        out.push(TermSuggestion {
                            insert: c.to_string(),
                            display: c.to_string(),
                            kind: "kw",
                        });
                    }
                }
            }
            "uv" => {
                for &c in UV_CMDS {
                    if cur_low.is_empty() || c.starts_with(&cur_low) {
                        out.push(TermSuggestion {
                            insert: c.to_string(),
                            display: c.to_string(),
                            kind: "kw",
                        });
                    }
                }
            }
            "git" => {
                for &c in GIT_CMDS {
                    if cur_low.is_empty() || c.starts_with(&cur_low) {
                        out.push(TermSuggestion {
                            insert: c.to_string(),
                            display: c.to_string(),
                            kind: "kw",
                        });
                    }
                }
            }
            "cd" | "ls" | "dir" | "cat" | "type" | "rm" | "rmdir" => {
                let dirs_only = cmd_low == "cd" || cmd_low == "rmdir";
                for (name, is_dir) in &self.cached_entries {
                    if dirs_only && !is_dir {
                        continue;
                    }
                    if cur_low.is_empty() || name.to_lowercase().starts_with(&cur_low) {
                        let insert = if name.contains(' ') {
                            format!("\"{name}\"")
                        } else {
                            name.clone()
                        };
                        out.push(TermSuggestion {
                            insert,
                            display: if *is_dir {
                                format!("{name}/")
                            } else {
                                name.clone()
                            },
                            kind: "var",
                        });
                    }
                }
            }
            _ => {}
        }

        out.truncate(10);
        (token_start, out)
    }

    pub fn poll(&mut self) {
        let mut finished = false;
        if let Some(rx) = &self.rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    TermEvent::Output(chunk) => {
                        self.output.push_str(&chunk.replace("\r\n", "\n"));
                        if self.output.len() > 64_000 {
                            let cut = self.output.len() - 48_000;
                            let safe = self.output.ceil_char_boundary(cut);
                            self.output.drain(..safe);
                        }
                    }
                    TermEvent::Exited(code) => {
                        if !self.output.ends_with('\n') && !self.output.is_empty() {
                            self.output.push('\n');
                        }
                        if let Some(c) = code {
                            if c != 0 {
                                self.output
                                    .push_str(&format!("[Process exited with code {c}]\n"));
                            }
                        }
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.running = false;
            self.debugging = false;
            self.rx = None;
            self.child_stdin = None;
            self.child_handle = None;
            self.invalidate_cache();
        }

        if let Some(rx) = &self.activate_rx {
            match rx.try_recv() {
                Ok(Ok((env_path, ver))) => {
                    let name = env_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "venv".to_string());
                    self.activated_env = Some(env_path);
                    self.activating = false;
                    self.activate_rx = None;
                    if !self.output.is_empty() && !self.output.ends_with('\n') {
                        self.output.push('\n');
                    }
                    self.output
                        .push_str(&format!("[Activated Python environment: {name} ({ver})]\n"));
                }
                Ok(Err(msg)) => {
                    self.activating = false;
                    self.activate_rx = None;
                    if !self.output.is_empty() && !self.output.ends_with('\n') {
                        self.output.push('\n');
                    }
                    self.output
                        .push_str(&format!("[Failed to activate environment: {msg}]\n"));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.activating = false;
                    self.activate_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn activate_env(&mut self, ctx: &egui::Context, env_path: &Path) {
        if self.activating {
            return;
        }
        self.activating = true;
        let path_owned = env_path.to_path_buf();
        let (tx, rx) = mpsc::channel();
        self.activate_rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let py_exe = {
                let venv_py = path_owned.join("Scripts").join("python.exe");
                if venv_py.is_file() {
                    venv_py
                } else {
                    path_owned.join("python.exe")
                }
            };
            if !py_exe.is_file() {
                let _ = tx.send(Err("python.exe not found in environment".to_string()));
                ctx.request_repaint();
                return;
            }
            let mut cmd = silent_command(&py_exe.to_string_lossy());
            cmd.args(["-c", "import sys; print(sys.version.split()[0])"])
                .env("VIRTUAL_ENV", &path_owned);
            let scripts = path_owned.join("Scripts");
            if let Ok(orig_path) = std::env::var("PATH") {
                cmd.env("PATH", format!("{};{}", scripts.display(), orig_path));
            }
            let res = match cmd.output() {
                Ok(out) if out.status.success() => {
                    let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    Ok((
                        path_owned,
                        if ver.is_empty() {
                            "Python".to_string()
                        } else {
                            ver
                        },
                    ))
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    Err(if err.is_empty() {
                        "interpreter check failed".to_string()
                    } else {
                        err
                    })
                }
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    pub fn deactivate_env(&mut self) {
        if self.activated_env.take().is_some() {
            self.output.push_str("\n[Deactivated Python environment]\n");
        }
    }

    pub fn kill_running(&mut self) {
        if let Some(child_arc) = self.child_handle.take() {
            if let Ok(mut child) = child_arc.lock() {
                let _ = child.kill();
            }
        }
        self.child_stdin = None;
        if self.running {
            self.output.push_str("\n[Process stopped]\n");
            self.running = false;
            self.debugging = false;
            self.rx = None;
        }
    }

    pub fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let idx = match self.history_idx {
            None => self.history.len() - 1,
            Some(0) => 0,
            Some(i) => i - 1,
        };
        self.history_idx = Some(idx);
        self.input = self.history[idx].clone();
    }

    pub fn history_down(&mut self) {
        let Some(i) = self.history_idx else {
            return;
        };
        if i + 1 >= self.history.len() {
            self.history_idx = None;
            self.input.clear();
        } else {
            self.history_idx = Some(i + 1);
            self.input = self.history[i + 1].clone();
        }
    }

    fn spawn_streamed(&mut self, ctx: &egui::Context, mut command: std::process::Command) {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .current_dir(&self.cwd)
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONIOENCODING", "utf-8");

        if let Some(env) = &self.activated_env {
            let scripts = env.join("Scripts");
            let lib_bin = env.join("Library").join("bin");
            if let Ok(orig_path) = std::env::var("PATH") {
                if lib_bin.is_dir() {
                    command.env(
                        "PATH",
                        format!(
                            "{};{};{};{}",
                            scripts.display(),
                            env.display(),
                            lib_bin.display(),
                            orig_path
                        ),
                    );
                } else {
                    command.env("PATH", format!("{};{}", scripts.display(), orig_path));
                }
            }
            command.env("VIRTUAL_ENV", env);
        }

        match command.spawn() {
            Ok(mut child) => {
                let stdin = child.stdin.take();
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                let (tx, rx) = mpsc::channel();

                // Stream stdout live (supports input("prompt") with NO trailing newline!)
                let out_handle = stdout.map(|mut out| {
                    let tx_o = tx.clone();
                    let ctx_o = ctx.clone();
                    thread::spawn(move || {
                        let mut buf = [0u8; 1024];
                        loop {
                            match out.read(&mut buf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => {
                                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                                    if tx_o.send(TermEvent::Output(s)).is_err() {
                                        break;
                                    }
                                    ctx_o.request_repaint();
                                }
                            }
                        }
                    })
                });

                // Stream stderr live
                let err_handle = stderr.map(|mut err| {
                    let tx_e = tx.clone();
                    let ctx_e = ctx.clone();
                    thread::spawn(move || {
                        let mut buf = [0u8; 1024];
                        loop {
                            match err.read(&mut buf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => {
                                    let s = String::from_utf8_lossy(&buf[..n]).to_string();
                                    if tx_e.send(TermEvent::Output(s)).is_err() {
                                        break;
                                    }
                                    ctx_e.request_repaint();
                                }
                            }
                        }
                    })
                });

                let child_arc = Arc::new(Mutex::new(child));
                self.child_stdin = stdin;
                self.child_handle = Some(child_arc.clone());
                self.running = true;
                self.rx = Some(rx);

                // Watcher thread waits for exit AND joins reader threads before sending Exited
                let ctx_w = ctx.clone();
                thread::spawn(move || {
                    let status = loop {
                        thread::sleep(std::time::Duration::from_millis(60));
                        if let Ok(mut ch) = child_arc.lock() {
                            match ch.try_wait() {
                                Ok(Some(st)) => break Some(st.code()),
                                Ok(None) => continue,
                                Err(_) => break Some(None),
                            }
                        } else {
                            break Some(None);
                        }
                    };
                    if let Some(h) = out_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = err_handle {
                        let _ = h.join();
                    }
                    let _ = tx.send(TermEvent::Exited(status.flatten()));
                    ctx_w.request_repaint();
                });
            }
            Err(e) => {
                self.debugging = false;
                self.output.push_str(&format!("Error: {e}\n"));
            }
        }
    }

    /// Runs a Python file directly with `-u` (unbuffered) and live interactive stdin/stdout!
    pub fn run_python_file(&mut self, ctx: &egui::Context, py_exe: &str, file_path: &Path) {
        if self.running {
            self.kill_running();
        }
        self.open = true;
        self.show_problems = false;
        self.debugging = false;
        self.ac_dismissed = false;
        self.ac_index = 0;

        let fname = file_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "script.py".to_string());
        self.output.push_str(&format!("[Running {fname}]\n"));

        let mut command = silent_command(py_exe);
        command.arg("-u").arg(file_path);
        self.spawn_streamed(ctx, command);
    }

    pub fn debug_python_file(
        &mut self,
        ctx: &egui::Context,
        py_exe: &str,
        file_path: &Path,
        breakpoints: &[usize],
    ) {
        if self.running {
            self.kill_running();
        }
        self.open = true;
        self.show_problems = false;
        self.debugging = true;
        self.ac_dismissed = false;
        self.ac_index = 0;

        let fname = file_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "script.py".to_string());
        self.output
            .push_str(&format!("[Debugging {fname} (pdb)]\n"));
        if breakpoints.is_empty() {
            self.output.push_str("[Paused at line 1 — use Continue / Step / Into / Vars above, or click gutter to add breakpoints.]\n");
        }

        let mut command = silent_command(py_exe);
        command.args(["-u", "-m", "pdb"]).arg(file_path);
        self.spawn_streamed(ctx, command);
        for &ln in breakpoints {
            self.send_stdin_line(&format!("b {ln}"));
        }
        if !breakpoints.is_empty() {
            self.send_stdin_line("c");
        }
    }

    pub fn send_stdin_line(&mut self, line: &str) {
        if let Some(stdin) = self.child_stdin.as_mut() {
            let _ = stdin.write_all(format!("{line}\n").as_bytes());
            let _ = stdin.flush();
        }
    }

    fn format_prompt(&self, cmd_text: &str) -> String {
        let pfx = match self.shell.as_str() {
            "cmd" => "",
            _ => "PS ",
        };
        if let Some(env) = &self.activated_env {
            let name = env
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "venv".to_string());
            format!("({name}) {pfx}{}> {cmd_text}\n", self.cwd.display())
        } else {
            format!("{pfx}{}> {cmd_text}\n", self.cwd.display())
        }
    }

    pub fn run_raw(&mut self, ctx: &egui::Context, cmd_text: String) {
        let cmd_text = cmd_text.trim().to_string();
        if cmd_text.is_empty() {
            return;
        }
        if self.running {
            self.kill_running();
        }
        self.show_problems = false;
        self.ac_dismissed = false;
        self.ac_index = 0;

        if self.history.last().map(|s| s.as_str()) != Some(cmd_text.as_str()) {
            self.history.push(cmd_text.clone());
        }
        self.history_idx = None;

        let prefix = self.format_prompt(&cmd_text);
        self.output.push_str(&prefix);

        if cmd_text.eq_ignore_ascii_case("cls") || cmd_text.eq_ignore_ascii_case("clear") {
            self.output.clear();
            return;
        }

        let cd_rest = if cmd_text.len() >= 3
            && cmd_text.as_bytes()[..2].eq_ignore_ascii_case(b"cd")
            && cmd_text.as_bytes()[2] == b' '
            && !cmd_text.contains("&&")
            && !cmd_text.contains(';')
            && !cmd_text.contains('|')
        {
            Some(&cmd_text[3..])
        } else {
            None
        };
        if let Some(rest) = cd_rest {
            let raw = rest.trim().strip_prefix("/d").or_else(|| rest.trim().strip_prefix("/D")).unwrap_or(rest.trim());
            let target = self.cwd.join(raw.trim().trim_matches('"').trim_matches('\''));
            if target.is_dir() {
                if let Ok(canon) = target.canonicalize() {
                    let s = canon.to_string_lossy().to_string();
                    let cleaned = if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
                        format!(r"\\{unc}")
                    } else if let Some(plain) = s.strip_prefix(r"\\?\") {
                        plain.to_string()
                    } else {
                        s
                    };
                    self.cwd = PathBuf::from(cleaned);
                } else {
                    self.cwd = target;
                }
                self.invalidate_cache();
            } else {
                self.output.push_str("Error: Directory not found.\n");
            }
            return;
        }

        // Interactive TUI / agent CLIs need a real console (PTY) rather than piped stdin/stdout
        let first_tok = cmd_text
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches('"')
            .to_lowercase();
        let is_interactive_cli = matches!(
            first_tok.as_str(),
            "agy"
                | "antigravity"
                | "claude"
                | "codex"
                | "opencode"
                | "gemini"
                | "vim"
                | "nvim"
                | "nano"
                | "ipython"
                | "htop"
                | "lazygit"
        );
        if is_interactive_cli {
            let mut ext = std::process::Command::new("cmd");
            ext.current_dir(&self.cwd);
            let shell_exe = match self.shell.as_str() {
                "pwsh" => "pwsh",
                "cmd" => "cmd",
                _ => "powershell",
            };
            if shell_exe == "cmd" {
                ext.args(["/C", "start", "", "cmd", "/K", &cmd_text]);
            } else {
                ext.args([
                    "/C", "start", "", shell_exe, "-NoExit", "-Command", &cmd_text,
                ]);
            }
            match ext.spawn() {
                Ok(_) => {
                    self.output.push_str(&format!(
                        "[Launched '{first_tok}' in an external terminal window]\n"
                    ));
                }
                Err(e) => {
                    self.output
                        .push_str(&format!("Error launching '{first_tok}': {e}\n"));
                }
            }
            return;
        }

        // If running a plain `python script.py` command, pass -u so input()/print() work live!
        // Avoid inserting `-u` before Python Launcher version/list flags (e.g. `py -3`, `py -0p`).
        let ps_cmd = if cmd_text.starts_with("python ") && !cmd_text.contains(" -u ") {
            cmd_text.replacen("python ", "python -u ", 1)
        } else if let Some(after) = cmd_text.strip_prefix("py ") {
            let first_arg = after.trim_start().split_whitespace().next().unwrap_or("");
            let is_launcher_flag = first_arg.starts_with("-0")
                || first_arg.starts_with("-1")
                || first_arg.starts_with("-2")
                || first_arg.starts_with("-3")
                || first_arg == "--list"
                || first_arg == "-V";
            if !is_launcher_flag && !cmd_text.contains(" -u ") {
                cmd_text.replacen("py ", "py -u ", 1)
            } else {
                cmd_text
            }
        } else {
            cmd_text
        };
        let command = match self.shell.as_str() {
            "cmd" => {
                let mut c = silent_command("cmd");
                c.args(["/C", &ps_cmd]);
                c
            }
            "pwsh" => {
                let mut c = silent_command("pwsh");
                c.args(["-NoProfile", "-Command", &ps_cmd]);
                c
            }
            _ => {
                let mut c = silent_command("powershell");
                c.args(["-NoProfile", "-Command", &ps_cmd]);
                c
            }
        };
        self.spawn_streamed(ctx, command);
    }

    /// Sends input directly to running process stdin when running, otherwise executes a command.
    pub fn submit_input(&mut self, ctx: &egui::Context) {
        if self.running {
            let line = std::mem::take(&mut self.input);
            self.output.push_str(&format!("{line}\n"));
            if let Some(stdin) = self.child_stdin.as_mut() {
                let _ = stdin.write_all(format!("{line}\n").as_bytes());
                let _ = stdin.flush();
            }
        } else {
            let cmd = std::mem::take(&mut self.input);
            self.run_raw(ctx, cmd);
        }
    }
}

fn append_command_tokens(job: &mut LayoutJob, text: &str, font: &FontId) {
    let make = |c: Color32| TextFormat {
        font_id: font.clone(),
        color: c,
        line_height: Some(font.size * 1.38),
        ..Default::default()
    };
    let f_text = make(C_TEXT);
    let f_cmd = make(C_CMD);
    let f_flag = make(C_FLAG);
    let f_str = make(C_STR);
    let f_num = make(C_NUM);
    let f_file = make(C_FILE);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut first_token = true;

    while i < len {
        let b = bytes[i];
        if b == b' ' || b == b'\t' {
            let start = i;
            while i < len && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }
            job.append(&text[start..i], 0.0, f_text.clone());
            continue;
        }
        if b == b'"' || b == b'\'' {
            let q = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            job.append(&text[start..i], 0.0, f_str.clone());
            first_token = false;
            continue;
        }
        let start = i;
        while i < len && bytes[i] != b' ' && bytes[i] != b'\t' {
            i += 1;
        }
        let tok = &text[start..i];
        let fmt = if first_token {
            first_token = false;
            if tok == "&" {
                &f_flag
            } else {
                &f_cmd
            }
        } else if tok.starts_with('-') {
            &f_flag
        } else if tok.to_lowercase().ends_with(".py")
            || tok.contains('\\')
            || tok.contains('/')
            || tok.to_lowercase().ends_with(".txt")
        {
            &f_file
        } else if tok.chars().all(|c| c.is_ascii_digit() || c == '.') {
            &f_num
        } else {
            &f_text
        };
        job.append(tok, 0.0, fmt.clone());
    }
}

impl Drop for TerminalState {
    fn drop(&mut self) {
        self.kill_running();
    }
}

pub fn highlight_input(text: &str, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(font_size);
    append_command_tokens(&mut job, text, &font);
    job
}

pub fn highlight_output(text: &str, font_size: f32, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(font_size);
    let make = |c: Color32| TextFormat {
        font_id: font.clone(),
        color: c,
        line_height: Some(font_size * 1.38),
        ..Default::default()
    };
    let f_text = make(C_TEXT);
    let f_prompt = make(C_PROMPT_DIR);
    let f_env = make(C_ENV);
    let f_err = make(C_ERR);
    let f_warn = make(C_WARN);

    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            job.append("\n", 0.0, f_text.clone());
        }
        if line.is_empty() {
            continue;
        }
        if line.starts_with("[Activated Python environment:") || line.starts_with("[Running ") {
            job.append(line, 0.0, f_env.clone());
        } else if line.starts_with("[Failed to activate ") {
            job.append(line, 0.0, f_err.clone());
        } else if line.starts_with("[Deactivated Python environment]")
            || line.starts_with("[Process exited with code ")
            || line.starts_with("[Process stopped]")
        {
            job.append(line, 0.0, f_warn.clone());
        } else if let Some(gt) = line.find("> ") {
            let head = &line[..=gt];
            let is_ps_prompt =
                head.contains("PS ") && (head.starts_with("PS ") || head.starts_with('('));
            if is_ps_prompt {
                if head.starts_with('(') {
                    if let Some(close) = head.find(") ") {
                        job.append(&head[..=close], 0.0, f_env.clone());
                        job.append(&head[close + 1..], 0.0, f_prompt.clone());
                    } else {
                        job.append(head, 0.0, f_prompt.clone());
                    }
                } else {
                    job.append(head, 0.0, f_prompt.clone());
                }
                job.append(" ", 0.0, f_text.clone());
                append_command_tokens(&mut job, &line[gt + 2..], &font);
            } else {
                job.append(line, 0.0, f_text.clone());
            }
        } else {
            let low = line.to_lowercase();
            if low.contains("error")
                || low.contains("traceback")
                || low.contains("exception")
                || low.contains("not recognized")
                || low.contains("cannot find")
            {
                job.append(line, 0.0, f_err.clone());
            } else if low.contains("warning") {
                job.append(line, 0.0, f_warn.clone());
            } else {
                job.append(line, 0.0, f_text.clone());
            }
        }
    }

    job
}
