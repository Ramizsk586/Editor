# Local AI Scan Once Per Session

## What changed

`src/app/local_ai.rs` — `ensure_scanned()` already guarded by `scanned_once`. Fixed a hidden double-scan: on fresh installs (no saved config), `auto_picked_backend` caused `poll()` to re-call `refresh_all()` (second scan) when auto-switching backend. Now it adopts the detected backend without re-scanning. Models are cached for the session; only manual Refresh / path change / app restart triggers a new scan.

## Files

- `src/app/local_ai.rs` — `ensure_scanned`, `poll`, `auto_picked_backend`.
