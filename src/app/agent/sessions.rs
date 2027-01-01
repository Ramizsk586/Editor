use crate::app::agent::{AgentMessage, AgentMode, MsgRole, ToolCallItem, ToolStatus, ToolUndoInfo};
use crate::app::ai::ReasoningReplay;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const MAX_SAVED_SESSIONS: usize = 50;
const MAX_SAVED_UNDO_BYTES: usize = 200_000;
const STORAGE_VERSION: u64 = 1;

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn relative_age(ts_unix: u64) -> String {
    let now = now_unix();
    let diff = now.saturating_sub(ts_unix);
    if diff < 60 {
        "now".to_string()
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86_400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86_400)
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len().min(48));
    for ch in name.chars().take(48) {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "agent-chat".to_string()
    } else {
        trimmed
    }
}

pub fn derive_auto_title(messages: &[AgentMessage]) -> String {
    for m in messages {
        if m.role == MsgRole::User && !m.is_summary {
            if let Some(line) = m.content.lines().find(|l| !l.trim().is_empty()) {
                let t = line.trim();
                let mut out: String = t.chars().take(42).collect();
                if t.chars().count() > 42 {
                    out.push_str("...");
                }
                return out;
            }
        }
    }
    "New Chat".to_string()
}

pub fn sessions_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Editor").join("agent_sessions.json")
}

#[derive(Clone)]
pub struct SavedSession {
    pub id: String,
    pub title: String,
    pub title_custom: bool,
    pub mode: AgentMode,
    pub model_key: Option<String>,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub messages: Vec<AgentMessage>,
    pub todo_items: Vec<(String, bool)>,
    pub todo_collapsed: bool,
    pub use_active_file: bool,
    pub reasoning_enabled: bool,
    pub auto_approve_edits: bool,
    pub attached_files: Vec<PathBuf>,
}

pub struct SessionStore {
    pub sessions: Vec<SavedSession>,
    pub dirty: bool,
}

impl Default for SessionStore {
    fn default() -> Self {
        Self {
            sessions: Vec::new(),
            dirty: false,
        }
    }
}

impl SessionStore {
    pub fn load() -> Self {
        let path = sessions_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let Ok(root) = serde_json::from_str::<Value>(&raw) else {
            return Self::default();
        };
        let Some(arr) = root.get("sessions").and_then(|v| v.as_array()) else {
            return Self::default();
        };
        let mut sessions: Vec<SavedSession> = arr.iter().filter_map(decode_session).collect();
        sessions.sort_by(|a, b| b.updated_at_unix.cmp(&a.updated_at_unix));
        if sessions.len() > MAX_SAVED_SESSIONS {
            sessions.truncate(MAX_SAVED_SESSIONS);
        }
        Self {
            sessions,
            dirty: false,
        }
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let path = sessions_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let payload = json!({
            "version": STORAGE_VERSION,
            "sessions": self.sessions.iter().map(encode_session).collect::<Vec<_>>(),
        });
        let Ok(bytes) = serde_json::to_vec(&payload) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, bytes).is_ok() {
            if fs::rename(&tmp, &path).is_err() {
                let _ = fs::remove_file(&path);
                if fs::rename(&tmp, &path).is_err() {
                    let _ = fs::remove_file(&tmp);
                    return;
                }
            }
            self.dirty = false;
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }

    pub fn upsert(&mut self, session: SavedSession) {
        let active_id = session.id.clone();
        if let Some(existing) = self.sessions.iter_mut().find(|s| s.id == session.id) {
            *existing = session;
        } else {
            self.sessions.push(session);
        }
        self.sessions
            .sort_by(|a, b| b.updated_at_unix.cmp(&a.updated_at_unix));
        if self.sessions.len() > MAX_SAVED_SESSIONS {
            let mut kept = Vec::with_capacity(MAX_SAVED_SESSIONS);
            for s in self.sessions.drain(..) {
                if kept.len() < MAX_SAVED_SESSIONS || s.id == active_id {
                    kept.push(s);
                }
            }
            if kept.len() > MAX_SAVED_SESSIONS {
                if let Some(pos) = kept.iter().rposition(|s| s.id != active_id) {
                    kept.remove(pos);
                }
            }
            self.sessions = kept;
        }
        self.dirty = true;
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.sessions.len();
        self.sessions.retain(|s| s.id != id);
        if self.sessions.len() != before {
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn max_item_id(&self) -> u64 {
        let mut mx = 0u64;
        for s in &self.sessions {
            for m in &s.messages {
                mx = mx.max(m.id);
                for tc in &m.tool_calls {
                    mx = mx.max(tc.id);
                }
            }
        }
        mx
    }
}

pub fn export_session_markdown(s: &SavedSession) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", s.title));
    out.push_str(&format!(
        "- **Mode:** {}\n- **Model:** {}\n- **Updated (unix):** {}\n- **Messages:** {}\n\n---\n\n",
        s.mode.label(),
        s.model_key.as_deref().unwrap_or("default"),
        s.updated_at_unix,
        s.messages.len()
    ));
    for m in &s.messages {
        if m.is_summary {
            out.push_str("---\n\n");
            out.push_str(&m.content);
            out.push_str("\n\n---\n\n");
            continue;
        }
        match m.role {
            MsgRole::User => {
                out.push_str("## You\n\n");
                if !m.attached_labels.is_empty() {
                    out.push_str(&format!("_Attached: {}_\n\n", m.attached_labels.join(", ")));
                }
                out.push_str(&m.content);
                out.push_str("\n\n");
            }
            MsgRole::Assistant => {
                out.push_str("## Assistant\n\n");
                if !m.reasoning.trim().is_empty() {
                    let dur = m
                        .reasoning_secs
                        .map(|d| format!(" ({d:.1}s)"))
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "<details><summary>Reasoning{dur}</summary>\n\n{}\n\n</details>\n\n",
                        m.reasoning.trim()
                    ));
                }
                if !m.tool_calls.is_empty() {
                    for tc in &m.tool_calls {
                        let st = status_str(tc.status);
                        let target = tc
                            .target_path
                            .as_ref()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| tc.summary.clone());
                        out.push_str(&format!(
                            "> **Tool:** `{}` (`{st}`) `{}`\n",
                            tc.name, target
                        ));
                        if !tc.output.trim().is_empty() {
                            let clip: String = tc.output.chars().take(1200).collect();
                            out.push_str(&format!("\n```text\n{}\n```\n\n", clip.trim_end()));
                        } else {
                            out.push('\n');
                        }
                    }
                }
                if !m.content.trim().is_empty() {
                    out.push_str(&m.content);
                    out.push_str("\n\n");
                }
                if let Some(err) = &m.error_text {
                    out.push_str(&format!("**Error:** {err}\n\n"));
                }
            }
        }
    }
    out
}

fn mode_str(m: AgentMode) -> &'static str {
    match m {
        AgentMode::Chat => "chat",
        AgentMode::Plan => "plan",
        AgentMode::Agent => "agent",
    }
}

fn parse_mode(s: &str) -> AgentMode {
    match s {
        "chat" => AgentMode::Chat,
        "plan" => AgentMode::Plan,
        _ => AgentMode::Agent,
    }
}

fn status_str(s: ToolStatus) -> &'static str {
    match s {
        ToolStatus::Generating => "generating",
        ToolStatus::PendingApproval => "pending_approval",
        ToolStatus::Running => "running",
        ToolStatus::Done => "done",
        ToolStatus::Errored => "errored",
        ToolStatus::Canceled => "canceled",
    }
}

fn parse_status_safe(s: &str) -> ToolStatus {
    match s {
        // Crash/reload safety: never leave restored sessions stuck spinning.
        "generating" | "running" => ToolStatus::Canceled,
        "pending_approval" => ToolStatus::PendingApproval,
        "done" => ToolStatus::Done,
        "errored" => ToolStatus::Errored,
        _ => ToolStatus::Canceled,
    }
}

fn encode_session(s: &SavedSession) -> Value {
    json!({
        "id": s.id,
        "title": s.title,
        "title_custom": s.title_custom,
        "mode": mode_str(s.mode),
        "model_key": s.model_key,
        "created_at_unix": s.created_at_unix,
        "updated_at_unix": s.updated_at_unix,
        "todo_items": s.todo_items.iter().map(|(t, d)| json!([t, d])).collect::<Vec<_>>(),
        "todo_collapsed": s.todo_collapsed,
        "use_active_file": s.use_active_file,
        "reasoning_enabled": s.reasoning_enabled,
        "auto_approve_edits": s.auto_approve_edits,
        "attached_files": s.attached_files.iter().map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>(),
        "messages": s.messages.iter().map(encode_message).collect::<Vec<_>>(),
    })
}

fn decode_session(v: &Value) -> Option<SavedSession> {
    let id = v.get("id")?.as_str()?.to_string();
    let messages: Vec<AgentMessage> = v
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|arr| arr.iter().filter_map(decode_message).collect())
        .unwrap_or_default();
    let title_custom = v
        .get("title_custom")
        .and_then(|b| b.as_bool())
        .unwrap_or(false);
    let title = v
        .get("title")
        .and_then(|t| t.as_str())
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.to_string())
        .unwrap_or_else(|| derive_auto_title(&messages));
    let todo_items = v
        .get("todo_items")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let pair = item.as_array()?;
                    let text = pair.first()?.as_str()?.to_string();
                    let done = pair.get(1).and_then(|b| b.as_bool()).unwrap_or(false);
                    Some((text, done))
                })
                .collect()
        })
        .unwrap_or_default();
    let attached_files = v
        .get("attached_files")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.as_str().map(PathBuf::from))
                .collect()
        })
        .unwrap_or_default();
    let created = v
        .get("created_at_unix")
        .and_then(|n| n.as_u64())
        .unwrap_or_else(now_unix);
    let updated = v
        .get("updated_at_unix")
        .and_then(|n| n.as_u64())
        .unwrap_or(created);
    Some(SavedSession {
        id,
        title,
        title_custom,
        mode: parse_mode(v.get("mode").and_then(|s| s.as_str()).unwrap_or("agent")),
        model_key: v
            .get("model_key")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string()),
        created_at_unix: created,
        updated_at_unix: updated,
        messages,
        todo_items,
        todo_collapsed: v
            .get("todo_collapsed")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
        use_active_file: v
            .get("use_active_file")
            .and_then(|b| b.as_bool())
            .unwrap_or(true),
        reasoning_enabled: v
            .get("reasoning_enabled")
            .and_then(|b| b.as_bool())
            .unwrap_or(true),
        auto_approve_edits: v
            .get("auto_approve_edits")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
        attached_files,
    })
}

fn encode_message(m: &AgentMessage) -> Value {
    let replay = m.reasoning_replay.as_ref().filter(|r| !r.is_empty()).map(|r| {
        json!({
            "field": r.field,
            "text": r.text,
            "details": r.details,
            "opaque": r.opaque,
            "anthropic_blocks": r.anthropic_blocks,
        })
    });
    json!({
        "id": m.id,
        "role": if m.role == MsgRole::User { "user" } else { "assistant" },
        "content": m.content,
        "reasoning": m.reasoning,
        "reasoning_open": m.reasoning_open,
        "reasoning_secs": m.reasoning_secs,
        "tool_calls": m.tool_calls.iter().map(encode_tool).collect::<Vec<_>>(),
        "group_open": m.group_open,
        "created_at_unix": m.created_at_unix,
        "attached_labels": m.attached_labels,
        "error_text": m.error_text,
        "is_summary": m.is_summary,
        "hit_step_limit": m.hit_step_limit,
        "raw_for_api": m.raw_for_api,
        "reasoning_replay": replay,
        "reasoning_model_key": m.reasoning_model_key,
    })
}

fn decode_message(v: &Value) -> Option<AgentMessage> {
    let id = v.get("id")?.as_u64()?;
    let role = match v.get("role").and_then(|s| s.as_str()).unwrap_or("assistant") {
        "user" => MsgRole::User,
        _ => MsgRole::Assistant,
    };
    let tool_calls = v
        .get("tool_calls")
        .and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter_map(decode_tool).collect())
        .unwrap_or_default();
    let reasoning_replay = v.get("reasoning_replay").and_then(|rv| {
        if rv.is_null() {
            return None;
        }
        let r = ReasoningReplay {
            field: rv.get("field").and_then(|x| x.as_str()).map(|s| s.to_string()),
            text: rv
                .get("text")
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string(),
            details: rv
                .get("details")
                .and_then(|x| x.as_array())
                .cloned(),
            opaque: rv
                .get("opaque")
                .and_then(|x| x.as_str())
                .map(|s| s.to_string()),
            anthropic_blocks: rv
                .get("anthropic_blocks")
                .and_then(|x| x.as_array())
                .cloned()
                .unwrap_or_default(),
        };
        if r.is_empty() {
            None
        } else {
            Some(r)
        }
    });
    Some(AgentMessage {
        id,
        role,
        content: v
            .get("content")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        reasoning: v
            .get("reasoning")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        reasoning_open: v
            .get("reasoning_open")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
        reasoning_start: None,
        reasoning_secs: v.get("reasoning_secs").and_then(|n| n.as_f64()).map(|f| f as f32),
        tool_calls,
        group_open: v.get("group_open").and_then(|b| b.as_bool()).unwrap_or(true),
        created_at: Instant::now(),
        created_at_unix: v
            .get("created_at_unix")
            .and_then(|n| n.as_u64())
            .unwrap_or_else(now_unix),
        attached_labels: v
            .get("attached_labels")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s.as_str().map(|x| x.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        error_text: v
            .get("error_text")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string()),
        is_summary: v.get("is_summary").and_then(|b| b.as_bool()).unwrap_or(false),
        hit_step_limit: v
            .get("hit_step_limit")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
        raw_for_api: v
            .get("raw_for_api")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        reasoning_replay,
        reasoning_model_key: v
            .get("reasoning_model_key")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string()),
    })
}

fn encode_tool(tc: &ToolCallItem) -> Value {
    let undo = tc.undo.as_ref().map(|u| {
        let prev = u
            .prev_content
            .as_ref()
            .filter(|s| s.len() <= MAX_SAVED_UNDO_BYTES)
            .cloned();
        json!({
            "path": u.path.to_string_lossy().to_string(),
            "prev_content": prev,
            "undone": u.undone || (u.prev_content.is_some() && prev.is_none()),
        })
    });
    json!({
        "id": tc.id,
        "api_call_id": tc.api_call_id,
        "name": tc.name,
        "args": tc.args,
        "args_json": tc.args_json,
        "status": status_str(tc.status),
        "output": tc.output,
        "summary": tc.summary,
        "target_path": tc.target_path.as_ref().map(|p| p.to_string_lossy().to_string()),
        "target_is_dir": tc.target_is_dir,
        "target_exists": tc.target_exists,
        "expanded": tc.expanded,
        "elapsed_secs": tc.elapsed_secs,
        "undo": undo,
    })
}

fn decode_tool(v: &Value) -> Option<ToolCallItem> {
    let id = v.get("id")?.as_u64()?;
    let mut args = HashMap::new();
    if let Some(obj) = v.get("args").and_then(|o| o.as_object()) {
        for (k, val) in obj {
            if let Some(s) = val.as_str() {
                args.insert(k.clone(), s.to_string());
            }
        }
    }
    let undo = v.get("undo").and_then(|uv| {
        let path = PathBuf::from(uv.get("path")?.as_str()?);
        let prev_content = uv
            .get("prev_content")
            .and_then(|s| s.as_str())
            .map(|s| s.to_string());
        let undone = uv.get("undone").and_then(|b| b.as_bool()).unwrap_or(false);
        Some(ToolUndoInfo {
            path,
            prev_content,
            undone,
        })
    });
    Some(ToolCallItem {
        id,
        api_call_id: v
            .get("api_call_id")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        name: v
            .get("name")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        args,
        args_json: v
            .get("args_json")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        status: parse_status_safe(v.get("status").and_then(|s| s.as_str()).unwrap_or("canceled")),
        output: v
            .get("output")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        summary: v
            .get("summary")
            .and_then(|s| s.as_str())
            .unwrap_or_default()
            .to_string(),
        target_path: v
            .get("target_path")
            .and_then(|s| s.as_str())
            .map(PathBuf::from),
        expanded: v.get("expanded").and_then(|b| b.as_bool()).unwrap_or(false),
        undo,
        started_at: None,
        elapsed_secs: v
            .get("elapsed_secs")
            .and_then(|n| n.as_f64())
            .map(|f| f as f32),
        target_is_dir: v
            .get("target_is_dir")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
        target_exists: v
            .get("target_exists")
            .and_then(|b| b.as_bool())
            .unwrap_or(false),
    })
}
