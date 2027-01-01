use eframe::egui::{
    self, Color32, FontFamily, FontId, Frame, Id, Margin, Rounding, ScrollArea, Sense, Stroke,
    TextEdit, Vec2,
};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use crate::app::preview::markdown;
use crate::app::editor::languages::syntax;
use crate::app::ui::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CellType {
    Code,
    Markdown,
}

#[derive(Clone)]
pub enum CellOutput {
    Stream {
        name: String,
        text: String,
    },
    Result {
        text: String,
    },
    Error {
        ename: String,
        evalue: String,
        traceback: String,
    },
}

#[derive(Clone)]
pub struct NotebookCell {
    pub id: u64,
    pub cell_type: CellType,
    pub source: String,
    pub execution_count: Option<u32>,
    pub outputs: Vec<CellOutput>,
    pub editing_md: bool,
    pub running: bool,
}

enum KernelMsg {
    Stream {
        cell_id: u64,
        name: String,
        text: String,
    },
    InputRequest {
        cell_id: u64,
        prompt: String,
    },
    Done {
        cell_id: u64,
        result: Option<String>,
        error: Option<(String, String, String)>,
    },
}

struct NotebookKernel {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<KernelMsg>,
    python_exe: String,
}

const KERNEL_BOOTSTRAP: &str = r#"
import ast, builtins, io, json, sys, threading, traceback, contextlib

_real_stdin = sys.stdin
_real_stdout = sys.stdout
_ns = {"__name__": "__main__"}
_active_cid = 0
_send_lock = threading.Lock()

def _send(obj):
    with _send_lock:
        _real_stdout.write(json.dumps(obj) + "\n")
        _real_stdout.flush()

class _StreamWriter:
    encoding = "utf-8"
    errors = "replace"
    def __init__(self, name):
        self._name = name
    def write(self, s):
        if s:
            _send({"type": "stream", "id": _active_cid, "name": self._name, "text": str(s)})
        return len(s)
    def writelines(self, lines):
        for line in lines:
            self.write(line)
    def flush(self):
        pass
    def isatty(self):
        return False
    def readable(self):
        return False
    def writable(self):
        return True
    def seekable(self):
        return False

def _nb_input(prompt=""):
    if prompt:
        _send({"type": "stream", "id": _active_cid, "name": "stdout", "text": str(prompt)})
    _send({"type": "input_request", "id": _active_cid, "prompt": str(prompt)})
    line = _real_stdin.readline()
    if not line:
        raise EOFError("Kernel stdin closed")
    try:
        msg = json.loads(line)
        val = str(msg.get("value", ""))
    except Exception:
        val = line.rstrip("\r\n")
    _send({"type": "stream", "id": _active_cid, "name": "stdout", "text": val + "\n"})
    return val

builtins.input = _nb_input

while True:
    line = _real_stdin.readline()
    if not line:
        break
    try:
        req = json.loads(line)
    except Exception:
        continue
    if req.get("type") not in (None, "execute"):
        continue
    _active_cid = req.get("id", 0)
    code = req.get("code", "")
    result = None
    err_obj = None
    out_w = _StreamWriter("stdout")
    err_w = _StreamWriter("stderr")
    try:
        tree = ast.parse(code, filename="<cell>", mode="exec")
        last_expr = None
        if tree.body and isinstance(tree.body[-1], ast.Expr):
            last_expr = ast.Expression(tree.body.pop().value)
        with contextlib.redirect_stdout(out_w), contextlib.redirect_stderr(err_w):
            if tree.body:
                exec(compile(tree, "<cell>", "exec"), _ns)
            if last_expr is not None:
                val = eval(compile(last_expr, "<cell>", "eval"), _ns)
                if val is not None:
                    _ns["_"] = val
                    result = repr(val)
    except BaseException as e:
        tb = traceback.format_exc()
        err_obj = [type(e).__name__, str(e), tb]
    _send({
        "type": "done",
        "id": _active_cid,
        "result": result,
        "error": err_obj,
    })
"#;

impl NotebookKernel {
    fn start(python_exe: &str, cwd: Option<&Path>) -> Result<Self, String> {
        let mut cmd = Command::new(python_exe);
        cmd.arg("-u")
            .arg("-c")
            .arg(KERNEL_BOOTSTRAP)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(dir) = cwd {
            if dir.is_dir() {
                cmd.current_dir(dir);
            }
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start Python ({python_exe}): {e}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open kernel stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open kernel stdout".to_string())?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut raw = Vec::new();
            loop {
                raw.clear();
                match reader.read_until(b'\n', &mut raw) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&raw);
                        if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                            let msg_type = v.get("type").and_then(|x| x.as_str()).unwrap_or("done");
                            let cell_id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                            let parsed = match msg_type {
                                "stream" => {
                                    let name = v
                                        .get("name")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("stdout")
                                        .to_string();
                                    let text = v
                                        .get("text")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    KernelMsg::Stream {
                                        cell_id,
                                        name,
                                        text,
                                    }
                                }
                                "input_request" => {
                                    let prompt = v
                                        .get("prompt")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    KernelMsg::InputRequest { cell_id, prompt }
                                }
                                _ => {
                                    let result = v
                                        .get("result")
                                        .and_then(|x| x.as_str())
                                        .map(|s| s.to_string());
                                    let error = v.get("error").and_then(|e| e.as_array()).and_then(|arr| {
                                        if arr.len() >= 3 {
                                            Some((
                                                arr[0].as_str().unwrap_or("Error").to_string(),
                                                arr[1].as_str().unwrap_or("").to_string(),
                                                arr[2].as_str().unwrap_or("").to_string(),
                                            ))
                                        } else {
                                            None
                                        }
                                    });
                                    KernelMsg::Done {
                                        cell_id,
                                        result,
                                        error,
                                    }
                                }
                            };
                            if tx.send(parsed).is_err() {
                                break;
                            }
                        }
                    }
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            rx,
            python_exe: python_exe.to_string(),
        })
    }

    fn execute(&mut self, cell_id: u64, code: &str) -> Result<(), String> {
        let payload = json!({ "type": "execute", "id": cell_id, "code": code }).to_string();
        writeln!(self.stdin, "{payload}").map_err(|e| format!("Kernel write failed: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("Kernel flush failed: {e}"))?;
        Ok(())
    }

    fn send_input_reply(&mut self, value: &str) -> Result<(), String> {
        let payload = json!({ "type": "input_reply", "value": value }).to_string();
        writeln!(self.stdin, "{payload}").map_err(|e| format!("Kernel write failed: {e}"))?;
        self.stdin
            .flush()
            .map_err(|e| format!("Kernel flush failed: {e}"))?;
        Ok(())
    }

    fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for NotebookKernel {
    fn drop(&mut self) {
        self.kill();
    }
}

pub struct NotebookState {
    pub cells: Vec<NotebookCell>,
    next_id: u64,
    exec_counter: u32,
    selected_cell: Option<usize>,
    kernel: Option<NotebookKernel>,
    pub busy: bool,
    run_queue: VecDeque<u64>,
    status: String,
    raw_metadata: Value,
    pending_input: Option<(u64, String)>,
    input_buf: String,
}

impl NotebookState {
    pub fn empty() -> Self {
        Self {
            cells: vec![NotebookCell {
                id: 1,
                cell_type: CellType::Code,
                source: String::new(),
                execution_count: None,
                outputs: Vec::new(),
                editing_md: false,
                running: false,
            }],
            next_id: 2,
            exec_counter: 0,
            selected_cell: Some(0),
            kernel: None,
            busy: false,
            run_queue: VecDeque::new(),
            status: "Kernel idle".to_string(),
            raw_metadata: json!({
                "kernelspec": {
                    "display_name": "Python 3",
                    "language": "python",
                    "name": "python3"
                },
                "language_info": {
                    "name": "python"
                }
            }),
            pending_input: None,
            input_buf: String::new(),
        }
    }

    pub fn from_ipynb_json(text: &str) -> Self {
        let cleaned = text.strip_prefix('\u{feff}').unwrap_or(text);
        let Ok(v) = serde_json::from_str::<Value>(cleaned) else {
            let mut nb = Self::empty();
            nb.status = "Invalid notebook JSON (opened empty view)".to_string();
            return nb;
        };
        let metadata = v.get("metadata").cloned().unwrap_or_else(|| {
            json!({
                "kernelspec": {
                    "display_name": "Python 3",
                    "language": "python",
                    "name": "python3"
                },
                "language_info": {
                    "name": "python"
                }
            })
        });
        let mut cells = Vec::new();
        let mut next_id: u64 = 1;
        let mut max_exec: u32 = 0;

        if let Some(arr) = v.get("cells").and_then(|c| c.as_array()) {
            for c in arr {
                let ct = match c.get("cell_type").and_then(|x| x.as_str()) {
                    Some("markdown") => CellType::Markdown,
                    _ => CellType::Code,
                };
                let source = match c.get("source") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Array(lines)) => lines
                        .iter()
                        .filter_map(|l| l.as_str())
                        .collect::<Vec<_>>()
                        .join(""),
                    _ => String::new(),
                };
                let exec_count = c
                    .get("execution_count")
                    .and_then(|x| x.as_u64())
                    .map(|n| n as u32);
                if let Some(n) = exec_count {
                    max_exec = max_exec.max(n);
                }
                let mut outputs = Vec::new();
                if let Some(outs) = c.get("outputs").and_then(|x| x.as_array()) {
                    for o in outs {
                        let otype = o.get("output_type").and_then(|x| x.as_str()).unwrap_or("");
                        match otype {
                            "stream" => {
                                let name = o
                                    .get("name")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("stdout")
                                    .to_string();
                                let text = value_to_text(o.get("text"));
                                outputs.push(CellOutput::Stream { name, text });
                            }
                            "execute_result" | "display_data" => {
                                if let Some(data) = o.get("data") {
                                    let text = value_to_text(data.get("text/plain"));
                                    if !text.is_empty() {
                                        outputs.push(CellOutput::Result { text });
                                    }
                                }
                            }
                            "error" => {
                                let ename = o
                                    .get("ename")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("Error")
                                    .to_string();
                                let evalue = o
                                    .get("evalue")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let traceback = match o.get("traceback") {
                                    Some(Value::Array(lines)) => lines
                                        .iter()
                                        .filter_map(|l| l.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                    _ => String::new(),
                                };
                                outputs.push(CellOutput::Error {
                                    ename,
                                    evalue,
                                    traceback,
                                });
                            }
                            _ => {}
                        }
                    }
                }
                let editing_md = source.trim().is_empty();
                cells.push(NotebookCell {
                    id: next_id,
                    cell_type: ct,
                    source,
                    execution_count: exec_count,
                    outputs,
                    editing_md,
                    running: false,
                });
                next_id += 1;
            }
        }
        if cells.is_empty() {
            return Self::empty();
        }
        Self {
            cells,
            next_id,
            exec_counter: max_exec,
            selected_cell: Some(0),
            kernel: None,
            busy: false,
            run_queue: VecDeque::new(),
            status: "Kernel idle".to_string(),
            raw_metadata: metadata,
            pending_input: None,
            input_buf: String::new(),
        }
    }

    pub fn to_ipynb_json(&self) -> String {
        let cells_json: Vec<Value> = self
            .cells
            .iter()
            .map(|c| {
                let source_lines = split_source_lines(&c.source);
                match c.cell_type {
                    CellType::Markdown => json!({
                        "cell_type": "markdown",
                        "metadata": {},
                        "source": source_lines,
                    }),
                    CellType::Code => {
                        let outs: Vec<Value> = c
                            .outputs
                            .iter()
                            .map(|o| match o {
                                CellOutput::Stream { name, text } => json!({
                                    "name": name,
                                    "output_type": "stream",
                                    "text": split_source_lines(text),
                                }),
                                CellOutput::Result { text } => json!({
                                    "data": { "text/plain": split_source_lines(text) },
                                    "execution_count": c.execution_count,
                                    "metadata": {},
                                    "output_type": "execute_result",
                                }),
                                CellOutput::Error {
                                    ename,
                                    evalue,
                                    traceback,
                                } => json!({
                                    "ename": ename,
                                    "evalue": evalue,
                                    "output_type": "error",
                                    "traceback": traceback.lines().collect::<Vec<_>>(),
                                }),
                            })
                            .collect();
                        json!({
                            "cell_type": "code",
                            "execution_count": c.execution_count,
                            "metadata": {},
                            "outputs": outs,
                            "source": source_lines,
                        })
                    }
                }
            })
            .collect();

        let root = json!({
            "cells": cells_json,
            "metadata": self.raw_metadata,
            "nbformat": 4,
            "nbformat_minor": 5,
        });
        serde_json::to_string_pretty(&root).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn poll_kernel(&mut self, python_exe: &str, cwd: Option<&Path>) -> bool {
        let mut changed = false;
        let mut msgs = Vec::new();
        let mut disconnected = false;
        if let Some(k) = &self.kernel {
            loop {
                match k.rx.try_recv() {
                    Ok(m) => msgs.push(m),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for msg in msgs {
            match msg {
                KernelMsg::Stream {
                    cell_id,
                    name,
                    text,
                } => {
                    changed = true;
                    if let Some(cell) = self.cells.iter_mut().find(|c| c.id == cell_id) {
                        if let Some(CellOutput::Stream {
                            name: last_name,
                            text: last_text,
                        }) = cell.outputs.last_mut()
                        {
                            if *last_name == name {
                                last_text.push_str(&text);
                                continue;
                            }
                        }
                        cell.outputs.push(CellOutput::Stream { name, text });
                    }
                }
                KernelMsg::InputRequest { cell_id, prompt } => {
                    changed = true;
                    self.pending_input = Some((cell_id, prompt));
                    self.input_buf.clear();
                    self.status = "Waiting for input...".to_string();
                }
                KernelMsg::Done {
                    cell_id,
                    result,
                    error,
                } => {
                    self.busy = false;
                    self.pending_input = None;
                    changed = true;
                    if let Some(cell) = self.cells.iter_mut().find(|c| c.id == cell_id) {
                        cell.running = false;
                        self.exec_counter += 1;
                        cell.execution_count = Some(self.exec_counter);
                        if let Some(res) = result {
                            cell.outputs.push(CellOutput::Result { text: res });
                        }
                        if let Some((ename, evalue, traceback)) = error {
                            cell.outputs.push(CellOutput::Error {
                                ename,
                                evalue,
                                traceback,
                            });
                        }
                    }
                    self.status = "Kernel idle".to_string();
                }
            }
        }
        if disconnected {
            self.kernel = None;
            if self.busy {
                self.busy = false;
                self.pending_input = None;
                self.run_queue.clear();
                for c in &mut self.cells {
                    c.running = false;
                }
                self.status = "Kernel exited unexpectedly".to_string();
                changed = true;
            }
        }
        if !self.busy {
            if let Some(next_id) = self.run_queue.pop_front() {
                self.dispatch_cell(next_id, python_exe, cwd);
            }
        }
        changed
    }

    fn ensure_kernel(&mut self, python_exe: &str, cwd: Option<&Path>) -> bool {
        let needs_restart = match &self.kernel {
            None => true,
            Some(k) => k.python_exe != python_exe,
        };
        if needs_restart {
            if let Some(mut old) = self.kernel.take() {
                old.kill();
            }
            match NotebookKernel::start(python_exe, cwd) {
                Ok(k) => {
                    self.kernel = Some(k);
                    self.status = "Kernel ready".to_string();
                    true
                }
                Err(e) => {
                    self.status = e;
                    false
                }
            }
        } else {
            true
        }
    }

    fn dispatch_cell(&mut self, cell_id: u64, python_exe: &str, cwd: Option<&Path>) {
        if !self.ensure_kernel(python_exe, cwd) {
            self.busy = false;
            return;
        }
        let code = match self.cells.iter().find(|c| c.id == cell_id) {
            Some(c) => c.source.clone(),
            None => return,
        };
        if let Some(cell) = self.cells.iter_mut().find(|c| c.id == cell_id) {
            cell.outputs.clear();
            cell.running = true;
        }
        self.pending_input = None;
        if let Some(k) = &mut self.kernel {
            if let Err(e) = k.execute(cell_id, &code) {
                self.status = e;
                self.busy = false;
                if let Some(cell) = self.cells.iter_mut().find(|c| c.id == cell_id) {
                    cell.running = false;
                }
            } else {
                self.busy = true;
                self.status = "Running...".to_string();
            }
        }
    }

    pub fn run_cell(&mut self, idx: usize, python_exe: &str, cwd: Option<&Path>) {
        if let Some(cell) = self.cells.get(idx) {
            if cell.cell_type != CellType::Code {
                return;
            }
            let cid = cell.id;
            if self.busy {
                self.run_queue.push_back(cid);
            } else {
                self.dispatch_cell(cid, python_exe, cwd);
            }
        }
    }

    pub fn restart_kernel(&mut self) {
        if let Some(mut k) = self.kernel.take() {
            k.kill();
        }
        self.busy = false;
        self.pending_input = None;
        self.input_buf.clear();
        self.run_queue.clear();
        for c in &mut self.cells {
            c.running = false;
        }
        self.status = "Kernel restarted".to_string();
    }
}

fn value_to_text(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|l| l.as_str())
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}

fn split_source_lines(s: &str) -> Vec<String> {
    if s.is_empty() {
        return Vec::new();
    }
    let parts: Vec<&str> = s.split('\n').collect();
    parts
        .iter()
        .enumerate()
        .map(|(i, line)| {
            if i + 1 < parts.len() {
                format!("{line}\n")
            } else {
                (*line).to_string()
            }
        })
        .collect()
}

pub fn draw_notebook_view(
    ui: &mut egui::Ui,
    nb: &mut NotebookState,
    python_exe: &str,
    cwd: Option<&Path>,
    font_size: f32,
) -> bool {
    let mut dirty = nb.poll_kernel(python_exe, cwd);
    if nb.busy {
        ui.ctx().request_repaint();
    }

    let bg_toolbar = theme::BG_TAB_BAR;
    let border = theme::BORDER;
    let accent = theme::ACCENT_BLUE;
    let text_pri = theme::TEXT_PRIMARY;
    let text_mut = theme::TEXT_MUTED;

    // Toolbar
    Frame::none()
        .fill(bg_toolbar)
        .stroke(Stroke::new(1.0_f32, border))
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                if nb_icon_btn(ui, "add_code", "Add Code Cell", text_pri).clicked() {
                    let id = nb.next_id;
                    nb.next_id += 1;
                    let ins = nb.selected_cell.map(|i| i + 1).unwrap_or(nb.cells.len());
                    nb.cells.insert(
                        ins.min(nb.cells.len()),
                        NotebookCell {
                            id,
                            cell_type: CellType::Code,
                            source: String::new(),
                            execution_count: None,
                            outputs: Vec::new(),
                            editing_md: false,
                            running: false,
                        },
                    );
                    nb.selected_cell = Some(ins.min(nb.cells.len() - 1));
                    dirty = true;
                }
                if nb_icon_btn(ui, "add_md", "Add Markdown Cell", text_pri).clicked() {
                    let id = nb.next_id;
                    nb.next_id += 1;
                    let ins = nb.selected_cell.map(|i| i + 1).unwrap_or(nb.cells.len());
                    nb.cells.insert(
                        ins.min(nb.cells.len()),
                        NotebookCell {
                            id,
                            cell_type: CellType::Markdown,
                            source: String::new(),
                            execution_count: None,
                            outputs: Vec::new(),
                            editing_md: true,
                            running: false,
                        },
                    );
                    nb.selected_cell = Some(ins.min(nb.cells.len() - 1));
                    dirty = true;
                }
                ui.add_space(4.0);
                let (sep_r, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), Sense::hover());
                ui.painter().line_segment(
                    [sep_r.center_top(), sep_r.center_bottom()],
                    Stroke::new(1.0_f32, border),
                );
                ui.add_space(4.0);
                if nb_icon_btn(ui, "run_all", "Run All Cells", theme::ACCENT_GREEN).clicked() {
                    for c in &nb.cells {
                        if c.cell_type == CellType::Code && !nb.run_queue.contains(&c.id) {
                            nb.run_queue.push_back(c.id);
                        }
                    }
                    if !nb.busy {
                        if let Some(next_id) = nb.run_queue.pop_front() {
                            nb.dispatch_cell(next_id, python_exe, cwd);
                        }
                    }
                }
                if nb_icon_btn(ui, "restart", "Restart Kernel", text_pri).clicked() {
                    nb.restart_kernel();
                }
                if nb_icon_btn(ui, "clear", "Clear All Outputs", text_mut).clicked() {
                    for c in &mut nb.cells {
                        c.outputs.clear();
                        c.execution_count = None;
                    }
                    dirty = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status_col = if nb.busy { accent } else { text_mut };
                    ui.label(egui::RichText::new(&nb.status).size(11.5).color(status_col));
                    ui.label(
                        egui::RichText::new(
                            Path::new(python_exe)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(python_exe),
                        )
                        .size(11.0)
                        .color(text_pri),
                    );
                });
            });
        });

    let mut run_idx: Option<usize> = None;
    let mut del_idx: Option<usize> = None;
    let mut submit_input: Option<String> = None;

    ScrollArea::vertical()
        .id_salt("ipynb_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(10.0);
            for (idx, cell) in nb.cells.iter_mut().enumerate() {
                let selected = nb.selected_cell == Some(idx);
                let cell_bg = if selected {
                    theme::BG_EDITOR_ACTIVE_LINE
                } else {
                    theme::BG_EDITOR
                };
                let cell_stroke = if selected {
                    Stroke::new(1.0_f32, accent)
                } else {
                    Stroke::new(1.0_f32, border)
                };

                Frame::none()
                    .fill(cell_bg)
                    .stroke(cell_stroke)
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(10.0, 8.0))
                    .outer_margin(Margin::symmetric(12.0, 4.0))
                    .show(ui, |ui| {
                        // Cell header bar
                        let hdr = ui.horizontal(|ui| {
                            if cell.cell_type == CellType::Code {
                                let label = if cell.running {
                                    "[*]".to_string()
                                } else if let Some(n) = cell.execution_count {
                                    format!("[{n}]")
                                } else {
                                    "[ ]".to_string()
                                };
                                ui.label(
                                    egui::RichText::new(label)
                                        .monospace()
                                        .size(11.5)
                                        .color(if cell.running { accent } else { text_mut }),
                                );
                                if nb_icon_btn(ui, "run", "Run Cell", theme::ACCENT_GREEN).clicked()
                                {
                                    run_idx = Some(idx);
                                }
                            } else {
                                let icon_kind = if cell.editing_md { "preview" } else { "edit" };
                                let tip = if cell.editing_md {
                                    "Preview Markdown"
                                } else {
                                    "Edit Markdown"
                                };
                                if nb_icon_btn(ui, icon_kind, tip, text_pri).clicked() {
                                    cell.editing_md = !cell.editing_md;
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                    if nb_icon_btn(ui, "delete", "Delete Cell", text_mut).clicked()
                                    {
                                        del_idx = Some(idx);
                                    }
                                },
                            );
                        });
                        if hdr.response.interact(Sense::click()).clicked() {
                            nb.selected_cell = Some(idx);
                        }

                        ui.add_space(4.0);

                        match cell.cell_type {
                            CellType::Code => {
                                let code_font = FontId::new(font_size, FontFamily::Monospace);
                                let mut layouter =
                                    |ui: &egui::Ui, string: &str, wrap_width: f32| {
                                        let job =
                                            syntax::highlight_code(string, font_size, wrap_width);
                                        ui.fonts(|f| f.layout_job(job))
                                    };
                                let rows = cell.source.lines().count().clamp(2, 24);
                                let te = TextEdit::multiline(&mut cell.source)
                                    .id(Id::new(("ipynb_cell", cell.id)))
                                    .font(code_font)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(rows)
                                    .frame(false)
                                    .layouter(&mut layouter);
                                let resp = ui.add(te);
                                if resp.gained_focus() || resp.clicked() {
                                    nb.selected_cell = Some(idx);
                                }
                                if resp.changed() {
                                    dirty = true;
                                }

                                // Outputs
                                if !cell.outputs.is_empty() {
                                    ui.add_space(6.0);
                                    Frame::none()
                                        .fill(theme::BG_TERMINAL)
                                        .rounding(Rounding::same(4.0))
                                        .inner_margin(Margin::symmetric(8.0, 6.0))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            for out in &cell.outputs {
                                                match out {
                                                    CellOutput::Stream { name, text } => {
                                                        let col = if name == "stderr" {
                                                            Color32::from_rgb(248, 113, 113)
                                                        } else {
                                                            text_pri
                                                        };
                                                        ui.label(
                                                            egui::RichText::new(text.trim_end())
                                                                .monospace()
                                                                .size(font_size - 1.0)
                                                                .color(col),
                                                        );
                                                    }
                                                    CellOutput::Result { text } => {
                                                        ui.label(
                                                            egui::RichText::new(text)
                                                                .monospace()
                                                                .size(font_size - 1.0)
                                                                .color(accent),
                                                        );
                                                    }
                                                    CellOutput::Error {
                                                        ename,
                                                        evalue,
                                                        traceback,
                                                    } => {
                                                        let msg = if traceback.is_empty() {
                                                            format!("{ename}: {evalue}")
                                                        } else {
                                                            traceback.clone()
                                                        };
                                                        ui.label(
                                                            egui::RichText::new(msg)
                                                                .monospace()
                                                                .size(font_size - 1.0)
                                                                .color(Color32::from_rgb(
                                                                    248, 113, 113,
                                                                )),
                                                        );
                                                    }
                                                }
                                            }
                                        });
                                }
                                // Inline interactive input() prompt
                                if let Some((req_cid, _req_prompt)) = &nb.pending_input {
                                    if *req_cid == cell.id {
                                        ui.add_space(6.0);
                                        Frame::none()
                                            .fill(theme::BG_INPUT)
                                            .stroke(Stroke::new(1.0_f32, accent))
                                            .rounding(Rounding::same(4.0))
                                            .inner_margin(Margin::symmetric(8.0, 6.0))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new("›")
                                                            .monospace()
                                                            .strong()
                                                            .color(accent),
                                                    );
                                                    let input_id =
                                                        Id::new(("ipynb_input", cell.id));
                                                    let te =
                                                        TextEdit::singleline(&mut nb.input_buf)
                                                            .id(input_id)
                                                            .hint_text(
                                                                "Type input and press Enter...",
                                                            )
                                                            .desired_width(
                                                                ui.available_width() - 4.0,
                                                            )
                                                            .frame(false)
                                                            .font(FontId::new(
                                                                font_size - 0.5,
                                                                FontFamily::Monospace,
                                                            ));
                                                    let inp_resp = ui.add(te);
                                                    if !inp_resp.has_focus()
                                                        && !ui
                                                            .ctx()
                                                            .memory(|m| m.focused().is_some())
                                                    {
                                                        inp_resp.request_focus();
                                                    }
                                                    if (inp_resp.lost_focus()
                                                        || inp_resp.has_focus())
                                                        && ui.input(|i| {
                                                            i.key_pressed(egui::Key::Enter)
                                                        })
                                                    {
                                                        submit_input =
                                                            Some(std::mem::take(&mut nb.input_buf));
                                                    }
                                                });
                                            });
                                    }
                                }
                            }
                            CellType::Markdown => {
                                if cell.editing_md {
                                    let rows = cell.source.lines().count().clamp(2, 16);
                                    let te = TextEdit::multiline(&mut cell.source)
                                        .id(Id::new(("ipynb_md", cell.id)))
                                        .font(FontId::new(font_size, FontFamily::Monospace))
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(rows)
                                        .frame(false);
                                    let resp = ui.add(te);
                                    if resp.gained_focus() || resp.clicked() {
                                        nb.selected_cell = Some(idx);
                                    }
                                    if resp.changed() {
                                        dirty = true;
                                    }
                                } else {
                                    let md_resp = ui.scope(|ui| {
                                        markdown::draw_markdown_preview(
                                            ui,
                                            &cell.source,
                                            font_size,
                                        );
                                    });
                                    if md_resp.response.interact(Sense::click()).double_clicked() {
                                        cell.editing_md = true;
                                    }
                                }
                            }
                        }
                    });
            }
            ui.add_space(24.0);
        });

    if let Some(val) = submit_input {
        nb.pending_input = None;
        nb.status = "Running...".to_string();
        if let Some(k) = &mut nb.kernel {
            if let Err(e) = k.send_input_reply(&val) {
                nb.status = e;
            }
        }
    }
    if let Some(i) = run_idx {
        nb.run_cell(i, python_exe, cwd);
    }
    if let Some(i) = del_idx {
        if i < nb.cells.len() {
            let removed_id = nb.cells[i].id;
            nb.run_queue.retain(|&cid| cid != removed_id);
            if nb.pending_input.as_ref().is_some_and(|(cid, _)| *cid == removed_id) {
                nb.pending_input = None;
                nb.restart_kernel();
            }
            nb.cells.remove(i);
            if nb.cells.is_empty() {
                let id = nb.next_id;
                nb.next_id += 1;
                nb.cells.push(NotebookCell {
                    id,
                    cell_type: CellType::Code,
                    source: String::new(),
                    execution_count: None,
                    outputs: Vec::new(),
                    editing_md: false,
                    running: false,
                });
            }
            nb.selected_cell = Some(i.min(nb.cells.len() - 1));
            dirty = true;
        }
    }

    dirty
}

fn nb_icon_btn(ui: &mut egui::Ui, kind: &str, tooltip: &str, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(4.0), theme::BG_HOVER);
    }
    let c = rect.center();
    let p = ui.painter();
    let stroke = Stroke::new(1.4_f32, color);
    match kind {
        "add_code" => {
            // + and < >
            p.line_segment([c + Vec2::new(-7.0, 0.0), c + Vec2::new(-3.0, 0.0)], stroke);
            p.line_segment(
                [c + Vec2::new(-5.0, -2.0), c + Vec2::new(-5.0, 2.0)],
                stroke,
            );
            p.line_segment([c + Vec2::new(1.5, -3.5), c + Vec2::new(-1.0, 0.0)], stroke);
            p.line_segment([c + Vec2::new(-1.0, 0.0), c + Vec2::new(1.5, 3.5)], stroke);
            p.line_segment([c + Vec2::new(4.0, -3.5), c + Vec2::new(6.5, 0.0)], stroke);
            p.line_segment([c + Vec2::new(6.5, 0.0), c + Vec2::new(4.0, 3.5)], stroke);
        }
        "add_md" => {
            // + and document lines
            p.line_segment([c + Vec2::new(-7.0, 0.0), c + Vec2::new(-3.0, 0.0)], stroke);
            p.line_segment(
                [c + Vec2::new(-5.0, -2.0), c + Vec2::new(-5.0, 2.0)],
                stroke,
            );
            p.rect_stroke(
                egui::Rect::from_center_size(c + Vec2::new(2.8, 0.0), Vec2::new(7.5, 9.5)),
                Rounding::same(1.5),
                stroke,
            );
            p.line_segment([c + Vec2::new(0.8, -2.0), c + Vec2::new(4.8, -2.0)], stroke);
            p.line_segment([c + Vec2::new(0.8, 1.5), c + Vec2::new(4.8, 1.5)], stroke);
        }
        "run" => {
            let pts = vec![
                c + Vec2::new(-3.5, -5.0),
                c + Vec2::new(4.8, 0.0),
                c + Vec2::new(-3.5, 5.0),
            ];
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        "run_all" => {
            let pts1 = vec![
                c + Vec2::new(-6.0, -4.5),
                c + Vec2::new(0.5, 0.0),
                c + Vec2::new(-6.0, 4.5),
            ];
            let pts2 = vec![
                c + Vec2::new(0.0, -4.5),
                c + Vec2::new(6.5, 0.0),
                c + Vec2::new(0.0, 4.5),
            ];
            p.add(egui::Shape::convex_polygon(pts1, color, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(pts2, color, Stroke::NONE));
        }
        "restart" => {
            let r = 5.0_f32;
            let mut arc = Vec::with_capacity(13);
            for i in 0..=12 {
                let a = std::f32::consts::TAU * (0.12 + 0.76 * (i as f32 / 12.0));
                arc.push(c + Vec2::new(a.cos() * r, a.sin() * r));
            }
            p.add(egui::Shape::line(arc, stroke));
            let tip = c + Vec2::new(
                r * (0.12_f32 * std::f32::consts::TAU).cos(),
                r * (0.12_f32 * std::f32::consts::TAU).sin(),
            );
            p.line_segment([tip, tip + Vec2::new(-3.2, -0.5)], stroke);
            p.line_segment([tip, tip + Vec2::new(-0.3, -3.2)], stroke);
        }
        "clear" => {
            // Trash / clear icon
            p.line_segment(
                [c + Vec2::new(-5.0, -3.5), c + Vec2::new(5.0, -3.5)],
                stroke,
            );
            p.line_segment(
                [c + Vec2::new(-2.0, -5.5), c + Vec2::new(2.0, -5.5)],
                stroke,
            );
            p.rect_stroke(
                egui::Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(7.5, 8.0)),
                Rounding::same(1.0),
                stroke,
            );
            p.line_segment(
                [c + Vec2::new(-1.5, -0.5), c + Vec2::new(-1.5, 3.5)],
                stroke,
            );
            p.line_segment([c + Vec2::new(1.5, -0.5), c + Vec2::new(1.5, 3.5)], stroke);
        }
        "delete" => {
            p.line_segment([c + Vec2::new(-3.8, -3.8), c + Vec2::new(3.8, 3.8)], stroke);
            p.line_segment([c + Vec2::new(3.8, -3.8), c + Vec2::new(-3.8, 3.8)], stroke);
        }
        "preview" => {
            p.circle_stroke(c, 2.1, stroke);
            let top = vec![
                c + Vec2::new(-6.0, 0.0),
                c + Vec2::new(-2.5, -3.8),
                c + Vec2::new(2.5, -3.8),
                c + Vec2::new(6.0, 0.0),
            ];
            let bot = vec![
                c + Vec2::new(-6.0, 0.0),
                c + Vec2::new(-2.5, 3.8),
                c + Vec2::new(2.5, 3.8),
                c + Vec2::new(6.0, 0.0),
            ];
            p.add(egui::Shape::line(top, stroke));
            p.add(egui::Shape::line(bot, stroke));
        }
        "edit" => {
            p.line_segment([c + Vec2::new(-4.0, 4.0), c + Vec2::new(3.5, -3.5)], stroke);
            p.line_segment([c + Vec2::new(-4.5, 4.5), c + Vec2::new(-2.0, 4.0)], stroke);
        }
        _ => {}
    }
    resp.on_hover_text(tooltip)
}
