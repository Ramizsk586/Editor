use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::app::agent::types::*;
use crate::app::agent::ui::*;
pub(in crate::app::agent) fn clean_model_path(raw: &str) -> String {
    let mut value = raw.trim();
    for prefix in ["arg value:", "path:", "filepath:", "file:", "value:"] {
        if value
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        {
            value = value[prefix.len()..].trim();
            break;
        }
    }
    loop {
        let trimmed = value.trim();
        if trimmed.len() >= 2 {
            let first = trimmed.chars().next().unwrap();
            let last = trimmed.chars().last().unwrap();
            if (first == '"' && last == '"')
                || (first == '\'' && last == '\'')
                || (first == '`' && last == '`')
            {
                value = &trimmed[first.len_utf8()..trimmed.len() - last.len_utf8()];
                continue;
            }
        }
        return trimmed.to_string();
    }
}

pub(in crate::app::agent) fn is_readonly_tool(name: &str) -> bool {
    matches!(
        name,
        "read_file"
            | "read_file_range"
            | "read_currently_open_file"
            | "ls"
            | "grep_search"
            | "file_glob_search"
            | "view_diff"
            | "todo_update"
    )
}

pub(in crate::app::agent) fn is_tool_allowed_in_mode(name: &str, mode: AgentMode) -> bool {
    match mode {
        AgentMode::Chat => false,
        AgentMode::Plan => is_readonly_tool(name),
        AgentMode::Agent => true,
    }
}

pub(in crate::app::agent) fn normalize_path_with_ancestor(target: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(target) {
        return canon;
    }
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = target;
    loop {
        if let Ok(canon) = fs::canonicalize(cur) {
            let mut out = canon;
            for part in missing.into_iter().rev() {
                if part == ".." {
                    out.pop();
                } else if part != "." {
                    out.push(part);
                }
            }
            return out;
        }
        let Some(name) = cur.file_name() else {
            break;
        };
        missing.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            break;
        };
        if parent == cur {
            break;
        }
        cur = parent;
    }
    let mut out = PathBuf::new();
    for comp in target.components() {
        match comp {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub(in crate::app::agent) fn is_within_workspace(target: &Path, root: &Path) -> bool {
    let canon_root = normalize_path_with_ancestor(root);
    let canon_target = normalize_path_with_ancestor(target);
    canon_target.starts_with(&canon_root)
}

pub(in crate::app::agent) fn resolve_path(raw: &str, root: Option<&Path>) -> PathBuf {
    let p = PathBuf::from(raw.trim().trim_matches('"'));
    if p.is_absolute() {
        p
    } else if let Some(r) = root {
        r.join(p)
    } else {
        p
    }
}

pub(in crate::app::agent) fn make_rel(path: &Path, root: Option<&Path>) -> String {
    if let Some(r) = root {
        if let Ok(rel) = path.strip_prefix(r) {
            return rel.to_string_lossy().replace('\\', "/");
        }
    }
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

pub(in crate::app::agent) fn describe_tool_call(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
) -> (String, Option<PathBuf>) {
    let path_str = args
        .get("path")
        .or_else(|| args.get("filepath"))
        .or_else(|| args.get("file"))
        .cloned();
    let target = path_str.as_deref().map(|p| resolve_path(p, root));
    let summary = match name {
        "read_file"
        | "read_file_range"
        | "create_new_file"
        | "create_folder"
        | "delete_file"
        | "delete_folder"
        | "edit_existing_file"
        | "single_find_and_replace" => target
            .as_deref()
            .map(|p| make_rel(p, root))
            .unwrap_or_else(|| "(no path)".to_string()),
        "rename_path" => {
            let o = args.get("old_path").map(String::as_str).unwrap_or("");
            let n = args.get("new_path").map(String::as_str).unwrap_or("");
            format!("{o} -> {n}")
        }
        "ls" => path_str.unwrap_or_else(|| ".".to_string()),
        "grep_search" => format!(
            "\"{}\"",
            args.get("query").map(String::as_str).unwrap_or("")
        ),
        "file_glob_search" => args.get("pattern").cloned().unwrap_or_default(),
        "run_terminal_command" => {
            clip_chars(args.get("command").map(String::as_str).unwrap_or(""), 48)
        }
        "view_diff" => "git diff".to_string(),
        "todo_update" => "update todo list".to_string(),
        "read_currently_open_file" => "active editor file".to_string(),
        _ => String::new(),
    };
    (summary, target)
}

