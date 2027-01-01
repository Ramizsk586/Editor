use eframe::egui::{
    self,
};
use std::fs;
use std::path::PathBuf;
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn session_path() -> Option<PathBuf> {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = PathBuf::from(appdata).join("Editor");
            let _ = fs::create_dir_all(&dir);
            return Some(dir.join("session.txt"));
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("session.txt")))
    }

    pub(in crate::app::window) fn save_session(&self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        let mut out = String::new();
        if let Some(root) = &self.root_folder {
            out.push_str(&format!("root={}\n", root.display()));
        }
        if let Some(idx) = self.active_tab_idx {
            out.push_str(&format!("active={idx}\n"));
        }
        for tab in &self.open_tabs {
            out.push_str(&format!("tab={}\n", tab.path.display()));
        }
        let _ = fs::write(path, out);
    }

    pub(in crate::app::window) fn load_session(&mut self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        let Ok(content) = fs::read_to_string(path) else {
            return;
        };
        let mut active_idx: Option<usize> = None;
        for line in content.lines() {
            if let Some(r) = line.strip_prefix("root=") {
                let p = PathBuf::from(r.trim());
                if p.is_dir() {
                    self.expanded_dirs.insert(p.clone());
                    self.terminal.set_cwd(&p);
                    self.root_folder = Some(p);
                }
            } else if let Some(a) = line.strip_prefix("active=") {
                active_idx = a.trim().parse::<usize>().ok();
            } else if let Some(t) = line.strip_prefix("tab=") {
                let p = PathBuf::from(t.trim());
                if p.is_file() {
                    self.load_file(&p);
                }
            }
        }
        if let Some(i) = active_idx {
            if i < self.open_tabs.len() {
                self.active_tab_idx = Some(i);
            }
        }
    }
}


pub(in crate::app::window) fn window_state_path() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("Editor");
        let _ = fs::create_dir_all(&dir);
        return Some(dir.join("window_state.txt"));
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("window_state.txt")))
}

pub(in crate::app::window) fn load_window_state() -> Option<(f32, f32, f32, f32)> {
    let path = window_state_path()?;
    let content = fs::read_to_string(path).ok()?;
    let mut parts = content
        .split_whitespace()
        .filter_map(|s| s.parse::<f32>().ok());
    let x = parts.next()?;
    let y = parts.next()?;
    let w = parts.next()?;
    let h = parts.next()?;
    if w >= 640.0 && h >= 420.0 && x.is_finite() && y.is_finite() {
        Some((x, y, w, h))
    } else {
        None
    }
}

pub(in crate::app::window) static LAST_WIN_GEOM: std::sync::Mutex<Option<(f32, f32, f32, f32)>> = std::sync::Mutex::new(None);

pub(in crate::app::window) fn record_window_state(ctx: &egui::Context) {
    let (maximized, minimized, outer, inner) = ctx.input(|i| {
        let vp = i.viewport();
        (
            vp.maximized.unwrap_or(false),
            vp.minimized.unwrap_or(false),
            vp.outer_rect,
            vp.inner_rect,
        )
    });
    if maximized || minimized {
        return;
    }
    if let (Some(o), Some(inn)) = (outer, inner) {
        let w = inn.width();
        let h = inn.height();
        if w >= 640.0 && h >= 420.0 {
            if let Ok(mut g) = LAST_WIN_GEOM.lock() {
                *g = Some((o.left(), o.top(), w, h));
            }
        }
    }
}

pub(in crate::app::window) fn save_window_state() {
    let geom = LAST_WIN_GEOM.lock().ok().and_then(|g| *g);
    if let (Some((x, y, w, h)), Some(path)) = (geom, window_state_path()) {
        let _ = fs::write(path, format!("{x} {y} {w} {h}"));
    }
}

