use super::python::silent_command;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

fn unique_temp_nonce() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{pid}_{ts}_{seq}")
}

struct TempFileGuard(PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn is_http_url(url: &str) -> bool {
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
            .args(["-sS", "--max-time", "30", "-K", "-"])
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

fn extract_serde_error(body: &str) -> Option<String> {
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

fn extract_value_text(val: &Value) -> Option<String> {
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

fn strip_think_blocks(s: &str) -> String {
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

/// Structured reasoning replay metadata captured from an assistant turn so multi-turn
/// tool calls satisfy DeepSeek, OpenRouter, Copilot, and Anthropic API requirements.
#[derive(Clone, Debug, Default)]
pub struct ReasoningReplay {
    /// OpenAI-compatible field name: "reasoning_content", "reasoning", or "reasoning_text".
    pub field: Option<String>,
    /// Accumulated reasoning text for OpenAI-compatible replay.
    pub text: String,
    /// OpenRouter's structured `reasoning_details` array (merged delta entries).
    pub details: Option<Vec<Value>>,
    /// GitHub Copilot / compatible `reasoning_opaque` token.
    pub opaque: Option<String>,
    /// Anthropic signed `thinking` / `redacted_thinking` content blocks.
    pub anthropic_blocks: Vec<Value>,
}

impl ReasoningReplay {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
            && self.details.as_ref().is_none_or(|d| d.is_empty())
            && self.opaque.as_ref().is_none_or(|o| o.is_empty())
            && self.anthropic_blocks.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct NativeToolCall {
    pub id: String,
    pub name: String,
    pub args_json: String,
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub tool_calls: Vec<NativeToolCall>,
    pub tool_call_id: Option<String>,
    pub reasoning_replay: Option<ReasoningReplay>,
}

impl ChatMessage {
    pub fn text(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            reasoning_replay: None,
        }
    }

    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: "tool".to_string(),
            content: content.into(),
            tool_calls: Vec::new(),
            tool_call_id: Some(tool_call_id.into()),
            reasoning_replay: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum StreamChunk {
    Thinking(String),
    Content(String),
    ReasoningReplay(ReasoningReplay),
    ToolCallStart {
        id: String,
        name: String,
    },
    ToolCallComplete {
        id: String,
        name: String,
        args_json: String,
    },
    ToolsUnsupported,
    Truncated,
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

struct ToolAccumulator {
    // OpenAI delta.tool_calls indexed by both stream `index` and `id` so providers
    // omitting `index` never collide multiple tool calls into slot 0 (matching B:\pi).
    openai_calls: Vec<NativeToolCall>,
    openai_by_index: HashMap<usize, usize>,
    openai_by_id: HashMap<String, usize>,
    openai_started: std::collections::HashSet<usize>,
    // Anthropic content_block_start/delta/stop keyed by index
    anthropic_calls: HashMap<usize, NativeToolCall>,
    // Anthropic thinking blocks: idx -> (text, signature, is_redacted_or_data)
    anthropic_thinking: HashMap<usize, (String, String, bool)>,
    // OpenAI Responses API keyed by output_index
    responses_calls: HashMap<usize, NativeToolCall>,
    flushed: bool,
}

impl ToolAccumulator {
    fn new() -> Self {
        Self {
            openai_calls: Vec::new(),
            openai_by_index: HashMap::new(),
            openai_by_id: HashMap::new(),
            openai_started: std::collections::HashSet::new(),
            anthropic_calls: HashMap::new(),
            anthropic_thinking: HashMap::new(),
            responses_calls: HashMap::new(),
            flushed: false,
        }
    }

    fn ensure_openai_slot(&mut self, stream_index: Option<usize>, id: Option<&str>) -> usize {
        if let Some(si) = stream_index {
            if let Some(&slot) = self.openai_by_index.get(&si) {
                if let Some(cid) = id.filter(|s| !s.is_empty()) {
                    self.openai_by_id.insert(cid.to_string(), slot);
                }
                return slot;
            }
        }
        if let Some(cid) = id.filter(|s| !s.is_empty()) {
            if let Some(&slot) = self.openai_by_id.get(cid) {
                if let Some(si) = stream_index {
                    self.openai_by_index.insert(si, slot);
                }
                return slot;
            }
        }
        if stream_index.is_none() && id.is_none() && !self.openai_calls.is_empty() {
            return self.openai_calls.len() - 1;
        }
        let slot = self.openai_calls.len();
        let fallback_id = id
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("call_{}", stream_index.unwrap_or(slot)));
        self.openai_calls.push(NativeToolCall {
            id: fallback_id,
            name: String::new(),
            args_json: String::new(),
        });
        if let Some(si) = stream_index {
            self.openai_by_index.insert(si, slot);
        }
        if let Some(cid) = id.filter(|s| !s.is_empty()) {
            self.openai_by_id.insert(cid.to_string(), slot);
        }
        slot
    }

    fn flush_all(&mut self, tx: &Sender<StreamChunk>) -> bool {
        if self.flushed {
            return false;
        }
        self.flushed = true;
        let mut emitted = false;
        for tc in self.openai_calls.drain(..) {
            if !tc.name.is_empty() {
                emitted = true;
                let _ = tx.send(StreamChunk::ToolCallComplete {
                    id: tc.id,
                    name: tc.name,
                    args_json: tc.args_json,
                });
            }
        }
        let mut a_keys: Vec<usize> = self.anthropic_calls.keys().copied().collect();
        a_keys.sort();
        for k in a_keys {
            if let Some(tc) = self.anthropic_calls.remove(&k) {
                if !tc.name.is_empty() {
                    emitted = true;
                    let _ = tx.send(StreamChunk::ToolCallComplete {
                        id: tc.id,
                        name: tc.name,
                        args_json: tc.args_json,
                    });
                }
            }
        }
        let mut r_keys: Vec<usize> = self.responses_calls.keys().copied().collect();
        r_keys.sort();
        for k in r_keys {
            if let Some(tc) = self.responses_calls.remove(&k) {
                if !tc.name.is_empty() {
                    emitted = true;
                    let _ = tx.send(StreamChunk::ToolCallComplete {
                        id: tc.id,
                        name: tc.name,
                        args_json: tc.args_json,
                    });
                }
            }
        }
        emitted
    }
}

struct StreamState {
    finish_reason: Option<String>,
    native_finish_reason: Option<String>,
    emitted_visible_or_tool: bool,
    stream_error: Option<String>,
    replay: ReasoningReplay,
    provider_is_opencode: bool,
}

impl StreamState {
    fn new(provider_is_opencode: bool) -> Self {
        Self {
            finish_reason: None,
            native_finish_reason: None,
            emitted_visible_or_tool: false,
            stream_error: None,
            replay: ReasoningReplay::default(),
            provider_is_opencode,
        }
    }

    fn flush_anthropic_thinking(&mut self, tool_acc: &mut ToolAccumulator) {
        let mut keys: Vec<usize> = tool_acc.anthropic_thinking.keys().copied().collect();
        keys.sort();
        for k in keys {
            if let Some((text, sig, is_redacted)) = tool_acc.anthropic_thinking.remove(&k) {
                if is_redacted {
                    if !sig.is_empty() {
                        self.replay.anthropic_blocks.push(json!({
                            "type": "redacted_thinking",
                            "data": sig,
                        }));
                    }
                } else if !sig.is_empty() {
                    self.replay.anthropic_blocks.push(json!({
                        "type": "thinking",
                        "thinking": text,
                        "signature": sig,
                    }));
                }
            }
        }
    }
}

/// Validates and merges streamed OpenRouter `reasoning_details` deltas (matching B:\pi).
fn append_reasoning_detail(details: &mut Vec<Value>, raw: &Value) {
    let Some(obj) = raw.as_object() else {
        return;
    };
    let Some(dtype) = obj.get("type").and_then(|t| t.as_str()) else {
        return;
    };
    let normalized = match dtype {
        "reasoning.summary" => {
            if !obj.get("summary").is_some_and(|v| v.is_string()) {
                return;
            }
            raw.clone()
        }
        "reasoning.encrypted" => {
            if !obj.get("data").is_some_and(|v| v.is_string()) {
                return;
            }
            raw.clone()
        }
        "reasoning.text" => {
            let has_text = obj.get("text").is_some_and(|v| v.is_string());
            let has_sig = obj
                .get("signature")
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.is_empty());
            if has_text {
                raw.clone()
            } else if has_sig {
                let mut cloned = obj.clone();
                cloned.insert("text".to_string(), Value::String(String::new()));
                Value::Object(cloned)
            } else {
                return;
            }
        }
        _ => return,
    };

    let incoming_idx = normalized.get("index").and_then(|v| v.as_i64());
    if let Some(last) = details.last_mut().and_then(|v| v.as_object_mut()) {
        let last_type = last.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let last_idx = last.get("index").and_then(|v| v.as_i64());
        let same_idx = incoming_idx.is_none() || last_idx.is_none() || incoming_idx == last_idx;
        if same_idx && last_type == dtype {
            if dtype == "reasoning.text" {
                let add_t = normalized
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let cur = last
                    .entry("text".to_string())
                    .or_insert_with(|| Value::String(String::new()));
                if let Some(s) = cur.as_str().map(str::to_string) {
                    *cur = Value::String(format!("{s}{add_t}"));
                }
                if let Some(sig) = normalized
                    .get("signature")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                {
                    let need = last
                        .get("signature")
                        .and_then(|v| v.as_str())
                        .is_none_or(|s| s.is_empty());
                    if need {
                        last.insert("signature".to_string(), Value::String(sig.to_string()));
                    }
                }
                for key in ["id", "format", "index"] {
                    if !last.contains_key(key) {
                        if let Some(val) = normalized.get(key) {
                            last.insert(key.to_string(), val.clone());
                        }
                    }
                }
                return;
            } else if dtype == "reasoning.summary" {
                let add_s = normalized
                    .get("summary")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let cur = last
                    .entry("summary".to_string())
                    .or_insert_with(|| Value::String(String::new()));
                if let Some(s) = cur.as_str().map(str::to_string) {
                    *cur = Value::String(format!("{s}{add_s}"));
                }
                for key in ["id", "format", "index"] {
                    if !last.contains_key(key) {
                        if let Some(val) = normalized.get(key) {
                            last.insert(key.to_string(), val.clone());
                        }
                    }
                }
                return;
            }
        }
    }
    details.push(normalized);
}

fn normalize_anthropic_tool_id(id: &str) -> String {
    let sanitized: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.len() > 64 {
        sanitized[..64].to_string()
    } else {
        sanitized
    }
}

fn normalize_openai_tool_id(id: &str, is_openai_official: bool) -> String {
    if let Some((call_part, item_part)) = id.split_once('|') {
        let clean = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect()
        };
        let c = clean(call_part);
        let it = clean(item_part);
        let combined = if it.is_empty() {
            c.clone()
        } else {
            format!("{c}_{it}")
        };
        if combined.len() <= 40 {
            return combined;
        }
        let mut h: u32 = 2166136261;
        for b in id.bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(16777619);
        }
        let suffix = format!("{h:08x}");
        let prefix_len = 40usize.saturating_sub(suffix.len() + 1).max(1);
        let prefix: String = c.chars().take(prefix_len).collect();
        return format!("{prefix}_{suffix}");
    }
    if is_openai_official && id.len() > 40 {
        id.chars().take(40).collect()
    } else {
        id.to_string()
    }
}

pub fn stream_chat_completion(
    model: AiModel,
    system_prompt: String,
    messages: Vec<ChatMessage>,
    tools: Vec<Value>,
    max_tokens: u32,
    reasoning_enabled: bool,
    session_id: String,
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
    let is_openai_official = url.contains("api.openai.com");
    let is_openrouter =
        url.contains("openrouter.ai") || model.provider.to_lowercase().contains("openrouter");
    let is_opencode = fmt == "opencode"
        || url.contains("opencode.ai")
        || model.provider.to_lowercase().contains("opencode");
    let is_deepseek = url.to_lowercase().contains("deepseek.com")
        || model.provider.to_lowercase().contains("deepseek");
    let has_tools = !tools.is_empty() && !is_ollama_gen;

    let body_val = if is_anthropic {
        let mut msgs: Vec<Value> = Vec::new();
        let mut has_unsigned_tool_assistant = false;
        for m in &messages {
            if m.role == "tool" {
                let tid =
                    normalize_anthropic_tool_id(m.tool_call_id.as_deref().unwrap_or("tool_0"));
                let block = json!({
                    "type": "tool_result",
                    "tool_use_id": tid,
                    "content": m.content,
                });
                if let Some(last) = msgs.last_mut() {
                    if last.get("role").and_then(|r| r.as_str()) == Some("user")
                        && last.get("content").and_then(|c| c.as_array()).is_some()
                    {
                        if let Some(arr) = last.get_mut("content").and_then(|c| c.as_array_mut()) {
                            arr.push(block);
                            continue;
                        }
                    }
                }
                msgs.push(json!({ "role": "user", "content": [block] }));
            } else if m.role == "assistant" && !m.tool_calls.is_empty() {
                let mut blocks: Vec<Value> = Vec::new();
                let mut had_signed_thinking = false;
                if let Some(rep) = &m.reasoning_replay {
                    if !rep.anthropic_blocks.is_empty() {
                        had_signed_thinking = true;
                        blocks.extend(rep.anthropic_blocks.iter().cloned());
                    }
                }
                if !had_signed_thinking {
                    has_unsigned_tool_assistant = true;
                }
                if !m.content.trim().is_empty() {
                    blocks.push(json!({ "type": "text", "text": m.content }));
                }
                for tc in &m.tool_calls {
                    let input_val: Value =
                        serde_json::from_str(&tc.args_json).unwrap_or_else(|_| json!({}));
                    blocks.push(json!({
                        "type": "tool_use",
                        "id": normalize_anthropic_tool_id(&tc.id),
                        "name": tc.name,
                        "input": input_val,
                    }));
                }
                msgs.push(json!({ "role": "assistant", "content": blocks }));
            } else if m.role == "user" || m.role == "assistant" {
                if m.role == "assistant" {
                    if let Some(rep) = &m.reasoning_replay {
                        if !rep.anthropic_blocks.is_empty() {
                            let mut blocks = rep.anthropic_blocks.clone();
                            if !m.content.trim().is_empty() {
                                blocks.push(json!({ "type": "text", "text": m.content }));
                            }
                            msgs.push(json!({ "role": "assistant", "content": blocks }));
                            continue;
                        }
                    }
                }
                msgs.push(json!({ "role": m.role, "content": m.content }));
            }
        }
        let mut obj = json!({
            "model": model.model,
            "max_tokens": max_tokens,
            "stream": true,
            "system": system_prompt,
            "messages": msgs,
        });
        if has_tools {
            let anth_tools: Vec<Value> = tools
                .iter()
                .filter_map(|t| {
                    let f = t.get("function")?;
                    Some(json!({
                        "name": f.get("name")?.clone(),
                        "description": f.get("description").cloned().unwrap_or_else(|| json!("")),
                        "input_schema": f.get("parameters").cloned().unwrap_or_else(|| json!({"type":"object","properties":{}})),
                    }))
                })
                .collect();
            if !anth_tools.is_empty() {
                obj["tools"] = Value::Array(anth_tools);
            }
        }
        // Only enable Anthropic extended thinking when prior assistant tool_use turns
        // carry signed thinking blocks; otherwise Anthropic rejects turn 2 with HTTP 400.
        if model.reasoning && reasoning_enabled && !has_unsigned_tool_assistant {
            let budget = (max_tokens / 2).max(1024).min(4096);
            if max_tokens > budget {
                obj["thinking"] = json!({
                    "type": "enabled",
                    "budget_tokens": budget
                });
            }
        }
        obj
    } else if is_responses {
        let mut input_items: Vec<Value> = Vec::new();
        for m in &messages {
            if m.role == "tool" {
                input_items.push(json!({
                    "type": "function_call_output",
                    "call_id": m.tool_call_id.clone().unwrap_or_default(),
                    "output": m.content,
                }));
            } else if m.role == "assistant" && !m.tool_calls.is_empty() {
                if !m.content.trim().is_empty() {
                    input_items.push(json!({ "role": "assistant", "content": m.content }));
                }
                for tc in &m.tool_calls {
                    input_items.push(json!({
                        "type": "function_call",
                        "call_id": tc.id,
                        "name": tc.name,
                        "arguments": tc.args_json,
                    }));
                }
            } else {
                let role = if m.role == "assistant" {
                    "assistant"
                } else {
                    "user"
                };
                input_items.push(json!({ "role": role, "content": m.content }));
            }
        }
        let mut obj = json!({
            "model": model.model,
            "instructions": system_prompt,
            "input": input_items,
            "stream": true,
        });
        if has_tools {
            let resp_tools: Vec<Value> = tools
                .iter()
                .filter_map(|t| {
                    let f = t.get("function")?;
                    Some(json!({
                        "type": "function",
                        "name": f.get("name")?.clone(),
                        "description": f.get("description").cloned().unwrap_or_else(|| json!("")),
                        "parameters": f.get("parameters").cloned().unwrap_or_else(|| json!({"type":"object","properties":{}})),
                    }))
                })
                .collect();
            if !resp_tools.is_empty() {
                obj["tools"] = Value::Array(resp_tools);
            }
        }
        obj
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
            if m.role == "tool" {
                msgs.push(json!({ "role": "tool", "content": m.content }));
            } else if m.role == "assistant" && !m.tool_calls.is_empty() {
                let tcs: Vec<Value> = m
                    .tool_calls
                    .iter()
                    .map(|tc| {
                        let args_val: Value =
                            serde_json::from_str(&tc.args_json).unwrap_or_else(|_| json!({}));
                        json!({ "function": { "name": tc.name, "arguments": args_val } })
                    })
                    .collect();
                msgs.push(json!({
                    "role": "assistant",
                    "content": m.content,
                    "tool_calls": tcs,
                }));
            } else {
                let role = if m.role == "assistant" {
                    "assistant"
                } else {
                    "user"
                };
                msgs.push(json!({ "role": role, "content": m.content }));
            }
        }
        let mut obj = json!({
            "model": model.model,
            "stream": true,
            "messages": msgs,
        });
        if has_tools {
            obj["tools"] = Value::Array(tools);
        }
        obj
    } else {
        // OpenAI-compatible (OpenAI, OpenRouter, LM Studio, llama.cpp, OpenCode, etc.)
        let mut msgs: Vec<Value> = Vec::with_capacity(messages.len() + 1);
        if !system_prompt.is_empty() {
            msgs.push(json!({ "role": "system", "content": system_prompt }));
        }
        for m in &messages {
            if m.role == "tool" && has_tools {
                let tid = normalize_openai_tool_id(
                    m.tool_call_id.as_deref().unwrap_or("call_0"),
                    is_openai_official,
                );
                msgs.push(json!({
                    "role": "tool",
                    "tool_call_id": tid,
                    "content": m.content,
                }));
            } else if m.role == "assistant" && !m.tool_calls.is_empty() && has_tools {
                let tcs: Vec<Value> = m
                    .tool_calls
                    .iter()
                    .map(|tc| {
                        json!({
                            "id": normalize_openai_tool_id(&tc.id, is_openai_official),
                            "type": "function",
                            "function": {
                                "name": tc.name,
                                "arguments": if tc.args_json.trim().is_empty() { "{}" } else { tc.args_json.as_str() },
                            }
                        })
                    })
                    .collect();
                let content_val = if m.content.trim().is_empty() {
                    Value::Null
                } else {
                    Value::String(m.content.clone())
                };
                let mut amsg = json!({
                    "role": "assistant",
                    "content": content_val,
                    "tool_calls": tcs,
                });
                apply_openai_reasoning_replay(
                    &mut amsg,
                    m.reasoning_replay.as_ref(),
                    is_opencode,
                    is_deepseek && model.reasoning,
                );
                msgs.push(amsg);
            } else if m.role == "tool" {
                msgs.push(json!({ "role": "user", "content": m.content }));
            } else {
                let role = if m.role == "assistant" {
                    "assistant"
                } else {
                    "user"
                };
                let mut amsg = json!({ "role": role, "content": m.content });
                if role == "assistant" {
                    apply_openai_reasoning_replay(
                        &mut amsg,
                        m.reasoning_replay.as_ref(),
                        is_opencode,
                        is_deepseek && model.reasoning,
                    );
                }
                msgs.push(amsg);
            }
        }
        let mut obj = json!({
            "model": model.model,
            "stream": true,
            "messages": msgs,
        });
        if is_openai_official {
            obj["max_completion_tokens"] = json!(max_tokens);
            if !(model.reasoning && reasoning_enabled) {
                obj["temperature"] = json!(0.2);
            }
        } else {
            obj["max_tokens"] = json!(max_tokens);
            obj["temperature"] = json!(0.2);
        }
        if has_tools {
            obj["tools"] = Value::Array(tools);
            obj["tool_choice"] = json!("auto");
        }
        obj
    };

    if !is_http_url(&url) {
        let _ = tx.send(StreamChunk::Error(
            "Invalid endpoint URL: must start with http:// or https://".to_string(),
        ));
        return;
    }
    let body = serde_json::to_string(&body_val).unwrap_or_else(|_| "{}".to_string());
    let nonce = unique_temp_nonce();
    let tmp_dir = std::env::temp_dir();
    let body_path = tmp_dir.join(format!("editor_agent_body_{nonce}.json"));
    let _body_guard = TempFileGuard(body_path.clone());

    if let Err(e) = fs::write(&body_path, body.as_bytes()) {
        let _ = tx.send(StreamChunk::Error(format!(
            "Failed to write request body: {e}"
        )));
        return;
    }

    let body_fwd = body_path.to_string_lossy().replace('\\', "/");
    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", escape_curl_cfg(&url)));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    cfg.push_str("header = \"Accept: text/event-stream, application/json\"\n");
    cfg.push_str("header = \"Connection: close\"\n");
    if is_openrouter {
        cfg.push_str("header = \"HTTP-Referer: https://localhost\"\n");
        cfg.push_str("header = \"X-Title: Editor\"\n");
        if !session_id.is_empty() {
            cfg.push_str(&format!(
                "header = \"x-session-id: {}\"\n",
                escape_curl_cfg(&session_id)
            ));
        }
    }
    if is_opencode && !session_id.is_empty() {
        cfg.push_str(&format!(
            "header = \"x-opencode-session: {}\"\n",
            escape_curl_cfg(&session_id)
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
    cfg.push_str("max-time = 180\n");
    cfg.push_str("write-out = \"\\n__HTTP__:%{http_code}\"\n");

    let mut child = match silent_command("curl.exe")
        .args(["-sS", "-N", "--no-buffer", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(StreamChunk::Error(format!(
                "Failed to launch curl.exe: {e}"
            )));
            return;
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }

    let stdout = match child.stdout.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = tx.send(StreamChunk::Error("Failed to read curl stdout".to_string()));
            return;
        }
    };
    let err_handle = child.stderr.take().map(|s| {
        std::thread::spawn(move || {
            BufReader::new(s)
                .lines()
                .map_while(Result::ok)
                .collect::<Vec<_>>()
                .join("\n")
        })
    });
    let child_arc = Arc::new(Mutex::new(child));
    let done_flag = Arc::new(AtomicBool::new(false));
    let cancel_watch = Arc::clone(&cancel);
    let done_watch = Arc::clone(&done_flag);
    let child_watch = Arc::clone(&child_arc);
    let watcher_handle = std::thread::spawn(move || loop {
        if done_watch.load(Ordering::Relaxed) {
            break;
        }
        if cancel_watch.load(Ordering::Relaxed) {
            if let Ok(mut ch) = child_watch.lock() {
                let _ = ch.kill();
            }
            break;
        }
        if let Ok(mut ch) = child_watch.lock() {
            if matches!(ch.try_wait(), Ok(Some(_)) | Err(_)) {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    });

    let mut splitter = ThinkTagSplitter::new();
    let mut tool_acc = ToolAccumulator::new();
    let mut state = StreamState::new(is_opencode);
    let mut emitted_any = false;
    let mut raw_fallback = String::new();
    let mut seen_sse = false;
    let mut http_status: u16 = 0;
    let mut ollama_tc_seq: usize = 0;

    let reader = BufReader::new(stdout);
    for line_res in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            done_flag.store(true, Ordering::Relaxed);
            if let Ok(mut ch) = child_arc.lock() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
            let _ = watcher_handle.join();
            let _ = err_handle.map(|h| h.join());
            splitter.finish(&tx);
            let _ = tx.send(StreamChunk::Done);
            return;
        }
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if let Some(code_str) = trimmed.strip_prefix("__HTTP__:") {
            http_status = code_str.trim().parse::<u16>().unwrap_or(0);
            continue;
        }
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
                if v.get("error").is_some_and(|e| !e.is_null())
                    || v.get("type").and_then(|t| t.as_str()) == Some("error")
                {
                    let err_msg =
                        extract_serde_error(data).unwrap_or_else(|| truncate_chars(data, 220));
                    if has_tools && looks_like_tools_unsupported(&err_msg) {
                        let _ = tx.send(StreamChunk::ToolsUnsupported);
                    } else {
                        let _ = tx.send(StreamChunk::Error(truncate_chars(&err_msg, 240)));
                    }
                    done_flag.store(true, Ordering::Relaxed);
                    if let Ok(mut ch) = child_arc.lock() {
                        let _ = ch.kill();
                        let _ = ch.wait();
                    }
                    let _ = watcher_handle.join();
                    let _ = err_handle.map(|h| h.join());
                    return;
                }
                if emit_stream_json_delta(&v, &mut splitter, &mut tool_acc, &mut state, &tx) {
                    emitted_any = true;
                }
                if let Some(err_msg) = state.stream_error.take() {
                    if has_tools && looks_like_tools_unsupported(&err_msg) {
                        let _ = tx.send(StreamChunk::ToolsUnsupported);
                    } else {
                        let _ = tx.send(StreamChunk::Error(truncate_chars(&err_msg, 240)));
                    }
                    done_flag.store(true, Ordering::Relaxed);
                    if let Ok(mut ch) = child_arc.lock() {
                        let _ = ch.kill();
                        let _ = ch.wait();
                    }
                    let _ = watcher_handle.join();
                    let _ = err_handle.map(|h| h.join());
                    return;
                }
            }
            continue;
        }

        // Ollama NDJSON lines
        if is_ollama_native {
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if let Some(err_msg) = v.get("error").and_then(|e| e.as_str()) {
                    if has_tools && looks_like_tools_unsupported(err_msg) {
                        let _ = tx.send(StreamChunk::ToolsUnsupported);
                    } else {
                        let _ = tx.send(StreamChunk::Error(truncate_chars(err_msg, 220)));
                    }
                    done_flag.store(true, Ordering::Relaxed);
                    if let Ok(mut ch) = child_arc.lock() {
                        let _ = ch.kill();
                        let _ = ch.wait();
                    }
                    let _ = watcher_handle.join();
                    let _ = err_handle.map(|h| h.join());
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
                        state.emitted_visible_or_tool = true;
                        splitter.push(t, &tx);
                    }
                }
                if let Some(tcs) = v
                    .get("message")
                    .and_then(|m| m.get("tool_calls"))
                    .and_then(|a| a.as_array())
                {
                    for tc in tcs.iter() {
                        if let Some(f) = tc.get("function") {
                            let name = f.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            if !name.is_empty() {
                                emitted_any = true;
                                state.emitted_visible_or_tool = true;
                                let id = format!("ollama_tc_{ollama_tc_seq}");
                                ollama_tc_seq += 1;
                                let args_json = f
                                    .get("arguments")
                                    .map(|a| {
                                        if let Some(s) = a.as_str() {
                                            s.to_string()
                                        } else {
                                            serde_json::to_string(a)
                                                .unwrap_or_else(|_| "{}".to_string())
                                        }
                                    })
                                    .unwrap_or_else(|| "{}".to_string());
                                let _ = tx.send(StreamChunk::ToolCallStart {
                                    id: id.clone(),
                                    name: name.to_string(),
                                });
                                let _ = tx.send(StreamChunk::ToolCallComplete {
                                    id,
                                    name: name.to_string(),
                                    args_json,
                                });
                            }
                        }
                    }
                }
                if v.get("done").and_then(|d| d.as_bool()) == Some(true) {
                    if let Some(dr) = v.get("done_reason").and_then(|d| d.as_str()) {
                        state.finish_reason = Some(dr.to_string());
                    }
                    break;
                }
                continue;
            }
        }

        raw_fallback.push_str(&line);
        raw_fallback.push('\n');
    }

    done_flag.store(true, Ordering::Relaxed);
    let status = child_arc.lock().ok().and_then(|mut ch| ch.wait().ok());
    let _ = watcher_handle.join();
    let stderr_txt = err_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    if cancel.load(Ordering::Relaxed) {
        splitter.finish(&tx);
        let _ = tx.send(StreamChunk::Done);
        return;
    }

    // Fallback: server returned non-streaming JSON body or HTTP error body
    if !emitted_any && !seen_sse && (!raw_fallback.trim().is_empty() || http_status >= 400) {
        if let Some(err_msg) = extract_serde_error(&raw_fallback) {
            if has_tools && looks_like_tools_unsupported(&err_msg) {
                let _ = tx.send(StreamChunk::ToolsUnsupported);
            } else {
                let full = if http_status >= 400 {
                    format!("HTTP {http_status}: {err_msg}")
                } else {
                    err_msg
                };
                let _ = tx.send(StreamChunk::Error(truncate_chars(&full, 240)));
            }
            return;
        }
        if http_status >= 400 {
            let detail = if !raw_fallback.trim().is_empty() {
                raw_fallback.trim().to_string()
            } else if !stderr_txt.trim().is_empty() {
                stderr_txt.trim().to_string()
            } else {
                "Request rejected by provider".to_string()
            };
            if has_tools && looks_like_tools_unsupported(&detail) {
                let _ = tx.send(StreamChunk::ToolsUnsupported);
            } else {
                let _ = tx.send(StreamChunk::Error(format!(
                    "HTTP {http_status}: {}",
                    truncate_chars(&detail, 220)
                )));
            }
            return;
        }
        if let Ok(v) = serde_json::from_str::<Value>(raw_fallback.trim()) {
            if let Some(ch) = v
                .get("choices")
                .and_then(|c| c.as_array())
                .and_then(|a| a.first())
            {
                if let Some(fr) = ch.get("finish_reason").and_then(|x| x.as_str()) {
                    state.finish_reason = Some(fr.to_string());
                }
                if is_openrouter {
                    if let Some(nfr) = ch.get("native_finish_reason").and_then(|x| x.as_str()) {
                        state.native_finish_reason = Some(nfr.to_string());
                    }
                }
                if let Some(msg) = ch.get("message") {
                    capture_openai_reasoning(msg, &mut state, &tx, &mut emitted_any);
                }
            }
            if emit_nonstream_tool_calls(&v, &tx) {
                emitted_any = true;
                state.emitted_visible_or_tool = true;
            }
            if let Some(text) = extract_value_text(&v) {
                emitted_any = true;
                state.emitted_visible_or_tool = true;
                splitter.push(&text, &tx);
            }
        }
    }

    if tool_acc.flush_all(&tx) {
        emitted_any = true;
        state.emitted_visible_or_tool = true;
    }
    state.flush_anthropic_thinking(&mut tool_acc);
    splitter.finish(&tx);

    // Match B:\pi openrouter-finish-reason.ts: flag empty stop with MALFORMED_RESPONSE.
    let fin = state.finish_reason.as_deref().unwrap_or("");
    let nfin = state.native_finish_reason.as_deref().unwrap_or("");
    if is_openrouter
        && fin == "stop"
        && nfin.eq_ignore_ascii_case("malformed_response")
        && !state.emitted_visible_or_tool
    {
        let _ = tx.send(StreamChunk::Error(format!(
            "OpenRouter returned an empty response (native_finish_reason: {nfin})"
        )));
        return;
    }
    if matches!(fin, "content_filter" | "network_error") {
        let mut msg = format!("Provider finish_reason: {fin}");
        if !nfin.is_empty() && nfin != fin {
            msg.push_str(&format!(" (native_finish_reason: {nfin})"));
        }
        let _ = tx.send(StreamChunk::Error(msg));
        return;
    }

    let failed = status.map(|s| !s.success()).unwrap_or(true);
    if !emitted_any {
        if failed && !stderr_txt.trim().is_empty() {
            let _ = tx.send(StreamChunk::Error(truncate_chars(stderr_txt.trim(), 220)));
            return;
        }
        if !raw_fallback.trim().is_empty() {
            let _ = tx.send(StreamChunk::Error(truncate_chars(raw_fallback.trim(), 220)));
            return;
        }
        let extra = if !nfin.is_empty() {
            format!(" (native_finish_reason: {nfin})")
        } else if !fin.is_empty() {
            format!(" (finish_reason: {fin})")
        } else {
            String::new()
        };
        let _ = tx.send(StreamChunk::Error(format!(
            "Model returned an empty response{extra}. Check API key, model ID, or rate limits."
        )));
        return;
    }
    if failed && state.finish_reason.is_none() {
        let msg = if !stderr_txt.trim().is_empty() {
            format!("Stream interrupted: {}", truncate_chars(stderr_txt.trim(), 200))
        } else {
            "Stream interrupted before completion.".to_string()
        };
        let _ = tx.send(StreamChunk::Error(msg));
        return;
    }

    if !state.replay.is_empty() {
        let _ = tx.send(StreamChunk::ReasoningReplay(state.replay));
    }
    if matches!(fin, "length" | "max_tokens" | "incomplete") {
        let _ = tx.send(StreamChunk::Truncated);
    } else {
        let _ = tx.send(StreamChunk::Done);
    }
}

fn apply_openai_reasoning_replay(
    amsg: &mut Value,
    replay: Option<&ReasoningReplay>,
    is_opencode: bool,
    force_empty_reasoning_content: bool,
) {
    if let Some(r) = replay {
        if let Some(details) = &r.details {
            if !details.is_empty() {
                amsg["reasoning_details"] = Value::Array(details.clone());
                return;
            }
        }
        if !r.text.trim().is_empty() {
            if let Some(field) = &r.field {
                let target_field = if is_opencode && field == "reasoning" {
                    "reasoning_content"
                } else {
                    field.as_str()
                };
                amsg[target_field] = Value::String(r.text.clone());
            }
        }
        if let Some(opaque) = &r.opaque {
            if !opaque.is_empty() {
                amsg["reasoning_opaque"] = Value::String(opaque.clone());
            }
        }
    }
    if force_empty_reasoning_content && amsg.get("reasoning_content").is_none() {
        amsg["reasoning_content"] = Value::String(String::new());
    }
}

fn looks_like_tools_unsupported(err: &str) -> bool {
    let low = err.to_lowercase();
    (low.contains("tool")
        || low.contains("function")
        || low.contains("tool_choice")
        || low.contains("tool_use"))
        && (low.contains("not support")
            || low.contains("unsupported")
            || low.contains("does not support")
            || low.contains("no endpoints found")
            || low.contains("unknown field")
            || low.contains("unrecognized")
            || low.contains("extra inputs are not permitted"))
}

fn emit_nonstream_tool_calls(v: &Value, tx: &Sender<StreamChunk>) -> bool {
    let mut emitted = false;
    // OpenAI non-streaming
    if let Some(tcs) = v
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|ch| ch.get("message"))
        .and_then(|m| m.get("tool_calls"))
        .and_then(|a| a.as_array())
    {
        for (i, tc) in tcs.iter().enumerate() {
            if let Some(f) = tc.get("function") {
                if let Some(name) = f.get("name").and_then(|n| n.as_str()) {
                    if !name.is_empty() {
                        emitted = true;
                        let id = tc
                            .get("id")
                            .and_then(|s| s.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("call_{i}"));
                        let args_json = f
                            .get("arguments")
                            .map(|a| {
                                a.as_str()
                                    .map(str::to_string)
                                    .unwrap_or_else(|| a.to_string())
                            })
                            .unwrap_or_else(|| "{}".to_string());
                        let _ = tx.send(StreamChunk::ToolCallStart {
                            id: id.clone(),
                            name: name.to_string(),
                        });
                        let _ = tx.send(StreamChunk::ToolCallComplete {
                            id,
                            name: name.to_string(),
                            args_json,
                        });
                    }
                }
            }
        }
    }
    // Anthropic non-streaming
    if let Some(content) = v.get("content").and_then(|c| c.as_array()) {
        for (i, b) in content.iter().enumerate() {
            if b.get("type").and_then(|t| t.as_str()) == Some("tool_use") {
                if let Some(name) = b.get("name").and_then(|n| n.as_str()) {
                    emitted = true;
                    let id = b
                        .get("id")
                        .and_then(|s| s.as_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("toolu_{i}"));
                    let args_json = b
                        .get("input")
                        .map(|inp| serde_json::to_string(inp).unwrap_or_else(|_| "{}".to_string()))
                        .unwrap_or_else(|| "{}".to_string());
                    let _ = tx.send(StreamChunk::ToolCallStart {
                        id: id.clone(),
                        name: name.to_string(),
                    });
                    let _ = tx.send(StreamChunk::ToolCallComplete {
                        id,
                        name: name.to_string(),
                        args_json,
                    });
                }
            }
        }
    }
    emitted
}

fn capture_openai_reasoning(
    delta_or_msg: &Value,
    state: &mut StreamState,
    tx: &Sender<StreamChunk>,
    emitted: &mut bool,
) {
    // Prefer the first non-empty plain reasoning field to avoid duplication (e.g. chutes.ai)
    for field in ["reasoning_content", "reasoning", "reasoning_text"] {
        if let Some(th) = delta_or_msg.get(field).and_then(|x| x.as_str()) {
            if !th.is_empty() {
                if state.replay.field.is_none() {
                    let stored = if state.provider_is_opencode && field == "reasoning" {
                        "reasoning_content"
                    } else {
                        field
                    };
                    state.replay.field = Some(stored.to_string());
                }
                state.replay.text.push_str(th);
                *emitted = true;
                let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                break;
            }
        }
    }
    if let Some(opaque) = delta_or_msg
        .get("reasoning_opaque")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
    {
        state.replay.opaque = Some(opaque.to_string());
    }
    if let Some(details) = delta_or_msg
        .get("reasoning_details")
        .and_then(|x| x.as_array())
    {
        let target = state.replay.details.get_or_insert_with(Vec::new);
        for d in details {
            append_reasoning_detail(target, d);
        }
    }
}

fn emit_stream_json_delta(
    v: &Value,
    splitter: &mut ThinkTagSplitter,
    tool_acc: &mut ToolAccumulator,
    state: &mut StreamState,
    tx: &Sender<StreamChunk>,
) -> bool {
    let mut emitted = false;

    // OpenAI Chat Completions streaming delta
    if let Some(choice) = v
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
    {
        if let Some(nfr) = choice
            .get("native_finish_reason")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
        {
            state.native_finish_reason = Some(nfr.to_string());
        }
        if let Some(fr) = choice
            .get("finish_reason")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
        {
            state.finish_reason = Some(fr.to_string());
        }
        if let Some(delta) = choice.get("delta") {
            capture_openai_reasoning(delta, state, tx, &mut emitted);
            if let Some(content_val) = delta.get("content") {
                if let Some(t) = content_val.as_str() {
                    if !t.is_empty() {
                        emitted = true;
                        state.emitted_visible_or_tool = true;
                        splitter.push(t, tx);
                    }
                } else if let Some(arr) = content_val.as_array() {
                    for part in arr {
                        if let Some(t) = part.get("text").and_then(|x| x.as_str()) {
                            if !t.is_empty() {
                                emitted = true;
                                state.emitted_visible_or_tool = true;
                                splitter.push(t, tx);
                            }
                        }
                    }
                }
            }
            if let Some(tcs) = delta.get("tool_calls").and_then(|a| a.as_array()) {
                for tc in tcs {
                    let stream_idx = tc.get("index").and_then(|i| i.as_u64()).map(|i| i as usize);
                    let id_opt = tc.get("id").and_then(|s| s.as_str());
                    let slot = tool_acc.ensure_openai_slot(stream_idx, id_opt);
                    let entry = &mut tool_acc.openai_calls[slot];
                    if let Some(id) = id_opt.filter(|s| !s.is_empty()) {
                        entry.id = id.to_string();
                    }
                    if let Some(f) = tc.get("function") {
                        if let Some(n) = f.get("name").and_then(|s| s.as_str()) {
                            entry.name.push_str(n);
                        }
                        if let Some(a) = f.get("arguments").and_then(|s| s.as_str()) {
                            entry.args_json.push_str(a);
                        }
                    }
                    if !entry.name.is_empty() && tool_acc.openai_started.insert(slot) {
                        let _ = tx.send(StreamChunk::ToolCallStart {
                            id: entry.id.clone(),
                            name: entry.name.clone(),
                        });
                    }
                    emitted = true;
                    state.emitted_visible_or_tool = true;
                }
            }
        } else if let Some(msg) = choice.get("message") {
            capture_openai_reasoning(msg, state, tx, &mut emitted);
            if let Some(t) = msg.get("content").and_then(|x| x.as_str()) {
                if !t.is_empty() {
                    emitted = true;
                    state.emitted_visible_or_tool = true;
                    splitter.push(t, tx);
                }
            }
            if let Some(tcs) = msg.get("tool_calls").and_then(|a| a.as_array()) {
                for (i, tc) in tcs.iter().enumerate() {
                    if let Some(f) = tc.get("function") {
                        if let Some(name) = f
                            .get("name")
                            .and_then(|n| n.as_str())
                            .filter(|s| !s.is_empty())
                        {
                            let id = tc
                                .get("id")
                                .and_then(|s| s.as_str())
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                                .unwrap_or_else(|| format!("call_{i}"));
                            let args_json = f
                                .get("arguments")
                                .map(|a| {
                                    a.as_str()
                                        .map(str::to_string)
                                        .unwrap_or_else(|| a.to_string())
                                })
                                .unwrap_or_else(|| "{}".to_string());
                            emitted = true;
                            state.emitted_visible_or_tool = true;
                            let _ = tx.send(StreamChunk::ToolCallStart {
                                id: id.clone(),
                                name: name.to_string(),
                            });
                            let _ = tx.send(StreamChunk::ToolCallComplete {
                                id,
                                name: name.to_string(),
                                args_json,
                            });
                        }
                    }
                }
            }
        }
    }

    // Anthropic & Responses API streaming events
    if let Some(ev_type) = v.get("type").and_then(|t| t.as_str()) {
        match ev_type {
            "content_block_start" => {
                let idx = v.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                if let Some(cb) = v.get("content_block") {
                    match cb.get("type").and_then(|t| t.as_str()) {
                        Some("tool_use") => {
                            let id = cb
                                .get("id")
                                .and_then(|s| s.as_str())
                                .map(str::to_string)
                                .unwrap_or_else(|| format!("toolu_{idx}"));
                            let name = cb
                                .get("name")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            let init_args = cb
                                .get("input")
                                .filter(|inp| inp.as_object().is_some_and(|o| !o.is_empty()))
                                .and_then(|inp| serde_json::to_string(inp).ok())
                                .unwrap_or_default();
                            if !name.is_empty() {
                                emitted = true;
                                state.emitted_visible_or_tool = true;
                                let _ = tx.send(StreamChunk::ToolCallStart {
                                    id: id.clone(),
                                    name: name.clone(),
                                });
                                tool_acc.anthropic_calls.insert(
                                    idx,
                                    NativeToolCall {
                                        id,
                                        name,
                                        args_json: init_args,
                                    },
                                );
                            }
                        }
                        Some("thinking") => {
                            let init_th = cb
                                .get("thinking")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            let init_sig = cb
                                .get("signature")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            tool_acc
                                .anthropic_thinking
                                .insert(idx, (init_th, init_sig, false));
                        }
                        Some("redacted_thinking") => {
                            let data = cb
                                .get("data")
                                .and_then(|s| s.as_str())
                                .unwrap_or("")
                                .to_string();
                            if !data.is_empty() {
                                tool_acc
                                    .anthropic_thinking
                                    .insert(idx, (String::new(), data, true));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "content_block_delta" => {
                let idx = v.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                if let Some(delta) = v.get("delta") {
                    if let Some(th) = delta.get("thinking").and_then(|x| x.as_str()) {
                        if !th.is_empty() {
                            emitted = true;
                            let entry = tool_acc
                                .anthropic_thinking
                                .entry(idx)
                                .or_insert_with(|| (String::new(), String::new(), false));
                            entry.0.push_str(th);
                            let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                        }
                    }
                    if let Some(sig) = delta.get("signature").and_then(|x| x.as_str()) {
                        if !sig.is_empty() {
                            let entry = tool_acc
                                .anthropic_thinking
                                .entry(idx)
                                .or_insert_with(|| (String::new(), String::new(), false));
                            entry.1.push_str(sig);
                        }
                    }
                    if let Some(t) = delta.get("text").and_then(|x| x.as_str()) {
                        if !t.is_empty() {
                            emitted = true;
                            state.emitted_visible_or_tool = true;
                            splitter.push(t, tx);
                        }
                    }
                    if let Some(pj) = delta.get("partial_json").and_then(|x| x.as_str()) {
                        if let Some(entry) = tool_acc.anthropic_calls.get_mut(&idx) {
                            emitted = true;
                            state.emitted_visible_or_tool = true;
                            entry.args_json.push_str(pj);
                        }
                    }
                }
            }
            "content_block_stop" => {
                let idx = v.get("index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                if let Some((text, sig, is_redacted)) = tool_acc.anthropic_thinking.remove(&idx) {
                    if is_redacted {
                        if !sig.is_empty() {
                            state.replay.anthropic_blocks.push(json!({
                                "type": "redacted_thinking",
                                "data": sig,
                            }));
                        }
                    } else if !sig.is_empty() {
                        state.replay.anthropic_blocks.push(json!({
                            "type": "thinking",
                            "thinking": text,
                            "signature": sig,
                        }));
                    }
                }
                if let Some(tc) = tool_acc.anthropic_calls.remove(&idx) {
                    if !tc.name.is_empty() {
                        emitted = true;
                        state.emitted_visible_or_tool = true;
                        let _ = tx.send(StreamChunk::ToolCallComplete {
                            id: tc.id,
                            name: tc.name,
                            args_json: tc.args_json,
                        });
                    }
                }
            }
            "message_delta" => {
                if let Some(sr) = v
                    .get("delta")
                    .and_then(|d| d.get("stop_reason"))
                    .and_then(|x| x.as_str())
                    .filter(|s| !s.is_empty())
                {
                    state.finish_reason = Some(sr.to_string());
                }
            }
            "response.output_item.added" => {
                let idx = v.get("output_index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                if let Some(item) = v.get("item") {
                    if item.get("type").and_then(|t| t.as_str()) == Some("function_call") {
                        let id = item
                            .get("call_id")
                            .or_else(|| item.get("id"))
                            .and_then(|s| s.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("fc_{idx}"));
                        let name = item
                            .get("name")
                            .and_then(|s| s.as_str())
                            .unwrap_or("")
                            .to_string();
                        if !name.is_empty() {
                            emitted = true;
                            state.emitted_visible_or_tool = true;
                            let _ = tx.send(StreamChunk::ToolCallStart {
                                id: id.clone(),
                                name: name.clone(),
                            });
                            tool_acc.responses_calls.insert(
                                idx,
                                NativeToolCall {
                                    id,
                                    name,
                                    args_json: String::new(),
                                },
                            );
                        }
                    }
                }
            }
            "response.function_call_arguments.delta" => {
                let idx = v.get("output_index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                if let Some(d) = v.get("delta").and_then(|s| s.as_str()) {
                    if let Some(entry) = tool_acc.responses_calls.get_mut(&idx) {
                        emitted = true;
                        state.emitted_visible_or_tool = true;
                        entry.args_json.push_str(d);
                    }
                }
            }
            "response.output_item.done" => {
                let idx = v.get("output_index").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                if let Some(mut tc) = tool_acc.responses_calls.remove(&idx) {
                    if tc.args_json.trim().is_empty() {
                        if let Some(args) = v
                            .get("item")
                            .and_then(|it| it.get("arguments"))
                            .and_then(|a| a.as_str())
                        {
                            tc.args_json = args.to_string();
                        }
                    }
                    if !tc.name.is_empty() {
                        emitted = true;
                        state.emitted_visible_or_tool = true;
                        let _ = tx.send(StreamChunk::ToolCallComplete {
                            id: tc.id,
                            name: tc.name,
                            args_json: tc.args_json,
                        });
                    }
                }
            }
            "response.output_text.delta" => {
                if let Some(t) = v.get("delta").and_then(|x| x.as_str()) {
                    if !t.is_empty() {
                        emitted = true;
                        state.emitted_visible_or_tool = true;
                        splitter.push(t, tx);
                    }
                }
            }
            "response.reasoning_summary_text.delta" => {
                if let Some(th) = v.get("delta").and_then(|x| x.as_str()) {
                    if !th.is_empty() {
                        emitted = true;
                        let _ = tx.send(StreamChunk::Thinking(th.to_string()));
                    }
                }
            }
            "response.incomplete" => {
                state.finish_reason = Some("incomplete".to_string());
            }
            "response.failed" => {
                let msg = v
                    .get("response")
                    .and_then(|r| r.get("error"))
                    .and_then(|e| e.get("message").or(Some(e)))
                    .map(|m| {
                        m.as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| m.to_string())
                    })
                    .unwrap_or_else(|| "Responses API request failed".to_string());
                state.stream_error = Some(msg);
            }
            _ => {}
        }
    }

    emitted
}

fn normalize_endpoint(raw: &str, api_format: &str) -> String {
    let trimmed = raw.trim();
    let (base_part, query_part) = match trimmed.split_once('?') {
        Some((b, q)) => (b.trim_end_matches('/'), Some(q)),
        None => (trimmed.trim_end_matches('/'), None),
    };
    let ep = base_part;
    let reattach = |s: String| match query_part {
        Some(q) => format!("{s}?{q}"),
        None => s,
    };
    if ep.ends_with("/chat/completions")
        || ep.ends_with("/responses")
        || ep.ends_with("/messages")
        || ep.ends_with("/api/generate")
        || ep.ends_with("/api/chat")
        || ep.contains(":generateContent")
    {
        return reattach(ep.to_string());
    }
    if api_format == "anthropic" || ep.contains("anthropic.com") {
        if ep.ends_with("/v1") {
            return reattach(format!("{ep}/messages"));
        }
        return reattach(format!("{ep}/v1/messages"));
    }
    if api_format == "openai-responses" {
        if ep.ends_with("/v1") || ep.ends_with("/openai") {
            return reattach(format!("{ep}/responses"));
        }
        return reattach(format!("{ep}/v1/responses"));
    }
    if api_format == "ollama-generate" {
        return reattach(format!("{ep}/api/generate"));
    }
    if api_format == "ollama" {
        return reattach(format!("{ep}/api/chat"));
    }
    if ep.ends_with("/v1") || ep.ends_with("/openai") {
        reattach(format!("{ep}/chat/completions"))
    } else {
        reattach(format!("{ep}/v1/chat/completions"))
    }
}

fn escape_curl_cfg(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' | '\n' | '\0' => {}
            _ => out.push(c),
        }
    }
    out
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
    while *pos < b.len() && matches!(b[*pos], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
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
