use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

use crate::app::agent::core::*;
use crate::app::agent::tools::*;
/// Parses Continue-style ```` ```tool ... ``` ```` blocks out of the assistant response.
/// Handles nested markdown fences inside `contents:` so blocks are never truncated early.
pub(in crate::app::agent) fn extract_tool_calls(raw: &str) -> (String, Vec<(String, HashMap<String, String>)>) {
    let (without_xml, mut calls) = extract_xml_tool_calls(raw);
    let mut cleaned = String::new();
    let mut rest = without_xml.as_str();

    while let Some(start) = rest.find("```tool") {
        let after_marker = &rest[start + 7..];
        let Some(nl) = after_marker.find('\n') else {
            break;
        };
        let header_tail = after_marker[..nl].trim();
        if !header_tail.is_empty() && header_tail != "call" {
            // Not a tool block (e.g. ```toml)
            cleaned.push_str(&rest[..start + 7 + nl + 1]);
            rest = &after_marker[nl + 1..];
            continue;
        }
        cleaned.push_str(&rest[..start]);
        let body_start = &after_marker[nl + 1..];

        // Track nested code fences so e.g. ```python inside contents doesn't close the tool block
        let mut depth: i32 = 0;
        let mut close_byte: Option<usize> = None;
        let mut offset = 0usize;
        for line in body_start.split_inclusive('\n') {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                if trimmed == "```" {
                    if depth == 0 {
                        close_byte = Some(offset);
                        break;
                    } else {
                        depth -= 1;
                    }
                } else {
                    depth += 1;
                }
            }
            offset += line.len();
        }
        let end = close_byte.unwrap_or(body_start.len());
        let block = &body_start[..end];
        if let Some(parsed) = parse_tool_block(block) {
            calls.push(parsed);
        }
        if let Some(cb) = close_byte {
            let after_close = &body_start[cb..];
            let skip = after_close
                .find('\n')
                .map(|i| i + 1)
                .unwrap_or(after_close.len());
            rest = &after_close[skip..];
        } else {
            rest = "";
            break;
        }
    }
    cleaned.push_str(rest);
    (cleaned.trim().to_string(), calls)
}

pub(in crate::app::agent) fn extract_xml_tool_calls(raw: &str) -> (String, Vec<(String, HashMap<String, String>)>) {
    let mut cleaned = String::new();
    let mut calls = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find("<tool_call>") {
        let after_open = &rest[start + "<tool_call>".len()..];
        let Some(end) = after_open.find("</tool_call>") else {
            cleaned.push_str(rest);
            return (cleaned, calls);
        };
        cleaned.push_str(&rest[..start]);
        let body = &after_open[..end];
        if let Some(call) = parse_xml_tool_call(body) {
            calls.push(call);
        } else {
            cleaned
                .push_str(&rest[start..start + "<tool_call>".len() + end + "</tool_call>".len()]);
        }
        rest = &after_open[end + "</tool_call>".len()..];
    }
    cleaned.push_str(rest);
    (cleaned, calls)
}

pub(in crate::app::agent) fn parse_xml_tool_call(body: &str) -> Option<(String, HashMap<String, String>)> {
    let mut name = None;
    let mut args = HashMap::new();
    let leading = body.trim_start();
    let name_end = leading.find('<').unwrap_or(leading.len());
    let bare_name = leading[..name_end].trim();
    if is_known_tool(bare_name) {
        name = Some(bare_name.to_string());
    }
    let mut rest = &leading[name_end..];
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        let Some(tag_end) = rest.find('>') else { break };
        let tag = rest[..tag_end].trim();
        rest = &rest[tag_end + 1..];
        if let Some(tool_name) = tag.strip_prefix("function=") {
            let tool_name = tool_name.trim().trim_end_matches('/').trim();
            if is_known_tool(tool_name) {
                name = Some(tool_name.to_string());
            }
        } else if let Some(arg_name) = tag.strip_prefix("parameter=") {
            let arg_name = arg_name.trim().trim_end_matches('/').trim();
            let close = format!("</parameter>");
            if let Some(value_end) = rest.find(&close) {
                args.insert(arg_name.to_string(), rest[..value_end].trim().to_string());
                rest = &rest[value_end + close.len()..];
            }
        } else if tag == "arg_key" {
            if let Some(key_end) = rest.find("</arg_key>") {
                let arg_name = rest[..key_end].trim().to_string();
                rest = rest[key_end + "</arg_key>".len()..].trim_start();
                if let Some(value_start) = rest.strip_prefix("<arg_value>") {
                    if let Some(value_end) = value_start.find("</arg_value>") {
                        args.insert(arg_name, value_start[..value_end].trim().to_string());
                        rest = &value_start[value_end + "</arg_value>".len()..];
                    }
                }
            }
        } else if matches!(
            tag,
            "path"
                | "filepath"
                | "file"
                | "contents"
                | "content"
                | "old_path"
                | "new_path"
                | "query"
                | "pattern"
                | "command"
                | "old_string"
                | "new_string"
                | "start_line"
                | "end_line"
        ) {
            let close = format!("</{tag}>");
            if let Some(value_end) = rest.find(&close) {
                args.insert(tag.to_string(), rest[..value_end].trim().to_string());
                rest = &rest[value_end + close.len()..];
            }
        } else if tag == "arg_value" {
            if let Some(value_end) = rest.find("</arg_value>") {
                args.insert(
                    "arg value".to_string(),
                    rest[..value_end].trim().to_string(),
                );
                rest = &rest[value_end + "</arg_value>".len()..];
            }
        }
    }
    name.map(|name| (name, args))
}

pub(in crate::app::agent) fn strip_inner_code_fence(s: &str) -> String {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let after_lang = rest.split_once('\n').map(|(_, r)| r).unwrap_or(rest);
        after_lang
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(after_lang)
            .trim_end()
            .to_string()
    } else {
        s.to_string()
    }
}

pub(in crate::app::agent) fn parse_tool_block(block: &str) -> Option<(String, HashMap<String, String>)> {
    let trimmed_block = block.trim();
    if trimmed_block.starts_with('{') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed_block) {
            if let Some(n) = v
                .get("name")
                .or_else(|| v.get("tool"))
                .or_else(|| v.get("function").and_then(|f| f.get("name")))
                .and_then(|x| x.as_str())
            {
                let mut args = HashMap::new();
                let arg_obj = v
                    .get("arguments")
                    .or_else(|| v.get("args"))
                    .or_else(|| v.get("parameters"))
                    .or_else(|| v.get("function").and_then(|f| f.get("arguments")));
                if let Some(obj) = arg_obj.and_then(|a| a.as_object()) {
                    for (k, val) in obj {
                        let s = val
                            .as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| val.to_string());
                        args.insert(k.clone(), s);
                    }
                } else if let Some(s) = arg_obj.and_then(|a| a.as_str()) {
                    args = parse_json_args_map(s);
                }
                if !n.trim().is_empty() {
                    return Some((n.trim().to_string(), args));
                }
            }
        }
    }
    let mut name = String::new();
    let mut args = HashMap::new();
    let mut cur_arg: Option<String> = None;
    let mut cur_val = Vec::new();

    for line in block.lines() {
        let t = line.trim_end_matches('\r');
        let trimmed = t.trim();
        if cur_arg.is_none() {
            if let Some(rest) = trimmed.strip_prefix("TOOL_NAME:") {
                name = rest.trim().to_string();
                continue;
            }
            // Accept the compact format commonly emitted by models, such as
            // `create_folder: path` followed by a BEGIN_ARG block.
            if name.is_empty() {
                if let Some((candidate, _)) = trimmed.split_once(':') {
                    let candidate = candidate.trim();
                    if is_known_tool(candidate) {
                        name = candidate.to_string();
                        continue;
                    }
                }
            }
            if let Some(rest) = trimmed.strip_prefix("BEGIN_ARG:") {
                cur_arg = Some(rest.trim().to_string());
                cur_val.clear();
                continue;
            }
            if name.is_empty() && !trimmed.is_empty() && !trimmed.contains(':') {
                // Loose model format: first bare line is tool name (e.g. `create_new_file`)
                name = trimmed.to_string();
                continue;
            }
            if let Some((k, v)) = t.split_once(':') {
                let key = k.trim();
                if matches!(
                    key,
                    "path"
                        | "filepath"
                        | "file"
                        | "old_path"
                        | "new_path"
                        | "query"
                        | "pattern"
                        | "command"
                        | "old_string"
                        | "new_string"
                        | "start_line"
                        | "end_line"
                ) {
                    args.insert(key.to_string(), v.trim().to_string());
                    continue;
                }
                if matches!(key, "contents" | "content") {
                    cur_arg = Some(key.to_string());
                    cur_val.clear();
                    let first = v.trim();
                    if !first.is_empty() {
                        cur_val.push(first);
                    }
                    continue;
                }
            }
        } else if trimmed == "END_ARG" {
            if let Some(k) = cur_arg.take() {
                let raw_v = cur_val.join("\n");
                let cleaned = if k == "contents" || k == "content" {
                    strip_inner_code_fence(&raw_v)
                } else {
                    raw_v
                };
                args.insert(k, cleaned);
            }
            cur_val.clear();
        } else {
            cur_val.push(t);
        }
    }
    if let Some(k) = cur_arg.take() {
        let raw_v = cur_val.join("\n");
        let cleaned = if k == "contents" || k == "content" {
            strip_inner_code_fence(&raw_v)
        } else {
            raw_v
        };
        args.insert(k, cleaned);
    }
    if name.is_empty() {
        None
    } else {
        Some((name, args))
    }
}

pub(in crate::app::agent) fn is_known_tool(name: &str) -> bool {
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
            | "create_new_file"
            | "create_folder"
            | "delete_file"
            | "delete_folder"
            | "rename_path"
            | "single_find_and_replace"
            | "edit_existing_file"
            | "run_terminal_command"
    )
}

pub(in crate::app::agent) fn validate_tool_call(name: &str, args: &HashMap<String, String>) -> Option<String> {
    if !is_known_tool(name) {
        return Some(format!("Unknown tool `{name}`. No changes were made."));
    }
    let has_value = |key: &str| args.get(key).is_some_and(|v| !v.trim().is_empty());
    let has_path = has_value("path") || has_value("filepath") || has_value("file");
    let missing = match name {
        "read_file" | "create_folder" | "delete_file" | "delete_folder" => {
            (!has_path).then_some("path")
        }
        "read_file_range" => {
            if !has_path {
                Some("path")
            } else if !has_value("start_line") {
                Some("start_line")
            } else if !has_value("end_line") {
                Some("end_line")
            } else {
                None
            }
        }
        "grep_search" => {
            if !has_value("query") {
                Some("query")
            } else {
                None
            }
        }
        "file_glob_search" => {
            if !has_value("pattern") {
                Some("pattern")
            } else {
                None
            }
        }
        "create_new_file" | "edit_existing_file" => {
            if !has_path {
                Some("path")
            } else if !args.contains_key("contents") && !args.contains_key("content") {
                Some("contents")
            } else {
                None
            }
        }
        "rename_path" => {
            if !has_value("old_path") {
                Some("old_path")
            } else if !has_value("new_path") {
                Some("new_path")
            } else {
                None
            }
        }
        "single_find_and_replace" => {
            if !has_path {
                Some("path")
            } else if !args.contains_key("old_string") {
                Some("old_string")
            } else if !args.contains_key("new_string") {
                Some("new_string")
            } else {
                None
            }
        }
        "run_terminal_command" => {
            if !has_value("command") {
                Some("command")
            } else {
                None
            }
        }
        "todo_update" => {
            if !has_value("items") {
                Some("items")
            } else {
                None
            }
        }
        _ => None,
    };
    missing.map(|arg| format!("Tool `{name}` needs `{arg}`. No changes were made. Retry the call with all required arguments."))
}

pub(in crate::app::agent) fn normalize_tool_args(name: &str, args: &mut HashMap<String, String>) {
    if let (Some(key), Some(value)) = (args.get("arg_key").cloned(), args.get("arg_value").cloned())
    {
        let key = key
            .trim()
            .trim_matches(|ch| matches!(ch, '<' | '>' | '"' | '\''))
            .to_lowercase();
        if matches!(
            key.as_str(),
            "path" | "filepath" | "file" | "contents" | "content" | "command"
        ) {
            args.entry(key).or_insert(value);
        }
    }
    for key in ["path", "filepath", "file", "old_path", "new_path"] {
        if let Some(value) = args.get(key).cloned() {
            args.insert(key.to_string(), clean_model_path(&value));
        }
    }
    if !args.contains_key("path") {
        if let Some(value) = args.get("filepath").or_else(|| args.get("file")).cloned() {
            args.insert("path".to_string(), clean_model_path(&value));
        }
    }
    if !args.contains_key("path")
        && matches!(
            name,
            "read_file"
                | "read_file_range"
                | "create_new_file"
                | "edit_existing_file"
                | "create_folder"
                | "delete_file"
                | "delete_folder"
                | "single_find_and_replace"
        )
    {
        if let Some(value) = args
            .get("arg value")
            .or_else(|| args.get("arg_value"))
            .or_else(|| args.get("value"))
            .cloned()
        {
            args.insert("path".to_string(), clean_model_path(&value));
        }
    }
    let path_tool = matches!(
        name,
        "read_file"
            | "read_file_range"
            | "create_new_file"
            | "edit_existing_file"
            | "create_folder"
            | "delete_file"
            | "delete_folder"
            | "single_find_and_replace"
    );
    if path_tool && !args.get("path").is_some_and(|v| !v.trim().is_empty()) {
        let candidate = args.iter().find_map(|(key, value)| {
            let cleaned = clean_model_path(value);
            let path_like = Path::new(&cleaned).extension().is_some()
                || cleaned.contains('/')
                || cleaned.contains('\\');
            (path_like && !matches!(key.as_str(), "contents" | "content" | "command"))
                .then_some(cleaned)
        });
        if let Some(candidate) = candidate {
            args.insert("path".to_string(), candidate);
        }
    }
    if matches!(name, "create_new_file" | "edit_existing_file")
        && !args.contains_key("contents")
        && !args.contains_key("content")
    {
        if let Some((_, value)) = args.iter().find(|(key, value)| {
            !matches!(
                key.as_str(),
                "path" | "filepath" | "file" | "arg value" | "arg_value"
            ) && !value.trim().is_empty()
        }) {
            args.insert("contents".to_string(), value.clone());
        }
    }
}

