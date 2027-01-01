use crate::app::agent::sessions::{
    derive_auto_title, export_session_markdown, now_unix, relative_age, sanitize_filename,
    SavedSession,
};
use crate::app::ai::AiModel;
use std::fs;
use std::sync::atomic::Ordering;

use crate::app::agent::types::*;
use crate::app::agent::core::*;
impl AgentPanelState {
    pub fn cycle_mode(&mut self) {
        self.mode = self.mode.next();
    }

    pub fn new_session(&mut self) {
        self.stop_generation();
        self.snapshot_current_session();
        self.sessions.save();
        self.apply_clean_reset();
    }

    pub(in crate::app::agent) fn apply_clean_reset(&mut self) {
        self.messages.clear();
        self.attached_files.clear();
        self.attached_token_cache.clear();
        self.draft.clear();
        self.tool_buffer.clear();
        self.todo_items.clear();
        self.todo_collapsed = false;
        self.todo_anim = 1.0;
        self.show_context_picker = false;
        self.context_query.clear();
        self.context_sel = 0;
        self.context_focus_pending = false;
        self.context_trigger_range = None;
        self.active_msg_id = None;
        self.session_id = make_session_id();
        self.session_title = "New Chat".to_string();
        self.session_title_custom = false;
        self.session_created_at_unix = now_unix();
        self.active_model_key = None;
        self.truncated_turn = false;
        self.steps_in_turn = 0;
        self.needs_followup = false;
        self.followup_hint = None;
        self.reasoning_retry_used = false;
        self.tool_repair_attempts = 0;
        self.retry_without_native_tools = false;
        self.last_copied = None;
        self.scroll_to_bottom = false;
        self.feed_pinned_to_bottom = true;
        self.anim_expand.clear();
        self.editing_msg = None;
        self.collapsed_code_blocks.clear();
        self.code_hl_cache.clear();
        self.history_idx = None;
        self.history_draft_stash.clear();
        self.slash_sel = 0;
        self.slash_dismissed = false;
        self.last_draft_for_slash.clear();
        self.composer_text_h = 22.0;
        self.pending_delete_session_id = None;
        self.renaming_session_id = None;
        self.rename_buffer.clear();
    }

    pub fn save_sessions(&mut self) {
        self.snapshot_current_session();
        self.sessions.save();
    }

    pub fn session_summaries(&self) -> Vec<(String, String, usize, &'static str, String)> {
        let q = self.sessions_filter.trim().to_lowercase();
        self.sessions
            .sessions
            .iter()
            .filter(|s| q.is_empty() || s.title.to_lowercase().contains(&q))
            .map(|s| {
                (
                    s.id.clone(),
                    s.title.clone(),
                    s.messages.len(),
                    s.mode.label(),
                    relative_age(s.updated_at_unix),
                )
            })
            .collect()
    }

    pub(in crate::app::agent) fn snapshot_current_session(&mut self) {
        let already_saved = self.sessions.sessions.iter().any(|s| s.id == self.session_id);
        if self.messages.is_empty() && !already_saved {
            return;
        }
        if !self.session_title_custom {
            self.session_title = derive_auto_title(&self.messages);
        }
        let saved = SavedSession {
            id: self.session_id.clone(),
            title: self.session_title.clone(),
            title_custom: self.session_title_custom,
            mode: self.mode,
            model_key: self.active_model_key.clone(),
            created_at_unix: self.session_created_at_unix,
            updated_at_unix: now_unix(),
            messages: self.messages.clone(),
            todo_items: self.todo_items.clone(),
            todo_collapsed: self.todo_collapsed,
            use_active_file: self.use_active_file,
            reasoning_enabled: self.reasoning_enabled,
            auto_approve_edits: self.auto_approve_edits,
            attached_files: self.attached_files.clone(),
        };
        self.sessions.upsert(saved);
    }

    pub(in crate::app::agent) fn switch_session(&mut self, id: &str) {
        if id == self.session_id {
            return;
        }
        let Some(target) = self.sessions.sessions.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        self.stop_generation();
        self.snapshot_current_session();
        self.apply_clean_reset();
        self.session_id = target.id;
        self.session_title = target.title;
        self.session_title_custom = target.title_custom;
        self.session_created_at_unix = target.created_at_unix;
        self.mode = target.mode;
        self.active_model_key = target.model_key;
        self.messages = target.messages;
        self.todo_items = target.todo_items;
        self.todo_collapsed = target.todo_collapsed;
        self.todo_anim = if target.todo_collapsed { 0.0 } else { 1.0 };
        self.use_active_file = target.use_active_file;
        self.reasoning_enabled = target.reasoning_enabled;
        self.auto_approve_edits = target.auto_approve_edits;
        self.attached_files = target.attached_files;
        for fp in &self.attached_files {
            if let Ok(m) = fs::metadata(fp) {
                self.attached_token_cache
                    .insert(fp.clone(), (m.len() as usize).min(8_000) / 4);
            }
        }
        self.scroll_to_bottom = true;
        self.feed_pinned_to_bottom = true;
        self.sessions.save();
    }

    pub(in crate::app::agent) fn rename_session(&mut self, id: &str, new_title: String) {
        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return;
        }
        if id == self.session_id {
            self.session_title = trimmed.to_string();
            self.session_title_custom = true;
            self.snapshot_current_session();
        } else if let Some(s) = self.sessions.sessions.iter_mut().find(|s| s.id == id) {
            s.title = trimmed.to_string();
            s.title_custom = true;
            s.updated_at_unix = now_unix();
            self.sessions.dirty = true;
        }
        self.sessions.save();
    }

    pub(in crate::app::agent) fn delete_session(&mut self, id: &str) {
        let deleting_active = id == self.session_id;
        self.sessions.remove(id);
        self.pending_delete_session_id = None;
        if self.renaming_session_id.as_deref() == Some(id) {
            self.renaming_session_id = None;
            self.rename_buffer.clear();
        }
        if deleting_active {
            self.stop_generation();
            let next_id = self.sessions.sessions.first().map(|s| s.id.clone());
            self.apply_clean_reset();
            if let Some(nid) = next_id {
                if let Some(target) = self.sessions.sessions.iter().find(|s| s.id == nid).cloned() {
                    self.session_id = target.id;
                    self.session_title = target.title;
                    self.session_title_custom = target.title_custom;
                    self.session_created_at_unix = target.created_at_unix;
                    self.mode = target.mode;
                    self.active_model_key = target.model_key;
                    self.messages = target.messages;
                    self.todo_items = target.todo_items;
                    self.todo_collapsed = target.todo_collapsed;
                    self.todo_anim = if target.todo_collapsed { 0.0 } else { 1.0 };
                    self.use_active_file = target.use_active_file;
                    self.reasoning_enabled = target.reasoning_enabled;
                    self.auto_approve_edits = target.auto_approve_edits;
                    self.attached_files = target.attached_files;
                }
            }
        }
        self.sessions.save();
    }

    pub(in crate::app::agent) fn export_session_with_dialog(&mut self, id: &str) {
        self.snapshot_current_session();
        let Some(s) = self.sessions.sessions.iter().find(|s| s.id == id).cloned() else {
            self.pending_actions
                .push(AgentAction::Notify("No messages to export yet.".to_string()));
            return;
        };
        let default_name = format!("{}.md", sanitize_filename(&s.title));
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .set_file_name(&default_name)
            .save_file()
        {
            let md = export_session_markdown(&s);
            match fs::write(&path, md) {
                Ok(()) => self.pending_actions.push(AgentAction::Notify(format!(
                    "Exported chat to {}",
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file.md")
                ))),
                Err(e) => self
                    .pending_actions
                    .push(AgentAction::Notify(format!("Export failed: {e}"))),
            }
        }
    }

    pub fn stop_generation(&mut self) {
        if let Some(flag) = self.cancel_flag.take() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(tflag) = self.tool_cancel_flag.take() {
            tflag.store(true, Ordering::Relaxed);
        }
        self.stream_rx = None;
        self.is_streaming = false;
        self.needs_followup = false;
        self.truncated_turn = false;
        self.followup_hint = None;
        self.retry_without_native_tools = false;
        self.steps_in_turn = 0;
        self.tool_repair_attempts = 0;
        if let Some(mid) = self.active_msg_id.take() {
            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                    m.reasoning_secs = m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                }
                for tc in &mut m.tool_calls {
                    if matches!(
                        tc.status,
                        ToolStatus::Generating | ToolStatus::Running | ToolStatus::PendingApproval
                    ) {
                        if let Some(st) = tc.started_at.take() {
                            tc.elapsed_secs = Some(st.elapsed().as_secs_f32());
                        }
                        tc.status = ToolStatus::Canceled;
                        if tc.output.is_empty() {
                            tc.output = "Canceled by user.".to_string();
                        }
                    }
                }
            }
        }
        self.running_tool = None;
    }

    pub fn take_actions(&mut self) -> Vec<AgentAction> {
        std::mem::take(&mut self.pending_actions)
    }

    pub(in crate::app::agent) fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(in crate::app::agent) fn context_usage(&self, model: Option<&AiModel>) -> (usize, usize, f32) {
        let limit = model
            .map(|m| estimated_model_context_tokens(&m.model))
            .unwrap_or(EST_CONTEXT_TOKENS);
        let start_idx = self
            .messages
            .iter()
            .rposition(|m| m.is_summary)
            .unwrap_or(0);
        let mut chars = 0usize;
        for m in &self.messages[start_idx..] {
            match m.role {
                MsgRole::User => {
                    let src = if m.raw_for_api.is_empty() {
                        &m.content
                    } else {
                        &m.raw_for_api
                    };
                    chars += src.chars().count();
                }
                MsgRole::Assistant => {
                    let src = if m.content.is_empty() {
                        &m.raw_for_api
                    } else {
                        &m.content
                    };
                    chars += src.chars().count();
                    if self.active_msg_id == Some(m.id) {
                        chars += m.reasoning.chars().count();
                    }
                    for tc in &m.tool_calls {
                        chars += tc.args_json.chars().count();
                        chars += tc.output.chars().count().min(MAX_TOOL_OUTPUT_CHARS);
                    }
                }
            }
        }
        let est_tokens = chars.div_ceil(4);
        let pct = (est_tokens as f32 / limit.max(1) as f32).clamp(0.0, 1.0);
        (est_tokens, limit, pct)
    }

}
