use crate::app::editor::python::silent_command;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::json::*;
use super::streaming::*;
pub(in crate::app::ai) static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub(in crate::app::ai) fn unique_temp_nonce() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{pid}_{ts}_{seq}")
}

pub(in crate::app::ai) struct TempFileGuard(pub(in crate::app::ai) PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(in crate::app::ai) fn is_http_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}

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
                        .replace("https://opencode.ai/zen/v1", "https://opencode.ai/inference/openai/v1");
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
                    let images = m.get("images").and_then(|v| v.as_bool()).unwrap_or(false);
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
        self.save_with_keys(true);
    }

    pub fn save_with_keys(&self, persist_keys: bool) {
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
            let stored_key = if persist_keys { m.api_key.as_str() } else { "" };
            s.push_str(&format!(
                "    {{\"provider\": {}, \"endpoint\": {}, \"api_key\": {}, \"model\": {}, \"api_format\": {}, \"reasoning\": {}, \"images\": {}}}",
                json_str(&m.provider),
                json_str(&m.endpoint),
                json_str(stored_key),
                json_str(&m.model),
                json_str(&m.api_format),
                if m.reasoning { "true" } else { "false" },
                if m.images { "true" } else { "false" },
            ));
        }
        s.push_str("\n  ]\n}\n");
        let tmp_path = path.with_extension("json.tmp");
        if fs::write(&tmp_path, &s).is_ok() {
            if fs::rename(&tmp_path, &path).is_err() {
                let _ = fs::remove_file(&tmp_path);
            }
        }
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
    let status_txt = String::from_utf8_lossy(&status_out.stdout)
        .trim()
        .to_string();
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
            if let Some(rest) = line.strip_prefix("?? ") {
                let rel = rest.trim().trim_matches('"');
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
    let is_ollama_native = (fmt == "ollama" || fmt == "ollama-generate")
        && (url.ends_with("/api/chat") || url.ends_with("/api/generate"));

    let system_prompt = "You are an expert software developer writing a concise Git commit message. Output ONLY a single short commit message line (max 72 chars, imperative mood, e.g. 'Fix input handling in Hello.py' or 'Add NumPy array script'). No quotes, no markdown, no explanation.";
    let user_prompt =
        format!("Write a single-line commit message for these changes:\n\n{diff_summary}");

    let body = if is_anthropic {
        format!(
            "{{\"model\":{},\"max_tokens\":512,\"system\":{},\"messages\":[{{\"role\":\"user\",\"content\":{}}}]}}",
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
            "{{\"model\":{},\"stream\":false,\"options\":{{\"num_predict\":512,\"temperature\":0.2}},\"prompt\":{}}}",
            json_str(&model.model),
            json_str(&format!("{system_prompt}\n\n{user_prompt}")),
        )
    } else if is_ollama_native {
        format!(
            "{{\"model\":{},\"stream\":false,\"options\":{{\"num_predict\":512,\"temperature\":0.2}},\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    } else {
        format!(
            "{{\"model\":{},\"stream\":false,\"temperature\":0.2,\"max_tokens\":512,\"messages\":[{{\"role\":\"system\",\"content\":{}}},{{\"role\":\"user\",\"content\":{}}}]}}",
            json_str(&model.model),
            json_str(system_prompt),
            json_str(&user_prompt),
        )
    };

    if !is_http_url(&url) {
        return Err("Invalid endpoint URL: must start with http:// or https://".to_string());
    }
    let nonce = unique_temp_nonce();
    let tmp_dir = std::env::temp_dir();
    let body_path = tmp_dir.join(format!("editor_ai_body_{nonce}.json"));
    let _body_guard = TempFileGuard(body_path.clone());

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
    if url.contains("openrouter.ai") {
        cfg.push_str("header = \"HTTP-Referer: https://localhost\"\n");
        cfg.push_str("header = \"X-Title: Editor\"\n");
        cfg.push_str(&format!(
            "header = \"x-session-id: editor-commit-{nonce}\"\n"
        ));
    }
    if fmt == "opencode" || url.contains("opencode.ai") {
        cfg.push_str(&format!(
            "header = \"x-opencode-session: editor-commit-{nonce}\"\n"
        ));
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
    cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        escape_curl_cfg(&body_fwd)
    ));
    cfg.push_str("write-out = \"\\n%{http_code}\"\n");

    let output = (|| -> std::io::Result<std::process::Output> {
        let mut child = silent_command("curl.exe")
            .args(["-sS", "--max-time", "45", "-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes());
        }
        child.wait_with_output()
    })();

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

    let parsed =
        parse_json(resp_body).ok_or_else(|| "Invalid JSON response from model".to_string())?;
    let text = extract_response_text(&parsed)
        .ok_or_else(|| "Could not find generated text in response".to_string())?;
    let cleaned = clean_commit_message(&strip_think_blocks(&text));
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

    let edit_max_tokens = if model.reasoning { 8192 } else { 4096 };
    let is_openai_official = url.contains("api.openai.com");
    let body_val = if is_anthropic {
        json!({
            "model": model.model,
            "max_tokens": edit_max_tokens,
            "system": system_prompt,
            "messages": [{ "role": "user", "content": user_prompt }],
        })
    } else if is_responses {
        json!({
            "model": model.model,
            "instructions": system_prompt,
            "input": user_prompt,
        })
    } else if is_ollama_native && url.ends_with("/api/generate") {
        json!({
            "model": model.model,
            "stream": false,
            "prompt": format!("{system_prompt}\n\n{user_prompt}"),
        })
    } else if is_ollama_native {
        json!({
            "model": model.model,
            "stream": false,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt },
            ],
        })
    } else {
        let mut obj = json!({
            "model": model.model,
            "stream": false,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt },
            ],
        });
        if is_openai_official {
            obj["max_completion_tokens"] = json!(edit_max_tokens);
            if !model.reasoning {
                obj["temperature"] = json!(0.2);
            }
        } else {
            obj["max_tokens"] = json!(edit_max_tokens);
            obj["temperature"] = json!(0.2);
        }
        obj
    };
    let body = serde_json::to_string(&body_val).unwrap_or_else(|_| "{}".to_string());

    if !is_http_url(&url) {
        return Err("Invalid endpoint URL: must start with http:// or https://".to_string());
    }
    let nonce = unique_temp_nonce();
    let tmp_dir = std::env::temp_dir();
    let body_path = tmp_dir.join(format!("editor_ai_edit_{nonce}.json"));
    let _body_guard = TempFileGuard(body_path.clone());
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
    if url.contains("openrouter.ai") {
        cfg.push_str("header = \"HTTP-Referer: https://localhost\"\n");
        cfg.push_str("header = \"X-Title: Editor\"\n");
        cfg.push_str(&format!("header = \"x-session-id: editor-edit-{nonce}\"\n"));
    }
    if fmt == "opencode" || url.contains("opencode.ai") {
        cfg.push_str(&format!(
            "header = \"x-opencode-session: editor-edit-{nonce}\"\n"
        ));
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
    cfg.push_str(&format!(
        "data-binary = \"@{}\"\n",
        escape_curl_cfg(&body_fwd)
    ));
    cfg.push_str("max-time = 90\n");
    cfg.push_str("silent\n");
    cfg.push_str("show-error\n");
    cfg.push_str("write-out = \"\\n__HTTP__:%{http_code}\"\n");

    let output = (|| -> std::io::Result<std::process::Output> {
        let mut child = silent_command("curl.exe")
            .args(["-K", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes());
        }
        child.wait_with_output()
    })();

    let out = output.map_err(|e| format!("Failed to invoke curl.exe: {e}"))?;
    let raw = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr_txt = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let (resp_body, status_code) = match raw.rfind("\n__HTTP__:") {
        Some(pos) => (
            raw[..pos].trim(),
            raw[pos + 10..].trim().parse::<u16>().unwrap_or(0),
        ),
        None => (raw.trim(), 0),
    };
    if !out.status.success() || status_code >= 400 || status_code == 0 {
        let detail = extract_serde_error(resp_body)
            .or_else(|| (!stderr_txt.is_empty()).then(|| stderr_txt.clone()))
            .or_else(|| (!resp_body.is_empty()).then(|| resp_body.to_string()))
            .unwrap_or_else(|| "Network or provider error".to_string());
        return Err(if status_code > 0 {
            format!("HTTP {status_code}: {}", truncate_chars(&detail, 200))
        } else {
            truncate_chars(&detail, 200)
        });
    }
    let parsed: Value = serde_json::from_str(resp_body)
        .map_err(|_| format!("Invalid JSON response: {}", truncate_chars(resp_body, 140)))?;
    if let Some(err_msg) = parsed
        .get("error")
        .and_then(|e| e.get("message").or(Some(e)))
        .and_then(|m| m.as_str())
    {
        return Err(truncate_chars(err_msg, 200));
    }
    let raw_text = extract_value_text(&parsed)
        .ok_or_else(|| "Model returned empty code response".to_string())?;
    let text = strip_think_blocks(&raw_text);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Model returned empty code (reasoning consumed output budget)".to_string());
    }
    let cleaned = if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest.split_once('\n').map(|(_, r)| r).unwrap_or(rest);
        after_lang
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(after_lang)
            .trim_end()
            .to_string()
    } else {
        trimmed.to_string()
    };
    Ok(cleaned)
}

pub(in crate::app::ai) fn extract_serde_error(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    let err_obj = v.get("error");
    let raw_meta = err_obj
        .and_then(|e| e.get("metadata"))
        .and_then(|m| m.get("raw"))
        .and_then(|r| r.as_str());
    let primary = err_obj
        .and_then(|e| e.get("message").or(Some(e)))
        .or_else(|| v.get("message"))
        .or_else(|| v.get("detail"))
        .and_then(|m| {
            m.as_str()
                .map(str::to_string)
                .or_else(|| Some(m.to_string()))
        });
    match (primary, raw_meta) {
        (Some(mut msg), Some(raw)) if !raw.trim().is_empty() && !msg.contains(raw) => {
            msg.push_str(" — ");
            msg.push_str(raw.trim());
            Some(msg)
        }
        (Some(msg), _) => Some(msg),
        (None, Some(raw)) if !raw.trim().is_empty() => Some(raw.trim().to_string()),
        (None, _) => None,
    }
}

pub(in crate::app::ai) fn extract_value_text(val: &Value) -> Option<String> {
    // OpenAI-compatible: choices[0].message.content or choices[0].text
    if let Some(first) = val
        .get("choices")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
    {
        if let Some(c) = first.get("message").and_then(|m| m.get("content")) {
            if let Some(s) = c.as_str() {
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            } else if let Some(arr) = c.as_array() {
                let joined: String = arr
                    .iter()
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .collect();
                if !joined.is_empty() {
                    return Some(joined);
                }
            }
        }
        if let Some(t) = first.get("text").and_then(|v| v.as_str()) {
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    // OpenAI Responses API
    if let Some(t) = val.get("output_text").and_then(|v| v.as_str()) {
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(output) = val.get("output").and_then(|v| v.as_array()) {
        for item in output {
            if let Some(content) = item.get("content").and_then(|v| v.as_array()) {
                for c in content {
                    if let Some(t) = c.get("text").and_then(|v| v.as_str()) {
                        if !t.is_empty() {
                            return Some(t.to_string());
                        }
                    }
                }
            }
        }
    }
    // Anthropic: content[].text (skip thinking blocks)
    if let Some(content) = val.get("content").and_then(|v| v.as_array()) {
        let mut out = String::new();
        for c in content {
            let ctype = c.get("type").and_then(|t| t.as_str()).unwrap_or("text");
            if ctype == "text" {
                if let Some(t) = c.get("text").and_then(|v| v.as_str()) {
                    out.push_str(t);
                }
            }
        }
        if !out.is_empty() {
            return Some(out);
        }
    }
    // Ollama /api/chat: message.content
    if let Some(t) = val
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    // Ollama /api/generate: response
    if let Some(t) = val.get("response").and_then(|v| v.as_str()) {
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    // Gemini native
    if let Some(t) = val
        .get("candidates")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|p| p.get("text"))
        .and_then(|v| v.as_str())
    {
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    None
}

pub(in crate::app::ai) fn strip_think_blocks(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 7..].find("</think>") {
            rest = &rest[start + 7 + end + 8..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

