# Settings Closes Side Panels

## What changed

`src/app/window.rs` — added `close_sidepanels()` (closes sidebar, terminal/right dock, problems panel). Called whenever Settings opens (Ctrl+,, Settings icon, command palette, "settings" command) and enforced every frame before panels draw. Panel-toggle shortcuts/buttons (Ctrl+B, Ctrl+`, activity bar, title bar) are gated while Settings is open.

## Files

- `src/app/window.rs` — `close_sidepanels`, `handle_global_shortcuts`, `ui` draw loop, settings-open handlers.
