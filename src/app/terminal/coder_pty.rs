use eframe::egui::{self, Color32, FontId, Id, Key, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub struct CoderPty {
    pub active: bool,
    pub cols: u16,
    pub rows: u16,
    parser: Arc<Mutex<vt100::Parser>>,
    writer: Option<Box<dyn Write + Send>>,
    master: Option<Box<dyn MasterPty + Send>>,
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    exited: Arc<AtomicBool>,
    active_cwd: Option<PathBuf>,
    active_shell: String,
    pub status_error: Option<String>,
    pending_cmd: Option<String>,
    pending_focus: bool,
    started_at: Option<std::time::Instant>,
}

impl Default for CoderPty {
    fn default() -> Self {
        Self {
            active: false,
            cols: 80,
            rows: 24,
            parser: Arc::new(Mutex::new(vt100::Parser::new(24, 80, 1000))),
            writer: None,
            master: None,
            child: None,
            exited: Arc::new(AtomicBool::new(false)),
            active_cwd: None,
            active_shell: String::new(),
            status_error: None,
            pending_cmd: None,
            pending_focus: false,
            started_at: None,
        }
    }
}

impl Drop for CoderPty {
    fn drop(&mut self) {
        self.stop();
    }
}

impl CoderPty {
    pub fn queue_command(&mut self, cmd: String) {
        self.pending_cmd = Some(cmd);
        self.pending_focus = true;
    }

    pub fn start(&mut self, ctx: &egui::Context, cwd: &Path, shell: &str) {
        self.stop();
        self.status_error = None;
        let pty_system = native_pty_system();
        let size = PtySize {
            rows: self.rows.max(6),
            cols: self.cols.max(20),
            pixel_width: 0,
            pixel_height: 0,
        };
        let pair = match pty_system.openpty(size) {
            Ok(p) => p,
            Err(e) => {
                self.status_error = Some(format!("Failed to open PTY: {e}"));
                return;
            }
        };

        let shell_exe = match shell {
            "pwsh" => "pwsh.exe",
            "cmd" => "cmd.exe",
            _ => "powershell.exe",
        };
        let mut cmd = CommandBuilder::new(shell_exe);
        if shell_exe == "powershell.exe" || shell_exe == "pwsh.exe" {
            cmd.arg("-NoLogo");
        }
        let safe_cwd = if cwd.is_dir() {
            cwd.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
        };
        cmd.cwd(&safe_cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("WT_SESSION", "1");

        let mut child = match pair.slave.spawn_command(cmd) {
            Ok(c) => c,
            Err(e) => {
                self.status_error = Some(format!("Failed to spawn {shell_exe}: {e}"));
                return;
            }
        };
        drop(pair.slave);

        let mut reader = match pair.master.try_clone_reader() {
            Ok(r) => r,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                self.status_error = Some(format!("Failed to clone PTY reader: {e}"));
                return;
            }
        };
        let writer = match pair.master.take_writer() {
            Ok(w) => w,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                self.status_error = Some(format!("Failed to take PTY writer: {e}"));
                return;
            }
        };

        let parser = Arc::new(Mutex::new(vt100::Parser::new(size.rows, size.cols, 1000)));
        let parser_clone = Arc::clone(&parser);
        let exited = Arc::new(AtomicBool::new(false));
        let exited_clone = Arc::clone(&exited);
        let ctx_clone = ctx.clone();

        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut p) = parser_clone.lock() {
                            p.process(&buf[..n]);
                        }
                        ctx_clone.request_repaint();
                    }
                }
            }
            exited_clone.store(true, Ordering::Release);
            ctx_clone.request_repaint();
        });

        self.parser = parser;
        self.writer = Some(writer);
        self.master = Some(pair.master);
        self.child = Some(child);
        self.exited = exited;
        self.active_cwd = Some(safe_cwd);
        self.active_shell = shell.to_string();
        self.started_at = Some(std::time::Instant::now());
    }

    pub fn stop(&mut self) {
        self.writer = None;
        self.master = None;
        self.started_at = None;
        self.active_cwd = None;
        self.active_shell.clear();
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) {
        if let Some(w) = self.writer.as_mut() {
            let _ = w.write_all(bytes);
            let _ = w.flush();
        }
    }

    pub fn resize_if_needed(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(20);
        let rows = rows.max(6);
        if cols == self.cols && rows == self.rows {
            return;
        }
        if let Some(m) = self.master.as_ref() {
            if m.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .is_err()
            {
                return;
            }
        }
        self.cols = cols;
        self.rows = rows;
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(rows, cols);
        }
    }

    fn map_color(c: vt100::Color, is_fg: bool) -> Color32 {
        match c {
            vt100::Color::Default => {
                if is_fg {
                    Color32::from_rgb(212, 212, 206)
                } else {
                    Color32::TRANSPARENT
                }
            }
            vt100::Color::Idx(i) => match i {
                0 => Color32::from_rgb(30, 30, 26),
                1 => Color32::from_rgb(224, 96, 86),
                2 => Color32::from_rgb(106, 185, 114),
                3 => Color32::from_rgb(225, 192, 92),
                4 => Color32::from_rgb(86, 156, 214),
                5 => Color32::from_rgb(198, 120, 221),
                6 => Color32::from_rgb(78, 201, 176),
                7 => Color32::from_rgb(212, 212, 206),
                8 => Color32::from_rgb(110, 110, 102),
                9 => Color32::from_rgb(244, 112, 103),
                10 => Color32::from_rgb(138, 215, 146),
                11 => Color32::from_rgb(242, 215, 126),
                12 => Color32::from_rgb(122, 186, 240),
                13 => Color32::from_rgb(218, 152, 236),
                14 => Color32::from_rgb(116, 224, 202),
                15 => Color32::from_rgb(240, 240, 236),
                16..=231 => {
                    let n = i - 16;
                    let r = n / 36;
                    let g = (n / 6) % 6;
                    let b = n % 6;
                    let conv = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
                    Color32::from_rgb(conv(r), conv(g), conv(b))
                }
                232..=255 => {
                    let v = 8 + (i - 232) * 10;
                    Color32::from_rgb(v, v, v)
                }
            },
            vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        }
    }

    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        cwd: &Path,
        shell: &str,
        font_size: f32,
    ) {
        let raw_avail = ui.available_size();
        let avail = Vec2::new(raw_avail.x.max(40.0), raw_avail.y.max(40.0));
        let font = FontId::monospace(font_size);
        let char_w = ui.fonts(|f| f.glyph_width(&font, 'M')).max(font_size * 0.6);
        let row_h = (font_size * 1.28).max(14.0);
        let pad_x = 8.0_f32;
        let pad_y = 6.0_f32;

        let cols = ((avail.x - pad_x * 2.0) / char_w).floor().max(20.0) as u16;
        let rows = ((avail.y - pad_y * 2.0) / row_h).floor().max(6.0) as u16;
        if self.exited.swap(false, Ordering::AcqRel) {
            self.stop();
        }
        let target_cwd = if cwd.is_dir() {
            cwd.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        };
        let needs_restart = self.writer.is_some()
            && (self.active_shell != shell
                || (self.pending_cmd.is_some()
                    && self.active_cwd.as_deref() != Some(target_cwd.as_path())));
        if needs_restart {
            self.stop();
        }
        if self.writer.is_none() && self.status_error.is_none() {
            self.cols = cols;
            self.rows = rows;
            self.start(ctx, cwd, shell);
        } else if self.writer.is_some() {
            self.resize_if_needed(cols, rows);
        }

        let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
        let pty_id = Id::new("coder_pty_focus");
        let resp = ui.interact(rect, pty_id, Sense::click());
        if self.pending_focus {
            self.pending_focus = false;
            resp.request_focus();
        }
        if resp.clicked()
            || ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer.hover_pos().is_some_and(|p| rect.contains(p))
            })
        {
            resp.request_focus();
        }
        // Dispatch any queued command (e.g. .bat run) only after ConPTY has finished booting.
        if self.pending_cmd.is_some() && self.writer.is_some() {
            let ready = self
                .started_at
                .is_some_and(|t| t.elapsed().as_millis() >= 250);
            if ready {
                if let Some(cmd) = self.pending_cmd.take() {
                    self.send_bytes(cmd.as_bytes());
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
        let has_focus = resp.has_focus();

        if has_focus {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    pty_id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
            });
            let mut to_send: Vec<u8> = Vec::new();
            let mut sent_ctrl_c = false;
            let mut sent_ctrl_x = false;
            ctx.input(|i| {
                for ev in &i.events {
                    match ev {
                        // egui-winit converts Ctrl+C / Ctrl+X into Copy / Cut events instead of
                        // Key events on Windows — translate them back to ETX (0x03) / CAN (0x18)
                        // so CLIs (pi, node, python, etc.) receive real Ctrl+C / Ctrl+X!
                        egui::Event::Copy => {
                            if !sent_ctrl_c {
                                to_send.push(0x03);
                                sent_ctrl_c = true;
                            }
                        }
                        egui::Event::Cut => {
                            if !sent_ctrl_x {
                                to_send.push(0x18);
                                sent_ctrl_x = true;
                            }
                        }
                        egui::Event::Text(s) => {
                            if !s.is_empty() && s != "\r" && s != "\n" && s != "\r\n" {
                                to_send.extend_from_slice(s.as_bytes());
                            }
                        }
                        egui::Event::Paste(s) => {
                            if !s.is_empty() {
                                let normalized = s.replace("\r\n", "\r").replace('\n', "\r");
                                to_send.extend_from_slice(normalized.as_bytes());
                            }
                        }
                        egui::Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } => {
                            if (modifiers.ctrl || modifiers.command) && !modifiers.alt {
                                if *key == Key::C {
                                    if !sent_ctrl_c {
                                        to_send.push(0x03);
                                        sent_ctrl_c = true;
                                    }
                                    continue;
                                }
                                if *key == Key::X {
                                    if !sent_ctrl_x {
                                        to_send.push(0x18);
                                        sent_ctrl_x = true;
                                    }
                                    continue;
                                }
                                if let Some(b) = ctrl_key_byte(*key) {
                                    to_send.push(b);
                                    continue;
                                }
                            }
                            match key {
                                Key::Enter => to_send.push(b'\r'),
                                Key::Backspace => to_send.push(0x7f),
                                Key::Tab => to_send.push(b'\t'),
                                Key::Escape => to_send.push(0x1b),
                                Key::ArrowUp => to_send.extend_from_slice(b"\x1b[A"),
                                Key::ArrowDown => to_send.extend_from_slice(b"\x1b[B"),
                                Key::ArrowRight => to_send.extend_from_slice(b"\x1b[C"),
                                Key::ArrowLeft => to_send.extend_from_slice(b"\x1b[D"),
                                Key::Home => to_send.extend_from_slice(b"\x1b[H"),
                                Key::End => to_send.extend_from_slice(b"\x1b[F"),
                                Key::PageUp => to_send.extend_from_slice(b"\x1b[5~"),
                                Key::PageDown => to_send.extend_from_slice(b"\x1b[6~"),
                                Key::Delete => to_send.extend_from_slice(b"\x1b[3~"),
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
            });
            if !to_send.is_empty() {
                self.send_bytes(&to_send);
            }
        }

        let painter = ui.painter_at(rect);
        if let Some(err) = &self.status_error {
            painter.text(
                rect.left_top() + Vec2::new(pad_x, pad_y),
                egui::Align2::LEFT_TOP,
                err,
                font,
                Color32::from_rgb(244, 112, 103),
            );
            return;
        }

        if let Ok(parser) = self.parser.lock() {
            let screen = parser.screen();
            let (cur_row, cur_col) = screen.cursor_position();
            let hide_cursor = screen.hide_cursor();

            for r in 0..self.rows {
                let y = rect.top() + pad_y + r as f32 * row_h;
                let mut line_str = String::new();
                let mut cur_fg = Color32::from_rgb(212, 212, 206);
                let mut seg_start_col = 0u16;

                for c in 0..self.cols {
                    let cell = match screen.cell(r, c) {
                        Some(cell) => cell,
                        None => continue,
                    };
                    let mut fg = Self::map_color(cell.fgcolor(), true);
                    let mut bg = Self::map_color(cell.bgcolor(), false);
                    if cell.inverse() {
                        std::mem::swap(&mut fg, &mut bg);
                        if fg == Color32::TRANSPARENT {
                            fg = Color32::from_rgb(30, 30, 26);
                        }
                        if bg == Color32::TRANSPARENT {
                            bg = Color32::from_rgb(212, 212, 206);
                        }
                    }
                    if cell.bold() && fg != Color32::TRANSPARENT {
                        fg = Color32::from_rgb(
                            fg.r().saturating_add(24),
                            fg.g().saturating_add(24),
                            fg.b().saturating_add(24),
                        );
                    }
                    if cell.italic() && fg != Color32::TRANSPARENT {
                        fg = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 170);
                    }
                    if bg != Color32::TRANSPARENT {
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + pad_x + c as f32 * char_w, y),
                            Vec2::new(char_w + 0.5, row_h),
                        );
                        painter.rect_filled(cell_rect, Rounding::ZERO, bg);
                    }
                    let ch = cell.contents();
                    let ch = if ch.is_empty() { " " } else { ch.as_str() };
                    if line_str.is_empty() {
                        cur_fg = fg;
                        seg_start_col = c;
                        line_str.push_str(ch);
                    } else if fg == cur_fg {
                        line_str.push_str(ch);
                    } else {
                        if !line_str.trim().is_empty() {
                            painter.text(
                                Pos2::new(rect.left() + pad_x + seg_start_col as f32 * char_w, y),
                                egui::Align2::LEFT_TOP,
                                &line_str,
                                font.clone(),
                                cur_fg,
                            );
                        }
                        line_str.clear();
                        cur_fg = fg;
                        seg_start_col = c;
                        line_str.push_str(ch);
                    }
                }
                if !line_str.trim().is_empty() {
                    painter.text(
                        Pos2::new(rect.left() + pad_x + seg_start_col as f32 * char_w, y),
                        egui::Align2::LEFT_TOP,
                        &line_str,
                        font.clone(),
                        cur_fg,
                    );
                }

                if !hide_cursor && r == cur_row {
                    let cx = rect.left() + pad_x + cur_col as f32 * char_w;
                    let t = ctx.input(|i| i.time);
                    let blink_on = ((t * 1.8) as u64) % 2 == 0;
                    if has_focus {
                        if blink_on {
                            painter.line_segment(
                                [Pos2::new(cx, y + 1.5), Pos2::new(cx, y + row_h - 1.5)],
                                Stroke::new(1.8_f32, Color32::from_rgb(230, 230, 224)),
                            );
                        }
                        ctx.request_repaint_after(std::time::Duration::from_millis(550));
                    } else {
                        painter.line_segment(
                            [Pos2::new(cx, y + 2.0), Pos2::new(cx, y + row_h - 2.0)],
                            Stroke::new(1.0_f32, Color32::from_rgb(138, 138, 130)),
                        );
                    }
                }
            }
        }
    }
}

fn ctrl_key_byte(key: Key) -> Option<u8> {
    match key {
        Key::A => Some(1),
        Key::B => Some(2),
        Key::C => Some(3),
        Key::D => Some(4),
        Key::E => Some(5),
        Key::F => Some(6),
        Key::G => Some(7),
        Key::H => Some(8),
        Key::I => Some(9),
        Key::J => Some(10),
        Key::K => Some(11),
        Key::L => Some(12),
        Key::M => Some(13),
        Key::N => Some(14),
        Key::O => Some(15),
        Key::P => Some(16),
        Key::Q => Some(17),
        Key::R => Some(18),
        Key::S => Some(19),
        Key::T => Some(20),
        Key::U => Some(21),
        Key::V => Some(22),
        Key::W => Some(23),
        Key::X => Some(24),
        Key::Y => Some(25),
        Key::Z => Some(26),
        _ => None,
    }
}
