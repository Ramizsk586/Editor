# Editor

A lightweight native desktop code editor for Windows built in Rust with [`eframe` / `egui`](https://github.com/emilk/egui).

## Features

- **Code Editing & Syntax Highlighting** — Custom syntax highlighting (`src/app/syntax.rs`) and language specs (`src/app/lang_specs.rs`), diagnostics, and theming (`src/app/theme.rs`).
- **Integrated Terminal & PTY** — Embedded terminal powered by `portable-pty` and `vt100` (`src/app/terminal.rs`, `src/app/coder_pty.rs`).
- **AI Assistant & Local AI Support** — Built-in agent/tool workflow, diff review & apply UI, and local AI discovery (`src/app/agent.rs`, `src/app/ai.rs`, `src/app/local_ai.rs`, `src/app/review.rs`, `src/app/review_ui.rs`, `src/app/diff.rs`).
- **Notebooks, Python & Previews** — Support for notebooks, Python integration, Markdown rendering, and web preview (`src/app/notebook.rs`, `src/app/python.rs`, `src/app/markdown.rs`, `src/app/web_preview.rs`).
- **Configurable Settings, Themes & Security** — 8 dark themes + 3 light themes, 10 accent colors, dynamic Light/Dark theming, interface density, polished grouped tabs, and a **Security & Privacy** center with workspace sandboxing, shell/delete confirmations, URL/CSS preview restrictions, API key masking, and session-only key storage (`src/app/settings.rs`, `src/app/theme.rs`, `src/app/icons.rs`).

## Prerequisites

- **Windows** (10/11)
- **Rust toolchain** (`cargo`, `rustc`) — install from [rustup.rs](https://rustup.rs/) with the MSVC build tools.

## Project Structure

```text
.
├── assets/             # Application icon (icon.ico)
├── bat/
│   ├── app.bat         # Launch dist\editor.exe
│   └── build.bat       # Release build, update dist\editor.exe, and run cargo clean
├── docs/
│   ├── build.md        # Build and cleanup notes
│   └── updates/        # Feature and fix notes
├── src/
│   ├── app/            # Editor modules (UI, terminal, syntax, AI/agent, review, settings, etc.)
│   ├── build.rs        # Windows resource/icon build script
│   └── main.rs         # Entry point
├── Cargo.toml
└── Cargo.lock
```

## Build & Run

### Using batch scripts

Build the release binary, replace `dist\editor.exe`, and clean the Cargo build cache:

```powershell
.\bat\build.bat
```

Launch the built editor:

```powershell
.\bat\app.bat
```

### Using Cargo directly

```powershell
# Debug build
cargo build

# Release build
cargo build --release

# Run debug build directly
cargo run
```

See [docs/build.md](docs/build.md) for manual build, verification, and cleanup instructions.

## Notes

- `target/` and `dist/` are excluded from Git via `.gitignore`.
- The Windows icon (`assets/icon.ico`) is embedded at build time by `src/build.rs` using `winresource`.
