# Apply Code Diff (no duplication)

## What changed

`src/app/window.rs` — `AgentAction::ApplyCode` no longer appends the new code under the existing file content (which caused duplication). It now runs `apply_code_diff`, an LCS-based line diff that compares the open file's current content against the AI's code and applies only the changed lines, preserving unchanged lines. Added the `apply_code_diff` helper function.

## Files

- `src/app/window.rs` — `AgentAction::ApplyCode` handler, `apply_code_diff`.
