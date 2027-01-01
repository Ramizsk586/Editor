use crate::app::editor::python::silent_command;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use super::config::*;
use super::json::*;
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

pub(in crate::app::ai) struct ThinkTagSplitter {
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

pub(in crate::app::ai) fn partial_tag_suffix(s: &str, tag: &str) -> usize {
    let max_check = tag.len().saturating_sub(1).min(s.len());
    for n in (1..=max_check).rev() {
        if s.ends_with(&tag[..n]) {
            return n;
        }
    }
    0
}

pub(in crate::app::ai) fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub(in crate::app::ai) struct ToolAccumulator {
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

pub(in crate::app::ai) struct StreamState {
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
pub(in crate::app::ai) fn append_reasoning_detail(details: &mut Vec<Value>, raw: &Value) {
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

pub(in crate::app::ai) fn normalize_anthropic_tool_id(id: &str) -> String {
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

pub(in crate::app::ai) fn normalize_openai_tool_id(id: &str, is_openai_official: bool) -> String {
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

pub(in crate::app::ai) fn apply_openai_reasoning_replay(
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

pub(in crate::app::ai) fn looks_like_tools_unsupported(err: &str) -> bool {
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

pub(in crate::app::ai) fn emit_nonstream_tool_calls(v: &Value, tx: &Sender<StreamChunk>) -> bool {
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

pub(in crate::app::ai) fn capture_openai_reasoning(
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

pub(in crate::app::ai) fn emit_stream_json_delta(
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

pub(in crate::app::ai) fn normalize_endpoint(raw: &str, api_format: &str) -> String {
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

