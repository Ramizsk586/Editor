# Agent Tools System Prompt

## What changed

`src/app/agent.rs` — `build_system_prompt` was rewritten so the AI receives a complete, concise tool inventory (read_file, grep_search, single_find_and_replace, create_new_file, edit_existing_file, run_terminal_command, etc.) with exact argument names, plus explicit instructions to call tools directly as native function calls (or via the ` ```tool ` fallback block), read-before-edit, prefer targeted edits, create folders before files, and that the terminal runs `cmd.exe`.

## Why

Previously the native-tool path had no tool instructions at all, so the model could not use tools reliably.

## Files

- `src/app/agent.rs` — `build_system_prompt`, `tool_spec`.
