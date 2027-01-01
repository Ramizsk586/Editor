use eframe::egui::Color32;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::merge::*;

/// Line ending style preserved when saving back to disk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineEnding {
    Lf,
    Crlf,
}

pub fn detect_line_ending(text: &str) -> LineEnding {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count().saturating_sub(crlf);
    if crlf > 0 && crlf >= lf {
        LineEnding::Crlf
    } else {
        LineEnding::Lf
    }
}

pub fn normalize_lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn restore_line_ending(text: &str, eol: LineEnding) -> String {
    let norm = normalize_lf(text);
    match eol {
        LineEnding::Lf => norm,
        LineEnding::Crlf => norm.replace('\n', "\r\n"),
    }
}

/// Animation speed preference stored in `EditorSettings`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffAnimSpeed {
    Slow,
    Normal,
    Fast,
    Off,
}

impl DiffAnimSpeed {
    pub fn from_str_key(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "slow" => Self::Slow,
            "fast" => Self::Fast,
            "off" | "none" => Self::Off,
            _ => Self::Normal,
        }
    }

    pub fn as_str_key(self) -> &'static str {
        match self {
            Self::Slow => "slow",
            Self::Normal => "normal",
            Self::Fast => "fast",
            Self::Off => "off",
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Slow => "Slow",
            Self::Normal => "Normal",
            Self::Fast => "Fast",
            Self::Off => "Off",
        }
    }

    /// Target seconds per chunk (before the 10s total apply cap).
    pub fn secs_per_chunk(self) -> f32 {
        match self {
            Self::Slow => 1.8,
            Self::Normal => 1.1,
            Self::Fast => 0.45,
            Self::Off => 0.0,
        }
    }

    pub fn max_total_secs(self) -> f32 {
        match self {
            Self::Slow => 10.0,
            Self::Normal => 10.0,
            Self::Fast => 5.0,
            Self::Off => 0.0,
        }
    }
}

/// Returns true if the OS asks for reduced motion (disables client area animations on Windows).
pub fn system_prefers_reduced_motion() -> bool {
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn SystemParametersInfoW(
                ui_action: u32,
                ui_param: u32,
                pv_param: *mut u32,
                f_win_ini: u32,
            ) -> i32;
        }
        const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
        let mut enabled: u32 = 1;
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut enabled, 0) };
        if ok != 0 {
            return enabled == 0;
        }
    }
    false
}

/// Diff colors following the exact CSS formula from the spec:
///   --diff-add: 46, 160, 67
///   --diff-del: 248, 81, 73
///   background alpha = 0.08 + 0.32 * intensity
pub fn diff_add_bg(intensity: f32) -> Color32 {
    let t = intensity.clamp(0.1, 1.0);
    let a = ((0.08 + 0.32 * t) * 255.0).round().clamp(16.0, 128.0) as u8;
    Color32::from_rgba_unmultiplied(46, 160, 67, a)
}

pub fn diff_del_bg(intensity: f32) -> Color32 {
    let t = intensity.clamp(0.1, 1.0);
    let a = ((0.08 + 0.32 * t) * 255.0).round().clamp(16.0, 128.0) as u8;
    Color32::from_rgba_unmultiplied(248, 81, 73, a)
}

pub fn diff_add_border(intensity: f32) -> Color32 {
    let t = intensity.clamp(0.1, 1.0);
    let a = ((0.22 + 0.60 * t) * 255.0).round().clamp(45.0, 225.0) as u8;
    Color32::from_rgba_unmultiplied(46, 160, 67, a)
}

pub fn diff_del_border(intensity: f32) -> Color32 {
    let t = intensity.clamp(0.1, 1.0);
    let a = ((0.22 + 0.60 * t) * 255.0).round().clamp(45.0, 225.0) as u8;
    Color32::from_rgba_unmultiplied(248, 81, 73, a)
}

pub fn diff_add_solid(is_light: bool) -> Color32 {
    if is_light {
        Color32::from_rgb(26, 127, 55)
    } else {
        Color32::from_rgb(63, 185, 80)
    }
}

pub fn diff_del_solid(is_light: bool) -> Color32 {
    if is_light {
        Color32::from_rgb(207, 34, 46)
    } else {
        Color32::from_rgb(248, 81, 73)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Existing,
    NewFile,
    DeletedFile,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChunkStatus {
    Pending,
    Accepted,
    Rejected,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChunkAnimState {
    Waiting,
    /// Showing red old lines before new green lines type in (or finished step for delete-only).
    ShowingOld,
    /// Typing green replacement/added lines progressively.
    TypingNew,
    Done,
}

#[derive(Clone, Debug)]
pub struct DiffChunk {
    pub id: usize,
    /// 0-indexed start line in `base_lines` where this chunk anchors.
    /// For pure insertions at EOF, `anchor_line == base_lines.len()`.
    pub anchor_line: usize,
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub status: ChunkStatus,
    pub anim_state: ChunkAnimState,
    /// Number of chars revealed inside `new_lines` (across lines joined by `\n`).
    pub shown_chars: usize,
}

impl DiffChunk {
    pub fn total_new_chars(&self) -> usize {
        if self.new_lines.is_empty() {
            return 0;
        }
        self.new_lines.iter().map(|s| s.chars().count()).sum::<usize>()
            + self.new_lines.len().saturating_sub(1)
    }

    pub fn is_resolved(&self) -> bool {
        self.status != ChunkStatus::Pending
    }

    pub fn added_count(&self) -> usize {
        self.new_lines.len()
    }

    pub fn removed_count(&self) -> usize {
        self.old_lines.len()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReviewPhase {
    Animating,
    Pending,
    Resolved,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockApplyStatus {
    Applying,
    ReviewPending,
    Accepted,
    Rejected,
    PartlyAccepted,
}

impl BlockApplyStatus {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Applying => "Applying…",
            Self::ReviewPending => "Review pending",
            Self::Accepted => "Accepted",
            Self::Rejected => "Rejected",
            Self::PartlyAccepted => "Partly accepted",
        }
    }
}

#[derive(Clone, Debug)]
pub struct BlockBadgeInfo {
    pub status: BlockApplyStatus,
    pub file_path: PathBuf,
    pub file_name: String,
    pub added: usize,
    pub removed: usize,
}

#[derive(Clone, Debug)]
pub struct FileReview {
    pub path: PathBuf,
    pub file_kind: FileKind,
    pub eol: LineEnding,
    pub had_trailing_nl: bool,
    pub original_text: String,
    pub base_lines: Vec<String>,
    pub chunks: Vec<DiffChunk>,
    pub active_chunk_idx: usize,
    pub phase: ReviewPhase,
    pub anim_chunk_idx: usize,
    pub anim_chunk_elapsed: f32,
    pub anim_total_elapsed: f32,
    pub anim_per_chunk_secs: f32,
    pub anim_total_budget_secs: f32,
    pub anim_user_scrolled: bool,
    pub anim_scroll_target_line: Option<usize>,
    pub source_block_ids: Vec<u64>,
    pub conflict_warning: Option<String>,
    pub pending_delete_on_accept: bool,
}

impl FileReview {
    pub fn new(
        path: PathBuf,
        file_kind: FileKind,
        original_raw: &str,
        proposed_raw: &str,
        speed: DiffAnimSpeed,
        source_block_id: Option<u64>,
        conflict_warning: Option<String>,
    ) -> Self {
        let eol = if file_kind == FileKind::NewFile {
            LineEnding::Lf
        } else {
            detect_line_ending(original_raw)
        };
        let orig_norm = normalize_lf(original_raw);
        let prop_norm = normalize_lf(proposed_raw);
        let had_trailing_nl = if file_kind == FileKind::NewFile {
            prop_norm.ends_with('\n')
        } else {
            orig_norm.ends_with('\n')
        };

        let base_lines = split_lines_exact(&orig_norm);
        let prop_lines = split_lines_exact(&prop_norm);
        let mut chunks = build_chunks(&base_lines, &prop_lines);

        let reduced = system_prefers_reduced_motion();
        let animate = !reduced && speed != DiffAnimSpeed::Off && !chunks.is_empty();
        let total_budget = speed.max_total_secs().max(0.1);
        let per_chunk = if chunks.is_empty() {
            0.0
        } else {
            let desired = speed.secs_per_chunk();
            (total_budget / chunks.len() as f32).min(desired).max(0.18)
        };

        if animate {
            for c in &mut chunks {
                c.anim_state = ChunkAnimState::Waiting;
                c.shown_chars = 0;
            }
            if let Some(first) = chunks.first_mut() {
                first.anim_state = if !first.old_lines.is_empty() {
                    ChunkAnimState::ShowingOld
                } else {
                    ChunkAnimState::TypingNew
                };
            }
        } else {
            for c in &mut chunks {
                c.anim_state = ChunkAnimState::Done;
                c.shown_chars = c.total_new_chars();
            }
        }

        let phase = if chunks.is_empty() {
            ReviewPhase::Resolved
        } else if animate {
            ReviewPhase::Animating
        } else {
            ReviewPhase::Pending
        };

        let mut source_block_ids = Vec::new();
        if let Some(bid) = source_block_id {
            source_block_ids.push(bid);
        }

        let scroll_target = chunks.first().map(|c| c.anchor_line);

        Self {
            path,
            file_kind,
            eol,
            had_trailing_nl,
            original_text: orig_norm,
            base_lines,
            chunks,
            active_chunk_idx: 0,
            phase,
            anim_chunk_idx: 0,
            anim_chunk_elapsed: 0.0,
            anim_total_elapsed: 0.0,
            anim_per_chunk_secs: per_chunk,
            anim_total_budget_secs: total_budget,
            anim_user_scrolled: false,
            anim_scroll_target_line: if animate { scroll_target } else { None },
            source_block_ids,
            conflict_warning,
            pending_delete_on_accept: file_kind == FileKind::DeletedFile,
        }
    }

    /// Totals across ALL chunks in this review: `(added_lines, removed_lines)`.
    pub fn diff_counts(&self) -> (usize, usize) {
        let mut add = 0usize;
        let mut rem = 0usize;
        for c in &self.chunks {
            add += c.added_count();
            rem += c.removed_count();
        }
        (add, rem)
    }

    pub fn pending_count(&self) -> usize {
        self.chunks.iter().filter(|c| !c.is_resolved()).count()
    }

    pub fn accepted_count(&self) -> usize {
        self.chunks
            .iter()
            .filter(|c| c.status == ChunkStatus::Accepted)
            .count()
    }

    pub fn rejected_count(&self) -> usize {
        self.chunks
            .iter()
            .filter(|c| c.status == ChunkStatus::Rejected)
            .count()
    }

    pub fn overall_status(&self) -> BlockApplyStatus {
        if self.phase == ReviewPhase::Animating {
            return BlockApplyStatus::Applying;
        }
        let pending = self.pending_count();
        if pending > 0 {
            return BlockApplyStatus::ReviewPending;
        }
        let acc = self.accepted_count();
        let rej = self.rejected_count();
        if acc > 0 && rej == 0 {
            BlockApplyStatus::Accepted
        } else if rej > 0 && acc == 0 {
            BlockApplyStatus::Rejected
        } else if acc > 0 && rej > 0 {
            BlockApplyStatus::PartlyAccepted
        } else {
            BlockApplyStatus::Accepted
        }
    }

    /// Advances the writing animation by `dt` seconds. Returns true if still animating.
    pub fn tick_animation(&mut self, dt: f32) -> bool {
        if self.phase != ReviewPhase::Animating {
            return false;
        }
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.anim_total_elapsed += dt;
        if self.anim_total_elapsed >= self.anim_total_budget_secs
            || self.anim_chunk_idx >= self.chunks.len()
        {
            self.skip_animation();
            return false;
        }

        self.anim_chunk_elapsed += dt;
        let idx = self.anim_chunk_idx;
        let dur = self.anim_per_chunk_secs.max(0.15);
        let chunk = &mut self.chunks[idx];

        let has_old = !chunk.old_lines.is_empty();
        let has_new = !chunk.new_lines.is_empty();
        let old_phase_dur = if has_old && has_new {
            dur * 0.30
        } else if has_old {
            dur * 0.55
        } else {
            0.0
        };

        if has_old && self.anim_chunk_elapsed < old_phase_dur {
            chunk.anim_state = ChunkAnimState::ShowingOld;
            chunk.shown_chars = 0;
        } else if has_new {
            chunk.anim_state = ChunkAnimState::TypingNew;
            let typing_dur = (dur - old_phase_dur).max(0.10);
            let frac = ((self.anim_chunk_elapsed - old_phase_dur) / typing_dur).clamp(0.0, 1.0);
            let total = chunk.total_new_chars();
            chunk.shown_chars = ((total as f32) * frac).ceil() as usize;
            if chunk.shown_chars > total {
                chunk.shown_chars = total;
            }
            if frac >= 1.0 {
                chunk.anim_state = ChunkAnimState::Done;
                chunk.shown_chars = total;
                self.advance_anim_chunk();
            }
        } else {
            // Delete-only chunk: old lines turned red with no typing.
            chunk.anim_state = ChunkAnimState::Done;
            self.advance_anim_chunk();
        }

        self.phase == ReviewPhase::Animating
    }

    fn advance_anim_chunk(&mut self) {
        self.anim_chunk_idx += 1;
        self.anim_chunk_elapsed = 0.0;
        if self.anim_chunk_idx >= self.chunks.len() {
            self.phase = ReviewPhase::Pending;
            self.anim_scroll_target_line = None;
        } else {
            let next = &mut self.chunks[self.anim_chunk_idx];
            next.anim_state = if !next.old_lines.is_empty() {
                ChunkAnimState::ShowingOld
            } else {
                ChunkAnimState::TypingNew
            };
            self.active_chunk_idx = self.anim_chunk_idx;
            if !self.anim_user_scrolled {
                self.anim_scroll_target_line = Some(next.anchor_line);
            }
        }
    }

    /// Jumps straight to the finished diff pending review.
    pub fn skip_animation(&mut self) {
        for c in &mut self.chunks {
            c.anim_state = ChunkAnimState::Done;
            c.shown_chars = c.total_new_chars();
        }
        self.anim_chunk_idx = self.chunks.len();
        self.anim_scroll_target_line = None;
        if self.pending_count() > 0 {
            self.phase = ReviewPhase::Pending;
        } else {
            self.phase = ReviewPhase::Resolved;
        }
    }

    pub fn accept_chunk(&mut self, chunk_id: usize) {
        if let Some(c) = self.chunks.iter_mut().find(|c| c.id == chunk_id) {
            c.status = ChunkStatus::Accepted;
            c.anim_state = ChunkAnimState::Done;
            c.shown_chars = c.total_new_chars();
        }
        self.after_chunk_decision();
    }

    pub fn reject_chunk(&mut self, chunk_id: usize) {
        if let Some(c) = self.chunks.iter_mut().find(|c| c.id == chunk_id) {
            c.status = ChunkStatus::Rejected;
            c.anim_state = ChunkAnimState::Done;
        }
        self.after_chunk_decision();
    }

    pub fn accept_all(&mut self) {
        for c in &mut self.chunks {
            if c.status == ChunkStatus::Pending {
                c.status = ChunkStatus::Accepted;
                c.anim_state = ChunkAnimState::Done;
                c.shown_chars = c.total_new_chars();
            }
        }
        self.phase = ReviewPhase::Resolved;
        self.anim_scroll_target_line = None;
    }

    pub fn reject_all(&mut self) {
        for c in &mut self.chunks {
            if c.status == ChunkStatus::Pending {
                c.status = ChunkStatus::Rejected;
                c.anim_state = ChunkAnimState::Done;
            }
        }
        self.phase = ReviewPhase::Resolved;
        self.anim_scroll_target_line = None;
    }

    fn after_chunk_decision(&mut self) {
        if self.pending_count() == 0 {
            self.phase = ReviewPhase::Resolved;
            self.anim_scroll_target_line = None;
        } else if self
            .chunks
            .get(self.active_chunk_idx)
            .is_none_or(|c| c.is_resolved())
        {
            if let Some(pos) = self.chunks.iter().position(|c| !c.is_resolved()) {
                self.active_chunk_idx = pos;
            }
        }
    }

    pub fn next_pending_chunk(&mut self) -> Option<usize> {
        if self.chunks.is_empty() {
            return None;
        }
        let n = self.chunks.len();
        for step in 1..=n {
            let idx = (self.active_chunk_idx + step) % n;
            if !self.chunks[idx].is_resolved() {
                self.active_chunk_idx = idx;
                return Some(self.chunks[idx].anchor_line);
            }
        }
        None
    }

    pub fn prev_pending_chunk(&mut self) -> Option<usize> {
        if self.chunks.is_empty() {
            return None;
        }
        let n = self.chunks.len();
        for step in 1..=n {
            let idx = (self.active_chunk_idx + n - step) % n;
            if !self.chunks[idx].is_resolved() {
                self.active_chunk_idx = idx;
                return Some(self.chunks[idx].anchor_line);
            }
        }
        None
    }

    /// Reconstructs the LF-normalized content containing **original + ACCEPTED chunks ONLY**.
    /// Ghost deleted lines and unreviewed pending additions are never included.
    pub fn materialized_lf(&self) -> String {
        let mut out: Vec<&str> = Vec::with_capacity(self.base_lines.len() + 16);
        let mut cur = 0usize;
        for c in &self.chunks {
            let anchor = c.anchor_line.min(self.base_lines.len());
            while cur < anchor {
                out.push(self.base_lines[cur].as_str());
                cur += 1;
            }
            match c.status {
                ChunkStatus::Accepted => {
                    for nl in &c.new_lines {
                        out.push(nl.as_str());
                    }
                    cur = (anchor + c.old_lines.len()).min(self.base_lines.len());
                }
                ChunkStatus::Rejected | ChunkStatus::Pending => {
                    let end = (anchor + c.old_lines.len()).min(self.base_lines.len());
                    while cur < end {
                        out.push(self.base_lines[cur].as_str());
                        cur += 1;
                    }
                }
            }
        }
        while cur < self.base_lines.len() {
            out.push(self.base_lines[cur].as_str());
            cur += 1;
        }
        let mut s = out.join("\n");
        if self.had_trailing_nl && !s.is_empty() && !s.ends_with('\n') {
            s.push('\n');
        }
        s
    }

    /// Returns the exact bytes to save to disk (original line endings preserved).
    pub fn materialized_disk_content(&self) -> String {
        restore_line_ending(&self.materialized_lf(), self.eol)
    }

    /// Returns `(current_1_based_pending_pos, total_pending)` for display like `"2 of 5"`.
    pub fn pending_position_counter(&self) -> (usize, usize) {
        let pending_indices: Vec<usize> = self
            .chunks
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_resolved())
            .map(|(i, _)| i)
            .collect();
        let total = pending_indices.len();
        if total == 0 {
            return (0, 0);
        }
        let pos = pending_indices
            .iter()
            .position(|&i| i == self.active_chunk_idx)
            .map(|p| p + 1)
            .unwrap_or(1);
        (pos, total)
    }

    /// Returns true if the entire deleted file should be removed from disk right now.
    pub fn should_delete_file_on_disk(&self) -> bool {
        self.pending_delete_on_accept
            && self.phase == ReviewPhase::Resolved
            && self.accepted_count() > 0
            && self.rejected_count() == 0
            && self.pending_count() == 0
    }
}

#[derive(Clone, Debug)]
pub struct Checkpoint {
    pub id: u64,
    pub label: String,
    pub files: Vec<(PathBuf, Option<String>)>,
}

#[derive(Clone, Debug)]
pub struct UndoEntry {
    pub label: String,
    /// `(path, original_content_on_disk_or_None_if_new_file)`
    pub files: Vec<(PathBuf, Option<String>)>,
}

#[derive(Default)]
pub struct ReviewManager {
    pub reviews: Vec<FileReview>,
    pub checkpoints: Vec<Checkpoint>,
    pub undo_stack: Vec<UndoEntry>,
    pub block_badges: HashMap<u64, BlockBadgeInfo>,
    next_checkpoint_id: u64,
}

impl ReviewManager {
    pub fn get(&self, path: &Path) -> Option<&FileReview> {
        self.reviews
            .iter()
            .find(|r| r.path == path && r.phase != ReviewPhase::Resolved)
    }

    pub fn get_mut(&mut self, path: &Path) -> Option<&mut FileReview> {
        self.reviews
            .iter_mut()
            .find(|r| r.path == path && r.phase != ReviewPhase::Resolved)
    }

    pub fn has_active_review(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    pub fn active_reviews(&self) -> Vec<&FileReview> {
        self.reviews
            .iter()
            .filter(|r| r.phase != ReviewPhase::Resolved)
            .collect()
    }

    pub fn has_block_applied(&self, block_id: u64) -> bool {
        self.block_badges.contains_key(&block_id)
    }

    pub fn create_checkpoint(&mut self, label: String, files: Vec<(PathBuf, Option<String>)>) -> u64 {
        self.next_checkpoint_id += 1;
        let id = self.next_checkpoint_id;
        self.checkpoints.push(Checkpoint {
            id,
            label: label.clone(),
            files: files.clone(),
        });
        if self.checkpoints.len() > 25 {
            self.checkpoints.remove(0);
        }
        self.undo_stack.push(UndoEntry { label, files });
        if self.undo_stack.len() > 50 {
            self.undo_stack.remove(0);
        }
        id
    }

    pub fn sync_badges(&mut self) {
        for r in &self.reviews {
            let (added, removed) = r.diff_counts();
            let status = r.overall_status();
            let file_name = r
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string();
            for &bid in &r.source_block_ids {
                self.block_badges.insert(
                    bid,
                    BlockBadgeInfo {
                        status,
                        file_path: r.path.clone(),
                        file_name: file_name.clone(),
                        added,
                        removed,
                    },
                );
            }
        }
    }

    pub fn tick_all(&mut self, dt: f32) -> bool {
        let mut any = false;
        for r in &mut self.reviews {
            if r.tick_animation(dt) {
                any = true;
            }
        }
        self.sync_badges();
        any
    }

    pub fn cleanup_resolved(&mut self) -> Vec<FileReview> {
        self.sync_badges();
        let mut done = Vec::new();
        let mut keep = Vec::new();
        for r in self.reviews.drain(..) {
            if r.phase == ReviewPhase::Resolved {
                done.push(r);
            } else {
                keep.push(r);
            }
        }
        self.reviews = keep;
        done
    }
}

