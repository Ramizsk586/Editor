use crate::app::agent::sessions::derive_auto_title;
use crate::app::ai::{
    self, AiModel, ChatMessage as ApiMessage, NativeToolCall,
    StreamChunk,
};
use eframe::egui::{
    self,
};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use crate::app::agent::types::*;
use crate::app::agent::core::*;
use crate::app::agent::tools::*;
use crate::app::agent::ui::*;
impl AgentPanelState {
    pub(in crate::app::agent) fn submit_prompt(&mut self, text: String, ctx: &AgentContext<'_>) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(model) = ctx.ai_config.active_model().cloned() else {
            self.pending_actions.push(AgentAction::Notify(
                "No AI model configured - add one in Settings -> AI Providers".to_string(),
            ));
            return;
        };

        if self.prompt_history.last().map(String::as_str) != Some(trimmed) {
            self.prompt_history.push(trimmed.to_string());
            if self.prompt_history.len() > MAX_PROMPT_HISTORY {
                self.prompt_history.remove(0);
            }
        }
        self.history_idx = None;
        self.history_draft_stash.clear();
        self.slash_sel = 0;
        self.slash_dismissed = false;
        self.context_trigger_range = None;
        self.composer_text_h = 22.0;

        let mut api_parts = Vec::new();
        let mut attached_labels = Vec::new();

        if self.use_active_file {
            if let (Some(ap), Some(content)) = (ctx.active_file, ctx.active_content) {
                let name = ap
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("active_file");
                let rel = make_rel(ap, ctx.root);
                let clipped = clip_chars(content, 10_000);
                api_parts.push(format!("Currently open file `{rel}`:\n```\n{clipped}\n```"));
                attached_labels.push(name.to_string());
            }
        }
        for fp in &self.attached_files {
            if Some(fp.as_path()) == ctx.active_file && self.use_active_file {
                continue;
            }
            if let Ok(content) = fs::read_to_string(fp) {
                let rel = make_rel(fp, ctx.root);
                let clipped = clip_chars(&content, 8_000);
                api_parts.push(format!("Attached file `{rel}`:\n```\n{clipped}\n```"));
                if let Some(n) = fp.file_name().and_then(|n| n.to_str()) {
                    attached_labels.push(n.to_string());
                }
            }
        }

        let api_content = if api_parts.is_empty() {
            trimmed.to_string()
        } else {
            format!("{}\n\n{}", api_parts.join("\n\n"), trimmed)
        };

        let uid = self.alloc_id();
        self.messages.push(AgentMessage::user(
            uid,
            trimmed.to_string(),
            api_content,
            attached_labels,
        ));
        if !self.session_title_custom && self.session_title == "New Chat" {
            self.session_title = derive_auto_title(&self.messages);
        }
        self.draft.clear();
        self.show_context_picker = false;
        self.steps_in_turn = 0;
        self.reasoning_retry_used = false;
        self.followup_hint = None;
        self.tool_repair_attempts = 0;
        self.scroll_to_bottom = true;
        self.feed_pinned_to_bottom = true;
        self.start_llm_turn(&model, ctx.root, ctx.active_file, ctx.show_hidden);
    }

    pub(in crate::app::agent) fn start_llm_turn(
        &mut self,
        model: &AiModel,
        root: Option<&Path>,
        active_file: Option<&Path>,
        show_hidden: bool,
    ) {
        self.steps_in_turn += 1;
        let aid = self.alloc_id();
        self.messages.push(AgentMessage::assistant(aid));
        self.active_msg_id = Some(aid);
        let model_key = model_cache_key(model);
        self.active_model_key = Some(model_key.clone());
        self.is_streaming = true;
        self.needs_followup = false;
        self.truncated_turn = false;
        self.tool_buffer.clear();
        self.scroll_to_bottom = true;

        let use_native_tools =
            self.mode != AgentMode::Chat && !self.native_tools_unsupported.contains(&model_key);
        let tools_schema = if use_native_tools {
            build_tool_schemas(self.mode)
        } else {
            Vec::new()
        };
        let system_prompt =
            build_system_prompt(self.mode, root, active_file, show_hidden, use_native_tools);
        let system_prompt = format!("{system_prompt}\n\nFor task lists and multi-step work, call the `todo_update` tool with the full current task list before starting work. Update it as tasks finish and mark tasks done when complete. Do not use a markdown block or write todo.txt for the panel.");
        let mut api_msgs = self.build_api_messages(use_native_tools, &model_key);
        if let Some(hint) = self.followup_hint.take() {
            api_msgs.push(ApiMessage::text("user", hint));
        }

        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.stream_rx = Some(rx);
        self.cancel_flag = Some(cancel.clone());

        let m_clone = model.clone();
        let reasoning_on = self.reasoning_enabled;
        let max_tokens = if model.reasoning && reasoning_on {
            8192
        } else {
            4096
        };
        let sid = self.session_id.clone();
        thread::spawn(move || {
            ai::stream_chat_completion(
                m_clone,
                system_prompt,
                api_msgs,
                tools_schema,
                max_tokens,
                reasoning_on,
                sid,
                cancel,
                tx,
            );
        });
    }

    pub(in crate::app::agent) fn build_api_messages(
        &self,
        use_native_tools: bool,
        target_model_key: &str,
    ) -> Vec<ApiMessage> {
        // Keep from latest summary if compacted
        let start_idx = self
            .messages
            .iter()
            .rposition(|m| m.is_summary)
            .unwrap_or(0);
        let mut out = Vec::new();
        for m in &self.messages[start_idx..] {
            if m.id == self.active_msg_id.unwrap_or(u64::MAX) {
                continue;
            }
            match m.role {
                MsgRole::User => {
                    out.push(ApiMessage::text(
                        "user",
                        if m.raw_for_api.is_empty() {
                            m.content.clone()
                        } else {
                            m.raw_for_api.clone()
                        },
                    ));
                }
                MsgRole::Assistant => {
                    // Only replay reasoning/signatures produced by the same model (matching B:\pi transform-messages.ts)
                    let same_model_replay =
                        if m.reasoning_model_key.as_deref() == Some(target_model_key) {
                            m.reasoning_replay.clone()
                        } else {
                            None
                        };
                    let native_items: Vec<&ToolCallItem> = if use_native_tools {
                        m.tool_calls
                            .iter()
                            .filter(|tc| !tc.api_call_id.is_empty())
                            .collect()
                    } else {
                        Vec::new()
                    };

                    if use_native_tools && !native_items.is_empty() {
                        let native_calls: Vec<NativeToolCall> = native_items
                            .iter()
                            .map(|tc| NativeToolCall {
                                id: tc.api_call_id.clone(),
                                name: tc.name.clone(),
                                args_json: if tc.args_json.trim().is_empty() {
                                    serde_json::to_string(&tc.args)
                                        .unwrap_or_else(|_| "{}".to_string())
                                } else {
                                    tc.args_json.clone()
                                },
                            })
                            .collect();
                        out.push(ApiMessage {
                            role: "assistant".to_string(),
                            content: m.content.clone(),
                            tool_calls: native_calls,
                            tool_call_id: None,
                            reasoning_replay: same_model_replay,
                        });
                        // Emit a tool result for EVERY api_call_id (synthetic if orphaned/unexecuted)
                        // so providers never reject history with HTTP 400.
                        for tc in native_items {
                            let body = match tc.status {
                                ToolStatus::Done => format!(
                                    "(success)\n{}",
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                ),
                                ToolStatus::Errored => format!(
                                    "(error)\n{}",
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                ),
                                ToolStatus::Canceled => format!(
                                    "(canceled by user)\n{}",
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                ),
                                _ => "No result provided".to_string(),
                            };
                            out.push(ApiMessage::tool_result(tc.api_call_id.clone(), body));
                        }
                    } else {
                        let completed_tools: Vec<&ToolCallItem> = m
                            .tool_calls
                            .iter()
                            .filter(|tc| {
                                matches!(
                                    tc.status,
                                    ToolStatus::Done | ToolStatus::Errored | ToolStatus::Canceled
                                )
                            })
                            .collect();
                        if !m.content.trim().is_empty() || !m.raw_for_api.trim().is_empty() {
                            let txt = if !m.raw_for_api.trim().is_empty() {
                                m.raw_for_api.clone()
                            } else {
                                m.content.clone()
                            };
                            let mut amsg = ApiMessage::text("assistant", txt);
                            amsg.reasoning_replay = same_model_replay;
                            out.push(amsg);
                        }
                        let completed: Vec<String> = completed_tools
                            .iter()
                            .map(|tc| {
                                let status = match tc.status {
                                    ToolStatus::Done => "success",
                                    ToolStatus::Errored => "error",
                                    ToolStatus::Canceled => "canceled by user",
                                    _ => "pending",
                                };
                                format!(
                                    "Tool `{}` ({}) result:\n{}",
                                    tc.name,
                                    status,
                                    clip_chars(&tc.output, MAX_TOOL_OUTPUT_CHARS)
                                )
                            })
                            .collect();
                        if !completed.is_empty() {
                            out.push(ApiMessage::text("user", completed.join("\n\n")));
                        }
                    }
                }
            }
        }
        out
    }

    pub(in crate::app::agent) fn compact_conversation(&mut self) {
        if self.is_streaming || self.running_tool.is_some() {
            self.pending_actions.push(AgentAction::Notify(
                "Stop the active response before compacting.".to_string(),
            ));
            return;
        }
        if self.messages.len() < 4 {
            self.pending_actions.push(AgentAction::Notify(
                "Need at least 4 messages to compact.".to_string(),
            ));
            return;
        }
        let start_idx = self
            .messages
            .iter()
            .rposition(|m| m.is_summary)
            .unwrap_or(0);
        let keep_tail = 2.min(self.messages.len().saturating_sub(start_idx));
        let cut = self.messages.len().saturating_sub(keep_tail);
        if cut <= start_idx {
            self.pending_actions.push(AgentAction::Notify(
                "Nothing older to compact yet.".to_string(),
            ));
            return;
        }
        let mut bullet_lines = Vec::new();
        let mut compacted_count = 0usize;
        for m in &self.messages[start_idx..cut] {
            if m.is_summary {
                for line in m.content.lines().skip(1) {
                    if !line.trim().is_empty() {
                        bullet_lines.push(line.to_string());
                    }
                }
                continue;
            }
            compacted_count += 1;
            let role = if m.role == MsgRole::User {
                "User"
            } else {
                "Agent"
            };
            let snippet = m
                .content
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim();
            if !snippet.is_empty() {
                bullet_lines.push(format!("- {role}: {}", clip_chars(snippet, 110)));
            }
            for tc in &m.tool_calls {
                let st = match tc.status {
                    ToolStatus::Done => "ok",
                    ToolStatus::Errored => "err",
                    ToolStatus::Canceled => "canceled",
                    _ => continue,
                };
                bullet_lines.push(format!(
                    "  - Tool `{}` [{st}] ({})",
                    tc.name,
                    clip_chars(&tc.summary, 60)
                ));
            }
        }
        let summary_text = format!(
            "Previous conversation compacted ({compacted_count} messages):\n{}",
            bullet_lines.join("\n")
        );
        let sid = self.alloc_id();
        let mut summary_msg =
            AgentMessage::user(sid, summary_text.clone(), summary_text, Vec::new());
        summary_msg.is_summary = true;
        // Insert divider instead of wiping scrollback/export history.
        self.messages.insert(cut, summary_msg);
        self.save_sessions();
        self.pending_actions
            .push(AgentAction::Notify("Conversation compacted.".to_string()));
    }

    pub(in crate::app::agent) fn poll_background(&mut self, ctx_egui: &egui::Context, ac: &AgentContext<'_>) {
        // 1. Poll active LLM stream
        let mut finished_stream = false;
        let mut errored_stream: Option<String> = None;
        if let Some(rx) = self.stream_rx.take() {
            let mut keep = true;
            loop {
                match rx.try_recv() {
                    Ok(StreamChunk::Thinking(th)) => {
                        if let Some(mid) = self.active_msg_id {
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if m.reasoning_start.is_none() {
                                    m.reasoning_start = Some(Instant::now());
                                }
                                m.reasoning.push_str(&th);
                            }
                        }
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::Content(text)) => {
                        if let Some(mid) = self.active_msg_id {
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                                    m.reasoning_secs =
                                        m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                                }
                                m.raw_for_api.push_str(&text);
                                m.content.push_str(&text);
                                if let Some(items) = parse_todo_block(&m.content) {
                                    self.todo_items = items;
                                }
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::ReasoningReplay(replay)) => {
                        if let Some(mid) = self.active_msg_id {
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                m.reasoning_replay = Some(replay);
                                m.reasoning_model_key = self.active_model_key.clone();
                            }
                        }
                    }
                    Ok(StreamChunk::ToolCallStart { id, name }) => {
                        if let Some(mid) = self.active_msg_id {
                            let cid = self.alloc_id();
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                                    m.reasoning_secs =
                                        m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                                }
                                if !m.tool_calls.iter().any(|tc| tc.api_call_id == id) {
                                    m.group_open = true;
                                    m.tool_calls.push(ToolCallItem {
                                        id: cid,
                                        api_call_id: id,
                                        name,
                                        args: HashMap::new(),
                                        args_json: String::new(),
                                        status: ToolStatus::Generating,
                                        output: String::new(),
                                        summary: String::new(),
                                        target_path: None,
                                        target_is_dir: false,
                                        target_exists: false,
                                        expanded: false,
                                        undo: None,
                                        started_at: None,
                                        elapsed_secs: None,
                                    });
                                }
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::ToolCallComplete {
                        id,
                        name,
                        args_json,
                    }) => {
                        if let Some(mid) = self.active_msg_id {
                            let (mut parsed_args, json_err) =
                                parse_json_args_map_strict(&args_json);
                            if json_err.is_none() {
                                normalize_tool_args(&name, &mut parsed_args);
                            }
                            let allowed_in_mode = is_tool_allowed_in_mode(&name, self.mode);
                            let (summary, target_path) =
                                describe_tool_call(&name, &parsed_args, ac.root);
                            let validation_error =
                                json_err.or_else(|| validate_tool_call(&name, &parsed_args));
                            let (target_is_dir, target_exists) =
                                inspect_tool_target(&name, target_path.as_deref());
                            let requires_approval = !allowed_in_mode
                                || classify_tool_approval(
                                    &name,
                                    &parsed_args,
                                    target_path.as_deref(),
                                    ac,
                                    self.auto_approve_edits,
                                );
                            let status = if !allowed_in_mode || validation_error.is_some() {
                                ToolStatus::Errored
                            } else if requires_approval {
                                ToolStatus::PendingApproval
                            } else {
                                ToolStatus::Generating
                            };
                            let output = if !allowed_in_mode {
                                format!("Tool `{name}` is disabled in {} mode.", self.mode.label())
                            } else if let Some(err) = validation_error {
                                err
                            } else {
                                String::new()
                            };

                            let new_cid = self.alloc_id();
                            if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                                if let Some(tc) =
                                    m.tool_calls.iter_mut().find(|tc| tc.api_call_id == id)
                                {
                                    tc.name = name;
                                    tc.args = parsed_args;
                                    tc.args_json = args_json;
                                    tc.summary = summary;
                                    tc.target_path = target_path;
                                    tc.target_is_dir = target_is_dir;
                                    tc.target_exists = target_exists;
                                    tc.status = status;
                                    tc.output = output;
                                } else {
                                    m.group_open = true;
                                    m.tool_calls.push(ToolCallItem {
                                        id: new_cid,
                                        api_call_id: id,
                                        name,
                                        args: parsed_args,
                                        args_json,
                                        status,
                                        output,
                                        summary,
                                        target_path,
                                        target_is_dir,
                                        target_exists,
                                        expanded: false,
                                        undo: None,
                                        started_at: None,
                                        elapsed_secs: None,
                                    });
                                }
                            }
                        }
                        self.scroll_to_bottom = true;
                        ctx_egui.request_repaint();
                    }
                    Ok(StreamChunk::ToolsUnsupported) => {
                        if let Some(key) = self
                            .active_model_key
                            .clone()
                            .or_else(|| ac.ai_config.active_model().map(model_cache_key))
                        {
                            self.native_tools_unsupported.insert(key);
                        }
                        self.retry_without_native_tools = true;
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Ok(StreamChunk::Truncated) => {
                        self.truncated_turn = true;
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Ok(StreamChunk::Error(err)) => {
                        errored_stream = Some(err);
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Ok(StreamChunk::Done) => {
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished_stream = true;
                        keep = false;
                        break;
                    }
                }
            }
            if keep {
                self.stream_rx = Some(rx);
            }
        }

        if finished_stream {
            self.is_streaming = false;
            self.cancel_flag = None;
            if self.retry_without_native_tools {
                self.retry_without_native_tools = false;
                if let Some(mid) = self.active_msg_id.take() {
                    self.messages.retain(|m| m.id != mid);
                }
                if let Some(model) = ac.ai_config.active_model().cloned() {
                    self.steps_in_turn = self.steps_in_turn.saturating_sub(1);
                    self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                }
                return;
            }
            let stream_failed = errored_stream.is_some();
            let was_truncated = self.truncated_turn;
            self.truncated_turn = false;
            if let Some(mid) = self.active_msg_id {
                let (parsed_tools, reasoning_only) = if let Some(m) =
                    self.messages.iter_mut().find(|m| m.id == mid)
                {
                    if m.reasoning_start.is_some() && m.reasoning_secs.is_none() {
                        m.reasoning_secs = m.reasoning_start.map(|s| s.elapsed().as_secs_f32());
                    }
                    if let Some(err) = errored_stream {
                        m.error_text = Some(err);
                    }
                    // Match B:\pi agent-loop.ts: fail tool calls from a token-limited response
                    // instead of executing silently truncated arguments.
                    if was_truncated && !m.tool_calls.is_empty() {
                        for tc in &mut m.tool_calls {
                            if matches!(
                                tc.status,
                                ToolStatus::Generating | ToolStatus::PendingApproval
                            ) {
                                tc.status = ToolStatus::Errored;
                                tc.output = format!(
                                    "Tool call `{}` was not executed: the response hit the output token limit, so its arguments may be truncated. Re-issue the tool call with complete arguments.",
                                    tc.name
                                );
                            }
                        }
                    } else if !m.tool_calls.is_empty() {
                        // Fail any native tool call that started without receiving ToolCallComplete
                        for tc in &mut m.tool_calls {
                            if tc.status == ToolStatus::Generating
                                && tc.summary.is_empty()
                                && tc.args.is_empty()
                                && tc.args_json.is_empty()
                            {
                                tc.status = ToolStatus::Errored;
                                tc.output = format!(
                                    "Tool call `{}` did not finish streaming and was not executed.",
                                    tc.name
                                );
                            }
                        }
                    }
                    if self.mode != AgentMode::Chat {
                        // Only parse fallback text/XML tool blocks when no native tool calls arrived
                        // (prevents duplicate execution if a model emitted both).
                        let tools = if m.tool_calls.is_empty() && !was_truncated {
                            let (cleaned, parsed) = extract_tool_calls(&m.raw_for_api);
                            if !parsed.is_empty() {
                                m.content = cleaned;
                            }
                            parsed
                        } else {
                            Vec::new()
                        };
                        let only_reasoning = !stream_failed
                            && !was_truncated
                            && tools.is_empty()
                            && m.tool_calls.is_empty()
                            && m.raw_for_api.trim().is_empty()
                            && m.content.trim().is_empty()
                            && !m.reasoning.trim().is_empty();
                        (tools, only_reasoning)
                    } else {
                        (Vec::new(), false)
                    }
                } else {
                    (Vec::new(), false)
                };

                if reasoning_only {
                    if !self.reasoning_retry_used && self.steps_in_turn < MAX_AGENT_STEPS {
                        self.reasoning_retry_used = true;
                        self.followup_hint = Some(
                            "Your previous turn produced internal reasoning only. Continue the user's request now. Do not send more thinking or an explanation first. Perform the requested change using exactly one complete tool call with every required argument, then stop. If the request is already complete, give a short final answer.".to_string(),
                        );
                        self.needs_followup = true;
                    } else if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.error_text = Some(
                            "The model returned internal reasoning but no answer or tool call. Try again, or toggle Thinking off in the header bar.".to_string(),
                        );
                    }
                }

                if !parsed_tools.is_empty() {
                    let mut created = Vec::new();
                    for (name, mut args) in parsed_tools {
                        normalize_tool_args(&name, &mut args);
                        let cid = self.alloc_id();
                        let allowed_in_mode = is_tool_allowed_in_mode(&name, self.mode);
                        let (summary, target_path) = describe_tool_call(&name, &args, ac.root);
                        let validation_error = validate_tool_call(&name, &args);
                        let (target_is_dir, target_exists) =
                            inspect_tool_target(&name, target_path.as_deref());
                        let requires_approval = !allowed_in_mode
                            || classify_tool_approval(
                                &name,
                                &args,
                                target_path.as_deref(),
                                ac,
                                self.auto_approve_edits,
                            );
                        let status = if !allowed_in_mode || validation_error.is_some() {
                            ToolStatus::Errored
                        } else if requires_approval {
                            ToolStatus::PendingApproval
                        } else {
                            ToolStatus::Generating
                        };
                        let output = if !allowed_in_mode {
                            format!("Tool `{name}` is disabled in {} mode.", self.mode.label())
                        } else if let Some(error) = validation_error {
                            error
                        } else {
                            String::new()
                        };
                        created.push(ToolCallItem {
                            id: cid,
                            api_call_id: String::new(),
                            name,
                            args,
                            args_json: String::new(),
                            status,
                            output,
                            summary,
                            target_path,
                            target_is_dir,
                            target_exists,
                            expanded: false,
                            undo: None,
                            started_at: None,
                            elapsed_secs: None,
                        });
                    }
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.tool_calls.extend(created);
                    }
                }
            }
            if !self.needs_followup && !stream_failed {
                self.start_next_ready_tool(ac);
            }
            if !self.needs_followup && self.running_tool.is_none() {
                self.save_sessions();
            }
        }

        // 2. Poll running background tool execution
        if let Some(job) = self.running_tool.take() {
            match job.rx.try_recv() {
                Ok((ok, output, undo, reload_path, proposal)) => {
                    self.tool_cancel_flag = None;
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == job.msg_id) {
                        if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == job.call_id) {
                            tc.status = if ok {
                                ToolStatus::Done
                            } else {
                                ToolStatus::Errored
                            };
                            if let Some(st) = tc.started_at.take() {
                                tc.elapsed_secs = Some(st.elapsed().as_secs_f32());
                            }
                            let (is_dir, exists) =
                                inspect_tool_target(&tc.name, tc.target_path.as_deref());
                            tc.target_is_dir = is_dir;
                            tc.target_exists = exists;
                            tc.output = output.clone();
                            tc.undo = undo;
                            if !ok {
                                tc.expanded = true;
                            }
                        }
                        if !m.tool_calls.is_empty()
                            && m.tool_calls.iter().all(|tc| tc.status == ToolStatus::Done)
                        {
                            m.group_open = false;
                        }
                    }
                    if ok {
                        if let Some(payload) = output.strip_prefix("TODO_ITEMS:") {
                            if let Ok(items) = serde_json::from_str::<Vec<(String, bool)>>(payload)
                            {
                                self.todo_items = items;
                            }
                        }
                    }
                    if let Some(prop) = proposal {
                        self.pending_actions.push(AgentAction::ProposeEdit {
                            path: prop.path,
                            proposed: prop.proposed,
                            is_full_file: true,
                            block_id: None,
                            label: prop.label,
                            snapshot_mtime: prop.snapshot_mtime,
                        });
                    } else if let Some(rp) = reload_path {
                        self.pending_actions.push(AgentAction::ReloadFile(rp));
                    }
                    if ok {
                        self.tool_repair_attempts = 0;
                    }
                    self.scroll_to_bottom = true;
                    ctx_egui.request_repaint();
                    self.start_next_ready_tool(ac);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.running_tool = Some(job);
                    ctx_egui.request_repaint();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.tool_cancel_flag = None;
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == job.msg_id) {
                        if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == job.call_id) {
                            if let Some(st) = tc.started_at.take() {
                                tc.elapsed_secs = Some(st.elapsed().as_secs_f32());
                            }
                            tc.status = ToolStatus::Errored;
                            tc.output = "Tool thread terminated unexpectedly.".to_string();
                            tc.expanded = true;
                        }
                    }
                    self.start_next_ready_tool(ac);
                }
            }
        }

        // 3. Continue agent loop after all tools for active message finish
        if self.needs_followup && !self.is_streaming && self.running_tool.is_none() {
            self.needs_followup = false;
            if self.steps_in_turn < MAX_AGENT_STEPS {
                if let Some(model) = ac.ai_config.active_model().cloned() {
                    self.start_llm_turn(&model, ac.root, ac.active_file, ac.show_hidden);
                }
            } else {
                if let Some(mid) = self.active_msg_id {
                    if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                        m.hit_step_limit = true;
                    }
                }
                self.save_sessions();
            }
        }
    }

    pub(in crate::app::agent) fn start_next_ready_tool(&mut self, ac: &AgentContext<'_>) {
        if self.running_tool.is_some() || self.is_streaming {
            return;
        }
        let Some(mid) = self.active_msg_id else {
            return;
        };
        let mut next_to_run: Option<(u64, String, HashMap<String, String>)> = None;
        let mut has_pending = false;
        let mut had_any_tools = false;
        let mut has_failed_tool = false;
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
            had_any_tools = !m.tool_calls.is_empty();
            for tc in &mut m.tool_calls {
                has_failed_tool |= tc.status == ToolStatus::Errored;
                if tc.status == ToolStatus::PendingApproval {
                    has_pending = true;
                } else if tc.status == ToolStatus::Generating && next_to_run.is_none() {
                    tc.status = ToolStatus::Running;
                    tc.started_at = Some(Instant::now());
                    tc.elapsed_secs = None;
                    next_to_run = Some((tc.id, tc.name.clone(), tc.args.clone()));
                }
            }
        }
        if let Some((cid, name, args)) = next_to_run {
            let root = ac.root.map(Path::to_path_buf);
            let active_file = ac.active_file.map(Path::to_path_buf);
            let active_content = ac.active_content.map(|s| s.to_string());
            let show_hidden = ac.show_hidden;
            let sandbox = ac.workspace_sandbox;
            let cancel_flag = Arc::new(AtomicBool::new(false));
            self.tool_cancel_flag = Some(cancel_flag.clone());
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let res = execute_tool(
                    &name,
                    &args,
                    root.as_deref(),
                    active_file.as_deref(),
                    active_content.as_deref(),
                    show_hidden,
                    sandbox,
                    &cancel_flag,
                );
                let _ = tx.send(res);
            });
            self.running_tool = Some(RunningToolJob {
                msg_id: mid,
                call_id: cid,
                rx,
            });
        } else if had_any_tools && !has_pending {
            if self.steps_in_turn >= MAX_AGENT_STEPS {
                self.needs_followup = false;
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                    m.hit_step_limit = true;
                }
                self.save_sessions();
            } else if has_failed_tool && self.tool_repair_attempts >= 3 {
                self.needs_followup = false;
                if let Some(m) = self.messages.iter_mut().find(|m| m.id == mid) {
                    m.error_text = Some(
                        "The model repeated a tool call with invalid arguments. Check the tool details and try again with a larger or more capable model.".to_string(),
                    );
                }
                self.save_sessions();
            } else {
                if has_failed_tool {
                    self.tool_repair_attempts += 1;
                } else {
                    self.tool_repair_attempts = 0;
                }
                self.needs_followup = true;
            }
        }
    }

    pub(in crate::app::agent) fn is_latest_assistant(&self, msg_id: u64) -> bool {
        self.messages
            .iter()
            .rev()
            .find(|m| m.role == MsgRole::Assistant)
            .map(|m| m.id)
            == Some(msg_id)
    }

    pub(in crate::app::agent) fn approve_tool(&mut self, msg_id: u64, call_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == call_id) {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Generating;
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    pub(in crate::app::agent) fn reject_tool(&mut self, msg_id: u64, call_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            if let Some(tc) = m.tool_calls.iter_mut().find(|t| t.id == call_id) {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Canceled;
                    tc.output = "Rejected by user.".to_string();
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    pub(in crate::app::agent) fn approve_all_pending(&mut self, msg_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            for tc in &mut m.tool_calls {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Generating;
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    pub(in crate::app::agent) fn reject_all_pending(&mut self, msg_id: u64, ac: &AgentContext<'_>) {
        if let Some(m) = self.messages.iter_mut().find(|m| m.id == msg_id) {
            for tc in &mut m.tool_calls {
                if tc.status == ToolStatus::PendingApproval {
                    tc.status = ToolStatus::Canceled;
                    tc.output = "Rejected by user.".to_string();
                }
            }
        }
        if !self.is_streaming && self.running_tool.is_none() && self.is_latest_assistant(msg_id) {
            self.active_msg_id = Some(msg_id);
            self.start_next_ready_tool(ac);
        }
    }

    pub(in crate::app::agent) fn first_pending_approval(&self) -> Option<(u64, u64, String, String)> {
        let scope_mid = if self.is_streaming || self.running_tool.is_some() {
            self.active_msg_id
        } else {
            None
        };
        for m in self.messages.iter().rev() {
            if let Some(sm) = scope_mid {
                if m.id != sm {
                    continue;
                }
            }
            for tc in &m.tool_calls {
                if tc.status == ToolStatus::PendingApproval {
                    return Some((m.id, tc.id, tc.name.clone(), tc.summary.clone()));
                }
            }
        }
        None
    }

    pub(in crate::app::agent) fn ensure_context_files(&mut self, root: Option<&Path>, show_hidden: bool) {
        let rbuf = root.map(Path::to_path_buf);
        if self.context_cache_root != rbuf || self.context_files_dirty {
            self.context_cache_root = rbuf;
            self.context_files_dirty = false;
            self.context_files_cache.clear();
            if let Some(r) = root {
                collect_workspace_files(r, show_hidden, 0, &mut self.context_files_cache);
                self.context_files_cache
                    .sort_by_key(|p| make_rel(p, root).to_lowercase());
            }
        }
    }

}
