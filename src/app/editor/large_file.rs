use crate::app::editor::languages::syntax;
use crate::app::ui::theme;
use eframe::egui::{
    self, Align2, Color32, FontId, Id, Key, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

/// Files at or above this size open instantly in virtualized streaming mode
/// (bounded memory & locked 60+ FPS scrolling even on multi-GB / billion-byte files).
/// Files below 16 MB stay 100% editable using cached galleys and coalesced highlighting.
pub const LARGE_FILE_THRESHOLD: u64 = 16 * 1024 * 1024;
const INITIAL_STRIDE: u64 = 64;
const MAX_CHECKPOINTS: usize = 1_500_000;
const READ_CHUNK_BYTES: usize = 4 * 1024 * 1024;
const MAX_DISPLAY_CHARS_PER_LINE: usize = 2_048;

struct LineIndexShared {
    checkpoints: Mutex<(u64, Vec<u64>)>, // (stride_lines, byte_offsets_at_multiples_of_stride)
    total_lines: AtomicU64,
    bytes_scanned: AtomicU64,
    done: AtomicBool,
    cancel: AtomicBool,
}

pub struct LargeFileState {
    pub path: PathBuf,
    shared: Arc<LineIndexShared>,
    pub scroll_line: f64,
    pub scroll_x: f32,
    pub active_line: u64,
    // Small window cache so idle frames do 0 disk syscalls
    win_cache: Option<(u64, usize, u64, Vec<(u64, String)>)>,
    // Cached line galleys for the currently visible screenful
    galley_cache: Vec<(u64, u32, u64, Arc<egui::Galley>)>,
    galley_cache_key: (u64, usize, u32, bool),
    // Cached minimap galley (capped at 120 chars/line)
    mm_galley_cache: Option<((u64, usize, u64, bool), Arc<egui::Galley>)>,
}

impl Drop for LargeFileState {
    fn drop(&mut self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }
}

impl LargeFileState {
    pub fn open(path: PathBuf) -> Self {
        let shared = Arc::new(LineIndexShared {
            checkpoints: Mutex::new((INITIAL_STRIDE, vec![0u64])),
            total_lines: AtomicU64::new(1),
            bytes_scanned: AtomicU64::new(0),
            done: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        });
        let bg_path = path.clone();
        let bg_shared = Arc::clone(&shared);
        thread::spawn(move || build_sparse_index(bg_path, bg_shared));

        Self {
            path,
            shared,
            scroll_line: 0.0,
            scroll_x: 0.0,
            active_line: 1,
            win_cache: None,
            galley_cache: Vec::new(),
            galley_cache_key: (u64::MAX, 0, 0, false),
            mm_galley_cache: None,
        }
    }

    pub fn total_lines(&self) -> u64 {
        self.shared.total_lines.load(Ordering::Relaxed).max(1)
    }

    fn read_window(&mut self, start_line_0: u64, count: usize) -> &[(u64, String)] {
        let total = self.total_lines();
        let start = start_line_0.min(total.saturating_sub(1));
        if let Some((cs, cc, ct, _)) = &self.win_cache {
            if *cs == start && *cc == count && *ct == total {
                return &self.win_cache.as_ref().unwrap().3;
            }
        }
        let mut lines = Vec::with_capacity(count);
        let (stride, offset, mut cur_line) = {
            let guard = self.shared.checkpoints.lock().unwrap();
            let stride = guard.0.max(1);
            let cp_idx = (start / stride) as usize;
            let clamped = cp_idx.min(guard.1.len().saturating_sub(1));
            (stride, guard.1[clamped], clamped as u64 * stride)
        };
        let _ = stride;

        if let Ok(mut f) = File::open(&self.path) {
            if f.seek(SeekFrom::Start(offset)).is_ok() {
                let mut buf = vec![0u8; 64 * 1024];
                let mut raw_line = Vec::with_capacity(256);
                let mut eof = false;
                while lines.len() < count && !eof {
                    let n = match f.read(&mut buf) {
                        Ok(0) => {
                            eof = true;
                            0
                        }
                        Ok(n) => n,
                        Err(_) => {
                            eof = true;
                            0
                        }
                    };
                    for &b in &buf[..n] {
                        if b == b'\n' {
                            if cur_line >= start {
                                let s = clean_display_line(&raw_line);
                                lines.push((cur_line + 1, s));
                                if lines.len() >= count {
                                    break;
                                }
                            }
                            raw_line.clear();
                            cur_line += 1;
                        } else if raw_line.len() < MAX_DISPLAY_CHARS_PER_LINE * 4 {
                            raw_line.push(b);
                        }
                    }
                }
                if eof && lines.len() < count && (!raw_line.is_empty() || cur_line == 0) {
                    if cur_line >= start {
                        lines.push((cur_line + 1, clean_display_line(&raw_line)));
                    }
                }
            }
        }

        self.win_cache = Some((start, count, total, lines));
        &self.win_cache.as_ref().unwrap().3
    }

    pub fn draw(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, font_size: f32, show_minimap: bool) {
        let pal = theme::palette();
        let total = self.total_lines();
        let done = self.shared.done.load(Ordering::Relaxed);
        if !done {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }

        let body_rect = ui.available_rect_before_wrap();
        let line_h = (font_size * 1.48).max(14.0);
        let full_vis_lines = (body_rect.height() / line_h).floor().max(1.0) as u64;
        let vis_lines = (body_rect.height() / line_h).ceil().max(1.0) as usize + 1;
        // Include 1.5 lines of bottom breathing room so the very last line is NEVER clipped.
        let max_scroll = (total as f64 - full_vis_lines as f64 + 1.5).max(0.0);

        // Wheel + keyboard scrolling when hovering
        if ui.rect_contains_pointer(body_rect) {
            let (dy, dx, shift) = ctx.input(|i| {
                (i.raw_scroll_delta.y, i.raw_scroll_delta.x, i.modifiers.shift)
            });
            let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
            if !ctrl {
                if shift && dy.abs() > 0.1 {
                    self.scroll_x = (self.scroll_x - dy * 2.0).max(0.0);
                } else if dy.abs() > 0.1 {
                    let lines_delta = -(dy as f64 / 24.0) * 3.0;
                    self.scroll_line = (self.scroll_line + lines_delta).clamp(0.0, max_scroll);
                }
                if dx.abs() > 0.1 {
                    self.scroll_x = (self.scroll_x - dx).max(0.0);
                }
            }
        }
        if ui.input(|i| i.key_pressed(Key::PageDown)) {
            self.scroll_line = (self.scroll_line + (vis_lines.saturating_sub(3) as f64)).clamp(0.0, max_scroll);
        }
        if ui.input(|i| i.key_pressed(Key::PageUp)) {
            self.scroll_line = (self.scroll_line - (vis_lines.saturating_sub(3) as f64)).clamp(0.0, max_scroll);
        }
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Home)) {
            self.scroll_line = 0.0;
        }
        if ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::End)) {
            self.scroll_line = max_scroll;
        }
        self.scroll_line = self.scroll_line.clamp(0.0, max_scroll);

        // Layout matches normal editor exactly: code | 70px minimap | 10px custom scrollbar
        let show_mm = show_minimap && body_rect.width() > 340.0;
        let mm_w = if show_mm { 70.0_f32 } else { 0.0_f32 };
        let sb_w = 10.0_f32;
        let code_rect = Rect::from_min_max(
            body_rect.left_top(),
            Pos2::new((body_rect.right() - mm_w - sb_w).max(body_rect.left() + 80.0), body_rect.bottom()),
        );
        let mm_rect = Rect::from_min_max(
            Pos2::new(code_rect.right(), body_rect.top()),
            Pos2::new((code_rect.right() + mm_w).min(body_rect.right()), body_rect.bottom()),
        );
        let sb_rect = Rect::from_min_max(
            Pos2::new(mm_rect.right(), body_rect.top()),
            body_rect.right_bottom(),
        );
        let gutter_w = ((total.to_string().len().max(3)) as f32 * (font_size * 0.62) + 20.0).max(52.0);
        let text_clip = Rect::from_min_max(
            Pos2::new(code_rect.left() + gutter_w + 6.0, code_rect.top()),
            code_rect.right_bottom(),
        );

        let start_line_0 = self.scroll_line.floor() as u64;
        let sub_y = ((self.scroll_line - start_line_0 as f64) * line_h as f64) as f32;
        let scroll_frac = if max_scroll > 0.0 {
            (self.scroll_line / max_scroll).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Fetch only visible lines for the editor canvas (zero full-file memory usage!)
        let rows: Vec<(u64, String)> = self.read_window(start_line_0, vis_lines).to_vec();
        let cache_key = (start_line_0, vis_lines, font_size.to_bits(), pal.is_light);
        if self.galley_cache_key != cache_key || self.galley_cache.len() != rows.len() {
            self.galley_cache.clear();
            let path = self.path.clone();
            let fonts = ui.fonts(|f| f.clone());
            for (ln, line_s) in &rows {
                let job = syntax::highlight_code_for(&path, line_s, font_size, f32::INFINITY);
                let g = fonts.layout_job(job);
                self.galley_cache.push((*ln, font_size.to_bits(), total, g));
            }
            self.galley_cache_key = cache_key;
        }

        let painter = ui.painter_at(code_rect);
        painter.rect_filled(code_rect, Rounding::ZERO, pal.bg_editor);
        let text_painter = ui.painter_at(text_clip);

        for (i, (ln, _)) in rows.iter().enumerate() {
            let y = code_rect.top() + i as f32 * line_h - sub_y;
            if *ln == self.active_line {
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(code_rect.left(), y), Vec2::new(code_rect.width(), line_h)),
                    Rounding::ZERO,
                    pal.bg_editor_active_line,
                );
            }
            painter.text(
                Pos2::new(code_rect.left() + gutter_w - 8.0, y + line_h * 0.5),
                Align2::RIGHT_CENTER,
                ln.to_string(),
                FontId::monospace((font_size - 0.8).max(9.5)),
                if *ln == self.active_line { pal.text_bright } else { pal.text_dim },
            );
            if let Some((_, _, _, g)) = self.galley_cache.get(i) {
                text_painter.galley(
                    Pos2::new(text_clip.left() - self.scroll_x, y),
                    Arc::clone(g),
                    pal.text_primary,
                );
            }
        }

        // Click to highlight a line
        let click_resp = ui.interact(code_rect, Id::new(("lf_canvas", &self.path)), Sense::click());
        if click_resp.clicked() {
            if let Some(pos) = click_resp.interact_pointer_pos() {
                let row_idx = ((pos.y - code_rect.top() + sub_y) / line_h).floor().max(0.0) as u64;
                self.active_line = (start_line_0 + row_idx + 1).clamp(1, total);
            }
        }

        let tint = if pal.is_light {
            Color32::from_rgb(15, 23, 42)
        } else {
            Color32::from_rgb(255, 255, 255)
        };
        let ptr_pos = ctx.input(|i| i.pointer.hover_pos());
        let over_right_cols = ptr_pos.is_some_and(|hp| {
            (show_mm && mm_rect.contains(hp)) || sb_rect.contains(hp)
        });

        // Slim 70px Minimap (capped at 120 chars/line & cached Arc<Galley>)
        if show_mm && mm_rect.width() > 24.0 && mm_rect.height() > 24.0 {
            let mm_font_size = 1.6_f32;
            let mm_line_h = 2.2_f32;
            let mm_pad_x = 3.0_f32;
            let mm_pad_y = 4.0_f32;
            let mm_view_h = (mm_rect.height() - mm_pad_y * 2.0).max(20.0);
            let mm_content_h = total as f64 * mm_line_h as f64;
            let mm_max_scroll = (mm_content_h - mm_view_h as f64).max(0.0);
            let mm_offset_y = scroll_frac * mm_max_scroll;
            let mm_start_line = (mm_offset_y / mm_line_h as f64).floor() as u64;
            let mm_sub_y = (mm_offset_y - mm_start_line as f64 * mm_line_h as f64) as f32;
            let mm_max_vis_lines = (mm_view_h / mm_line_h).ceil() as usize + 2;
            let chunk_h = ((vis_lines as f32) * mm_line_h).clamp(24.0, mm_view_h);

            let mm_key = (mm_start_line, mm_max_vis_lines, total, pal.is_light);
            let mm_galley = match &self.mm_galley_cache {
                Some((k, g)) if *k == mm_key => Arc::clone(g),
                _ => {
                    let mm_rows = self.read_window(mm_start_line, mm_max_vis_lines);
                    let mut mm_slice = String::with_capacity(mm_rows.len() * 48);
                    for (idx, (_, line)) in mm_rows.iter().enumerate() {
                        if idx > 0 {
                            mm_slice.push('\n');
                        }
                        if line.len() <= 120 {
                            mm_slice.push_str(line);
                        } else {
                            let mut end = 120;
                            while end > 0 && !line.is_char_boundary(end) {
                                end -= 1;
                            }
                            mm_slice.push_str(&line[..end]);
                        }
                    }
                    let mm_job = syntax::highlight_code_minimap_for(
                        &self.path,
                        &mm_slice,
                        mm_font_size,
                        mm_line_h,
                    );
                    let g = ui.fonts(|f| f.layout_job(mm_job));
                    self.mm_galley_cache = Some((mm_key, Arc::clone(&g)));
                    g
                }
            };

            let mm_resp = ui.allocate_rect(mm_rect, Sense::click_and_drag());
            let mp = ui.painter_at(mm_rect);
            mp.rect_filled(mm_rect, Rounding::ZERO, pal.bg_editor);
            let vp_span = (mm_content_h.min(mm_view_h as f64) as f32 - chunk_h).max(0.0);
            let vp_y = mm_rect.top() + mm_pad_y + scroll_frac as f32 * vp_span;
            let vp_rect = Rect::from_min_size(
                Pos2::new(mm_rect.left() + 1.0, vp_y),
                Vec2::new((mm_rect.width() - 2.0).max(8.0), chunk_h),
            );
            let vp_alpha = if over_right_cols || mm_resp.dragged() { 0.095 } else { 0.045 };
            mp.rect_filled(vp_rect, Rounding::same(5.0), theme::mix_color(pal.bg_editor, tint, vp_alpha));

            let mm_text_clip = Rect::from_min_max(
                Pos2::new(mm_rect.left() + mm_pad_x, mm_rect.top() + mm_pad_y),
                Pos2::new(
                    (mm_rect.right() - 4.0).max(mm_rect.left() + mm_pad_x + 4.0),
                    (mm_rect.bottom() - mm_pad_y).max(mm_rect.top() + mm_pad_y + 4.0),
                ),
            );
            ui.painter_at(mm_text_clip).galley(
                Pos2::new(mm_rect.left() + mm_pad_x, mm_rect.top() + mm_pad_y - mm_sub_y),
                mm_galley,
                pal.text_primary,
            );

            if (mm_resp.clicked() || mm_resp.dragged()) && max_scroll > 0.0 {
                if let Some(pos) = mm_resp.interact_pointer_pos() {
                    let eff_h = mm_content_h.min(mm_view_h as f64) as f32;
                    let travel = (eff_h - chunk_h).max(1.0);
                    let frac = ((pos.y - mm_rect.top() - mm_pad_y - chunk_h * 0.5) / travel).clamp(0.0, 1.0) as f64;
                    self.scroll_line = frac * max_scroll;
                }
            }
        }

        // Slim custom virtual scrollbar (uses f64 so even billions of lines scroll smoothly)
        let sr = sb_rect;
        let sb_resp = ui.allocate_rect(sb_rect, Sense::click_and_drag());
        let sp = ui.painter_at(sr);
        sp.rect_filled(sr, Rounding::ZERO, pal.bg_editor);
        sp.line_segment([sr.left_top(), sr.left_bottom()], Stroke::new(1.0_f32, pal.border));
        let track_top = sr.top() + 2.0;
        let track_h = (sr.height() - 4.0).max(20.0);
        let vis_frac = (vis_lines as f64 / total.max(1) as f64).clamp(0.0, 1.0);
        let thumb_h = (vis_frac as f32 * track_h).clamp(24.0, track_h);
        let thumb_travel = (track_h - thumb_h).max(0.0);
        let thumb_y = track_top + scroll_frac as f32 * thumb_travel;
        let thumb_rect = Rect::from_min_size(
            Pos2::new(sr.left() + 2.0, thumb_y),
            Vec2::new((sr.width() - 4.0).max(4.0), thumb_h),
        );
        if max_scroll > 0.0 {
            let alpha = if sb_resp.dragged() { 0.36 } else if sb_resp.hovered() || over_right_cols { 0.25 } else { 0.14 };
            sp.rect_filled(thumb_rect, Rounding::same(3.0), theme::mix_color(pal.bg_editor, tint, alpha));
            if sb_resp.clicked() || sb_resp.dragged() {
                if let Some(pos) = sb_resp.interact_pointer_pos() {
                    if thumb_travel > 0.0 {
                        let frac = ((pos.y - track_top - thumb_h * 0.5) / thumb_travel).clamp(0.0, 1.0) as f64;
                        self.scroll_line = frac * max_scroll;
                    }
                }
            }
        }
        // Subtle active-line tick on the scrollbar
        let cur_frac = ((self.active_line.saturating_sub(1)) as f64 / (total.max(2) - 1) as f64).clamp(0.0, 1.0) as f32;
        let cur_y = track_top + cur_frac * (track_h - 2.0).max(0.0);
        sp.rect_filled(
            Rect::from_min_size(Pos2::new(sr.left() + 2.0, cur_y), Vec2::new((sr.width() - 4.0).max(4.0), 1.5)),
            Rounding::same(0.5),
            theme::mix_color(pal.bg_editor, pal.text_bright, 0.72),
        );
    }
}

fn build_sparse_index(path: PathBuf, shared: Arc<LineIndexShared>) {
    let Ok(mut f) = File::open(&path) else {
        shared.done.store(true, Ordering::Relaxed);
        return;
    };
    let mut buf = vec![0u8; READ_CHUNK_BYTES];
    let mut byte_pos = 0u64;
    let mut line_no = 0u64; // 0-indexed line count of completed newlines
    let mut local_stride = INITIAL_STRIDE;
    let mut local_cps = vec![0u64];
    let mut last_flush = std::time::Instant::now();

    loop {
        if shared.cancel.load(Ordering::Relaxed) {
            return;
        }
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        for &b in &buf[..n] {
            byte_pos += 1;
            if b == b'\n' {
                line_no += 1;
                if line_no % local_stride == 0 {
                    local_cps.push(byte_pos);
                    // Double stride when hitting cap -> bounded O(1) memory even on 1 TB files!
                    if local_cps.len() >= MAX_CHECKPOINTS {
                        let compacted: Vec<u64> = local_cps.iter().step_by(2).copied().collect();
                        local_cps = compacted;
                        local_stride *= 2;
                    }
                }
            }
        }
        shared.bytes_scanned.store(byte_pos, Ordering::Relaxed);
        shared.total_lines.store(line_no + 1, Ordering::Relaxed);
        if last_flush.elapsed().as_millis() >= 120 {
            if let Ok(mut g) = shared.checkpoints.lock() {
                g.0 = local_stride;
                g.1 = local_cps.clone();
            }
            last_flush = std::time::Instant::now();
        }
    }
    if let Ok(mut g) = shared.checkpoints.lock() {
        g.0 = local_stride;
        g.1 = local_cps;
    }
    shared.bytes_scanned.store(byte_pos, Ordering::Relaxed);
    shared.total_lines.store(line_no + 1, Ordering::Relaxed);
    shared.done.store(true, Ordering::Relaxed);
}

fn clean_display_line(raw: &[u8]) -> String {
    let trimmed = raw.strip_suffix(b"\r").unwrap_or(raw);
    let mut s = String::from_utf8_lossy(trimmed).into_owned();
    if s.chars().count() > MAX_DISPLAY_CHARS_PER_LINE {
        let end = s
            .char_indices()
            .nth(MAX_DISPLAY_CHARS_PER_LINE)
            .map(|(i, _)| i)
            .unwrap_or(s.len());
        s.truncate(end);
        s.push_str("  ... [line truncated]");
    }
    s
}
