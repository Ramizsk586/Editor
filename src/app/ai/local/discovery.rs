use crate::app::ai::parse_json;
use crate::app::editor::python::silent_command;
use std::fs;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::*;
pub(in crate::app::ai::local) fn port_open(port: u16) -> bool {
    let addr = format!("127.0.0.1:{port}");
    addr.parse()
        .ok()
        .map(|s| TcpStream::connect_timeout(&s, Duration::from_millis(50)).is_ok())
        .unwrap_or(false)
}

pub(in crate::app::ai::local) fn detect_default_models_dir() -> PathBuf {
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

pub(in crate::app::ai::local) fn infer_llama_variant(path_str: &str) -> String {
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

pub(in crate::app::ai::local) fn where_exe(name: &str) -> Option<String> {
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

pub(in crate::app::ai::local) fn list_lms_models(lms_exe: &str) -> Vec<LocalModelFile> {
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

pub(in crate::app::ai::local) fn list_ollama_models(ollama_exe: &str) -> Vec<LocalModelFile> {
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

pub(in crate::app::ai::local) fn parse_size_text(num: &str, unit: &str) -> u64 {
    let val = num.parse::<f64>().unwrap_or(0.0);
    match unit.to_ascii_uppercase().as_str() {
        "GB" => (val * 1_073_741_824.0) as u64,
        "MB" => (val * 1_048_576.0) as u64,
        "KB" => (val * 1024.0) as u64,
        _ => val as u64,
    }
}

pub(in crate::app::ai::local) fn scan_gguf_recursive(base: &Path, dir: &Path, depth: usize, out: &mut Vec<LocalModelFile>) {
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

pub(in crate::app::ai::local) fn format_rel_time(t: SystemTime) -> String {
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
pub(in crate::app::ai::local) fn extract_params_hint(s: &str) -> String {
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

pub(in crate::app::ai::local) fn extract_quant_hint(fname: &str) -> String {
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
