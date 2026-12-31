# Build & Cleanup

## Prerequisites

- Rust toolchain (cargo, rustc) installed.
- Windows (PowerShell 7+).

## Build (debug)

```powershell
cargo build
```

## Build (release)

```powershell
cargo build --release
```

## Replace the binary and clean cache

Run the provided `bat\build.bat` from the project root. It builds in release mode, copies `target\release\editor.exe` to `dist\editor.exe` (replacing the old binary), then runs `cargo clean` to remove build cache so the source tree stays clean.

```powershell
.\bat\build.bat
```

To launch the built editor:

```powershell
.\bat\app.bat
```

## Manual build + cleanup

```powershell
cargo build --release
Copy-Item -Force target\release\editor.exe dist\editor.exe
cargo clean
```

## Verify

```powershell
Get-ChildItem dist\editor.exe
Get-ChildItem target -ErrorAction SilentlyContinue  # should be empty/absent
```

## Notes

- Do not commit the `target/` directory; it is build cache and is removed by `cargo clean`.
- `dist/editor.exe` is the shipped binary.
- Run `cargo fmt` / `cargo clippy` before committing if available.
