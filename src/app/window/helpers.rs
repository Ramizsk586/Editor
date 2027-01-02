use eframe::egui::{
    self, Color32, Pos2, Stroke,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use crate::app::window::*;
pub(in crate::app::window) fn read_dir_sorted(dir: &Path) -> Vec<DirEntryInfo> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<DirEntryInfo> = entries
        .filter_map(|e| e.ok())
        .map(|e| {
            let path = e.path();
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let name = e.file_name().to_string_lossy().to_string();
            DirEntryInfo { path, name, is_dir }
        })
        .collect();
    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items
}

pub(in crate::app::window) fn match_glob_simple(name_low: &str, pattern_low: &str) -> bool {
    let p = pattern_low.trim();
    if p.is_empty() {
        return false;
    }
    if let Some(ext) = p.strip_prefix('*') {
        name_low.ends_with(ext)
    } else if let Some(prefix) = p.strip_suffix('*') {
        name_low.starts_with(prefix)
    } else {
        name_low.contains(p)
    }
}

pub(in crate::app::window) fn line_matches_search(line: &str, query: &str, case_sensitive: bool, whole_word: bool) -> bool {
    if query.is_empty() {
        return false;
    }
    let hay = if case_sensitive {
        line.to_string()
    } else {
        line.to_lowercase()
    };
    let needle = if case_sensitive {
        query.to_string()
    } else {
        query.to_lowercase()
    };
    if !whole_word {
        return hay.contains(&needle);
    }
    let mut start = 0;
    while let Some(pos) = hay[start..].find(&needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        let left_ok = hay[..abs]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric() && c != '_')
            .unwrap_or(true);
        let right_ok = hay[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric() && c != '_')
            .unwrap_or(true);
        if left_ok && right_ok {
            return true;
        }
        start = abs + needle.len().max(1);
    }
    false
}

pub(in crate::app::window) fn collect_search_matches(
    root: &Path,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    includes: &[String],
    excludes: &[String],
    out: &mut Vec<SearchMatch>,
) {
    if out.len() >= 250 {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= 250 {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let name_low = name.to_lowercase();
        if path.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | ".venv" | "venv" | "__pycache__" | "node_modules" | "target"
            ) {
                continue;
            }
            if excludes.iter().any(|e| match_glob_simple(&name_low, e)) {
                continue;
            }
            collect_search_matches(
                &path,
                query,
                case_sensitive,
                whole_word,
                includes,
                excludes,
                out,
            );
        } else {
            if !includes.is_empty() && !includes.iter().any(|inc| match_glob_simple(&name_low, inc))
            {
                continue;
            }
            if excludes.iter().any(|e| match_glob_simple(&name_low, e)) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path) {
                for (idx, line) in content.lines().enumerate() {
                    if line_matches_search(line, query, case_sensitive, whole_word) {
                        let snippet = line.trim();
                        let snippet = if snippet.len() > 80 {
                            format!("{}...", &snippet[..snippet.floor_char_boundary(80)])
                        } else {
                            snippet.to_string()
                        };
                        out.push(SearchMatch {
                            path: path.clone(),
                            line: idx + 1,
                            snippet,
                        });
                        if out.len() >= 250 {
                            break;
                        }
                    }
                }
            }
        }
    }
}

pub(in crate::app::window) fn find_matching_bracket(text: &str, cursor_char: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let check_pos = [cursor_char, cursor_char.saturating_sub(1)];
    for pos in check_pos {
        let Some(&ch) = chars.get(pos) else {
            continue;
        };
        let (target, dir): (char, i32) = match ch {
            '(' => (')', 1),
            '[' => (']', 1),
            '{' => ('}', 1),
            ')' => ('(', -1),
            ']' => ('[', -1),
            '}' => ('{', -1),
            _ => continue,
        };
        let mut depth = 0i32;
        let mut i = pos as i32;
        while i >= 0 && (i as usize) < chars.len() {
            let c = chars[i as usize];
            if c == ch {
                depth += 1;
            } else if c == target {
                depth -= 1;
                if depth == 0 {
                    return Some((pos, i as usize));
                }
            }
            i += dir;
        }
    }
    None
}

pub(in crate::app::window) fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    copy_dir_all_inner(src, dst, 0)
}

pub(in crate::app::window) fn copy_dir_all_inner(src: &Path, dst: &Path, depth: usize) -> std::io::Result<()> {
    if depth > 64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Directory nesting too deep (possible cycle)",
        ));
    }
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            copy_dir_all_inner(&entry.path(), &dst.join(entry.file_name()), depth + 1)?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

pub(in crate::app::window) fn blend_srgb(bg: Color32, fg: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (bg.r() as f32 + (fg.r() as f32 - bg.r() as f32) * t).round() as u8;
    let g = (bg.g() as f32 + (fg.g() as f32 - bg.g() as f32) * t).round() as u8;
    let b = (bg.b() as f32 + (fg.b() as f32 - bg.b() as f32) * t).round() as u8;
    Color32::from_rgb(r, g, b)
}

/// Fast prefix/suffix + hash-anchored line diff returning 1-indexed `(line, kind)` markers.
pub(in crate::app::window) fn compute_line_diffs(base: &str, current: &str) -> Vec<(usize, LineDiffKind)> {
    // Never stall the UI thread diffing huge multi-MB bundles.
    if base.len() > 1_000_000 || current.len() > 1_000_000 {
        return Vec::new();
    }
    let a: Vec<&str> = base.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let b: Vec<&str> = current
        .split('\n')
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    if a == b {
        return Vec::new();
    }
    let mut prefix = 0usize;
    let min_len = a.len().min(b.len());
    while prefix < min_len && a[prefix] == b[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix + prefix < min_len && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix] {
        suffix += 1;
    }
    let a_mid = &a[prefix..a.len() - suffix];
    let b_mid = &b[prefix..b.len() - suffix];
    let mut out = Vec::new();
    if a_mid.is_empty() && !b_mid.is_empty() {
        for j in 0..b_mid.len() {
            out.push((prefix + j + 1, LineDiffKind::Added));
        }
        return out;
    }
    if b_mid.is_empty() && !a_mid.is_empty() {
        out.push(((prefix + 1).min(b.len().max(1)), LineDiffKind::Deleted));
        return out;
    }
    // Use exact LCS when middle slice is modest, otherwise fast positional fallback.
    if a_mid.len() * b_mid.len() <= 200_000 {
        let m = a_mid.len();
        let n = b_mid.len();
        let mut dp = vec![0u32; (m + 1) * (n + 1)];
        let w = n + 1;
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                dp[i * w + j] = if a_mid[i] == b_mid[j] {
                    dp[(i + 1) * w + (j + 1)] + 1
                } else {
                    dp[(i + 1) * w + j].max(dp[i * w + (j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        let mut pending_del = 0usize;
        while i < m || j < n {
            if i < m && j < n && a_mid[i] == b_mid[j] {
                pending_del = 0;
                i += 1;
                j += 1;
            } else if i < m && j < n && dp[(i + 1) * w + j] == dp[i * w + (j + 1)] {
                out.push((prefix + j + 1, LineDiffKind::Modified));
                pending_del = 0;
                i += 1;
                j += 1;
            } else if j < n && (i == m || dp[i * w + (j + 1)] >= dp[(i + 1) * w + j]) {
                let kind = if pending_del > 0 {
                    pending_del -= 1;
                    LineDiffKind::Modified
                } else {
                    LineDiffKind::Added
                };
                out.push((prefix + j + 1, kind));
                j += 1;
            } else {
                pending_del += 1;
                i += 1;
                if i == m && j == n {
                    out.push(((prefix + j + 1).min(b.len().max(1)), LineDiffKind::Deleted));
                }
            }
        }
        if pending_del > 0 {
            out.push((
                (prefix + j).max(1).min(b.len().max(1)),
                LineDiffKind::Deleted,
            ));
        }
    } else {
        let base_set: HashSet<&str> = a_mid.iter().copied().collect();
        for (j, line) in b_mid.iter().enumerate() {
            if !base_set.contains(line) {
                let kind = if j < a_mid.len() {
                    LineDiffKind::Modified
                } else {
                    LineDiffKind::Added
                };
                out.push((prefix + j + 1, kind));
            }
        }
    }
    out
}

pub(crate) fn fuzzy_score(haystack: &str, needle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let h: Vec<char> = haystack.to_lowercase().chars().collect();
    let n: Vec<char> = needle.to_lowercase().chars().collect();
    let mut hi = 0usize;
    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;
    for &nc in &n {
        let mut found = None;
        while hi < h.len() {
            if h[hi] == nc {
                found = Some(hi);
                hi += 1;
                break;
            }
            hi += 1;
        }
        let pos = found?;
        score += 10;
        if let Some(p) = prev_match {
            if pos == p + 1 {
                score += 14;
            }
        }
        if pos == 0 || matches!(h[pos - 1], '/' | '\\' | '_' | '-' | '.' | ' ') {
            score += 12;
        }
        prev_match = Some(pos);
    }
    score -= (h.len() as i32) / 6;
    Some(score)
}

#[derive(Clone)]
pub(in crate::app::window) enum RxTok {
    Lit(char),
    Any,
    Digit,
    Word,
    Space,
    Class(Vec<(char, char)>, bool),
}

pub(in crate::app::window) fn parse_simple_regex(pattern: &str, case_sensitive: bool) -> (bool, bool, Vec<(RxTok, u8)>) {
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    let anchor_start = chars.first() == Some(&'^');
    if anchor_start {
        i = 1;
    }
    let anchor_end = chars.len() > i && chars.last() == Some(&'$') && {
        let mut bs = 0;
        let mut k = chars.len() - 1;
        while k > 0 && chars[k - 1] == '\\' {
            bs += 1;
            k -= 1;
        }
        bs % 2 == 0
    };
    let end = if anchor_end {
        chars.len() - 1
    } else {
        chars.len()
    };
    let mut out = Vec::new();
    let norm = |c: char| {
        if case_sensitive {
            c
        } else {
            c.to_ascii_lowercase()
        }
    };
    while i < end {
        let tok = match chars[i] {
            '\\' if i + 1 < end => {
                i += 1;
                match chars[i] {
                    'd' => RxTok::Digit,
                    'w' => RxTok::Word,
                    's' => RxTok::Space,
                    c => RxTok::Lit(norm(c)),
                }
            }
            '.' => RxTok::Any,
            '[' => {
                i += 1;
                let neg = i < end && chars[i] == '^';
                if neg {
                    i += 1;
                }
                let mut ranges = Vec::new();
                while i < end && chars[i] != ']' {
                    let c1 = norm(chars[i]);
                    if i + 2 < end && chars[i + 1] == '-' && chars[i + 2] != ']' {
                        let c2 = norm(chars[i + 2]);
                        ranges.push((c1, c2));
                        i += 3;
                    } else {
                        ranges.push((c1, c1));
                        i += 1;
                    }
                }
                RxTok::Class(ranges, neg)
            }
            c => RxTok::Lit(norm(c)),
        };
        i += 1;
        let q = if i < end {
            match chars[i] {
                '*' => {
                    i += 1;
                    b'*'
                }
                '+' => {
                    i += 1;
                    b'+'
                }
                '?' => {
                    i += 1;
                    b'?'
                }
                _ => 0,
            }
        } else {
            0
        };
        out.push((tok, q));
    }
    (anchor_start, anchor_end, out)
}

pub(in crate::app::window) fn rx_tok_matches(tok: &RxTok, ch: char, case_sensitive: bool) -> bool {
    let c = if case_sensitive {
        ch
    } else {
        ch.to_ascii_lowercase()
    };
    match tok {
        RxTok::Lit(t) => c == *t,
        RxTok::Any => ch != '\n',
        RxTok::Digit => ch.is_ascii_digit(),
        RxTok::Word => ch.is_ascii_alphanumeric() || ch == '_',
        RxTok::Space => ch.is_ascii_whitespace(),
        RxTok::Class(ranges, neg) => {
            let hit = ranges.iter().any(|(a, b)| c >= *a && c <= *b);
            if *neg {
                !hit
            } else {
                hit
            }
        }
    }
}

pub(in crate::app::window) fn rx_match_here(
    toks: &[(RxTok, u8)],
    chars: &[char],
    ci: usize,
    anchor_end: bool,
    case_sensitive: bool,
    steps: &mut usize,
) -> Option<usize> {
    if *steps == 0 {
        return None;
    }
    *steps -= 1;
    if toks.is_empty() {
        return if !anchor_end || ci == chars.len() || chars[ci] == '\n' {
            Some(ci)
        } else {
            None
        };
    }
    let (ref tok, q) = toks[0];
    let rest = &toks[1..];
    match q {
        b'*' | b'+' => {
            let min = if q == b'+' { 1 } else { 0 };
            let mut k = 0;
            while ci + k < chars.len() && rx_tok_matches(tok, chars[ci + k], case_sensitive) {
                k += 1;
            }
            for step in (min..=k).rev() {
                if *steps == 0 {
                    return None;
                }
                if let Some(end) =
                    rx_match_here(rest, chars, ci + step, anchor_end, case_sensitive, steps)
                {
                    return Some(end);
                }
            }
            None
        }
        b'?' => {
            if ci < chars.len() && rx_tok_matches(tok, chars[ci], case_sensitive) {
                if let Some(end) =
                    rx_match_here(rest, chars, ci + 1, anchor_end, case_sensitive, steps)
                {
                    return Some(end);
                }
            }
            rx_match_here(rest, chars, ci, anchor_end, case_sensitive, steps)
        }
        _ => {
            if ci < chars.len() && rx_tok_matches(tok, chars[ci], case_sensitive) {
                rx_match_here(rest, chars, ci + 1, anchor_end, case_sensitive, steps)
            } else {
                None
            }
        }
    }
}

/// Returns up to 500 `(char_start, char_end, line_1idx)` matches in `text`.
pub(in crate::app::window) fn find_matches_in_text(
    text: &str,
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    use_regex: bool,
) -> Vec<(usize, usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut line = 1usize;

    if use_regex {
        let (anchor_start, anchor_end, toks) = parse_simple_regex(query, case_sensitive);
        if toks.is_empty() {
            return Vec::new();
        }
        let mut budget: usize = 200_000;
        let mut i = 0;
        while i < chars.len() && budget > 0 {
            let at_line_start = i == 0 || chars[i - 1] == '\n';
            if !anchor_start || at_line_start {
                if let Some(end) =
                    rx_match_here(&toks, &chars, i, anchor_end, case_sensitive, &mut budget)
                {
                    if end > i {
                        let word_ok = !whole_word
                            || ((i == 0 || !is_word(chars[i - 1]))
                                && (end == chars.len() || !is_word(chars[end])));
                        if word_ok {
                            out.push((i, end, line));
                            if out.len() >= 500 {
                                break;
                            }
                            for &c in &chars[i..end] {
                                if c == '\n' {
                                    line += 1;
                                }
                            }
                            i = end;
                            continue;
                        }
                    }
                }
            }
            if chars[i] == '\n' {
                line += 1;
            }
            i += 1;
        }
        return out;
    }

    let needle: Vec<char> = if case_sensitive {
        query.chars().collect()
    } else {
        query.to_lowercase().chars().collect()
    };
    let nlen = needle.len();
    if nlen == 0 || nlen > chars.len() {
        return Vec::new();
    }
    let mut i = 0;
    while i + nlen <= chars.len() {
        let hit = chars[i..i + nlen].iter().zip(&needle).all(|(&a, &b)| {
            if case_sensitive {
                a == b
            } else {
                a.to_lowercase().next().unwrap_or(a) == b
            }
        });
        if hit {
            let end = i + nlen;
            let word_ok = !whole_word
                || ((i == 0 || !is_word(chars[i - 1]))
                    && (end == chars.len() || !is_word(chars[end])));
            if word_ok {
                out.push((i, end, line));
                if out.len() >= 500 {
                    break;
                }
                for &c in &chars[i..end] {
                    if c == '\n' {
                        line += 1;
                    }
                }
                i = end;
                continue;
            }
        }
        if chars[i] == '\n' {
            line += 1;
        }
        i += 1;
    }
    out
}

pub(in crate::app::window) fn backup_path_for(path: &Path) -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    let dir = PathBuf::from(appdata).join("Editor").join("backups");
    let _ = fs::create_dir_all(&dir);
    let mut hash: u64 = 14695981039346656037;
    for b in path.to_string_lossy().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    Some(dir.join(format!("{hash:016x}.bak")))
}

pub(in crate::app::window) fn spawn_project_files_scan(
    ctx: &egui::Context,
    root: PathBuf,
    show_hidden: bool,
) -> Receiver<(PathBuf, Vec<PathBuf>, bool)> {
    let (tx, rx) = mpsc::channel();
    let ctx_bg = ctx.clone();
    std::thread::spawn(move || {
        let mut batch = Vec::with_capacity(256);
        let mut total = 0usize;
        let max_files = 10_000usize;
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            if total >= max_files {
                break;
            }
            let Ok(rd) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let ft = match entry.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let name_os = entry.file_name();
                let name = name_os.to_string_lossy();
                if !show_hidden && name.starts_with('.') {
                    continue;
                }
                if ft.is_dir() {
                    if matches!(
                        name.as_ref(),
                        ".git"
                            | "target"
                            | "node_modules"
                            | "__pycache__"
                            | ".venv"
                            | "venv"
                            | "dist"
                            | ".next"
                            | "build"
                    ) {
                        continue;
                    }
                    stack.push(entry.path());
                } else if ft.is_file() {
                    batch.push(entry.path());
                    total += 1;
                    if batch.len() >= 250 {
                        let send_batch = std::mem::take(&mut batch);
                        if tx.send((root.clone(), send_batch, false)).is_err() {
                            return;
                        }
                        ctx_bg.request_repaint();
                    }
                    if total >= max_files {
                        break;
                    }
                }
            }
        }
        let _ = tx.send((root, batch, true));
        ctx_bg.request_repaint();
    });
    rx
}

pub(in crate::app::window) fn draw_single_border_line(painter: &egui::Painter, p1: Pos2, p2: Pos2, color: Color32) {
    painter.line_segment([p1, p2], Stroke::new(1.0_f32, color));
}

#[cfg(windows)]
pub(in crate::app::window) fn apply_win11_rounded_corners() -> bool {
    use std::ffi::c_void;
    type Hwnd = *mut c_void;
    type Hmodule = *mut c_void;
    type DwmSetAttrFn = unsafe extern "system" fn(Hwnd, u32, *const c_void, u32) -> i32;

    extern "system" {
        fn GetActiveWindow() -> Hwnd;
        fn LoadLibraryA(name: *const u8) -> Hmodule;
        fn GetProcAddress(module: Hmodule, name: *const u8) -> *const c_void;
    }

    unsafe {
        let hwnd = GetActiveWindow();
        if hwnd.is_null() {
            return false;
        }
        let lib = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
        if lib.is_null() {
            return true;
        }
        let proc = GetProcAddress(lib, b"DwmSetWindowAttribute\0".as_ptr());
        if proc.is_null() {
            return true;
        }
        let dwm_set: DwmSetAttrFn = std::mem::transmute(proc);
        // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2
        let round_pref: u32 = 2;
        dwm_set(
            hwnd,
            33,
            (&round_pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        // DWMWA_BORDER_COLOR = 34 (COLORREF BGR for #3A3A32 subtle outer border)
        let border_bgr: u32 = 0x0032_3A3A;
        dwm_set(
            hwnd,
            34,
            (&border_bgr as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        true
    }
}

#[cfg(not(windows))]
pub(in crate::app::window) fn apply_win11_rounded_corners() -> bool {
    true
}

