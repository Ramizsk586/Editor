use crate::app::editor::python::silent_command;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::app::agent::types::*;
use crate::app::agent::tools::*;
use crate::app::agent::ui::*;

thread_local! {
    static PENDING_FILE_PROPOSAL: std::cell::RefCell<Option<PendingFileProposal>> =
        const { std::cell::RefCell::new(None) };
}
pub(in crate::app::agent) fn execute_tool(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
    active_file: Option<&Path>,
    active_content: Option<&str>,
    show_hidden: bool,
    workspace_sandbox: bool,
    cancel: &Arc<AtomicBool>,
) -> (bool, String, Option<ToolUndoInfo>, Option<PathBuf>, Option<PendingFileProposal>) {
    PENDING_FILE_PROPOSAL.with(|c| *c.borrow_mut() = None);
    let (ok, out, undo, reload) = execute_tool_inner(
        name,
        args,
        root,
        active_file,
        active_content,
        show_hidden,
        workspace_sandbox,
        cancel,
    );
    let prop = PENDING_FILE_PROPOSAL.with(|c| c.borrow_mut().take());
    (ok, out, undo, reload, prop)
}

pub(in crate::app::agent) fn execute_tool_inner(
    name: &str,
    args: &HashMap<String, String>,
    root: Option<&Path>,
    active_file: Option<&Path>,
    active_content: Option<&str>,
    show_hidden: bool,
    workspace_sandbox: bool,
    cancel: &Arc<AtomicBool>,
) -> (bool, String, Option<ToolUndoInfo>, Option<PathBuf>) {
    if workspace_sandbox {
        if let Some(r) = root {
            let check_key = |k: &str| {
                if let Some(raw) = args.get(k) {
                    let p = resolve_path(raw, Some(r));
                    if !is_within_workspace(&p, r) {
                        return Some(format!(
                            "Blocked by Strict Workspace Sandbox: `{}` is outside the workspace.",
                            raw.trim()
                        ));
                    }
                }
                None
            };
            if matches!(
                name,
                "read_file"
                    | "read_file_range"
                    | "create_new_file"
                    | "edit_existing_file"
                    | "single_find_and_replace"
                    | "create_folder"
                    | "delete_file"
                    | "delete_folder"
                    | "grep_search"
                    | "ls"
            ) {
                if let Some(err) = check_key("path")
                    .or_else(|| check_key("filepath"))
                    .or_else(|| check_key("file"))
                {
                    return (false, err, None, None);
                }
            }
            if name == "rename_path" {
                if let Some(err) = check_key("old_path").or_else(|| check_key("new_path")) {
                    return (false, err, None, None);
                }
            }
        }
    }
    match name {
        "todo_update" => {
            let Some(raw) = args.get("items") else {
                return (false, "Missing `items` argument.".to_string(), None, None);
            };
            let Ok(values) = serde_json::from_str::<Vec<Value>>(raw) else {
                return (
                    false,
                    "`items` must be an array of task objects.".to_string(),
                    None,
                    None,
                );
            };
            let items: Vec<(String, bool)> = values
                .into_iter()
                .filter_map(|value| {
                    let task = value.get("task")?.as_str()?.trim();
                    if task.is_empty() {
                        return None;
                    }
                    Some((
                        task.to_string(),
                        value.get("done").and_then(Value::as_bool).unwrap_or(false),
                    ))
                })
                .collect();
            match serde_json::to_string(&items) {
                Ok(json) => (true, format!("TODO_ITEMS:{json}"), None, None),
                Err(e) => (
                    false,
                    format!("Could not encode todo items: {e}"),
                    None,
                    None,
                ),
            }
        }
        "read_currently_open_file" => match (active_file, active_content) {
            (Some(p), Some(c)) => (
                true,
                format!(
                    "File `{}`:\n{}",
                    make_rel(p, root),
                    clip_chars(c, MAX_TOOL_OUTPUT_CHARS)
                ),
                None,
                None,
            ),
            _ => (false, "No file is currently open.".to_string(), None, None),
        },
        "read_file" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            match fs::read_to_string(&path) {
                Ok(txt) => (true, clip_chars(&txt, MAX_TOOL_OUTPUT_CHARS), None, None),
                Err(e) => (
                    false,
                    format!("Failed to read {}: {e}", path.display()),
                    None,
                    None,
                ),
            }
        }
        "read_file_range" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let start: usize = args
                .get("start_line")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(1)
                .max(1);
            let end: usize = args
                .get("end_line")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(start.saturating_add(100));
            let path = resolve_path(p_raw, root);
            match fs::read_to_string(&path) {
                Ok(txt) => {
                    let lines: Vec<String> = txt
                        .lines()
                        .enumerate()
                        .filter(|(i, _)| i + 1 >= start && i + 1 <= end)
                        .map(|(i, l)| format!("{}: {l}", i + 1))
                        .collect();
                    (
                        true,
                        clip_chars(&lines.join("\n"), MAX_TOOL_OUTPUT_CHARS),
                        None,
                        None,
                    )
                }
                Err(e) => (
                    false,
                    format!("Failed to read {}: {e}", path.display()),
                    None,
                    None,
                ),
            }
        }
        "ls" => {
            let dir = args
                .get("path")
                .map(|p| resolve_path(p, root))
                .or_else(|| root.map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("."));
            match fs::read_dir(&dir) {
                Ok(entries) => {
                    let mut out: Vec<String> = entries
                        .filter_map(|e| e.ok())
                        .filter_map(|e| {
                            let n = e.file_name().to_string_lossy().to_string();
                            if !show_hidden && n.starts_with('.') {
                                return None;
                            }
                            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                            Some(if is_dir { format!("{n}/") } else { n })
                        })
                        .collect();
                    out.sort();
                    (true, out.join("\n"), None, None)
                }
                Err(e) => (
                    false,
                    format!("Failed to list {}: {e}", dir.display()),
                    None,
                    None,
                ),
            }
        }
        "grep_search" => {
            let Some(query) = args.get("query") else {
                return (false, "Missing `query` argument.".to_string(), None, None);
            };
            let base = args
                .get("path")
                .map(|p| resolve_path(p, root))
                .or_else(|| root.map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("."));
            let q = query.trim().to_lowercase();
            let mut hits = Vec::new();
            let mut files = Vec::new();
            collect_workspace_files(&base, show_hidden, 0, &mut files);
            for fp in files {
                if hits.len() >= 80 {
                    break;
                }
                if let Ok(txt) = fs::read_to_string(&fp) {
                    let rel = make_rel(&fp, root);
                    for (i, line) in txt.lines().enumerate() {
                        if line.to_lowercase().contains(&q) {
                            hits.push(format!("{rel}:{}: {}", i + 1, clip_chars(line.trim(), 140)));
                            if hits.len() >= 80 {
                                break;
                            }
                        }
                    }
                }
            }
            if hits.is_empty() {
                (true, format!("No matches found for `{query}`."), None, None)
            } else {
                (true, hits.join("\n"), None, None)
            }
        }
        "file_glob_search" => {
            let pattern = args
                .get("pattern")
                .map(|s| s.trim().to_lowercase())
                .unwrap_or_default();
            let base = root.unwrap_or_else(|| Path::new("."));
            let mut files = Vec::new();
            collect_workspace_files(base, show_hidden, 0, &mut files);
            let matches: Vec<String> = files
                .iter()
                .map(|p| make_rel(p, root))
                .filter(|rel| {
                    let low = rel.to_lowercase();
                    if pattern.is_empty() {
                        true
                    } else if pattern.starts_with("*.") {
                        low.ends_with(&pattern[1..])
                    } else {
                        low.contains(pattern.trim_matches('*'))
                    }
                })
                .take(100)
                .collect();
            (
                true,
                if matches.is_empty() {
                    "No matching files found.".to_string()
                } else {
                    matches.join("\n")
                },
                None,
                None,
            )
        }
        "view_diff" => {
            let base = root.unwrap_or_else(|| Path::new("."));
            match silent_command("git")
                .args(["diff", "--no-color"])
                .current_dir(base)
                .output()
            {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if !out.status.success() {
                        let msg = if stderr.to_lowercase().contains("not a git repository") {
                            "Not a git repository (no .git directory found in workspace)."
                                .to_string()
                        } else if !stderr.trim().is_empty() {
                            format!("git diff failed: {}", stderr.trim())
                        } else {
                            format!("git diff exited with status {}.", out.status)
                        };
                        (false, msg, None, None)
                    } else {
                        (
                            true,
                            if stdout.trim().is_empty() {
                                "No unstaged git diff.".to_string()
                            } else {
                                clip_chars(&stdout, MAX_TOOL_OUTPUT_CHARS)
                            },
                            None,
                            None,
                        )
                    }
                }
                Err(e) => (false, format!("Failed to run git diff: {e}"), None, None),
            }
        }
        "create_folder" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            match fs::create_dir_all(&path) {
                Ok(()) => (
                    true,
                    format!("Created folder {}", make_rel(&path, root)),
                    None,
                    Some(path),
                ),
                Err(e) => (false, format!("Failed to create folder: {e}"), None, None),
            }
        }
        "delete_file" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            let prev = fs::read_to_string(&path).ok();
            if prev.is_none() {
                return (false, format!("File not found: {}", make_rel(&path, root)), None, None);
            }
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let rel = make_rel(&path, root);
            PENDING_FILE_PROPOSAL.with(|c| {
                *c.borrow_mut() = Some(PendingFileProposal {
                    path: path.clone(),
                    proposed: None,
                    label: format!("Delete {rel}"),
                    snapshot_mtime: mtime,
                });
            });
            (
                true,
                format!("Proposed deleting {rel} (awaiting review)."),
                prev.map(|p| ToolUndoInfo {
                    path: path.clone(),
                    prev_content: Some(p),
                    undone: false,
                }),
                None,
            )
        }
        "delete_folder" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let path = resolve_path(p_raw, root);
            if let Some(r) = root {
                if !is_within_workspace(&path, r) {
                    return (false, "Refusing to delete folder outside the workspace.".to_string(), None, None);
                }
                if normalize_path_with_ancestor(&path) == normalize_path_with_ancestor(r) {
                    return (false, "Refusing to delete the workspace root folder.".to_string(), None, None);
                }
            }
            match fs::remove_dir_all(&path) {
                Ok(()) => (
                    true,
                    format!("Deleted folder {}", make_rel(&path, root)),
                    None,
                    Some(path),
                ),
                Err(e) => (false, format!("Failed to delete folder: {e}"), None, None),
            }
        }
        "rename_path" => {
            let Some(old_raw) = args.get("old_path") else {
                return (
                    false,
                    "Missing `old_path` argument.".to_string(),
                    None,
                    None,
                );
            };
            let Some(new_raw) = args.get("new_path") else {
                return (
                    false,
                    "Missing `new_path` argument.".to_string(),
                    None,
                    None,
                );
            };
            let old_p = resolve_path(old_raw, root);
            let new_p = resolve_path(new_raw, root);
            if let Some(r) = root {
                if !is_within_workspace(&old_p, r) || !is_within_workspace(&new_p, r) {
                    return (false, "Refusing to rename paths outside the workspace.".to_string(), None, None);
                }
            }
            if let Some(parent) = new_p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::rename(&old_p, &new_p) {
                Ok(()) => (
                    true,
                    format!(
                        "Renamed {} -> {}",
                        make_rel(&old_p, root),
                        make_rel(&new_p, root)
                    ),
                    None,
                    Some(new_p),
                ),
                Err(e) => (false, format!("Failed to rename: {e}"), None, None),
            }
        }
        "create_new_file" | "edit_existing_file" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let contents = args
                .get("contents")
                .or_else(|| args.get("content"))
                .cloned()
                .unwrap_or_default();
            let path = resolve_path(p_raw, root);
            let prev = fs::read_to_string(&path).ok();
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let rel = make_rel(&path, root);
            let label = format!("{} {rel}", if prev.is_some() { "Edit" } else { "Create" });
            PENDING_FILE_PROPOSAL.with(|c| {
                *c.borrow_mut() = Some(PendingFileProposal {
                    path: path.clone(),
                    proposed: Some(contents.clone()),
                    label,
                    snapshot_mtime: mtime,
                });
            });
            (
                true,
                format!(
                    "Proposed {} {} ({} lines, awaiting review).",
                    if prev.is_some() { "updating" } else { "creating" },
                    rel,
                    contents.lines().count()
                ),
                Some(ToolUndoInfo {
                    path: path.clone(),
                    prev_content: prev,
                    undone: false,
                }),
                None,
            )
        }
        "single_find_and_replace" => {
            let Some(p_raw) = args.get("path").or_else(|| args.get("filepath")) else {
                return (false, "Missing `path` argument.".to_string(), None, None);
            };
            let old_s = args.get("old_string").cloned().unwrap_or_default();
            let new_s = args.get("new_string").cloned().unwrap_or_default();
            let path = resolve_path(p_raw, root);
            let Ok(orig) = fs::read_to_string(&path) else {
                return (false, format!("Cannot read {}", path.display()), None, None);
            };
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let rel = make_rel(&path, root);
            match apply_find_and_replace(&orig, &old_s, &new_s) {
                Ok(updated) => {
                    PENDING_FILE_PROPOSAL.with(|c| {
                        *c.borrow_mut() = Some(PendingFileProposal {
                            path: path.clone(),
                            proposed: Some(updated),
                            label: format!("Replace in {rel}"),
                            snapshot_mtime: mtime,
                        });
                    });
                    (
                        true,
                        format!("Proposed edit to {rel} (awaiting review)."),
                        Some(ToolUndoInfo {
                            path: path.clone(),
                            prev_content: Some(orig),
                            undone: false,
                        }),
                        None,
                    )
                }
                Err(msg) => (false, msg, None, None),
            }
        }
        "run_terminal_command" => {
            let Some(cmd_str) = args.get("command") else {
                return (false, "Missing `command` argument.".to_string(), None, None);
            };
            let base = root.unwrap_or_else(|| Path::new("."));
            let mut child = match silent_command("cmd.exe")
                .args(["/C", cmd_str])
                .current_dir(base)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => return (false, format!("Command failed: {e}"), None, None),
            };
            let pid = child.id();
            let (out_tx, out_rx) = mpsc::channel();
            let (err_tx, err_rx) = mpsc::channel();
            const MAX_CMD_BYTES: u64 = 512 * 1024;
            if let Some(s) = child.stdout.take() {
                thread::spawn(move || {
                    let mut buf = Vec::new();
                    let _ = s.take(MAX_CMD_BYTES).read_to_end(&mut buf);
                    let _ = out_tx.send(buf);
                });
            } else {
                drop(out_tx);
            }
            if let Some(s) = child.stderr.take() {
                thread::spawn(move || {
                    let mut buf = Vec::new();
                    let _ = s.take(MAX_CMD_BYTES).read_to_end(&mut buf);
                    let _ = err_tx.send(buf);
                });
            } else {
                drop(err_tx);
            }
            let start = Instant::now();
            let timeout = Duration::from_secs(20);
            let exit_status = loop {
                if cancel.load(Ordering::Relaxed) {
                    let _ = silent_command("taskkill")
                        .args(["/T", "/F", "/PID", &pid.to_string()])
                        .output();
                    let _ = child.kill();
                    let _ = child.wait();
                    return (false, "Command canceled by user.".to_string(), None, None);
                }
                if start.elapsed() > timeout {
                    let _ = silent_command("taskkill")
                        .args(["/T", "/F", "/PID", &pid.to_string()])
                        .output();
                    let _ = child.kill();
                    let _ = child.wait();
                    return (
                        false,
                        "Command timed out after 20s and was terminated.".to_string(),
                        None,
                        None,
                    );
                }
                match child.try_wait() {
                    Ok(Some(status)) => break Some(status),
                    Ok(None) => thread::sleep(Duration::from_millis(25)),
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                }
            };
            let stdout_bytes = out_rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default();
            let stderr_bytes = err_rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default();
            let stdout = String::from_utf8_lossy(&stdout_bytes);
            let stderr = String::from_utf8_lossy(&stderr_bytes);
            let mut combined = String::new();
            if !stdout.trim().is_empty() {
                combined.push_str(&stdout);
            }
            if !stderr.trim().is_empty() {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(&stderr);
            }
            let ok = exit_status.map(|s| s.success()).unwrap_or(false);
            if combined.trim().is_empty() {
                combined = format!("Exited with code {:?}", exit_status.and_then(|s| s.code()));
            }
            (ok, clip_chars(&combined, MAX_TOOL_OUTPUT_CHARS), None, None)
        }
        _ => (false, format!("Unknown tool `{name}`."), None, None),
    }
}

pub(in crate::app::agent) fn apply_find_and_replace(orig: &str, old_s: &str, new_s: &str) -> Result<String, String> {
    if old_s.is_empty() {
        return Err("old_string must not be empty.".to_string());
    }
    // Strip BOM for matching and restore it when writing back (matching B:\pi edit-diff.ts).
    let (bom, body) = match orig.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", orig),
    };
    let uses_crlf = body.contains("\r\n");
    let norm_body = body.replace("\r\n", "\n").replace('\r', "\n");
    let norm_old = old_s.replace("\r\n", "\n").replace('\r', "\n");
    let norm_new = new_s.replace("\r\n", "\n").replace('\r', "\n");

    // 1. Exact match (with CRLF/LF normalized)
    let matches: Vec<usize> = norm_body.match_indices(&norm_old).map(|(i, _)| i).collect();
    if matches.len() > 1 {
        return Err(format!(
            "old_string matched {} locations. Include more surrounding context to make it unique.",
            matches.len()
        ));
    }
    if matches.len() == 1 {
        let updated_lf = norm_body.replacen(&norm_old, &norm_new, 1);
        let final_body = if uses_crlf {
            updated_lf.replace('\n', "\r\n")
        } else {
            updated_lf
        };
        return Ok(format!("{bom}{final_body}"));
    }

    // 2. Fuzzy line-based fallback (ignore trailing whitespace and Unicode quotes/dashes/spaces)
    let body_lines: Vec<&str> = norm_body.split('\n').collect();
    let old_lines: Vec<&str> = norm_old.split('\n').collect();
    if !old_lines.is_empty() && old_lines.len() <= body_lines.len() {
        let norm_line = |s: &str| -> String {
            s.trim_end()
                .chars()
                .map(|c| match c {
                    '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => '\'',
                    '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' => '"',
                    '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}'
                    | '\u{2212}' => '-',
                    '\u{00A0}' | '\u{2002}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => {
                        ' '
                    }
                    other => other,
                })
                .collect()
        };
        let target: Vec<String> = old_lines.iter().map(|l| norm_line(l)).collect();
        let hay: Vec<String> = body_lines.iter().map(|l| norm_line(l)).collect();
        let mut hits = Vec::new();
        for start in 0..=(hay.len() - target.len()) {
            if hay[start..start + target.len()] == target[..] {
                hits.push(start);
            }
        }
        if hits.len() > 1 {
            return Err(format!(
                "old_string matched {} locations (fuzzy). Include more surrounding context to make it unique.",
                hits.len()
            ));
        }
        if hits.len() == 1 {
            let start = hits[0];
            let mut out_lines: Vec<String> = Vec::with_capacity(body_lines.len());
            for l in &body_lines[..start] {
                out_lines.push((*l).to_string());
            }
            for l in norm_new.split('\n') {
                out_lines.push(l.to_string());
            }
            for l in &body_lines[start + target.len()..] {
                out_lines.push((*l).to_string());
            }
            let updated_lf = out_lines.join("\n");
            let final_body = if uses_crlf {
                updated_lf.replace('\n', "\r\n")
            } else {
                updated_lf
            };
            return Ok(format!("{bom}{final_body}"));
        }
    }

    Err("old_string not found in file. Read the file first and copy the exact lines.".to_string())
}

pub(in crate::app::agent) fn collect_workspace_files(dir: &Path, show_hidden: bool, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 || out.len() >= 400 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if matches!(
            name.as_str(),
            ".git" | "target" | "node_modules" | "__pycache__" | ".venv" | "dist"
        ) {
            continue;
        }
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let path = e.path();
        if path.is_dir() {
            collect_workspace_files(&path, show_hidden, depth + 1, out);
        } else {
            out.push(path);
            if out.len() >= 400 {
                return;
            }
        }
    }
}

