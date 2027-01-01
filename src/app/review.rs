use eframe::egui::Color32;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

/// Splits text into lines preserving empty lines accurately (without turning a trailing `\n`
/// into an extra spurious blank line).
pub fn split_lines_exact(norm_lf: &str) -> Vec<String> {
    if norm_lf.is_empty() {
        return Vec::new();
    }
    let stripped = norm_lf.strip_suffix('\n').unwrap_or(norm_lf);
    stripped.split('\n').map(|s| s.to_string()).collect()
}

/// Result of attempting to merge an AI-proposed snippet into an existing file.
#[derive(Debug)]
pub enum MergeResult {
    Merged(String),
    Ambiguous(String),
    NoMatch(String),
}

/// Safely merges an AI-proposed code block into `original`.
/// - If `is_full_file` is true, or `original` is empty, returns `Merged(proposed)`.
/// - If `proposed` contains ellipsis markers (`// ... existing code ...`, `# ...`, `/* ... */`, `...`),
///   splits on markers and matches each anchor uniquely.
/// - If `proposed` looks like a partial snippet (e.g., a single function from chat Apply),
///   searches for the unique matching region in `original`. Never wipes the rest of the file!
pub fn merge_proposed_content(original: &str, proposed: &str, is_full_file: bool) -> MergeResult {
    let orig_norm = normalize_lf(original);
    let prop_norm = normalize_lf(proposed);
    if is_full_file || orig_norm.trim().is_empty() {
        return MergeResult::Merged(prop_norm);
    }

    let orig_lines = split_lines_exact(&orig_norm);
    let prop_lines = split_lines_exact(&prop_norm);
    if prop_lines.is_empty() {
        return MergeResult::NoMatch("Proposed code block is empty.".to_string());
    }

    // Check for explicit ellipsis markers like `// ... existing code ...`
    if prop_lines.iter().any(|l| is_ellipsis_marker(l)) {
        return merge_with_ellipsis_markers(&orig_lines, &prop_lines, orig_norm.ends_with('\n'));
    }

    // Exact match already? Nothing to change.
    if orig_norm.trim_end_matches('\n') == prop_norm.trim_end_matches('\n') {
        return MergeResult::Merged(orig_norm);
    }

    // Heuristic: if proposed is very large relative to original (>= 75% line count and shares >= 40% lines),
    // treat as a full file rewrite.
    if prop_lines.len() * 10 >= orig_lines.len().max(1) * 7 {
        let orig_set: std::collections::HashSet<&str> =
            orig_lines.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        let shared = prop_lines
            .iter()
            .filter(|l| !l.trim().is_empty() && orig_set.contains(l.trim()))
            .count();
        let prop_nonempty = prop_lines.iter().filter(|l| !l.trim().is_empty()).count().max(1);
        if shared * 10 >= prop_nonempty * 3 {
            return MergeResult::Merged(prop_norm);
        }
    }

    // Partial snippet: match by first non-empty line (e.g., function/struct/def/class signature)
    // and optional last line / closing brace.
    let first_sig = prop_lines
        .iter()
        .find(|l| !l.trim().is_empty())
        .map(|s| s.trim());
    let Some(sig) = first_sig else {
        return MergeResult::NoMatch("Proposed snippet contains only whitespace.".to_string());
    };

    let mut matches: Vec<usize> = orig_lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim() == sig)
        .map(|(i, _)| i)
        .collect();

    // Secondary fuzzy match on function/class/struct header name if exact header was tweaked
    if matches.is_empty() {
        if let Some(header_key) = extract_header_key(sig) {
            matches = orig_lines
                .iter()
                .enumerate()
                .filter(|(_, l)| extract_header_key(l.trim()).as_deref() == Some(header_key.as_str()))
                .map(|(i, _)| i)
                .collect();
        }
    }

    if matches.is_empty() {
        return MergeResult::NoMatch(format!(
            "Could not uniquely locate `{sig}` in the file. Keeping file unchanged."
        ));
    }
    if matches.len() > 1 {
        return MergeResult::Ambiguous(format!(
            "Found {} matches for `{sig}` in the file. Keeping file unchanged — select the exact lines or ask AI for a targeted edit.",
            matches.len()
        ));
    }

    let start = matches[0];
    let end = find_region_end(&orig_lines, start, &prop_lines);
    let mut merged = Vec::with_capacity(orig_lines.len() + prop_lines.len());
    merged.extend_from_slice(&orig_lines[..start]);
    // Preserve base indentation of the matched start line if snippet starts unindented
    let base_indent = leading_ws(&orig_lines[start]);
    let prop_indent = prop_lines
        .iter()
        .find(|l| !l.trim().is_empty())
        .map(|l| leading_ws(l))
        .unwrap_or("");
    if !base_indent.is_empty() && prop_indent.is_empty() {
        for l in &prop_lines {
            if l.is_empty() {
                merged.push(String::new());
            } else {
                merged.push(format!("{base_indent}{l}"));
            }
        }
    } else {
        merged.extend_from_slice(&prop_lines);
    }
    if end < orig_lines.len() {
        merged.extend_from_slice(&orig_lines[end..]);
    }

    let mut out = merged.join("\n");
    if orig_norm.ends_with('\n') && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    MergeResult::Merged(out)
}

fn is_ellipsis_marker(line: &str) -> bool {
    let t = line.trim().to_ascii_lowercase();
    if t == "..." {
        return true;
    }
    (t.contains("...") || t.contains("…"))
        && (t.contains("existing")
            || t.contains("unchanged")
            || t.contains("rest of")
            || t.contains("omit")
            || t.contains("same as"))
        && (t.starts_with("//") || t.starts_with('#') || t.starts_with("/*") || t.starts_with("<!--"))
}

fn merge_with_ellipsis_markers(
    orig: &[String],
    prop: &[String],
    trailing_nl: bool,
) -> MergeResult {
    // Split proposed lines into chunks separated by ellipsis marker lines.
    let mut parts: Vec<Vec<&str>> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for line in prop {
        if is_ellipsis_marker(line) {
            if !cur.is_empty() {
                parts.push(cur);
                cur = Vec::new();
            }
        } else {
            cur.push(line.as_str());
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    if parts.is_empty() {
        return MergeResult::NoMatch("Snippet only contained ellipsis markers.".to_string());
    }

    let mut out: Vec<String> = Vec::new();
    let mut orig_cursor = 0usize;
    for part in parts {
        let anchor_line = match part.iter().find(|l| !l.trim().is_empty()) {
            Some(l) => l.trim(),
            None => continue,
        };
        let found: Vec<usize> = orig
            .iter()
            .enumerate()
            .skip(orig_cursor)
            .filter(|(_, l)| l.trim() == anchor_line)
            .map(|(i, _)| i)
            .collect();
        if found.is_empty() {
            return MergeResult::NoMatch(format!(
                "Could not locate anchor `{anchor_line}` while merging partial snippet."
            ));
        }
        if found.len() > 1 {
            return MergeResult::Ambiguous(format!(
                "Found {} matches for anchor `{anchor_line}` while merging partial snippet.",
                found.len()
            ));
        }
        let start = found[0];
        out.extend_from_slice(&orig[orig_cursor..start]);
        let end = (start + part.len()).min(orig.len());
        for l in &part {
            out.push((*l).to_string());
        }
        orig_cursor = end;
    }
    if orig_cursor < orig.len() {
        out.extend_from_slice(&orig[orig_cursor..]);
    }

    let mut s = out.join("\n");
    if trailing_nl && !s.is_empty() && !s.ends_with('\n') {
        s.push('\n');
    }
    MergeResult::Merged(s)
}

fn find_region_end(orig: &[String], start: usize, prop: &[String]) -> usize {
    // 1. If proposed has a distinctive last non-empty line, try matching it after `start`.
    let last_prop = prop.iter().rev().find(|l| !l.trim().is_empty()).map(|s| s.trim());
    if let Some(lp) = last_prop {
        if !matches!(
            lp,
            "}" | "};" | "});" | ");" | "]," | "end" | ")" | "]" | "return;" | "return None;" | "return None" | "pass"
        ) && start + 1 < orig.len()
        {
            let max_search = (start + prop.len() + 25).min(orig.len());
            if let Some(pos) = orig[start + 1..max_search]
                .iter()
                .position(|l| l.trim() == lp)
            {
                return start + 1 + pos + 1;
            }
        }
    }

    // 2. Brace-depth matching for C/JS/TS/Rust/Java/Go blocks (ignoring strings & comments).
    let first = orig[start].trim();
    if first.contains('{') || prop.iter().any(|l| l.contains('{')) {
        let mut depth = 0i32;
        let mut seen_open = false;
        let mut in_block_comment = false;
        for (idx, line) in orig.iter().enumerate().skip(start) {
            let bytes = line.as_bytes();
            let mut k = 0usize;
            let mut in_str: Option<u8> = None;
            while k < bytes.len() {
                if in_block_comment {
                    if k + 1 < bytes.len() && bytes[k] == b'*' && bytes[k + 1] == b'/' {
                        in_block_comment = false;
                        k += 2;
                    } else {
                        k += 1;
                    }
                    continue;
                }
                if let Some(q) = in_str {
                    if bytes[k] == b'\\' {
                        k += 2;
                        continue;
                    }
                    if bytes[k] == q {
                        in_str = None;
                    }
                    k += 1;
                    continue;
                }
                if k + 1 < bytes.len() && bytes[k] == b'/' && bytes[k + 1] == b'/' {
                    break;
                }
                if k + 1 < bytes.len() && bytes[k] == b'/' && bytes[k + 1] == b'*' {
                    in_block_comment = true;
                    k += 2;
                    continue;
                }
                if bytes[k] == b'"' {
                    in_str = Some(b'"');
                    k += 1;
                    continue;
                }
                if bytes[k] == b'{' {
                    depth += 1;
                    seen_open = true;
                } else if bytes[k] == b'}' {
                    depth -= 1;
                }
                k += 1;
            }
            if seen_open && depth <= 0 {
                return idx + 1;
            }
        }
    }

    // 3. Indentation-based block matching for Python (`def `, `class `).
    if first.starts_with("def ") || first.starts_with("async def ") || first.starts_with("class ") {
        let base_ws = leading_ws(&orig[start]).len();
        let mut end = start + 1;
        while end < orig.len() {
            let l = &orig[end];
            if !l.trim().is_empty() && leading_ws(l).len() <= base_ws {
                break;
            }
            end += 1;
        }
        return end;
    }

    // 4. Fallback: replace same number of lines as proposed (bounded by file end).
    (start + prop.len()).min(orig.len())
}

fn leading_ws(line: &str) -> &str {
    let trimmed = line.trim_start();
    &line[..line.len() - trimmed.len()]
}

fn extract_header_key(sig: &str) -> Option<String> {
    for kw in ["fn ", "pub fn ", "async fn ", "pub async fn ", "function ", "async function ", "def ", "async def ", "class ", "struct ", "enum ", "impl "] {
        if let Some(rest) = sig.strip_prefix(kw) {
            let ident: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !ident.is_empty() {
                return Some(format!("{kw}{ident}"));
            }
        }
    }
    None
}

/// Computes an exact line diff between `old` and `new` and groups consecutive
/// changes into `DiffChunk`s (adjacent red + green = 1 chunk; unchanged line splits chunks).
pub fn build_chunks(old: &[String], new: &[String]) -> Vec<DiffChunk> {
    let old_len = old.len();
    let new_len = new.len();

    // Fast common prefix / suffix trimming
    let mut prefix = 0usize;
    while prefix < old_len && prefix < new_len && old[prefix] == new[prefix] {
        prefix += 1;
    }
    if prefix == old_len && prefix == new_len {
        return Vec::new();
    }

    let mut suffix = 0usize;
    while suffix < (old_len - prefix)
        && suffix < (new_len - prefix)
        && old[old_len - 1 - suffix] == new[new_len - 1 - suffix]
    {
        suffix += 1;
    }

    let old_mid = &old[prefix..old_len - suffix];
    let new_mid = &new[prefix..new_len - suffix];
    let m = old_mid.len();
    let n = new_mid.len();

    // If huge middle diff, emit a single chunk to stay responsive.
    if m.saturating_mul(n) > 250_000 {
        return vec![DiffChunk {
            id: 0,
            anchor_line: prefix,
            old_lines: old_mid.to_vec(),
            new_lines: new_mid.to_vec(),
            status: ChunkStatus::Pending,
            anim_state: ChunkAnimState::Done,
            shown_chars: 0,
        }];
    }

    let mut dp = vec![vec![0u32; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if old_mid[i] == new_mid[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    // Walk LCS to emit chunks grouped cleanly whenever a gap of unchanged lines separates edits.
    let mut chunks: Vec<DiffChunk> = Vec::new();
    let mut cur_anchor: Option<usize> = None;
    let mut cur_old: Vec<String> = Vec::new();
    let mut cur_new: Vec<String> = Vec::new();

    let flush = |chunks: &mut Vec<DiffChunk>,
                 cur_anchor: &mut Option<usize>,
                 cur_old: &mut Vec<String>,
                 cur_new: &mut Vec<String>| {
        if !cur_old.is_empty() || !cur_new.is_empty() {
            let id = chunks.len();
            chunks.push(DiffChunk {
                id,
                anchor_line: cur_anchor.take().unwrap_or(prefix),
                old_lines: std::mem::take(cur_old),
                new_lines: std::mem::take(cur_new),
                status: ChunkStatus::Pending,
                anim_state: ChunkAnimState::Done,
                shown_chars: 0,
            });
        } else {
            *cur_anchor = None;
        }
    };

    let (mut i, mut j) = (0usize, 0usize);
    while i < m || j < n {
        if i < m && j < n && old_mid[i] == new_mid[j] {
            flush(&mut chunks, &mut cur_anchor, &mut cur_old, &mut cur_new);
            i += 1;
            j += 1;
        } else if i < m && (j == n || dp[i + 1][j] >= dp[i][j + 1]) {
            if cur_anchor.is_none() {
                cur_anchor = Some(prefix + i);
            }
            cur_old.push(old_mid[i].clone());
            i += 1;
        } else {
            if cur_anchor.is_none() {
                cur_anchor = Some(prefix + i);
            }
            cur_new.push(new_mid[j].clone());
            j += 1;
        }
    }
    flush(&mut chunks, &mut cur_anchor, &mut cur_old, &mut cur_new);
    chunks
}

/// Computes a stable hash ID for a chat code block so Apply cannot double-apply the same block.
pub fn stable_block_id(msg_id: u64, code: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in msg_id.to_le_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    for b in code.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_consecutive_new_lines_form_one_chunk() {
        let old = split_lines_exact("a\nb\n");
        let new = split_lines_exact("a\nx\ny\nb\n");
        let chunks = build_chunks(&old, &new);
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].old_lines.is_empty());
        assert_eq!(chunks[0].new_lines, vec!["x", "y"]);
    }

    #[test]
    fn changing_one_line_gives_one_red_and_green_chunk() {
        let old = split_lines_exact("a\nlet sum = 0\nb\n");
        let new = split_lines_exact("a\nlet sum = 0;\nb\n");
        let chunks = build_chunks(&old, &new);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].old_lines, vec!["let sum = 0"]);
        assert_eq!(chunks[0].new_lines, vec!["let sum = 0;"]);
    }

    #[test]
    fn unchanged_line_splits_two_chunks() {
        let old = split_lines_exact("a\nb\nc\nd\ne\n");
        let new = split_lines_exact("a\nB\nc\nD\ne\n");
        let chunks = build_chunks(&old, &new);
        assert_eq!(chunks.len(), 2);
    }

    #[test]
    fn accept_and_reject_all_match_exact_text() {
        let orig = "a\nlet sum = 0\nreturn sum;\n";
        let prop = "a\nlet sum = 0;\nconst tax = 0.18;\nreturn sum;\n";
        let mut r = FileReview::new(
            PathBuf::from("test.js"),
            FileKind::Existing,
            orig,
            prop,
            DiffAnimSpeed::Off,
            None,
            None,
        );
        // Before accepting, disk content stays exact original!
        assert_eq!(r.materialized_lf(), orig);
        r.reject_all();
        assert_eq!(r.materialized_lf(), orig);

        let mut r2 = FileReview::new(
            PathBuf::from("test.js"),
            FileKind::Existing,
            orig,
            prop,
            DiffAnimSpeed::Off,
            None,
            None,
        );
        r2.accept_all();
        assert_eq!(r2.materialized_lf(), prop);
    }

    #[test]
    fn crlf_highlights_only_real_changes_and_preserves_crlf() {
        let orig = "line1\r\nold\r\nline3\r\n";
        let prop = "line1\nnew\nline3\n";
        let mut r = FileReview::new(
            PathBuf::from("win.txt"),
            FileKind::Existing,
            orig,
            prop,
            DiffAnimSpeed::Off,
            None,
            None,
        );
        assert_eq!(r.eol, LineEnding::Crlf);
        assert_eq!(r.chunks.len(), 1);
        assert_eq!(r.chunks[0].old_lines, vec!["old"]);
        assert_eq!(r.chunks[0].new_lines, vec!["new"]);
        r.accept_all();
        assert_eq!(r.materialized_disk_content(), "line1\r\nnew\r\nline3\r\n");
    }

    #[test]
    fn partial_snippet_merges_without_wiping_file() {
        let orig = "fn keep_top() {}\n\nfn target() {\n    let x = 1;\n}\n\nfn keep_bottom() {}\n";
        let snippet = "fn target() {\n    let x = 42;\n}";
        match merge_proposed_content(orig, snippet, false) {
            MergeResult::Merged(out) => {
                assert!(out.contains("fn keep_top() {}"));
                assert!(out.contains("let x = 42;"));
                assert!(out.contains("fn keep_bottom() {}"));
            }
            other => panic!("expected Merged, got {other:?}"),
        }
    }

    #[test]
    fn partial_snippet_no_match_never_wipes_file() {
        let orig = "fn keep_a() {}\nfn keep_b() {}\nfn keep_c() {}\nfn keep_d() {}\nfn keep_e() {}\nfn keep_f() {}\nfn keep_g() {}\nfn keep_h() {}\n";
        let snippet = "fn nonexistent() {\n    return 1;\n}";
        assert!(matches!(
            merge_proposed_content(orig, snippet, false),
            MergeResult::NoMatch(_)
        ));
    }

    #[test]
    fn partial_snippet_ambiguous_match_asks_instead_of_guessing() {
        let orig = "foo();\nbar();\nfoo();\nbaz();\nqux();\nquux();\ncorge();\ngrault();\n";
        let snippet = "foo();\nchanged();";
        assert!(matches!(
            merge_proposed_content(orig, snippet, false),
            MergeResult::Ambiguous(_)
        ));
    }
}
