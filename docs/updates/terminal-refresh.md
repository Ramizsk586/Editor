# Terminal Refresh on Folder Change

## What changed

`src/app/terminal.rs` — `set_cwd` now kills any running process, clears output, and resets the cache when the directory actually changes, so opening another folder refreshes the terminal and starts on the new dir instead of sticking to the old one. All existing `set_cwd` call sites benefit automatically.

## Files

- `src/app/terminal.rs` — `set_cwd`.
- `src/app/window.rs` — `open_folder_dialog`, session restore, context menus (call sites).
