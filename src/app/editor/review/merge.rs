
use super::core::*;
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

pub(in crate::app::editor::review) fn is_ellipsis_marker(line: &str) -> bool {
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

pub(in crate::app::editor::review) fn merge_with_ellipsis_markers(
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

pub(in crate::app::editor::review) fn find_region_end(orig: &[String], start: usize, prop: &[String]) -> usize {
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

pub(in crate::app::editor::review) fn leading_ws(line: &str) -> &str {
    let trimmed = line.trim_start();
    &line[..line.len() - trimmed.len()]
}

pub(in crate::app::editor::review) fn extract_header_key(sig: &str) -> Option<String> {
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
    use std::path::PathBuf;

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
