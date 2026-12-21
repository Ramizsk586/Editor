use super::python::silent_command;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default)]
pub struct AiModel {
    pub provider: String,
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
    pub api_format: String, // "openai", "anthropic", or "ollama"
    pub reasoning: bool,
    pub images: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AiConfig {
    pub models: Vec<AiModel>,
    pub active_idx: Option<usize>,
}

impl AiConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Editor").join("models.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let Some(val) = parse_json(&raw) else {
            return Self::default();
        };
        let Some(obj) = val.as_obj() else {
            return Self::default();
        };
        let mut models = Vec::new();
        if let Some(arr) = obj.get("models").and_then(|v| v.as_arr()) {
            for item in arr {
                if let Some(m) = item.as_obj() {
                    let provider = m
                        .get("provider")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let endpoint = m
                        .get("endpoint")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let api_key = m
                        .get("api_key")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let model = m
                        .get("model")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let api_format = m
                        .get("api_format")
                        .and_then(|v| v.as_str())
                        .unwrap_or("openai")
                        .to_string();
                    let reasoning = m
                        .get("reasoning")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let images = m
                        .get("images")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if !provider.is_empty() && !endpoint.is_empty() && !model.is_empty() {
                        models.push(AiModel {
                            provider,
                            endpoint,
                            api_key,
                            model,
                            api_format,
                            reasoning,
                            images,
                        });
                    }
                }
            }
        }
        let active_idx = obj
            .get("active_idx")
            .and_then(|v| v.as_num())
            .map(|n| n as usize)
            .filter(|&i| i < models.len())
            .or_else(|| if models.is_empty() { None } else { Some(0) });
        Self { models, active_idx }
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut s = String::from("{\n  \"active_idx\": ");
        match self.active_idx {
            Some(i) => s.push_str(&i.to_string()),
            None => s.push_str("null"),
        }
        s.push_str(",\n  \"models\": [\n");
        for (i, m) in self.models.iter().enumerate() {
            if i > 0 {
                s.push_str(",\n");
            }
            s.push_str(&format!(
                "    {{\"provider\": {}, \"endpoint\": {}, \"api_key\": {}, \"model\": {}, \"api_format\": {}, \"reasoning\": {}, \"images\": {}}}",
                json_str(&m.provider),
                json_str(&m.endpoint),
                json_str(&m.api_key),
                json_str(&m.model),
                json_str(&m.api_format),
                if m.reasoning { "true" } else { "false" },
                if m.images { "true" } else { "false" },
            ));
        }
        s.push_str("\n  ]\n}\n");
        let _ = fs::write(path, s);
    }

    pub fn active_model(&self) -> Option<&AiModel> {
        let idx = self.active_idx?;
        self.models.get(idx)
    }
}

/// Collects a compact summary of the repository's current changes for commit generation.
pub fn collect_git_diff_summary(root: &Path) -> Result<String, String> {
    let status_out = silent_command("git")
        .args(["status", "--short", "-uall"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("Failed to run git: {e}"))?;
    if !status_out.status.success() {
        return Err("Not a Git repository".to_string());
    }
    let status_txt = String::from_utf8_lossy(&status_out.stdout).trim().to_string();
    if status_txt.is_empty() {
        return Err("No changes to generate a commit message for".to_string());
    }

    let mut diff_buf = String::new();
    for args in [
        ["diff", "--cached", "--no-color"].as_slice(),
        ["diff", "--no-color"].as_slice(),
    ] {
        if let Ok(out) = silent_command("git").args(args).current_dir(root).output() {
            if out.status.success() {
                let chunk = String::from_utf8_lossy(&out.stdout);
                if !chunk.trim().is_empty() {
                    if !diff_buf.is_empty() {
                        diff_buf.push('\n');
                    }
                    diff_buf.push_str(&chunk);
                }
            }
        }
    }

    // Truncate very large diffs so requests remain fast and within token limits
    let diff_trimmed: String = if diff_buf.chars().count() > 3000 {
        let mut s: String = diff_buf.chars().take(3000).collect();
        s.push_str("\n... (diff truncated)");
        s
    } else {
        diff_buf
    };

    let mut summary = format!("Changed files (git status --short):\n{status_txt}");
    if !diff_trimmed.trim().is_empty() {
        summary.push_str("\n\nGit diff:\n");
        summary.push_str(&diff_trimmed);
    } else {
        // Untracked-only files: include short snippets so the AI understands what was added
        let mut snippets = String::new();
        for line in status_txt.lines().take(6) {
            if line.len() >= 4 && line.starts_with("??") {
                let rel = line[3..].trim().trim_matches('"');
                let fp = root.join(rel);
                if let Ok(content) = fs::read_to_string(&fp) {
                    let preview: String = content.chars().take(700).collect();
                    snippets.push_str(&format!("\n--- New file: {rel} ---\n{preview}\n"));
                }
            }
        }
        if !snippets.is_empty() {
            summary.push_str("\n\nNew file previews:");
            summary.push_str(&snippets);
        }
    }
    Ok(summary)
}

pub fn generate_commit_message(model: &AiModel, diff_summary: &str) -> Result<String, String> {
    let fmt = model.api_format.to_lowercase();
    let url = normalize_endpoint(&model.endpoint, &fmt);
    let is_anthropic =
        fmt == "anthropic" || url.contains("anthropic.com") || url.ends_with("/messages");
    let is_responses = fmt == "openai-responses" || url.ends_with("/responses");
    let is_ollama_native =
        (fmt == "ollama" || fmt == "ollama-generate")
            && (url.ends_with("/api/chat") || url.ends_with("/api/generate"));

    let system_prompt = "You are an expert software developer writing a concise Git commit message. Output ONLY a single short commit message line (max 72 chars, imperative mood, e.g. 'Fix input handling in Hello.py' or 'Add NumPy array script'). No quotes, no markdown, no explanation.";
    let user_prompt = format!("Write a single-line commit message for these changes:\n\n{diff_summary}");

    let body = if is_anthropic {
        format!(
            "{{\"model\":{},\"max_tokens\":64,\"system\":{},\"messages\":[{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else if is_responses {
        format!(
            "{{\"model\":{},\"instructions\":{},\"input\":{}}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else if is_ollama_native && url.ends_with("/api/generate") {
        format!(
            "{{\"model\":{},\"stream\":false,\"options\":{{\"num_predict\":64,\"temperature\":0.2}},\"prompt\":{}}}",
            json_str(&model.model),
            json_str(&format!("{system_prompt}\n\n{user_prompt}")),
        )
    } else if is_ollama_native {
        format!(
            "{{\"model\":{},\"stream\":false,\"options\":{{\"num_predict\":64,\"temperature\":0.2}},\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else {
        format!(
            "{{\"model\":{},\"stream\":false,\"temperature\":0.2,\"max_tokens\":64,\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir = std::env::temp_dir();
    let body_path = tmp_dir.join(format!("editor_ai_body_{nonce}.json"));
    let cfg_path = tmp_dir.join(format!("editor_ai_cfg_{nonce}.txt"));

    fs::write(&body_path, body.as_bytes())
        .map_err(|e| format!("Failed to write request body: {e}"))?;

    let body_fwd = body_path.to_string_lossy().replace('\\', "/");
    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", escape_curl_cfg(&url)));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    // Ensure local servers (LM Studio / llama.cpp / Ollama) close the socket immediately
    // after returning the JSON body instead of stalling curl.exe on HTTP/1.1 Keep-Alive.
    cfg.push_str("header = \"Connection: close\"\n");
    if !model.api_key.trim().is_empty() {
        if is_anthropic {
            cfg.push_str(&format!(
                "header = \"x-api-key: {}\"\n",
                escape_curl_cfg(model.api_key.trim())
            ));
            cfg.push_str("header = \"anthropic-version: 2023-06-01\"\n");
        } else {
            cfg.push_str(&format!(
                "header = \"Authorization: Bearer {}\"\n",
                escape_curl_cfg(model.api_key.trim())
            ));
        }
    }
    cfg.push_str(&format!("data-binary = \"@{}\"\n", escape_curl_cfg(&body_fwd)));
    cfg.push_str("write-out = \"\\n%{http_code}\"\n");

    let cfg_write = fs::write(&cfg_path, cfg.as_bytes());
    if let Err(e) = cfg_write {
        let _ = fs::remove_file(&body_path);
        return Err(format!("Failed to write request config: {e}"));
    }

    let output = silent_command("curl.exe")
        .args(["-sS", "--max-time", "30", "-K"])
        .arg(&cfg_path)
        .output();

    let _ = fs::remove_file(&body_path);
    let _ = fs::remove_file(&cfg_path);

    let out = output.map_err(|e| format!("Failed to launch curl.exe: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Network request failed".to_string()
        } else {
            truncate_chars(&err, 140)
        });
    }

    let raw = String::from_utf8_lossy(&out.stdout).to_string();
    let (resp_body, status_code) = match raw.rsplit_once('\n') {
        Some((b, code)) => (b.trim(), code.trim().parse::<u16>().unwrap_or(0)),
        None => (raw.trim(), 0),
    };

    if status_code >= 400 || status_code == 0 {
        let api_err = parse_json(resp_body)
            .and_then(|v| {
                v.as_obj()?
                    .get("error")?
                    .as_obj()?
                    .get("message")?
                    .as_str()
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| truncate_chars(resp_body, 140));
        return Err(if status_code > 0 {
            format!("HTTP {status_code}: {api_err}")
        } else {
            api_err
        });
    }

    let parsed = parse_json(resp_body).ok_or_else(|| "Invalid JSON response from model".to_string())?;
    let text = extract_response_text(&parsed)
        .ok_or_else(|| "Could not find generated text in response".to_string())?;
    let cleaned = clean_commit_message(&text);
    if cleaned.is_empty() {
        return Err("Model returned an empty commit message".to_string());
    }
    Ok(cleaned)
}

pub fn generate_code_edit(
    model: &AiModel,
    instruction: &str,
    selected: &str,
) -> Result<String, String> {
    let fmt = model.api_format.to_lowercase();
    let url = normalize_endpoint(&model.endpoint, &fmt);
    let is_anthropic =
        fmt == "anthropic" || url.contains("anthropic.com") || url.ends_with("/messages");
    let is_responses = fmt == "openai-responses" || url.ends_with("/responses");
    let is_ollama_native = (fmt == "ollama" || fmt == "ollama-generate")
        && (url.ends_with("/api/chat") || url.ends_with("/api/generate"));

    let system_prompt = "You are an expert code editor. Return ONLY the replacement code with no markdown fences, no explanation, and no commentary.";
    let user_prompt = if selected.trim().is_empty() {
        format!("Write code for this request:\n{instruction}")
    } else {
        format!("Instruction: {instruction}\n\nSelected code:\n{selected}")
    };

    let body = if is_anthropic {
        format!(
            "{{\"model\":{},\"max_tokens\":1024,\"system\":{},\"messages\":[{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else if is_responses {
        format!(
            "{{\"model\":{},\"instructions\":{},\"input\":{}}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else if is_ollama_native && url.ends_with("/api/generate") {
        format!(
            "{{\"model\":{},\"stream\":false,\"prompt\":{}}}",
            json_str(&model.model),
            json_str(&format!("{system_prompt}\n\n{user_prompt}")),
        )
    } else if is_ollama_native {
        format!(
            "{{\"model\":{},\"stream\":false,\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else {
        format!(
            "{{\"model\":{},\"temperature\":0.2,\"max_tokens\":1024,\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir = std::env::temp_dir();
    let body_path = tmp_dir.join(format!("editor_ai_edit_{nonce}.json"));
    let cfg_path = tmp_dir.join(format!("editor_ai_edit_cfg_{nonce}.txt"));
    fs::write(&body_path, body.as_bytes())
        .map_err(|e| format!("Failed to write request body: {e}"))?;

    let body_fwd = body_path.to_string_lossy().replace('\\', "/");
    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", escape_curl_cfg(&url)));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    // Ensure local servers (LM Studio / llama.cpp / Ollama) close the socket immediately
    // after returning the JSON body instead of stalling curl.exe on HTTP/1.1 Keep-Alive.
    cfg.push_str("header = \"Connection: close\"\n");
    if !model.api_key.trim().is_empty() {
        if is_anthropic {
            cfg.push_str(&format!(
                "header = \"x-api-key: {}\"\n",
                escape_curl_cfg(model.api_key.trim())
            ));
            cfg.push_str("header = \"anthropic-version: 2023-06-01\"\n");
        } else {
            cfg.push_str(&format!(
                "header = \"Authorization: Bearer {}\"\n",
                escape_curl_cfg(model.api_key.trim())
            ));
        }
    }
    cfg.push_str(&format!("data-binary = \"@{}\"\n", escape_curl_cfg(&body_fwd)));
    cfg.push_str("max-time = 60\n");
    cfg.push_str("silent\n");
    cfg.push_str("show-error\n");
    cfg.push_str("write-out = \"\\n__HTTP__:%{http_code}\"\n");
    fs::write(&cfg_path, cfg.as_bytes())
        .map_err(|e| format!("Failed to write curl config: {e}"))?;

    let output = silent_command("curl.exe").arg("-K").arg(&cfg_path).output();
    let _ = fs::remove_file(&body_path);
    let _ = fs::remove_file(&cfg_path);

    let out = output.map_err(|e| format!("Failed to invoke curl.exe: {e}"))?;
    let raw = String::from_utf8_lossy(&out.stdout).to_string();
    let (resp_body, status_code) = match raw.rfind("\n__HTTP__:") {
        Some(pos) => (raw[..pos].trim(), raw[pos + 10..].trim().parse::<u16>().unwrap_or(0)),
        None => (raw.trim(), 0),
    };
    if !out.status.success() || (status_code >= 400 && status_code != 0) {
        return Err(format!("AI request failed (HTTP {status_code})"));
    }
    let parsed = parse_json(resp_body).ok_or_else(|| "Invalid JSON response from model".to_string())?;
    let text = extract_response_text(&parsed)
        .ok_or_else(|| "Could not find generated code in response".to_string())?;
    let trimmed = text.trim();
    let cleaned = if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest.split_once('\n').map(|(_, r)| r).unwrap_or(rest);
        after_lang.trim_end().trim_end_matches("```").trim_end().to_string()
    } else {
        trimmed.to_string()
    };
    Ok(cleaned)
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Debug)]
pub enum StreamChunk {
    Thinking(String),
    Content(String),
    Done,
    Error(String),
}

struct ThinkTagSplitter {
    in_think: bool,
    buf: String,
}

impl ThinkTagSplitter {
    fn new() -> Self {
        Self {
            in_think: false,
            buf: String::new(),
        }
    }

    fn push(&mut self, chunk: &str, tx: &Sender<StreamChunk>) {
        self.buf.push_str(chunk);
        loop {
            if !self.in_think {
                if let Some(pos) = self.buf.find("<think>") {
                    if pos > 0 {
                        let pre: String = self.buf.drain(..pos).collect();
                        let _ = tx.send(StreamChunk::Content(pre));
                    }
                    self.buf.drain(..7);
                    self.in_think = true;
                } else {
                    // Hold back a short suffix if it might be a partial `<think>` tag
                    let keep = partial_tag_suffix(&self.buf, "<think>");
                    let emit_len = self.buf.len().saturating_sub(keep);
                    if emit_len > 0 {
                        let safe_len = floor_char_boundary(&self.buf, emit_len);
                        if safe_len > 0 {
                            let pre: String = self.buf.drain(..safe_len).collect();
                            let _ = tx.send(StreamChunk::Content(pre));
                        }
                    }
                    break;
                }
            } else if let Some(pos) = self.buf.find("</think>") {
                if pos > 0 {
                    let th: String = self.buf.drain(..pos).collect();
                    let _ = tx.send(StreamChunk::Thinking(th));
                }
                self.buf.drain(..8);
                self.in_think = false;
            } else {
                let keep = partial_tag_suffix(&self.buf, "</think>");
                let emit_len = self.buf.len().saturating_sub(keep);
                if emit_len > 0 {
                    let safe_len = floor_char_boundary(&self.buf, emit_len);
                    if safe_len > 0 {
                        let th: String = self.buf.drain(..safe_len).collect();
                        let _ = tx.send(StreamChunk::Thinking(th));
                    }
                }
                break;
            }
        }
    }

    fn finish(&mut self, tx: &Sender<StreamChunk>) {
        if !self.buf.is_empty() {
            let rest = std::mem::take(&mut self.buf);
            if self.in_think {
                let _ = tx.send(StreamChunk::Thinking(rest));
            } else {
                let _ = tx.send(StreamChunk::Content(rest));
            }
        }
    }
}

fn partial_tag_suffix(s: &str, tag: &str) -> usize {
    let max_check = tag.len().saturating_sub(1).min(s.len());
    for n in (1..=max_check).rev() {
        if s.ends_with(&tag[..n]) {
            return n;
        }
    }
    0
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub fn stream_chat_completion(
    model: AiModel,
    system_prompt: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
    reasoning_enabled: bool,
    cancel: Arc<AtomicBool>,
    tx: Sender<StreamChunk>,
) {
    let fmt = model.api_format.to_lowercase();
    let url = normalize_endpoint(&model.endpoint, &fmt);
    let is_anthropic =
        fmt == "anthropic" || url.contains("anthropic.com") || url.ends_with("/messages");
    let is_responses = fmt == "openai-responses" || url.ends_with("/responses");
    let is_ollama_native = (fmt == "ollama" || fmt == "ollama-generate")
        && (url.ends_with("/api/chat") || url.ends_with("/api/generate"));
    let is_ollama_gen = is_ollama_native && url.ends_with("/api/generate");

    let body_val = if is_anthropic {
        let msgs: Vec<Value> = messages
            .iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .map(|m| json!({ "role": m.role, "content": m.content }))
            .collect();
        let mut obj = json!({
            "model": model.model,
            "max_tokens": max_tokens,
            "stream": true,
            "system": system_prompt,
            "messages": msgs,
        });
        if model.reasoning && reasoning_enabled {
            obj["thinking"] = json!({
                "type": "enabled",
                "budget_tokens": (max_tokens / 2).max(1024).min(4096)
            });
        }
        obj
    } else if is_responses {
        let mut input_items: Vec<Value> = Vec::with_capacity(messages.len());
        for m in &messages {
            let role = if m.role == "assistant" { "assistant" } else { "user" };
            input_items.push(json!({ "role": role, "content": m.content }));
        }
        json!({
            "model": model.model,
            "instructions": system_prompt,
            "input": input_items,
            "stream": true,
        })
    } else if is_ollama_gen {
        let mut prompt = String::new();
        if !system_prompt.is_empty() {
            prompt.push_str(&format!("System: {system_prompt}\n\n"));
        }
        for m in &messages {
            prompt.push_str(&format!("{}: {}\n\n", m.role, m.content));
        }
        prompt.push_str("assistant: ");
        json!({
            "model": model.model,
            "stream": true,
            "prompt": prompt,
        })
    } else if is_ollama_native {
        let mut msgs: Vec<Value> = Vec::with_capacity(messages.len() + 1);
        if !system_prompt.is_empty() {
            msgs.push(json!({ "role": "system", "content": system_prompt }));
        }
        for m in &messages {
            let role = if m.role == "assistant" { "assistant" } else { "user" };
            msgs.push(json!({ "role": role, "content": m.content }));
        }
        json!({
            "model": model.model,
            "stream": true,
            "messages": msgs,
        })
    } else {
        let mut msgs: Vec<Value> = Vec::with_capacity(messages.len() + 1);
        if !system_prompt.is_empty() {
            msgs.push(json!({ "role": "system", "content": system_prompt }));
        }
        for m in &messages {
            let role = if m.role == "assistant" { "assistant" } else { "user" };
            msgs.push(json!({ "role": role, "content": m.content }));
        }
        json!({
            "model": model.model,
            "stream": true,
            "temperature": 0.2,
            "max_tokens": max_tokens,
            "messages": msgs,
        })
    };

    let body = serde_json::to_string(&body_val).unwrap_or_else(|_| "{}".to_string());
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir = std::env::temp_dir();
    let body_path = tmp_dir.join(format!("editor_agent_body_{nonce}.json"));
    let cfg_path = tmp_dir.join(format!("editor_agent_cfg_{nonce}.txt"));

    if let Err(e) = fs::write(&body_path, body.as_bytes()) {
        let _ = tx.send(StreamChunk::Error(format!("Failed to write request body: {e}")));
        return;
    }

    let body_fwd = body_path.to_string_lossy().replace('\\', "/");
    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", escape_curl_cfg(&url)));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    cfg.push_str("header = \"Accept: text/event-stream, application/json\"\n");
    cfg.push_str("header = \"Connection: close\"\n");
    if url.contains("openrouter.ai") {
        cfg.push_str("header = \"HTTP-Referer: https://localhost\"\n");
        cfg.push_str("header = \"X-Title: Editor\"\n");
    }
    if !model.api_key.trim().is_empty() {
        if is_anthropic {
            cfg.push_str(&format!(
                "header = \"x-api-key: {}\"\n",
                escape_curl_cfg(model.api_key.trim())
            ));
            cfg.push_str("header = \"anthropic-version: 2023-06-01\"\n");
        } else {
            cfg.push_str(&format!(
                "header = \"Authorization: Bearer {}\"\n",
                escape_curl_cfg(model.api_key.trim())
            ));
        }
    }
    cfg.push_str(&format!("data-binary = \"@{}\"\n", escape_curl_cfg(&body_fwd)));
    cfg.push_str("max-time = 180\n");

    if let Err(e) = fs::write(&cfg_path, cfg.as_bytes()) {
        let _ = fs::remove_file(&body_path);
        let _ = tx.send(StreamChunk::Error(format!("Failed to write curl config: {e}")));
        return;
    }

    let mut child = match silent_command("curl.exe")
        .args(["-sS", "-N", "--no-buffer", "-K"])
        .arg(&cfg_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&body_path);
            let _ = fs::remove_file(&cfg_path);
            let _ = tx.send(StreamChunk::Error(format!("Failed to launch curl.exe: {e}")));
            return;
        }
    };

    let stdout = match child.stdout.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            let _ = fs::remove_file(&body_path);
            let _ = fs::remove_file(&cfg_path);
            let _ = tx.send(StreamChunk::Error("Failed to read curl stdout".to_string()));
            return;
        }
    };

    let mut splitter = ThinkTagSplitter::new();
    let mut emitted_any = false;
    let mut raw_fallback = String::new();
    let mut seen_sse = false;

    let reader = BufReader::new(stdout);
    for line_res in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&body_path);
            let _ = fs::remove_file(&cfg_path);
            splitter.finish(&tx);
            let _ = tx.send(StreamChunk::Done);
            return;
        }
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("event:") || trimmed.starts_with(':') {
            continue;
        }

        // SSE `data: ...` lines (OpenAI, Anthropic, Responses API, LM Studio, llama.cpp)
        if let Some(data) = trimmed.strip_prefix("data:") {
            seen_sse = true;
            let data = data.trim();
            if data == "[DONE]" {
                break;
            }
            if let Ok(v) = serde_json::from_str::<Value>(data) {
                if let Some(err_msg) = v
                    .get("error")
                    .and_then(|e| e.get("message").or(Some(e)))
                    .and_then(|m| m.as_str())
                {
                    let _ = tx.send(StreamChunk::Error(truncate_chars(err_msg, 220)));
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = fs::remove_file(&body_path);
                    let _ = fs::remove_file(&cfg_path);
                    return;
                }
                if emit_stream_json_delta(&v, &mut splitter, &tx) {
                    emitted_any = true;
                }
            }
            continue;
        }

        // Ollama NDJSON lines
        if is_ollama_native {
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if let Some(err_msg) = v.get("error").and_then(|e| e.as_str()) {
                    let _ = tx.send(StreamChunk::Error(truncate_chars(err_msg, 220)));
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = fs::remove_file(&body_path);
                    let _ = fs::remove_file(&cfg_path);
                    return;
                }
                if let Some(th) = v
                    .get("message")
                    .and_then(|m| m.get("thinking"))
                    .or_else(|| v.get("thinking"))
                    .and_then(|x| x.as_str())
                {
                    if !th.is_empty() {
                        emitted_any = true;
                        let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                    }
                }
                if let Some(t) = v
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .or_else(|| v.get("response"))
                    .and_then(|x| x.as_str())
                {
                    if !t.is_empty() {
                        emitted_any = true;
                        splitter.push(t, &tx);
                    }
                }
                if v.get("done").and_then(|d| d.as_bool()) == Some(true) {
                    break;
                }
                continue;
            }
        }

        raw_fallback.push_str(&line);
        raw_fallback.push('\n');
    }

    let stderr_txt = child
        .stderr
        .take()
        .map(|s| {
            BufReader::new(s)
                .lines()
                .map_while(Result::ok)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let status = child.wait();
    let _ = fs::remove_file(&body_path);
    let _ = fs::remove_file(&cfg_path);

    if cancel.load(Ordering::Relaxed) {
        splitter.finish(&tx);
        let _ = tx.send(StreamChunk::Done);
        return;
    }

    // Fallback: server returned non-streaming JSON body
    if !emitted_any && !seen_sse && !raw_fallback.trim().is_empty() {
        if let Some(parsed) = parse_json(raw_fallback.trim()) {
            if let Some(err_msg) = parsed
                .as_obj()
                .and_then(|o| o.get("error"))
                .and_then(|e| e.as_obj())
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
            {
                let _ = tx.send(StreamChunk::Error(truncate_chars(err_msg, 220)));
                return;
            }
            if let Some(text) = extract_response_text(&parsed) {
                emitted_any = true;
                splitter.push(&text, &tx);
            }
        } else if let Ok(v) = serde_json::from_str::<Value>(raw_fallback.trim()) {
            if let Some(err_msg) = v
                .get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .and_then(|m| m.as_str())
            {
                let _ = tx.send(StreamChunk::Error(truncate_chars(err_msg, 220)));
                return;
            }
        }
    }

    splitter.finish(&tx);

    if !emitted_any {
        let failed = status.map(|s| !s.success()).unwrap_or(true);
        if failed && !stderr_txt.trim().is_empty() {
            let _ = tx.send(StreamChunk::Error(truncate_chars(stderr_txt.trim(), 220)));
            return;
        }
        if !raw_fallback.trim().is_empty() {
            let _ = tx.send(StreamChunk::Error(truncate_chars(raw_fallback.trim(), 220)));
            return;
        }
        let _ = tx.send(StreamChunk::Error(
            "Model returned an empty response. Check API key, model ID, or rate limits."
                .to_string(),
        ));
        return;
    }
    let _ = tx.send(StreamChunk::Done);
}

fn emit_stream_json_delta(v: &Value, splitter: &mut ThinkTagSplitter, tx: &Sender<StreamChunk>) -> bool {
    let mut emitted = false;

    // OpenAI Chat Completions streaming delta
    if let Some(choice) = v.get("choices").and_then(|c| c.as_array()).and_then(|a| a.first()) {
        if let Some(delta) = choice.get("delta") {
            if let Some(th) = delta
                .get("reasoning_content")
                .or_else(|| delta.get("reasoning"))
                .and_then(|x| x.as_str())
            {
                if !th.is_empty() {
                    emitted = true;
                    let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                }
            }
            if let Some(t) = delta.get("content").and_then(|x| x.as_str()) {
                if !t.is_empty() {
                    emitted = true;
                    splitter.push(t, tx);
                }
            }
        } else if let Some(t) = choice
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|x| x.as_str())
        {
            if !t.is_empty() {
                emitted = true;
                splitter.push(t, tx);
            }
        }
    }

    // Anthropic streaming delta
    if let Some(ev_type) = v.get("type").and_then(|t| t.as_str()) {
        if ev_type == "content_block_delta" {
            if let Some(delta) = v.get("delta") {
                if let Some(th) = delta.get("thinking").and_then(|x| x.as_str()) {
                    if !th.is_empty() {
                        emitted = true;
                        let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                    }
                }
                if let Some(t) = delta.get("text").and_then(|x| x.as_str()) {
                    if !t.is_empty() {
                        emitted = true;
                        splitter.push(t, tx);
                    }
                }
            }
        } else if ev_type == "response.output_text.delta" {
            if let Some(t) = v.get("delta").and_then(|x| x.as_str()) {
                if !t.is_empty() {
                    emitted = true;
                    splitter.push(t, tx);
                }
            }
        } else if ev_type == "response.reasoning_summary_text.delta" {
            if let Some(th) = v.get("delta").and_then(|x| x.as_str()) {
                if !th.is_empty() {
                    emitted = true;
                    let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                }
            }
        }
    }

    emitted
}

fn normalize_endpoint(raw: &str, api_format: &str) -> String {
    let ep = raw.trim().trim_end_matches('/');
    if ep.ends_with("/chat/completions")
        || ep.ends_with("/responses")
        || ep.ends_with("/messages")
        || ep.ends_with("/api/generate")
        || ep.ends_with("/api/chat")
        || ep.contains(":generateContent")
    {
        return ep.to_string();
    }
    if api_format == "anthropic" || ep.contains("anthropic.com") {
        if ep.ends_with("/v1") {
            return format!("{ep}/messages");
        }
        return format!("{ep}/v1/messages");
    }
    if api_format == "openai-responses" {
        if ep.ends_with("/v1") || ep.ends_with("/openai") {
            return format!("{ep}/responses");
        }
        return format!("{ep}/v1/responses");
    }
    if api_format == "ollama-generate" {
        return format!("{ep}/api/generate");
    }
    if api_format == "ollama" {
        return format!("{ep}/api/chat");
    }
    if ep.ends_with("/v1") || ep.ends_with("/openai") {
        format!("{ep}/chat/completions")
    } else {
        format!("{ep}/v1/chat/completions")
    }
}

fn escape_curl_cfg(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn extract_response_text(val: &JsonVal) -> Option<String> {
    let obj = val.as_obj()?;
    // OpenAI-compatible: choices[0].message.content or choices[0].text
    if let Some(choices) = obj.get("choices").and_then(|v| v.as_arr()) {
        if let Some(first) = choices.first().and_then(|v| v.as_obj()) {
            if let Some(msg) = first
                .get("message")
                .and_then(|v| v.as_obj())
                .and_then(|m| m.get("content"))
                .and_then(|v| v.as_str())
            {
                return Some(msg.to_string());
            }
            if let Some(t) = first.get("text").and_then(|v| v.as_str()) {
                return Some(t.to_string());
            }
        }
    }
    // OpenAI Responses API: output_text or output[0].content[0].text
    if let Some(t) = obj.get("output_text").and_then(|v| v.as_str()) {
        return Some(t.to_string());
    }
    if let Some(output) = obj.get("output").and_then(|v| v.as_arr()) {
        for item in output {
            if let Some(content) = item
                .as_obj()
                .and_then(|o| o.get("content"))
                .and_then(|v| v.as_arr())
            {
                if let Some(t) = content
                    .first()
                    .and_then(|v| v.as_obj())
                    .and_then(|c| c.get("text"))
                    .and_then(|v| v.as_str())
                {
                    return Some(t.to_string());
                }
            }
        }
    }
    // Anthropic: content[0].text
    if let Some(content) = obj.get("content").and_then(|v| v.as_arr()) {
        if let Some(t) = content
            .first()
            .and_then(|v| v.as_obj())
            .and_then(|c| c.get("text"))
            .and_then(|v| v.as_str())
        {
            return Some(t.to_string());
        }
    }
    // Ollama /api/chat: message.content
    if let Some(t) = obj
        .get("message")
        .and_then(|v| v.as_obj())
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        return Some(t.to_string());
    }
    // Ollama /api/generate: response
    if let Some(t) = obj.get("response").and_then(|v| v.as_str()) {
        return Some(t.to_string());
    }
    // Gemini native: candidates[0].content.parts[0].text
    if let Some(cands) = obj.get("candidates").and_then(|v| v.as_arr()) {
        if let Some(parts) = cands
            .first()
            .and_then(|v| v.as_obj())
            .and_then(|c| c.get("content"))
            .and_then(|v| v.as_obj())
            .and_then(|c| c.get("parts"))
            .and_then(|v| v.as_arr())
        {
            if let Some(t) = parts
                .first()
                .and_then(|v| v.as_obj())
                .and_then(|p| p.get("text"))
                .and_then(|v| v.as_str())
            {
                return Some(t.to_string());
            }
        }
    }
    None
}

fn clean_commit_message(raw: &str) -> String {
    let mut text = raw.trim();
    if let Some(inner) = text.strip_prefix("```") {
        let inner = inner.trim_start_matches(|c: char| c.is_alphanumeric());
        text = inner.trim().trim_end_matches("```").trim();
    }
    let first = text
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let unquoted = first
        .trim_matches('"')
        .trim_matches('\'')
        .trim_matches('`')
        .trim();
    truncate_chars(unquoted, 120)
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut chars = s.chars();
    let out: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{out}...")
    } else {
        out
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(crate) enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(HashMap<String, JsonVal>),
}

impl JsonVal {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            JsonVal::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            JsonVal::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub(crate) fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            JsonVal::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub(crate) fn as_obj(&self) -> Option<&HashMap<String, JsonVal>> {
        match self {
            JsonVal::Obj(o) => Some(o),
            _ => None,
        }
    }
}

pub(crate) fn parse_json(input: &str) -> Option<JsonVal> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    let val = parse_val(bytes, &mut pos)?;
    Some(val)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && matches!(b[*pos], b' ' | b'\n' | b'\r' | b'\t') {
        *pos += 1;
    }
}

fn parse_val(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    skip_ws(b, pos);
    let &ch = b.get(*pos)?;
    match ch {
        b'"' => parse_str(b, pos).map(JsonVal::Str),
        b'{' => parse_obj(b, pos),
        b'[' => parse_arr(b, pos),
        b't' if b[*pos..].starts_with(b"true") => {
            *pos += 4;
            Some(JsonVal::Bool(true))
        }
        b'f' if b[*pos..].starts_with(b"false") => {
            *pos += 5;
            Some(JsonVal::Bool(false))
        }
        b'n' if b[*pos..].starts_with(b"null") => {
            *pos += 4;
            Some(JsonVal::Null)
        }
        b'-' | b'0'..=b'9' => parse_num(b, pos),
        _ => None,
    }
}

fn parse_str(b: &[u8], pos: &mut usize) -> Option<String> {
    if b.get(*pos) != Some(&b'"') {
        return None;
    }
    *pos += 1;
    let mut out = Vec::new();
    while *pos < b.len() {
        let ch = b[*pos];
        *pos += 1;
        if ch == b'"' {
            return String::from_utf8(out).ok();
        }
        if ch == b'\\' {
            let esc = *b.get(*pos)?;
            *pos += 1;
            match esc {
                b'"' => out.push(b'"'),
                b'\\' => out.push(b'\\'),
                b'/' => out.push(b'/'),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'u' => {
                    let hex = std::str::from_utf8(b.get(*pos..*pos + 4)?).ok()?;
                    *pos += 4;
                    let code = u32::from_str_radix(hex, 16).ok()?;
                    if let Some(c) = char::from_u32(code) {
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                    }
                }
                _ => out.push(esc),
            }
        } else {
            out.push(ch);
        }
    }
    None
}

fn parse_num(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    let start = *pos;
    if b.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    while *pos < b.len()
        && matches!(b[*pos], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
    {
        *pos += 1;
    }
    let s = std::str::from_utf8(&b[start..*pos]).ok()?;
    s.parse::<f64>().ok().map(JsonVal::Num)
}

fn parse_arr(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    *pos += 1; // skip '['
    let mut items = Vec::new();
    skip_ws(b, pos);
    if b.get(*pos) == Some(&b']') {
        *pos += 1;
        return Some(JsonVal::Arr(items));
    }
    loop {
        items.push(parse_val(b, pos)?);
        skip_ws(b, pos);
        match b.get(*pos)? {
            b',' => *pos += 1,
            b']' => {
                *pos += 1;
                return Some(JsonVal::Arr(items));
            }
            _ => return None,
        }
    }
}

fn parse_obj(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    *pos += 1; // skip '{'
    let mut map = HashMap::new();
    skip_ws(b, pos);
    if b.get(*pos) == Some(&b'}') {
        *pos += 1;
        return Some(JsonVal::Obj(map));
    }
    loop {
        skip_ws(b, pos);
        let key = parse_str(b, pos)?;
        skip_ws(b, pos);
        if *b.get(*pos)? != b':' {
            return None;
        }
        *pos += 1;
        let val = parse_val(b, pos)?;
        map.insert(key, val);
        skip_ws(b, pos);
        match b.get(*pos)? {
            b',' => *pos += 1,
            b'}' => {
                *pos += 1;
                return Some(JsonVal::Obj(map));
            }
            _ => return None,
        }
    }
}
