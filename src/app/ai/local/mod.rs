mod discovery;
mod manager;

pub use discovery::*;
pub use manager::*;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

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

