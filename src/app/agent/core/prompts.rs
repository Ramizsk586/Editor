use crate::app::ai::{
    AiConfig, AiModel,
};
use crate::app::window::fuzzy_score;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::app::agent::types::*;
use crate::app::agent::tools::*;
use crate::app::agent::ui::*;
pub(in crate::app::agent) fn parse_todo_block(text: &str) -> Option<Vec<(String, bool)>> {
    let start = text.find("```todo")? + "```todo".len();
    let rest = &text[start..];
    let end = rest.find("```")?;
    let items: Vec<_> = rest[..end]
        .lines()
        .filter_map(|line| {
            let line = line.trim().trim_start_matches(['-', '*', ' ']).trim();
            if let Some(task) = line.strip_prefix("[ ]") {
                Some((task.trim().to_string(), false))
            } else if let Some(task) = line
                .strip_prefix("[x]")
                .or_else(|| line.strip_prefix("[X]"))
            {
                Some((task.trim().to_string(), true))
            } else {
                None
            }
        })
        .filter(|(task, _)| !task.is_empty())
        .collect();
    Some(items)
}

pub(in crate::app::agent) fn build_system_prompt(
    mode: AgentMode,
    root: Option<&Path>,
    active_file: Option<&Path>,
    show_hidden: bool,
    use_native_tools: bool,
) -> String {
    let ws = root
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(no folder open)".to_string());
    let af = active_file
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(none)".to_string());
    let workspace_tree = root
        .map(|r| format_workspace_tree(r, show_hidden))
        .unwrap_or_else(|| "(no folder open)".to_string());

    let mode_rules = match mode {
        AgentMode::Chat => {
            "You are in Chat mode. Answer concisely and clearly. Use fenced code blocks with language tags (e.g. ```python). No tools are enabled in this mode."
        }
        AgentMode::Plan => {
            "You are in Plan mode. Inspect the codebase using read-only tools and formulate a clear plan. Do NOT modify files or run commands."
        }
        AgentMode::Agent => {
            "You are in Agent mode inside a code editor. Inspect before editing, prefer single_find_and_replace for targeted edits and create_new_file/edit_existing_file for new or full-file rewrites, and call your tools directly to create files, create folders, edit code, delete items, and run commands instead of asking the user to do them manually. Never guess file contents or claim an action succeeded if a tool returned an error. The terminal runs Windows cmd.exe, not bash."
        }
    };

    let tool_spec = if mode == AgentMode::Chat || use_native_tools {
        ""
    } else {
        r#"

<tool_use_instructions>
To call a tool, output a ```tool code block in EXACTLY this format:
```tool
TOOL_NAME: create_folder
BEGIN_ARG: path
Hello
END_ARG
```
Rules:
1. Only call ONE tool per block. Put tool blocks at the end of your response and stop.
2. Paths may be relative to the workspace root.
3. Tools & arguments:
   - read_file: path
   - read_file_range: path, start_line, end_line
   - read_currently_open_file: (no args)
   - ls: path (optional)
   - grep_search: query, path (optional)
   - file_glob_search: pattern
   - view_diff: (no args)
   - create_new_file: path, contents
   - create_folder: path
   - delete_file: path
   - delete_folder: path
   - rename_path: old_path, new_path
   - single_find_and_replace: path, old_string, new_string
   - edit_existing_file: path, contents
   - run_terminal_command: command
4. Never guess file contents — use read_file or grep_search first.
5. Include every required argument. Never put markdown fences around text inside BEGIN_ARG/END_ARG.
</tool_use_instructions>"#
    };

    format!(
        "You are an expert AI coding assistant.\nWorkspace: {ws}\nActive file: {af}\n\nWorkspace structure (partial, use tools to inspect more):\n{workspace_tree}\n\n{mode_rules}{tool_spec}"
    )
}

pub(in crate::app::agent) fn build_tool_schemas(mode: AgentMode) -> Vec<Value> {
    let fn_def = |name: &str, desc: &str, props: Value, required: Vec<&str>| {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": desc,
                "parameters": {
                    "type": "object",
                    "properties": props,
                    "required": required,
                }
            }
        })
    };
    let mut tools = vec![
        fn_def(
            "todo_update",
            "Create or replace the visible To Do list for the current request. Always call this tool when the user asks for tasks, a plan, or work that has multiple steps. Pass every task and its current completion state.",
            json!({ "items": { "type": "array", "items": { "type": "object", "properties": { "task": { "type": "string" }, "done": { "type": "boolean" } }, "required": ["task", "done"] } } }),
            vec!["items"],
        ),
        fn_def(
            "read_file",
            "Read the full contents of a file in the workspace.",
            json!({ "path": { "type": "string", "description": "File path relative to workspace or absolute" } }),
            vec!["path"],
        ),
        fn_def(
            "read_file_range",
            "Read a range of lines from a file.",
            json!({
                "path": { "type": "string" },
                "start_line": { "type": "integer" },
                "end_line": { "type": "integer" }
            }),
            vec!["path", "start_line", "end_line"],
        ),
        fn_def(
            "read_currently_open_file",
            "Read the file currently active in the editor.",
            json!({}),
            vec![],
        ),
        fn_def(
            "ls",
            "List entries in a directory.",
            json!({ "path": { "type": "string", "description": "Directory path (defaults to workspace root)" } }),
            vec![],
        ),
        fn_def(
            "grep_search",
            "Search for text across files in the workspace.",
            json!({
                "query": { "type": "string" },
                "path": { "type": "string", "description": "Optional directory to scope search" }
            }),
            vec!["query"],
        ),
        fn_def(
            "file_glob_search",
            "Find files matching a glob or substring pattern.",
            json!({ "pattern": { "type": "string" } }),
            vec!["pattern"],
        ),
        fn_def(
            "view_diff",
            "Show unstaged git diff in the workspace.",
            json!({}),
            vec![],
        ),
    ];
    if mode == AgentMode::Agent {
        tools.extend([
            fn_def(
                "create_folder",
                "Create a folder (including missing parent folders).",
                json!({ "path": { "type": "string", "description": "Folder path relative to workspace or absolute" } }),
                vec!["path"],
            ),
            fn_def(
                "create_new_file",
                "Create a new file with the given contents (overwrites if it exists).",
                json!({
                    "path": { "type": "string" },
                    "contents": { "type": "string" }
                }),
                vec!["path", "contents"],
            ),
            fn_def(
                "edit_existing_file",
                "Replace the full contents of an existing file.",
                json!({
                    "path": { "type": "string" },
                    "contents": { "type": "string" }
                }),
                vec!["path", "contents"],
            ),
            fn_def(
                "single_find_and_replace",
                "Replace one exact occurrence of old_string with new_string in a file.",
                json!({
                    "path": { "type": "string" },
                    "old_string": { "type": "string" },
                    "new_string": { "type": "string" }
                }),
                vec!["path", "old_string", "new_string"],
            ),
            fn_def(
                "delete_file",
                "Delete a file from disk.",
                json!({ "path": { "type": "string" } }),
                vec!["path"],
            ),
            fn_def(
                "delete_folder",
                "Recursively delete a folder from disk.",
                json!({ "path": { "type": "string" } }),
                vec!["path"],
            ),
            fn_def(
                "rename_path",
                "Rename or move a file or folder.",
                json!({
                    "old_path": { "type": "string" },
                    "new_path": { "type": "string" }
                }),
                vec!["old_path", "new_path"],
            ),
            fn_def(
                "run_terminal_command",
                "Run a shell command in the workspace using Windows cmd.exe.",
                json!({ "command": { "type": "string" } }),
                vec!["command"],
            ),
        ]);
    }
    tools
}

pub(in crate::app::agent) fn parse_json_args_map(args_json: &str) -> HashMap<String, String> {
    parse_json_args_map_strict(args_json).0
}

pub(in crate::app::agent) fn parse_json_args_map_strict(args_json: &str) -> (HashMap<String, String>, Option<String>) {
    let mut map = HashMap::new();
    let trimmed = args_json.trim();
    if trimmed.is_empty() {
        return (map, None);
    }
    let val = match serde_json::from_str::<Value>(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return (
                map,
                Some(format!(
                    "Invalid JSON arguments ({e}). Retry the tool call with valid JSON."
                )),
            );
        }
    };
    if let Some(obj) = val.as_object() {
        for (k, v) in obj {
            let s = match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            map.insert(k.clone(), s);
        }
    }
    (map, None)
}

pub(in crate::app::agent) fn model_cache_key(model: &AiModel) -> String {
    format!("{}::{}", model.provider, model.model)
}

pub(in crate::app::agent) fn make_session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("editor-{nanos:x}-{seq:x}")
}

pub(in crate::app::agent) fn estimated_model_context_tokens(model_name: &str) -> usize {
    let m = model_name.to_lowercase();
    if m.contains("gemini") || m.contains("1m") {
        200_000
    } else if m.contains("claude") || m.contains("sonnet") || m.contains("opus") || m.contains("haiku") {
        200_000
    } else if m.contains("gpt-4o") || m.contains("gpt-4.1") || m.contains("gpt-5") || m.contains("o3") || m.contains("o4") || m.contains("o1") {
        128_000
    } else if m.contains("deepseek") || m.contains("qwen") || m.contains("llama-3.3") || m.contains("llama-3.1") || m.contains("mistral") {
        64_000
    } else {
        EST_CONTEXT_TOKENS
    }
}

pub(in crate::app::agent) fn classify_tool_approval(
    name: &str,
    args: &HashMap<String, String>,
    target_path: Option<&Path>,
    ac: &AgentContext<'_>,
    auto_approve_edits: bool,
) -> bool {
    if name == "run_terminal_command" && ac.confirm_shell_cmds {
        return true;
    }
    if name == "delete_folder" && ac.confirm_recursive_delete {
        return true;
    }
    if ac.workspace_sandbox {
        if let Some(r) = ac.root {
            if let Some(tp) = target_path {
                if !is_within_workspace(tp, r) {
                    return true;
                }
            }
            if name == "rename_path" {
                for key in ["old_path", "new_path"] {
                    if let Some(raw) = args.get(key) {
                        if !is_within_workspace(&resolve_path(raw, Some(r)), r) {
                            return true;
                        }
                    }
                }
            }
        }
    }
    if is_readonly_tool(name) {
        false
    } else {
        !auto_approve_edits
    }
}

pub(in crate::app::agent) fn inspect_tool_target(name: &str, target_path: Option<&Path>) -> (bool, bool) {
    if matches!(name, "create_folder" | "delete_folder" | "ls") {
        return (true, target_path.is_some_and(|p| p.exists()));
    }
    match target_path {
        Some(p) => match fs::metadata(p) {
            Ok(md) => (md.is_dir(), true),
            Err(_) => (false, false),
        },
        None => (false, false),
    }
}

pub(in crate::app::agent) struct PendingRiskSummary {
    pub(in crate::app::agent) total: usize,
    pub(in crate::app::agent) shell_cmds: usize,
    pub(in crate::app::agent) folder_deletes: usize,
    pub(in crate::app::agent) file_edits: usize,
    pub(in crate::app::agent) outside_ws: usize,
}

impl PendingRiskSummary {
    pub(in crate::app::agent) fn summary_text(&self) -> String {
        let mut parts = Vec::new();
        if self.shell_cmds > 0 {
            parts.push(format!(
                "{} shell cmd{}",
                self.shell_cmds,
                if self.shell_cmds == 1 { "" } else { "s" }
            ));
        }
        if self.folder_deletes > 0 {
            parts.push(format!(
                "{} folder del{}",
                self.folder_deletes,
                if self.folder_deletes == 1 { "" } else { "s" }
            ));
        }
        if self.file_edits > 0 {
            parts.push(format!(
                "{} file edit{}",
                self.file_edits,
                if self.file_edits == 1 { "" } else { "s" }
            ));
        }
        if self.outside_ws > 0 {
            parts.push(format!("{} outside ws", self.outside_ws));
        }
        if parts.is_empty() {
            format!("{} awaiting approval", self.total)
        } else {
            format!("{} awaiting: {}", self.total, parts.join(", "))
        }
    }
}

pub(in crate::app::agent) fn summarize_pending_risks(tools: &[ToolCallItem], root: Option<&Path>) -> PendingRiskSummary {
    let mut s = PendingRiskSummary {
        total: 0,
        shell_cmds: 0,
        folder_deletes: 0,
        file_edits: 0,
        outside_ws: 0,
    };
    for tc in tools {
        if tc.status != ToolStatus::PendingApproval {
            continue;
        }
        s.total += 1;
        match tc.name.as_str() {
            "run_terminal_command" => s.shell_cmds += 1,
            "delete_folder" => s.folder_deletes += 1,
            n if !is_readonly_tool(n) => s.file_edits += 1,
            _ => {}
        }
        if let Some(r) = root {
            let mut out = false;
            if let Some(tp) = &tc.target_path {
                out |= !is_within_workspace(tp, r);
            }
            if tc.name == "rename_path" {
                for key in ["old_path", "new_path"] {
                    if let Some(raw) = tc.args.get(key) {
                        out |= !is_within_workspace(&resolve_path(raw, Some(r)), r);
                    }
                }
            }
            if out {
                s.outside_ws += 1;
            }
        }
    }
    s
}

pub(in crate::app::agent) enum SlashView {
    Commands,
    Modes,
    Models,
}

pub(in crate::app::agent) enum SlashAction {
    Fill(String),
    SetMode(AgentMode),
    SetModel(usize),
}

pub(in crate::app::agent) struct SlashItem {
    pub(in crate::app::agent) title: String,
    pub(in crate::app::agent) desc: String,
    pub(in crate::app::agent) is_active: bool,
    pub(in crate::app::agent) action: SlashAction,
}

pub(in crate::app::agent) fn expand_slash_prompt(cmd: &str) -> Option<&'static str> {
    match cmd {
        "/fix" => Some("Fix all errors and issues in the currently open file."),
        "/explain" => Some("Explain what the currently open file does step by step."),
        "/refactor" => Some(
            "Refactor the currently open file for clarity and maintainability without changing behavior.",
        ),
        "/test" => Some(
            "Write unit tests covering the main functions and edge cases in the currently open file.",
        ),
        "/review" => Some(
            "Review the currently open file for bugs, edge cases, and potential improvements.",
        ),
        _ => None,
    }
}

pub(in crate::app::agent) fn slash_candidates(draft: &str, ai_config: &AiConfig) -> (SlashView, Vec<SlashItem>) {
    let trimmed = draft.trim_start();
    let low = trimmed.to_lowercase();
    if let Some(rest) = low.strip_prefix("/agent ") {
        let f = rest.trim().to_string();
        let mut items = Vec::new();
        for m in [AgentMode::Chat, AgentMode::Plan, AgentMode::Agent] {
            if f.is_empty() || m.label().to_lowercase().contains(&f) {
                items.push(SlashItem {
                    title: m.label().to_string(),
                    desc: m.description().to_string(),
                    is_active: false,
                    action: SlashAction::SetMode(m),
                });
            }
        }
        return (SlashView::Modes, items);
    }
    if let Some(rest) = low.strip_prefix("/model ") {
        let f = rest.trim().to_string();
        let mut items = Vec::new();
        for (idx, m) in ai_config.models.iter().enumerate() {
            let short = short_model_name(&m.model);
            if f.is_empty()
                || m.model.to_lowercase().contains(&f)
                || m.provider.to_lowercase().contains(&f)
            {
                items.push(SlashItem {
                    title: short,
                    desc: m.provider.clone(),
                    is_active: ai_config.active_idx == Some(idx),
                    action: SlashAction::SetModel(idx),
                });
            }
        }
        return (SlashView::Models, items);
    }
    let query = low.trim();
    let all = [
        ("/agent", "Switch mode (Chat / Plan / Agent)", "/agent "),
        ("/model", "Choose AI model", "/model "),
        ("/new", "Start a new chat", "/new"),
        ("/compress", "Compact chat history", "/compress"),
        ("/clear", "Clear chat history", "/clear"),
        ("/help", "Show available commands", "/help"),
        ("/fix", "Fix errors in active file", "/fix"),
        ("/explain", "Explain active file", "/explain"),
        ("/refactor", "Refactor active file", "/refactor"),
        ("/test", "Write unit tests for active file", "/test"),
        ("/review", "Review code for bugs", "/review"),
        ("/enable allow mode", "Auto-approve edits", "/enable allow mode"),
        ("/disable allow mode", "Ask before edits", "/disable allow mode"),
    ];
    let q_no_slash = query.strip_prefix('/').unwrap_or(query);
    let mut scored = Vec::new();
    for (cmd, desc, fill) in all {
        if q_no_slash.is_empty() {
            scored.push((1000, SlashItem {
                title: cmd.to_string(),
                desc: desc.to_string(),
                is_active: false,
                action: SlashAction::Fill(fill.to_string()),
            }));
        } else if let Some(mut sc) = fuzzy_score(cmd, query) {
            if cmd.starts_with(query) {
                sc += 100;
            }
            scored.push((sc, SlashItem {
                title: cmd.to_string(),
                desc: desc.to_string(),
                is_active: false,
                action: SlashAction::Fill(fill.to_string()),
            }));
        }
    }
    if !q_no_slash.is_empty() {
        scored.sort_by(|a, b| b.0.cmp(&a.0));
    }
    (
        SlashView::Commands,
        scored.into_iter().map(|(_, it)| it).collect(),
    )
}

pub(in crate::app::agent) fn format_workspace_tree(root: &Path, show_hidden: bool) -> String {
    fn visit(dir: &Path, root: &Path, depth: usize, show_hidden: bool, out: &mut Vec<String>) {
        if depth >= 4 || out.len() >= 160 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
        for entry in entries {
            if out.len() >= 160 {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(
                name.as_str(),
                ".git" | "target" | "node_modules" | "__pycache__" | ".venv" | "dist"
            ) || (!show_hidden && name.starts_with('.'))
            {
                continue;
            }
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let is_dir = path.is_dir();
            out.push(format!(
                "{}{} {}",
                "  ".repeat(depth),
                if is_dir { "[dir]" } else { "[file]" },
                rel
            ));
            if is_dir {
                visit(&path, root, depth + 1, show_hidden, out);
            }
        }
    }

    let mut lines = Vec::new();
    visit(root, root, 0, show_hidden, &mut lines);
    if lines.is_empty() {
        "(empty or unreadable workspace)".to_string()
    } else {
        lines.join("\n")
    }
}

