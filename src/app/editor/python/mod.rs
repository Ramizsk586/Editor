pub mod notebook;

use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn silent_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnvKind {
    Global,
    Venv,
    Conda,
    Uv,
}

#[derive(Clone)]
pub struct PythonEnv {
    pub name: String,
    pub path: String,
    pub version: String,
    pub kind: EnvKind,
}

enum PyEvent {
    Refreshed {
        global: Vec<PythonEnv>,
        venv: Vec<PythonEnv>,
        conda: Vec<PythonEnv>,
    },
    ActionDone {
        msg: String,
        ok: bool,
        project_root: Option<PathBuf>,
    },
}

pub struct PythonManager {
    pub global_envs: Vec<PythonEnv>,
    pub venv_envs: Vec<PythonEnv>,
    pub conda_envs: Vec<PythonEnv>,
    pub active_env: Option<PythonEnv>,
    pub status_msg: String,
    pub status_is_error: bool,
    pub busy: bool,
    pub show_create_modal: bool,
    pub create_kind: EnvKind,
    pub create_name: String,
    pub create_version: String,
    pub sec_projects: bool,
    pub sec_env_mgrs: bool,
    pub sec_global: bool,
    pub sec_venv: bool,
    pub sec_conda: bool,
    pub sec_pyenv: bool,
    pub sec_pipenv: bool,
    pub sec_poetry: bool,
    pub pyenv_envs: Vec<PythonEnv>,
    pub pipenv_envs: Vec<PythonEnv>,
    pub poetry_envs: Vec<PythonEnv>,
    rx: Option<Receiver<PyEvent>>,
    started_initial_scan: bool,
    pending_refresh_root: Option<Option<PathBuf>>,
}

impl Default for PythonManager {
    fn default() -> Self {
        Self {
            global_envs: Vec::new(),
            venv_envs: Vec::new(),
            conda_envs: Vec::new(),
            active_env: None,
            status_msg: String::new(),
            status_is_error: false,
            busy: false,
            show_create_modal: false,
            create_kind: EnvKind::Venv,
            create_name: ".venv".to_string(),
            create_version: "3.12".to_string(),
            sec_projects: true,
            sec_env_mgrs: true,
            sec_global: false,
            sec_venv: false,
            sec_conda: false,
            sec_pyenv: false,
            sec_pipenv: false,
            sec_poetry: false,
            pyenv_envs: Vec::new(),
            pipenv_envs: Vec::new(),
            poetry_envs: Vec::new(),
            rx: None,
            started_initial_scan: false,
            pending_refresh_root: None,
        }
    }
}

fn scan_envs(project_root: Option<&Path>) -> (Vec<PythonEnv>, Vec<PythonEnv>, Vec<PythonEnv>) {
    let mut global = Vec::new();
    let mut venv = Vec::new();
    let mut conda = Vec::new();

    // 1. Detect Global Python via `py -0p` first, fallback to `python`
    let mut seen_paths = std::collections::HashSet::new();
    if let Ok(out) = silent_command("py").arg("-0p").output() {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let trimmed = line.trim();
                if let Some((spec, path)) = trimmed.split_once(char::is_whitespace) {
                    let exe = path.trim().trim_start_matches('*').trim().to_string();
                    if exe.to_lowercase().ends_with(".exe") && seen_paths.insert(exe.to_lowercase())
                    {
                        let ver = spec.trim().trim_start_matches("-V:").to_string();
                        global.push(PythonEnv {
                            name: format!("Python {ver}"),
                            path: exe,
                            version: ver,
                            kind: EnvKind::Global,
                        });
                    }
                }
            }
        }
    }

    if global.is_empty() {
        if let Ok(out) = silent_command("python").arg("--version").output() {
            if out.status.success() {
                let ver = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .trim_start_matches("Python ")
                    .to_string();
                let path = silent_command("where")
                    .arg("python")
                    .output()
                    .ok()
                    .and_then(|o| {
                        String::from_utf8_lossy(&o.stdout)
                            .lines()
                            .next()
                            .map(|s| s.trim().to_string())
                    })
                    .unwrap_or_else(|| "python".to_string());
                global.push(PythonEnv {
                    name: format!("Python {ver}"),
                    path,
                    version: ver,
                    kind: EnvKind::Global,
                });
            }
        }
    }

    // 2. Detect project venvs (.venv, venv, env, or any dir with Scripts/python.exe)
    if let Some(root) = project_root {
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                let p = entry.path();
                let py_exe = p.join("Scripts").join("python.exe");
                if p.is_dir() && py_exe.exists() {
                    let name = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "venv".to_string());
                    let ver = read_pyvenv_version(&p).unwrap_or_else(|| "venv".to_string());
                    venv.push(PythonEnv {
                        name,
                        path: p.to_string_lossy().to_string(),
                        version: ver,
                        kind: EnvKind::Venv,
                    });
                }
            }
        }
        venv.sort_by(|a, b| a.name.cmp(&b.name));
    }

    // 3. Detect Conda environments
    if let Ok(out) = silent_command("conda").args(["env", "list"]).output() {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 2 {
                    let name = parts[0].to_string();
                    let path = parts.last().unwrap_or(&"").to_string();
                    conda.push(PythonEnv {
                        name,
                        path,
                        version: "conda".to_string(),
                        kind: EnvKind::Conda,
                    });
                }
            }
        }
    }

    (global, venv, conda)
}

fn read_pyvenv_version(venv_dir: &Path) -> Option<String> {
    let cfg = fs::read_to_string(venv_dir.join("pyvenv.cfg")).ok()?;
    let mut fallback = None;
    for line in cfg.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key == "version" && !val.is_empty() {
                return Some(val.to_string());
            }
            if key == "version_info" && !val.is_empty() && fallback.is_none() {
                fallback = Some(val.to_string());
            }
        }
    }
    fallback
}

impl PythonManager {
    pub fn ensure_initial_scan(&mut self, ctx: &egui::Context, project_root: Option<&Path>) {
        if !self.started_initial_scan {
            self.started_initial_scan = true;
            self.refresh(ctx, project_root);
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut next_refresh: Option<Option<PathBuf>> = None;
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(PyEvent::Refreshed {
                    global,
                    venv,
                    conda,
                }) => {
                    self.global_envs = global;
                    self.venv_envs = venv;
                    self.conda_envs = conda;
                    self.busy = false;
                    self.rx = None;
                    if let Some(active) = &self.active_env {
                        let exists = self
                            .global_envs
                            .iter()
                            .chain(self.venv_envs.iter())
                            .chain(self.conda_envs.iter())
                            .any(|e| e.path == active.path);
                        if !exists {
                            self.active_env = None;
                        }
                    }
                    if self.active_env.is_none() {
                        if let Some(v) = self.venv_envs.first() {
                            self.active_env = Some(v.clone());
                        } else if let Some(g) = self.global_envs.first() {
                            self.active_env = Some(g.clone());
                        }
                    }
                    if let Some(queued) = self.pending_refresh_root.take() {
                        next_refresh = Some(queued);
                    }
                }
                Ok(PyEvent::ActionDone {
                    msg,
                    ok,
                    project_root,
                }) => {
                    self.status_msg = msg;
                    self.status_is_error = !ok;
                    self.busy = false;
                    self.rx = None;
                    next_refresh = Some(project_root);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.busy = false;
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(root) = next_refresh {
            self.refresh(ctx, root.as_deref());
        }
    }

    pub fn refresh(&mut self, ctx: &egui::Context, project_root: Option<&Path>) {
        if self.busy {
            self.pending_refresh_root = Some(project_root.map(|p| p.to_path_buf()));
            return;
        }
        self.busy = true;
        let root_owned = project_root.map(|p| p.to_path_buf());
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let (global, venv, conda) = scan_envs(root_owned.as_deref());
            let _ = tx.send(PyEvent::Refreshed {
                global,
                venv,
                conda,
            });
            ctx.request_repaint();
        });
    }

    pub fn create_env(&mut self, ctx: &egui::Context, project_root: Option<&Path>) {
        let name = self.create_name.trim().to_string();
        if name.is_empty() || self.busy {
            return;
        }
        let invalid_name = name.starts_with('-')
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains('\\')
            || name.contains("..")
            || Path::new(&name).is_absolute();
        if invalid_name {
            self.status_msg = "Invalid environment name (no path separators, '..', or leading '-').".to_string();
            self.status_is_error = true;
            return;
        }
        let kind = self.create_kind;
        let ver = self.create_version.trim().to_string();
        let root_owned = project_root.map(|p| p.to_path_buf());
        self.busy = true;
        self.status_msg = format!("Creating {name}...");
        self.status_is_error = false;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let (msg, ok) = match kind {
                EnvKind::Venv => {
                    let target = root_owned
                        .as_deref()
                        .map(|r| r.join(&name))
                        .unwrap_or_else(|| PathBuf::from(&name));
                    match silent_command("python")
                        .args(["-m", "venv"])
                        .arg(&target)
                        .output()
                    {
                        Ok(o) if o.status.success() => (format!("Created venv: {name}"), true),
                        Ok(o) => (String::from_utf8_lossy(&o.stderr).trim().to_string(), false),
                        Err(e) => (format!("Failed: {e}"), false),
                    }
                }
                EnvKind::Conda => {
                    let py_arg = format!("python={}", if ver.is_empty() { "3.12" } else { &ver });
                    match silent_command("conda")
                        .args(["create", "-n", &name, &py_arg, "-y"])
                        .output()
                    {
                        Ok(o) if o.status.success() => (format!("Created conda: {name}"), true),
                        Ok(o) => (String::from_utf8_lossy(&o.stderr).trim().to_string(), false),
                        Err(e) => (format!("Conda not found: {e}"), false),
                    }
                }
                EnvKind::Uv => {
                    let target = root_owned
                        .as_deref()
                        .map(|r| r.join(&name))
                        .unwrap_or_else(|| PathBuf::from(&name));
                    let mut cmd = silent_command("uv");
                    cmd.arg("venv").arg(&target);
                    if !ver.is_empty() {
                        cmd.args(["--python", &ver]);
                    }
                    match cmd.output() {
                        Ok(o) if o.status.success() => (format!("Created uv env: {name}"), true),
                        Ok(o) => (String::from_utf8_lossy(&o.stderr).trim().to_string(), false),
                        Err(e) => (format!("uv not found: {e}"), false),
                    }
                }
                EnvKind::Global => ("Cannot create global env".to_string(), false),
            };
            let _ = tx.send(PyEvent::ActionDone {
                msg,
                ok,
                project_root: root_owned,
            });
            ctx.request_repaint();
        });
    }

    pub fn delete_env(
        &mut self,
        ctx: &egui::Context,
        env: &PythonEnv,
        project_root: Option<&Path>,
    ) {
        if self.busy {
            return;
        }
        let env_name = env.name.clone();
        let env_path = env.path.clone();
        let env_kind = env.kind;
        let root_owned = project_root.map(|p| p.to_path_buf());
        if self.active_env.as_ref().map(|a| &a.path) == Some(&env_path) {
            self.active_env = None;
        }
        self.busy = true;
        self.status_msg = format!("Deleting {env_name}...");
        self.status_is_error = false;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();

        thread::spawn(move || {
            let (msg, ok) = match env_kind {
                EnvKind::Venv | EnvKind::Uv => {
                    let target = Path::new(&env_path);
                    let is_safe_venv = target.is_dir()
                        && target.join("pyvenv.cfg").is_file()
                        && fs::symlink_metadata(target)
                            .is_ok_and(|m| !m.file_type().is_symlink());
                    if !is_safe_venv {
                        (
                            "Refusing to delete: target is not a regular virtual environment (missing pyvenv.cfg or is a symlink).".to_string(),
                            false,
                        )
                    } else {
                        match fs::remove_dir_all(&env_path) {
                            Ok(()) => (format!("Deleted {env_name}"), true),
                            Err(e) => (format!("Delete failed: {e}"), false),
                        }
                    }
                }
                EnvKind::Conda => match silent_command("conda")
                    .args(["env", "remove", "-n", &env_name, "-y"])
                    .output()
                {
                    Ok(o) if o.status.success() => (format!("Deleted conda: {env_name}"), true),
                    Ok(o) => (String::from_utf8_lossy(&o.stderr).trim().to_string(), false),
                    Err(e) => (format!("Delete failed: {e}"), false),
                },
                EnvKind::Global => ("Cannot delete global env".to_string(), false),
            };
            let _ = tx.send(PyEvent::ActionDone {
                msg,
                ok,
                project_root: root_owned,
            });
            ctx.request_repaint();
        });
    }

    pub fn python_exe_for(&self, env: &PythonEnv) -> String {
        match env.kind {
            EnvKind::Global => env.path.clone(),
            EnvKind::Venv | EnvKind::Uv => PathBuf::from(&env.path)
                .join("Scripts")
                .join("python.exe")
                .to_string_lossy()
                .to_string(),
            EnvKind::Conda => PathBuf::from(&env.path)
                .join("python.exe")
                .to_string_lossy()
                .to_string(),
        }
    }
}
