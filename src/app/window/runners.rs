use eframe::egui::{
    self,
};
use std::path::Path;
use crate::app::window::*;
pub(in crate::app::window) fn find_tool_on_path(tool: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            if dir.join(format!("{tool}{ext}")).is_file() {
                return true;
            }
        }
    }
    false
}

pub(in crate::app::window) fn build_run_command_for_file(path: &Path, shell: &str) -> Option<Result<String, String>> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let p_str = path.to_string_lossy();
    let stem = path.file_stem()?.to_string_lossy();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let out_exe = parent.join(if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    });
    let out_str = out_exe.to_string_lossy();
    let is_cmd = shell.eq_ignore_ascii_case("cmd");
    let q = |s: &str| {
        if is_cmd {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            format!("'{}'", s.replace('\'', "''"))
        }
    };
    let chain = |build: String, run: String| -> String {
        if is_cmd {
            format!("{build} && {run}\r")
        } else {
            format!("{build}; if ($LASTEXITCODE -eq 0) {{ {run} }}\r")
        }
    };
    let run_exe = |exe: &str| {
        if is_cmd {
            q(exe)
        } else {
            format!("& {}", q(exe))
        }
    };

    let cmd = match ext.as_str() {
        "c" => {
            if find_tool_on_path("gcc") {
                Ok(chain(
                    format!("gcc {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else if find_tool_on_path("clang") {
                Ok(chain(
                    format!("clang {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else {
                Err("No C compiler found on PATH (install gcc / MinGW-w64 or clang).".to_string())
            }
        }
        "cpp" | "cc" | "cxx" => {
            if find_tool_on_path("g++") {
                Ok(chain(
                    format!("g++ {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else if find_tool_on_path("clang++") {
                Ok(chain(
                    format!("clang++ {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else {
                Err("No C++ compiler found on PATH (install g++ / MinGW-w64 or clang++).".to_string())
            }
        }
        "rs" => {
            if parent.join("Cargo.toml").is_file() && find_tool_on_path("cargo") {
                Ok("cargo run\r".to_string())
            } else if find_tool_on_path("rustc") {
                Ok(chain(
                    format!("rustc {} -o {}", q(&p_str), q(&out_str)),
                    run_exe(&out_str),
                ))
            } else {
                Err("No Rust toolchain found on PATH (install rustup / cargo / rustc).".to_string())
            }
        }
        "go" => {
            if find_tool_on_path("go") {
                Ok(format!("go run {}\r", q(&p_str)))
            } else {
                Err("Go compiler not found on PATH.".to_string())
            }
        }
        "java" => {
            if find_tool_on_path("javac") && find_tool_on_path("java") {
                Ok(chain(
                    format!("javac {}", q(&p_str)),
                    format!("java -cp {} {}", q(&parent.to_string_lossy()), q(&stem)),
                ))
            } else {
                Err("JDK (javac/java) not found on PATH.".to_string())
            }
        }
        "js" | "mjs" => {
            if find_tool_on_path("node") {
                Ok(format!("node {}\r", q(&p_str)))
            } else {
                Err("Node.js not found on PATH.".to_string())
            }
        }
        "ts" => {
            if find_tool_on_path("npx") {
                Ok(format!("npx ts-node {}\r", q(&p_str)))
            } else {
                Err("Node.js / npx not found on PATH.".to_string())
            }
        }
        _ => return None,
    };
    Some(cmd)
}


impl EditorApp {
    pub(in crate::app::window) fn run_active_compiled_file(&mut self, ctx: &egui::Context) {
        self.save_active_tab();
        let Some(path) = self
            .active_tab_idx
            .and_then(|i| self.open_tabs.get(i).map(|t| t.path.clone()))
        else {
            return;
        };
        let Some(result) = build_run_command_for_file(&path, &self.settings.term_shell) else {
            self.show_toast("No build/run toolchain configured for this file type.");
            return;
        };
        match result {
            Ok(cmd) => {
                if let Some(parent) = path.parent() {
                    self.terminal.set_cwd(parent);
                }
                self.terminal.open = true;
                self.focus_dock_tab(DockTab::Terminal);
                self.coder_pty.queue_command(cmd);
                ctx.request_repaint();
            }
            Err(msg) => {
                self.show_toast(msg);
            }
        }
    }

}
