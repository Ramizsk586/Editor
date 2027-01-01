use crate::app::editor::python::silent_command;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use super::*;
pub(in crate::app::ai::local) enum ScanEvent {
    Done {
        gen: u64,
        detected: DetectedBackends,
        models: Vec<LocalModelFile>,
    },
}

pub(in crate::app::ai::local) enum ActionEvent {
    Log(String),
    Done(Result<String, String>),
}

pub struct LocalAiManager {
    pub config: LocalAiConfig,
    pub detected: DetectedBackends,
    pub models: Vec<LocalModelFile>,
    pub filter_query: String,
    pub status: ServerStatus,
    pub loaded_model: Option<LocalModelFile>,
    pub configuring_model: Option<LocalModelFile>,
    pub show_advanced: bool,
    pub show_server_settings: bool,
    pub show_logs: bool,
    pub logs: Vec<String>,
    pub status_msg: Option<String>,
    pub scanning: bool,
    pub(in crate::app::ai::local) child: Option<Child>,
    pub(in crate::app::ai::local) log_rx: Option<Receiver<String>>,
    pub(in crate::app::ai::local) action_rx: Option<Receiver<ActionEvent>>,
    pub(in crate::app::ai::local) scan_rx: Option<Receiver<ScanEvent>>,
    pub(in crate::app::ai::local) scan_gen: u64,
    pub(in crate::app::ai::local) scanned_once: bool,
    pub(in crate::app::ai::local) auto_picked_backend: bool,
    pub(in crate::app::ai::local) poll_counter: u32,
}

impl Default for LocalAiManager {
    fn default() -> Self {
        let mut cfg = LocalAiConfig::load();
        let has_saved_backend = LocalAiConfig::config_path().is_file();
        if cfg.llama_server_path.is_empty() {
            if let Some((path, _)) = detect_llama_server_vulkan_first() {
                cfg.llama_server_path = path;
            }
        }
        Self {
            config: cfg,
            detected: DetectedBackends::default(),
            models: Vec::new(),
            filter_query: String::new(),
            status: ServerStatus::Stopped,
            loaded_model: None,
            configuring_model: None,
            show_advanced: false,
            show_server_settings: false,
            show_logs: false,
            logs: Vec::new(),
            status_msg: None,
            scanning: false,
            child: None,
            log_rx: None,
            action_rx: None,
            scan_rx: None,
            scan_gen: 0,
            scanned_once: false,
            auto_picked_backend: has_saved_backend,
            poll_counter: 0,
        }
    }
}

impl LocalAiManager {
    pub fn ensure_scanned(&mut self) {
        if !self.scanned_once {
            self.scanned_once = true;
            self.refresh_all();
        }
    }

    pub fn refresh_all(&mut self) {
        self.scan_gen = self.scan_gen.wrapping_add(1);
        let gen = self.scan_gen;
        self.scanning = true;
        let backend = self.config.backend;
        let models_dir = PathBuf::from(self.config.models_dir.trim());
        let manual_llama = self.config.llama_server_path.trim().to_string();
        let ollama_port = self.config.ollama_port;
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);

        thread::spawn(move || {
            let lms_exe = detect_lms_exe();
            let ollama_exe = detect_ollama_exe();
            let (llama_exe, llama_variant) =
                if !manual_llama.is_empty() && Path::new(&manual_llama).is_file() {
                    (
                        Some(manual_llama.clone()),
                        infer_llama_variant(&manual_llama),
                    )
                } else {
                    match detect_llama_server_vulkan_first() {
                        Some((p, v)) => (Some(p), v),
                        None => (None, String::new()),
                    }
                };

            let lms_server_on = if let Some(ref lms) = lms_exe {
                silent_command(lms)
                    .arg("status")
                    .output()
                    .ok()
                    .map(|o| {
                        let txt = String::from_utf8_lossy(&o.stdout).to_lowercase();
                        txt.contains("server:  on") || txt.contains("server: on")
                    })
                    .unwrap_or(false)
            } else {
                false
            };

            let ollama_running = port_open(ollama_port);

            let detected = DetectedBackends {
                lms_exe: lms_exe.clone(),
                lms_server_on,
                ollama_exe: ollama_exe.clone(),
                ollama_running,
                llama_exe,
                llama_variant,
            };

            let models = match backend {
                LocalBackend::LmStudio => {
                    let mut list = lms_exe.as_deref().map(list_lms_models).unwrap_or_default();
                    if list.is_empty() && models_dir.is_dir() {
                        scan_gguf_recursive(&models_dir, &models_dir, 0, &mut list);
                    }
                    list
                }
                LocalBackend::Ollama => ollama_exe
                    .as_deref()
                    .map(list_ollama_models)
                    .unwrap_or_default(),
                LocalBackend::LlamaCpp => {
                    let mut list = Vec::new();
                    if models_dir.is_dir() {
                        scan_gguf_recursive(&models_dir, &models_dir, 0, &mut list);
                        list.sort_by(|a, b| {
                            a.display_name
                                .to_lowercase()
                                .cmp(&b.display_name.to_lowercase())
                        });
                    }
                    list
                }
            };

            let _ = tx.send(ScanEvent::Done { gen, detected, models });
        });
    }

    pub fn set_backend(&mut self, backend: LocalBackend) {
        if self.config.backend != backend {
            self.config.backend = backend;
            self.config.save();
            self.configuring_model = None;
            self.models.clear();
            self.refresh_all();
        }
    }

    pub fn push_log(&mut self, line: String) {
        if self.logs.len() >= 250 {
            self.logs.drain(0..50);
        }
        self.logs.push(line);
    }

    pub fn load_model(&mut self, model: LocalModelFile) -> Result<String, String> {
        self.config.save();
        match self.config.backend {
            LocalBackend::LmStudio => self.load_via_lmstudio(model),
            LocalBackend::Ollama => self.load_via_ollama(model),
            LocalBackend::LlamaCpp => self.start_llamacpp_server(model),
        }
    }

    fn load_via_lmstudio(&mut self, model: LocalModelFile) -> Result<String, String> {
        let Some(lms) = self.detected.lms_exe.clone().or_else(detect_lms_exe) else {
            return Err(
                "LM Studio CLI (lms.exe) not found. Install LM Studio or switch to llama.cpp."
                    .to_string(),
            );
        };
        let port = self.config.port;
        let serve_lan = self.config.serve_lan;
        let enable_cors = self.config.enable_cors;
        let ctx_len = self.config.ctx_size.min(model.max_ctx.max(4096));
        let gpu_flag = if self.config.lms_gpu_ratio <= 0.01 {
            "off".to_string()
        } else if self.config.lms_gpu_ratio >= 0.99 {
            "max".to_string()
        } else {
            format!("{:.2}", self.config.lms_gpu_ratio)
        };
        let key = model.model_key.clone();

        self.status = ServerStatus::Starting;
        self.loaded_model = Some(model.clone());
        self.show_logs = true;
        self.status_msg = Some(format!("Loading {} via LM Studio...", model.display_name));
        self.push_log(format!(
            "[LM Studio] Starting server on port {port} & loading '{key}' (ctx={ctx_len}, gpu={gpu_flag})..."
        ));

        let (tx, rx) = mpsc::channel();
        self.action_rx = Some(rx);

        thread::spawn(move || {
            let mut start_args = vec![
                "server".to_string(),
                "start".to_string(),
                "-p".to_string(),
                port.to_string(),
            ];
            if serve_lan {
                start_args.push("--bind".to_string());
                start_args.push("0.0.0.0".to_string());
            }
            if enable_cors {
                start_args.push("--cors".to_string());
            }
            if let Ok(out) = silent_command(&lms).args(&start_args).output() {
                let s = String::from_utf8_lossy(&out.stdout);
                let e = String::from_utf8_lossy(&out.stderr);
                for l in s.lines().chain(e.lines()) {
                    let t = l.trim();
                    if !t.is_empty() {
                        let _ = tx.send(ActionEvent::Log(format!("[lms] {t}")));
                    }
                }
            }

            let mut load_cmd = silent_command(&lms);
            load_cmd
                .args([
                    "load",
                    &key,
                    "-c",
                    &ctx_len.to_string(),
                    "--gpu",
                    &gpu_flag,
                    "-y",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            match load_cmd.spawn() {
                Ok(mut child) => {
                    if let Some(stdout) = child.stdout.take() {
                        let tx_o = tx.clone();
                        thread::spawn(move || {
                            for line in BufReader::new(stdout).lines().flatten() {
                                let t = line.trim();
                                if !t.is_empty() {
                                    let _ = tx_o.send(ActionEvent::Log(t.to_string()));
                                }
                            }
                        });
                    }
                    if let Some(stderr) = child.stderr.take() {
                        let tx_e = tx.clone();
                        thread::spawn(move || {
                            for line in BufReader::new(stderr).lines().flatten() {
                                let t = line.trim();
                                if !t.is_empty() {
                                    let _ = tx_e.send(ActionEvent::Log(t.to_string()));
                                }
                            }
                        });
                    }
                    match child.wait() {
                        Ok(st) if st.success() => {
                            let _ = tx.send(ActionEvent::Done(Ok(format!(
                                "LM Studio running {key} on http://127.0.0.1:{port}"
                            ))));
                        }
                        Ok(st) => {
                            let _ = tx.send(ActionEvent::Done(Err(format!(
                                "lms load exited with code {}",
                                st.code().unwrap_or(-1)
                            ))));
                        }
                        Err(e) => {
                            let _ = tx.send(ActionEvent::Done(Err(format!("lms load error: {e}"))));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(ActionEvent::Done(Err(format!("Failed to launch lms: {e}"))));
                }
            }
        });

        Ok(format!("http://127.0.0.1:{port}/v1/chat/completions"))
    }

    fn load_via_ollama(&mut self, model: LocalModelFile) -> Result<String, String> {
        let Some(ollama) = self.detected.ollama_exe.clone().or_else(detect_ollama_exe) else {
            return Err(
                "Ollama not found on this device. Install Ollama or switch to LM Studio."
                    .to_string(),
            );
        };
        let port = self.config.ollama_port;
        if !port_open(port) {
            self.push_log("[Ollama] Starting `ollama serve`...".to_string());
            let mut cmd = silent_command(&ollama);
            cmd.arg("serve").stdout(Stdio::null()).stderr(Stdio::null());
            if let Ok(ch) = cmd.spawn() {
                self.child = Some(ch);
            }
        }
        self.loaded_model = Some(model.clone());
        self.status = ServerStatus::Running;
        self.status_msg = Some(format!(
            "Ollama ready with {} on http://127.0.0.1:{port}",
            model.model_key
        ));
        Ok(format!("http://127.0.0.1:{port}/v1/chat/completions"))
    }

    fn start_llamacpp_server(&mut self, model: LocalModelFile) -> Result<String, String> {
        let exe_opt = if !self.config.llama_server_path.trim().is_empty()
            && Path::new(self.config.llama_server_path.trim()).is_file()
        {
            Some(self.config.llama_server_path.trim().to_string())
        } else {
            self.detected
                .llama_exe
                .clone()
                .or_else(|| detect_llama_server_vulkan_first().map(|(p, _)| p))
        };
        let Some(exe) = exe_opt else {
            return Err(
                "llama-server.exe not found. Click 'Install llama.cpp' or 'Set Path...' first."
                    .to_string(),
            );
        };
        if !model.path.is_file() {
            return Err(format!("Model file not found: {}", model.path.display()));
        }

        self.shutdown_owned();

        let host = if self.config.serve_lan {
            "0.0.0.0"
        } else {
            "127.0.0.1"
        };
        let mut cmd = silent_command(&exe);
        cmd.arg("-m").arg(&model.path).args([
            "--host",
            host,
            "--port",
            &self.config.port.to_string(),
            "-c",
            &self.config.ctx_size.to_string(),
            "-ngl",
            &self.config.gpu_layers.to_string(),
            "-t",
            &self.config.cpu_threads.to_string(),
            "-b",
            &self.config.batch_size.to_string(),
            "-ub",
            &self.config.ubatch_size.to_string(),
        ]);

        if self.config.flash_attn {
            cmd.args(["-fa", "on"]);
        }
        if self.config.mlock {
            cmd.arg("--mlock");
        }
        if !self.config.mmap {
            cmd.arg("--no-mmap");
        }
        if self.config.kv_cache_k != "f16" {
            cmd.args(["--cache-type-k", &self.config.kv_cache_k]);
        }
        if self.config.kv_cache_v != "f16" {
            cmd.args(["--cache-type-v", &self.config.kv_cache_v]);
        }
        for tok in self.config.extra_args.split_whitespace() {
            cmd.arg(tok);
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        self.push_log(format!(
            "[llama.cpp] Starting {} ({}) with {} on {}:{}",
            infer_llama_variant(&exe),
            exe,
            model.display_name,
            host,
            self.config.port
        ));

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start llama-server.exe: {e}"))?;
        let (tx, rx) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            let tx_o = tx.clone();
            thread::spawn(move || {
                for line in BufReader::new(stdout).lines().flatten() {
                    let _ = tx_o.send(line);
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx_e = tx.clone();
            thread::spawn(move || {
                for line in BufReader::new(stderr).lines().flatten() {
                    let _ = tx_e.send(line);
                }
            });
        }
        self.child = Some(child);
        self.log_rx = Some(rx);
        self.loaded_model = Some(model.clone());
        self.status = ServerStatus::Starting;
        self.show_logs = true;
        self.status_msg = Some(format!("Loading {} via llama.cpp...", model.display_name));

        Ok(format!(
            "http://127.0.0.1:{}/v1/chat/completions",
            self.config.port
        ))
    }

    pub fn install_llama_cpp(&mut self) {
        if self.status == ServerStatus::Installing {
            return;
        }
        self.status = ServerStatus::Installing;
        self.show_logs = true;
        self.status_msg = Some("Installing llama.cpp via winget...".to_string());
        self.push_log("[Installer] Running: winget install --id ggml.llamacpp -e".to_string());
        let (tx, rx) = mpsc::channel();
        self.action_rx = Some(rx);

        thread::spawn(move || {
            let mut cmd = silent_command("winget");
            cmd.args([
                "install",
                "--id",
                "ggml.llamacpp",
                "-e",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

            match cmd.spawn() {
                Ok(mut child) => {
                    if let Some(stdout) = child.stdout.take() {
                        let tx_o = tx.clone();
                        thread::spawn(move || {
                            for line in BufReader::new(stdout).lines().flatten() {
                                let t = line.trim();
                                if !t.is_empty() {
                                    let _ = tx_o.send(ActionEvent::Log(t.to_string()));
                                }
                            }
                        });
                    }
                    if let Some(stderr) = child.stderr.take() {
                        let tx_e = tx.clone();
                        thread::spawn(move || {
                            for line in BufReader::new(stderr).lines().flatten() {
                                let t = line.trim();
                                if !t.is_empty() {
                                    let _ = tx_e.send(ActionEvent::Log(t.to_string()));
                                }
                            }
                        });
                    }
                    match child.wait() {
                        Ok(st) if st.success() => {
                            let _ = tx.send(ActionEvent::Done(Ok(
                                "llama.cpp installed successfully.".to_string(),
                            )));
                        }
                        Ok(st) => {
                            let _ = tx.send(ActionEvent::Done(Err(format!(
                                "winget exited with code {}. Click Set Path... to select llama-server.exe.",
                                st.code().unwrap_or(-1)
                            ))));
                        }
                        Err(e) => {
                            let _ =
                                tx.send(ActionEvent::Done(Err(format!("Installer error: {e}"))));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(ActionEvent::Done(Err(format!(
                        "Could not run winget ({e}). Click Set Path... to choose llama-server.exe."
                    ))));
                }
            }
        });
    }

    pub fn stop_server(&mut self) {
        self.action_rx = None;
        match self.config.backend {
            LocalBackend::LmStudio => {
                let lms_opt = self.detected.lms_exe.clone().or_else(detect_lms_exe);
                let key_opt = self.loaded_model.as_ref().map(|m| m.model_key.clone());
                self.push_log(
                    "[LM Studio] Unloading model and ending LM Studio task...".to_string(),
                );
                if let Some(mut ch) = self.child.take() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
                thread::spawn(move || {
                    if let Some(lms) = lms_opt {
                        if let Some(key) = key_opt {
                            let _ = silent_command(&lms).args(["unload", &key]).output();
                        } else {
                            let _ = silent_command(&lms).args(["unload", "--all"]).output();
                        }
                        let _ = silent_command(&lms).args(["server", "stop"]).output();
                    }
                    let _ = silent_command("taskkill")
                        .args(["/F", "/IM", "LM Studio.exe", "/T"])
                        .output();
                    let _ = silent_command("taskkill")
                        .args(["/F", "/IM", "lms.exe", "/T"])
                        .output();
                });
            }
            LocalBackend::Ollama => {
                let ollama_opt = self.detected.ollama_exe.clone().or_else(detect_ollama_exe);
                let key_opt = self.loaded_model.as_ref().map(|m| m.model_key.clone());
                self.push_log("[Ollama] Unloading model and ending Ollama task...".to_string());
                if let Some(mut ch) = self.child.take() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
                thread::spawn(move || {
                    if let (Some(ollama), Some(key)) = (ollama_opt, key_opt) {
                        let _ = silent_command(&ollama).args(["stop", &key]).output();
                    }
                    let _ = silent_command("taskkill")
                        .args(["/F", "/IM", "ollama.exe", "/T"])
                        .output();
                    let _ = silent_command("taskkill")
                        .args(["/F", "/IM", "ollama app.exe", "/T"])
                        .output();
                });
            }
            LocalBackend::LlamaCpp => {
                self.push_log("[llama.cpp] Stopping server and freeing RAM...".to_string());
                if let Some(mut ch) = self.child.take() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
                thread::spawn(|| {
                    let _ = silent_command("taskkill")
                        .args(["/F", "/IM", "llama-server.exe", "/T"])
                        .output();
                });
            }
        }
        self.log_rx = None;
        self.loaded_model = None;
        if self.status != ServerStatus::Installing {
            self.status = ServerStatus::Stopped;
            self.status_msg = None;
        }
    }

    /// Cleanly terminates only child processes spawned directly by the editor.
    pub fn shutdown_owned(&mut self) {
        if let Some(mut ch) = self.child.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }

    pub fn poll(&mut self) {
        // Poll async backend & model scan
        let mut scan_done: Option<(u64, DetectedBackends, Vec<LocalModelFile>)> = None;
        let mut scan_disconnected = false;
        if let Some(rx) = &self.scan_rx {
            match rx.try_recv() {
                Ok(ScanEvent::Done {
                    gen,
                    detected,
                    models,
                }) => {
                    scan_done = Some((gen, detected, models));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    scan_disconnected = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if scan_disconnected {
            self.scanning = false;
            self.scan_rx = None;
        }
        if let Some((gen, detected, models)) = scan_done {
            if gen == self.scan_gen {
                self.scanning = false;
                self.scan_rx = None;
                let auto_switch = !self.auto_picked_backend;
                self.auto_picked_backend = true;
                if auto_switch {
                    let preferred = if detected.lms_exe.is_some() {
                        LocalBackend::LmStudio
                    } else if detected.ollama_exe.is_some() {
                        LocalBackend::Ollama
                    } else {
                        LocalBackend::LlamaCpp
                    };
                    if preferred != self.config.backend {
                        self.config.backend = preferred;
                        if self.config.llama_server_path.is_empty() {
                            if let Some(ref le) = detected.llama_exe {
                                self.config.llama_server_path = le.clone();
                            }
                        }
                        self.detected = detected;
                        self.models.clear();
                        self.config.save();
                        self.refresh_all();
                        return;
                    }
                }
                if self.config.llama_server_path.is_empty() {
                    if let Some(ref le) = detected.llama_exe {
                        self.config.llama_server_path = le.clone();
                    }
                }
                if self.config.backend == LocalBackend::LmStudio
                    && detected.lms_server_on
                    && self.status == ServerStatus::Stopped
                {
                    self.status = ServerStatus::Running;
                }
                self.detected = detected;
                self.models = models;
            }
        }

        // Poll async action logs (lms load / winget install)
        let mut logs_buf = Vec::new();
        let mut done_ev: Option<Result<String, String>> = None;
        let mut action_disconnected = false;
        if let Some(rx) = &self.action_rx {
            loop {
                match rx.try_recv() {
                    Ok(ActionEvent::Log(l)) => logs_buf.push(l),
                    Ok(ActionEvent::Done(res)) => {
                        done_ev = Some(res);
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        action_disconnected = true;
                        break;
                    }
                }
            }
        }
        if action_disconnected && done_ev.is_none() {
            self.action_rx = None;
            if matches!(self.status, ServerStatus::Starting | ServerStatus::Installing) {
                self.status = ServerStatus::Stopped;
            }
        }
        for l in logs_buf {
            self.push_log(l);
        }
        if let Some(res) = done_ev {
            let was_install = self.status == ServerStatus::Installing;
            self.action_rx = None;
            match res {
                Ok(msg) => {
                    self.status = if was_install {
                        ServerStatus::Stopped
                    } else {
                        ServerStatus::Running
                    };
                    self.status_msg = Some(msg.clone());
                    self.push_log(format!("[OK] {msg}"));
                    if was_install {
                        self.refresh_all();
                    }
                }
                Err(err) => {
                    self.status = ServerStatus::Stopped;
                    self.status_msg = Some(err.clone());
                    self.push_log(format!("[Error] {err}"));
                }
            }
        }

        // Poll llama-server stdout/stderr logs
        let mut server_logs = Vec::new();
        if let Some(rx) = &self.log_rx {
            while let Ok(line) = rx.try_recv() {
                server_logs.push(line);
            }
        }
        for line in server_logs {
            let low = line.to_lowercase();
            if self.status == ServerStatus::Starting
                && (low.contains("server is listening")
                    || low.contains("listening on")
                    || low.contains("http server listening"))
            {
                self.status = ServerStatus::Running;
                if let Some(m) = &self.loaded_model {
                    self.status_msg = Some(format!(
                        "Running {} on http://127.0.0.1:{}",
                        m.display_name, self.config.port
                    ));
                }
            }
            self.push_log(line);
        }

        let exited_code = if let Some(ch) = &mut self.child {
            ch.try_wait().ok().flatten().map(|s| s.code().unwrap_or(-1))
        } else {
            None
        };
        if let Some(code) = exited_code {
            let mut drained = Vec::new();
            if let Some(rx) = &self.log_rx {
                while let Ok(line) = rx.try_recv() {
                    drained.push(line);
                }
            }
            for line in drained {
                self.push_log(line);
            }
            self.push_log(format!("[Server] Exited ({code})."));
            self.child = None;
            self.log_rx = None;
            self.loaded_model = None;
            self.status = ServerStatus::Stopped;
            self.status_msg = Some("Server stopped. Check Server Logs.".to_string());
        }

        if self.status == ServerStatus::Starting && self.config.backend == LocalBackend::LlamaCpp {
            self.poll_counter += 1;
            if self.poll_counter >= 20 {
                self.poll_counter = 0;
                if port_open(self.config.port) {
                    self.status = ServerStatus::Running;
                    if let Some(m) = &self.loaded_model {
                        self.status_msg = Some(format!(
                            "Running {} on http://127.0.0.1:{}",
                            m.display_name, self.config.port
                        ));
                    }
                }
            }
        }
    }

    pub fn total_models_size(&self) -> u64 {
        self.models.iter().map(|m| m.size_bytes).sum()
    }
}

