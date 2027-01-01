use super::{ai::parse_json, python::silent_command};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalBackend {
    LmStudio,
    Ollama,
    LlamaCpp,
}

impl LocalBackend {
    pub fn label(self) -> &'static str {
        match self {
            LocalBackend::LmStudio => "LM Studio",
            LocalBackend::Ollama => "Ollama",
            LocalBackend::LlamaCpp => "llama.cpp",
        }
    }

    fn as_key(self) -> &'static str {
        match self {
            LocalBackend::LmStudio => "lmstudio",
            LocalBackend::Ollama => "ollama",
            LocalBackend::LlamaCpp => "llamacpp",
        }
    }

    fn from_key(s: &str) -> Self {
        match s {
            "ollama" => LocalBackend::Ollama,
            "llamacpp" => LocalBackend::LlamaCpp,
            _ => LocalBackend::LmStudio,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LocalModelFile {
    pub display_name: String,
    pub model_key: String, // lms modelKey / ollama tag / gguf path name
    pub path: PathBuf,
    pub size_bytes: u64,
    pub meta_label: String, // e.g. "10 days ago" or "128K ctx"
    pub params_hint: String,
    pub quant: String,
    pub arch: String,
    pub max_ctx: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServerStatus {
    Stopped,
    Starting,
    Running,
    Installing,
}

#[derive(Clone, Debug)]
pub struct DetectedBackends {
    pub lms_exe: Option<String>,
    pub lms_server_on: bool,
    pub ollama_exe: Option<String>,
    pub ollama_running: bool,
    pub llama_exe: Option<String>,
    pub llama_variant: String, // e.g. "Vulkan 2.89.0", "CUDA 2.67.0", "AVX2"
}

impl Default for DetectedBackends {
    fn default() -> Self {
        Self {
            lms_exe: None,
            lms_server_on: false,
            ollama_exe: None,
            ollama_running: false,
            llama_exe: None,
            llama_variant: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LocalAiConfig {
    pub backend: LocalBackend,
    pub llama_server_path: String,
    pub models_dir: String,
    pub port: u16,
    pub ollama_port: u16,
    pub serve_lan: bool,
    pub enable_cors: bool,
    pub ctx_size: u32,
    pub gpu_layers: i32,
    pub lms_gpu_ratio: f32, // 0.0 = off, 1.0 = max
    pub cpu_threads: u32,
    pub batch_size: u32,
    pub ubatch_size: u32,
    pub flash_attn: bool,
    pub mlock: bool,
    pub mmap: bool,
    pub kv_cache_k: String,
    pub kv_cache_v: String,
    pub extra_args: String,
}

impl Default for LocalAiConfig {
    fn default() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4);
        Self {
            backend: LocalBackend::LmStudio,
            llama_server_path: String::new(),
            models_dir: detect_default_models_dir().to_string_lossy().to_string(),
            port: 1234,
            ollama_port: 11434,
            serve_lan: false,
            enable_cors: false,
            ctx_size: 8192,
            gpu_layers: 36,
            lms_gpu_ratio: 1.0,
            cpu_threads: (cores / 2).max(2),
            batch_size: 2048,
            ubatch_size: 512,
            flash_attn: true,
            mlock: false,
            mmap: true,
            kv_cache_k: "f16".to_string(),
            kv_cache_v: "f16".to_string(),
            extra_args: String::new(),
        }
    }
}

impl LocalAiConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Editor").join("local_ai.conf")
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Ok(raw) = fs::read_to_string(Self::config_path()) else {
            return cfg;
        };
        let mut map = HashMap::new();
        for line in raw.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        if let Some(v) = map.get("backend") {
            cfg.backend = LocalBackend::from_key(v);
        }
        if let Some(v) = map.get("llama_server_path") {
            if !v.is_empty() {
                cfg.llama_server_path = v.clone();
            }
        }
        if let Some(v) = map.get("models_dir") {
            if !v.is_empty() {
                cfg.models_dir = v.clone();
            }
        }
        if let Some(v) = map.get("port").and_then(|s| s.parse().ok()) {
            cfg.port = v;
        }
        if let Some(v) = map.get("ollama_port").and_then(|s| s.parse().ok()) {
            cfg.ollama_port = v;
        }
        if let Some(v) = map.get("serve_lan") {
            cfg.serve_lan = v == "true";
        }
        if let Some(v) = map.get("enable_cors") {
            cfg.enable_cors = v == "true";
        }
        if let Some(v) = map.get("ctx_size").and_then(|s| s.parse().ok()) {
            cfg.ctx_size = v;
        }
        if let Some(v) = map.get("gpu_layers").and_then(|s| s.parse().ok()) {
            cfg.gpu_layers = v;
        }
        if let Some(v) = map.get("lms_gpu_ratio").and_then(|s| s.parse().ok()) {
            cfg.lms_gpu_ratio = v;
        }
        if let Some(v) = map.get("cpu_threads").and_then(|s| s.parse().ok()) {
            cfg.cpu_threads = v;
        }
        if let Some(v) = map.get("batch_size").and_then(|s| s.parse().ok()) {
            cfg.batch_size = v;
        }
        if let Some(v) = map.get("ubatch_size").and_then(|s| s.parse().ok()) {
            cfg.ubatch_size = v;
        }
        if let Some(v) = map.get("flash_attn") {
            cfg.flash_attn = v == "true";
        }
        if let Some(v) = map.get("mlock") {
            cfg.mlock = v == "true";
        }
        if let Some(v) = map.get("mmap") {
            cfg.mmap = v == "true";
        }
        if let Some(v) = map.get("kv_cache_k") {
            if !v.is_empty() {
                cfg.kv_cache_k = v.clone();
            }
        }
        if let Some(v) = map.get("kv_cache_v") {
            if !v.is_empty() {
                cfg.kv_cache_v = v.clone();
            }
        }
        if let Some(v) = map.get("extra_args") {
            cfg.extra_args = v.clone();
        }
        cfg
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let body = format!(
            "backend={}\nllama_server_path={}\nmodels_dir={}\nport={}\nollama_port={}\nserve_lan={}\nenable_cors={}\nctx_size={}\ngpu_layers={}\nlms_gpu_ratio={}\ncpu_threads={}\nbatch_size={}\nubatch_size={}\nflash_attn={}\nmlock={}\nmmap={}\nkv_cache_k={}\nkv_cache_v={}\nextra_args={}\n",
            self.backend.as_key(),
            self.llama_server_path,
            self.models_dir,
            self.port,
            self.ollama_port,
            self.serve_lan,
            self.enable_cors,
            self.ctx_size,
            self.gpu_layers,
            self.lms_gpu_ratio,
            self.cpu_threads,
            self.batch_size,
            self.ubatch_size,
            self.flash_attn,
            self.mlock,
            self.mmap,
            self.kv_cache_k,
            self.kv_cache_v,
            self.extra_args,
        );
        let _ = fs::write(path, body);
    }
}

enum ScanEvent {
    Done {
        gen: u64,
        detected: DetectedBackends,
        models: Vec<LocalModelFile>,
    },
}

enum ActionEvent {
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
    child: Option<Child>,
    log_rx: Option<Receiver<String>>,
    action_rx: Option<Receiver<ActionEvent>>,
    scan_rx: Option<Receiver<ScanEvent>>,
    scan_gen: u64,
    scanned_once: bool,
    auto_picked_backend: bool,
    poll_counter: u32,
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

fn port_open(port: u16) -> bool {
    let addr = format!("127.0.0.1:{port}");
    addr.parse()
        .ok()
        .map(|s| TcpStream::connect_timeout(&s, Duration::from_millis(50)).is_ok())
        .unwrap_or(false)
}

fn detect_default_models_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let lmstudio = home.join(".lmstudio").join("models");
        if lmstudio.is_dir() {
            return lmstudio;
        }
        return home.join(".editor_models");
    }
    PathBuf::from("models")
}

pub fn detect_lms_exe() -> Option<String> {
    if let Some(found) = where_exe("lms.exe") {
        return Some(found);
    }
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let p = home.join(".lmstudio").join("bin").join("lms.exe");
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

pub fn detect_ollama_exe() -> Option<String> {
    if let Some(found) = where_exe("ollama.exe") {
        return Some(found);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let p = local.join("Programs").join("Ollama").join("ollama.exe");
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

/// Automatically detects llama-server.exe, prioritizing LM Studio's Vulkan builds (highest version first).
pub fn detect_llama_server_vulkan_first() -> Option<(String, String)> {
    let mut vulkan_hits: Vec<(String, PathBuf)> = Vec::new();
    let mut cuda_hits: Vec<(String, PathBuf)> = Vec::new();
    let mut other_hits: Vec<(String, PathBuf)> = Vec::new();

    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let backends = home.join(".lmstudio").join("extensions").join("backends");
        if let Ok(entries) = fs::read_dir(&backends) {
            for e in entries.flatten() {
                let dir = e.path();
                if !dir.is_dir() {
                    continue;
                }
                let exe = dir.join("llama-server.exe");
                if !exe.is_file() {
                    continue;
                }
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.contains("vulkan") {
                    vulkan_hits.push((name, exe));
                } else if name.contains("cuda") {
                    cuda_hits.push((name, exe));
                } else {
                    other_hits.push((name, exe));
                }
            }
        }
    }

    vulkan_hits.sort_by(|a, b| b.0.cmp(&a.0));
    cuda_hits.sort_by(|a, b| b.0.cmp(&a.0));
    other_hits.sort_by(|a, b| b.0.cmp(&a.0));

    if let Some((_, p)) = vulkan_hits.into_iter().next() {
        let s = p.to_string_lossy().to_string();
        return Some((s.clone(), infer_llama_variant(&s)));
    }
    if let Some((_, p)) = cuda_hits.into_iter().next() {
        let s = p.to_string_lossy().to_string();
        return Some((s.clone(), infer_llama_variant(&s)));
    }
    if let Some((_, p)) = other_hits.into_iter().next() {
        let s = p.to_string_lossy().to_string();
        return Some((s.clone(), infer_llama_variant(&s)));
    }
    if let Some(found) = where_exe("llama-server.exe") {
        return Some((found.clone(), infer_llama_variant(&found)));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let candidates = [
            local
                .join("Editor")
                .join("llama.cpp")
                .join("llama-server.exe"),
            local
                .join("Microsoft")
                .join("WinGet")
                .join("Links")
                .join("llama-server.exe"),
        ];
        for c in candidates {
            if c.is_file() {
                let s = c.to_string_lossy().to_string();
                return Some((s.clone(), infer_llama_variant(&s)));
            }
        }
    }
    None
}

fn infer_llama_variant(path_str: &str) -> String {
    let low = path_str.to_lowercase();
    let kind = if low.contains("vulkan") {
        "Vulkan"
    } else if low.contains("cuda") {
        "CUDA"
    } else if low.contains("rocm") {
        "ROCm"
    } else if low.contains("avx2") {
        "AVX2 CPU"
    } else {
        "Local"
    };
    // Extract version like 2.89.0 if present in folder name
    for part in path_str.split(|c: char| matches!(c, '\\' | '/' | '-')) {
        let dots = part.chars().filter(|c| *c == '.').count();
        if dots == 2 && part.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return format!("{kind} {part}");
        }
    }
    kind.to_string()
}

fn where_exe(name: &str) -> Option<String> {
    silent_command("where")
        .arg(name)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .find(|l| !l.is_empty() && Path::new(l).is_file())
        })
}

fn list_lms_models(lms_exe: &str) -> Vec<LocalModelFile> {
    let Ok(out) = silent_command(lms_exe).args(["ls", "--json"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let Some(val) = parse_json(&raw) else {
        return Vec::new();
    };
    let Some(arr) = val.as_arr() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for item in arr {
        let Some(obj) = item.as_obj() else {
            continue;
        };
        if obj.get("type").and_then(|v| v.as_str()) == Some("embedding") {
            continue;
        }
        let model_key = obj
            .get("modelKey")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if model_key.is_empty() {
            continue;
        }
        let display_name = obj
            .get("displayName")
            .and_then(|v| v.as_str())
            .unwrap_or(&model_key)
            .to_string();
        let params_hint = obj
            .get("paramsString")
            .and_then(|v| v.as_str())
            .unwrap_or("GGUF")
            .to_string();
        let size_bytes = obj.get("sizeBytes").and_then(|v| v.as_num()).unwrap_or(0.0) as u64;
        let max_ctx = obj
            .get("maxContextLength")
            .and_then(|v| v.as_num())
            .unwrap_or(8192.0) as u32;
        let quant = obj
            .get("quantization")
            .and_then(|v| v.as_obj())
            .and_then(|q| q.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let arch = obj
            .get("architecture")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let meta_label = if max_ctx >= 1024 {
            format!("{}K ctx", max_ctx / 1024)
        } else {
            format!("{max_ctx} ctx")
        };
        items.push(LocalModelFile {
            display_name,
            model_key: model_key.clone(),
            path: PathBuf::from(model_key),
            size_bytes,
            meta_label,
            params_hint,
            quant,
            arch,
            max_ctx,
        });
    }
    items
}

fn list_ollama_models(ollama_exe: &str) -> Vec<LocalModelFile> {
    let Ok(out) = silent_command(ollama_exe).arg("list").output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let mut items = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 {
            let tag = cols[0].to_string();
            let size_bytes = if cols.len() >= 5 {
                parse_size_text(cols[2], cols[3])
            } else {
                0
            };
            let modified = if cols.len() >= 5 {
                cols[4..].join(" ")
            } else {
                "—".to_string()
            };
            items.push(LocalModelFile {
                display_name: tag.clone(),
                model_key: tag.clone(),
                path: PathBuf::from(&tag),
                size_bytes,
                meta_label: modified,
                params_hint: extract_params_hint(&tag),
                quant: String::new(),
                arch: "ollama".to_string(),
                max_ctx: 8192,
            });
        }
    }
    items
}

fn parse_size_text(num: &str, unit: &str) -> u64 {
    let val = num.parse::<f64>().unwrap_or(0.0);
    match unit.to_ascii_uppercase().as_str() {
        "GB" => (val * 1_073_741_824.0) as u64,
        "MB" => (val * 1_048_576.0) as u64,
        "KB" => (val * 1024.0) as u64,
        _ => val as u64,
    }
}

fn scan_gguf_recursive(base: &Path, dir: &Path, depth: usize, out: &mut Vec<LocalModelFile>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            scan_gguf_recursive(base, &p, depth + 1, out);
        } else if ft.is_file() {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let fname = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if ext == "gguf" && !fname.to_ascii_lowercase().starts_with("mmproj") {
                let meta = entry.metadata().ok();
                let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let meta_label = meta
                    .and_then(|m| m.modified().ok())
                    .map(format_rel_time)
                    .unwrap_or_else(|| "—".to_string());
                let display_name = p
                    .parent()
                    .and_then(|pr| pr.strip_prefix(base).ok())
                    .map(|rel| {
                        let s = rel.to_string_lossy().replace('\\', "/");
                        if s.is_empty() {
                            fname.trim_end_matches(".gguf").to_string()
                        } else {
                            s
                        }
                    })
                    .unwrap_or_else(|| fname.trim_end_matches(".gguf").to_string());
                let params_hint = extract_params_hint(&format!("{display_name} {fname}"));
                out.push(LocalModelFile {
                    display_name: display_name.clone(),
                    model_key: display_name,
                    path: p,
                    size_bytes,
                    meta_label,
                    params_hint,
                    quant: extract_quant_hint(&fname),
                    arch: "gguf".to_string(),
                    max_ctx: 32768,
                });
            }
        }
    }
}

fn format_rel_time(t: SystemTime) -> String {
    let Ok(el) = SystemTime::now().duration_since(t) else {
        return "just now".to_string();
    };
    let secs = el.as_secs();
    if secs < 60 {
        "just now".to_string()
    } else if secs < 3600 {
        format!("{} min ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        let days = secs / 86_400;
        if days == 1 {
            "1d ago".to_string()
        } else {
            format!("{days}d ago")
        }
    }
}

/// Preserves decimal sizes like "1.2B" and "1.7B" instead of splitting on '.'.
fn extract_params_hint(s: &str) -> String {
    for tok in s.split(|c: char| matches!(c, '-' | '_' | '/' | ' ' | ':')) {
        let up = tok.to_ascii_uppercase();
        if let Some(num) = up.strip_suffix('B') {
            if !num.is_empty()
                && num.chars().all(|c| c.is_ascii_digit() || c == '.')
                && num.chars().any(|c| c.is_ascii_digit())
            {
                return up;
            }
        }
    }
    "GGUF".to_string()
}

fn extract_quant_hint(fname: &str) -> String {
    let lower = fname.to_ascii_lowercase();
    let stem = if lower.ends_with(".gguf") {
        &fname[..fname.len() - 5]
    } else {
        fname
    };
    for tok in stem.split(|c: char| matches!(c, '-' | '_')) {
        let up = tok.to_ascii_uppercase();
        if up.starts_with('Q')
            && up.len() >= 3
            && up
                .chars()
                .nth(1)
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
        {
            return up;
        }
    }
    String::new()
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
