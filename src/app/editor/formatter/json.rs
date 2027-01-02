use super::lexer::next_char_len;
use super::push_indent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonTokKind {
    StringLit,
    Number,
    Word,
    Punct,
    Comment,
    Newline,
    Space,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonTok {
    pub kind: JsonTokKind,
    pub start: usize,
    pub end: usize,
}

impl JsonTok {
    #[inline]
    pub fn slice<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }

    #[inline]
    pub fn is_meaningful(&self) -> bool {
        !matches!(self.kind, JsonTokKind::Newline | JsonTokKind::Space)
    }
}

pub struct JsonLexResult {
    pub tokens: Vec<JsonTok>,
    pub had_error: bool,
}

pub fn lex_json(src: &str) -> JsonLexResult {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::with_capacity((len / 4).max(8));
    let mut had_error = false;
    let mut i = 0usize;
    let mut stack: Vec<u8> = Vec::new();

    while i < len {
        let b = bytes[i];
        if b == b'\r' || b == b'\n' {
            let s = i;
            if b == b'\r' && i + 1 < len && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::Newline,
                start: s,
                end: i,
            });
            continue;
        }
        if matches!(b, b' ' | b'\t') {
            let s = i;
            while i < len && matches!(bytes[i], b' ' | b'\t') {
                i += 1;
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::Space,
                start: s,
                end: i,
            });
            continue;
        }
        // JSONC comments
        if bytes[i..].starts_with(b"//") {
            let s = i;
            i += 2;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += next_char_len(src, i);
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::Comment,
                start: s,
                end: i,
            });
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let s = i;
            i += 2;
            let mut closed = false;
            while i < len {
                if bytes[i..].starts_with(b"*/") {
                    i += 2;
                    closed = true;
                    break;
                }
                i += next_char_len(src, i);
            }
            if !closed {
                had_error = true;
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::Comment,
                start: s,
                end: i,
            });
            continue;
        }
        if b == b'"' {
            let s = i;
            i += 1;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' {
                    i += 1;
                    if i >= len {
                        had_error = true;
                        break;
                    }
                    i += next_char_len(src, i);
                    continue;
                }
                if c == b'"' {
                    i += 1;
                    closed = true;
                    break;
                }
                if c < 0x20 {
                    had_error = true;
                }
                i += next_char_len(src, i);
            }
            if !closed {
                had_error = true;
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::StringLit,
                start: s,
                end: i,
            });
            continue;
        }
        if b == b'-' || b.is_ascii_digit() {
            let s = i;
            if let Some(end) = scan_json_number(bytes, i) {
                i = end;
                tokens.push(JsonTok {
                    kind: JsonTokKind::Number,
                    start: s,
                    end: i,
                });
                continue;
            }
            had_error = true;
            break;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') {
            match b {
                b'{' | b'[' => stack.push(b),
                b'}' => {
                    if stack.pop() != Some(b'{') {
                        had_error = true;
                    }
                }
                b']' => {
                    if stack.pop() != Some(b'[') {
                        had_error = true;
                    }
                }
                _ => {}
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::Punct,
                start: i,
                end: i + 1,
            });
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() {
            let s = i;
            while i < len && bytes[i].is_ascii_alphabetic() {
                i += 1;
            }
            let w = &src[s..i];
            if !matches!(w, "true" | "false" | "null") {
                had_error = true;
            }
            tokens.push(JsonTok {
                kind: JsonTokKind::Word,
                start: s,
                end: i,
            });
            continue;
        }
        had_error = true;
        break;
    }

    if !stack.is_empty() {
        had_error = true;
    }
    JsonLexResult { tokens, had_error }
}

fn scan_json_number(bytes: &[u8], start: usize) -> Option<usize> {
    let len = bytes.len();
    let mut i = start;
    if i < len && bytes[i] == b'-' {
        i += 1;
    }
    if i >= len {
        return None;
    }
    if bytes[i] == b'0' {
        i += 1;
        if i < len && bytes[i].is_ascii_digit() {
            return None;
        }
    } else if bytes[i].is_ascii_digit() {
        while i < len && bytes[i].is_ascii_digit() {
            i += 1;
        }
    } else {
        return None;
    }
    if i < len && bytes[i] == b'.' {
        i += 1;
        if i >= len || !bytes[i].is_ascii_digit() {
            return None;
        }
        while i < len && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i < len && matches!(bytes[i], b'e' | b'E') {
        i += 1;
        if i < len && matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        if i >= len || !bytes[i].is_ascii_digit() {
            return None;
        }
        while i < len && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    Some(i)
}

/// Validates JSON/JSONC token stream structure (allows JSONC comments and trailing commas).
fn validate_json_grammar(src: &str, tokens: &[JsonTok]) -> bool {
    let meaningful: Vec<JsonTok> = tokens
        .iter()
        .copied()
        .filter(|t| t.is_meaningful() && t.kind != JsonTokKind::Comment)
        .collect();
    if meaningful.is_empty() {
        return true;
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum State {
        ExpectValue,
        AfterValue,
        ObjKeyOrEnd,
        ObjKey,
        ObjColon,
        ObjAfterValue,
        ArrValueOrEnd,
        ArrAfterValue,
    }
    let mut states = vec![State::ExpectValue];

    for tok in meaningful {
        let sl = tok.slice(src);
        let top = match states.pop() {
            Some(s) => s,
            None => return false,
        };
        match top {
            State::ExpectValue => match tok.kind {
                JsonTokKind::StringLit | JsonTokKind::Number | JsonTokKind::Word => {
                    states.push(State::AfterValue);
                }
                JsonTokKind::Punct if sl == "{" => {
                    states.push(State::AfterValue);
                    states.push(State::ObjKeyOrEnd);
                }
                JsonTokKind::Punct if sl == "[" => {
                    states.push(State::AfterValue);
                    states.push(State::ArrValueOrEnd);
                }
                _ => return false,
            },
            State::AfterValue => return false,
            State::ObjKeyOrEnd => match tok.kind {
                JsonTokKind::Punct if sl == "}" => {}
                JsonTokKind::StringLit => states.push(State::ObjColon),
                _ => return false,
            },
            State::ObjKey => match tok.kind {
                JsonTokKind::StringLit => states.push(State::ObjColon),
                // Allow JSONC trailing comma
                JsonTokKind::Punct if sl == "}" => {}
                _ => return false,
            },
            State::ObjColon => {
                if tok.kind == JsonTokKind::Punct && sl == ":" {
                    states.push(State::ObjAfterValue);
                    states.push(State::ExpectValue);
                } else {
                    return false;
                }
            }
            State::ObjAfterValue => match tok.kind {
                JsonTokKind::Punct if sl == "," => states.push(State::ObjKey),
                JsonTokKind::Punct if sl == "}" => {}
                _ => return false,
            },
            State::ArrValueOrEnd => match tok.kind {
                JsonTokKind::Punct if sl == "]" => {}
                _ => {
                    states.push(State::ArrAfterValue);
                    states.push(State::ExpectValue);
                    // Re-process token under ExpectValue:
                    let v = states.pop().unwrap();
                    debug_assert_eq!(v, State::ExpectValue);
                    match tok.kind {
                        JsonTokKind::StringLit | JsonTokKind::Number | JsonTokKind::Word => {
                            states.push(State::AfterValue);
                        }
                        JsonTokKind::Punct if sl == "{" => {
                            states.push(State::AfterValue);
                            states.push(State::ObjKeyOrEnd);
                        }
                        JsonTokKind::Punct if sl == "[" => {
                            states.push(State::AfterValue);
                            states.push(State::ArrValueOrEnd);
                        }
                        _ => return false,
                    }
                }
            },
            State::ArrAfterValue => match tok.kind {
                JsonTokKind::Punct if sl == "," => states.push(State::ArrValueOrEnd),
                JsonTokKind::Punct if sl == "]" => {}
                _ => return false,
            },
        }
        // Collapse finished ExpectValue -> AfterValue frames
        while states.len() >= 2 && states.last() == Some(&State::AfterValue) {
            let prev = states[states.len() - 2];
            if matches!(prev, State::ObjAfterValue | State::ArrAfterValue) {
                states.pop();
            } else {
                break;
            }
        }
    }

    states == [State::AfterValue]
}

pub fn is_safe_json(before: &str, after: &str) -> bool {
    let lb = lex_json(before);
    let la = lex_json(after);
    if lb.had_error || la.had_error {
        return false;
    }
    let mut ib = 0usize;
    let mut ia = 0usize;
    let mut prev_line_comment = false;

    loop {
        let mut nl_b = false;
        while ib < lb.tokens.len() && !lb.tokens[ib].is_meaningful() {
            if lb.tokens[ib].kind == JsonTokKind::Newline {
                nl_b = true;
            }
            ib += 1;
        }
        let mut nl_a = false;
        while ia < la.tokens.len() && !la.tokens[ia].is_meaningful() {
            if la.tokens[ia].kind == JsonTokKind::Newline {
                nl_a = true;
            }
            ia += 1;
        }
        if prev_line_comment && nl_b && !nl_a {
            return false;
        }
        match (ib < lb.tokens.len(), ia < la.tokens.len()) {
            (false, false) => return true,
            (true, true) => {
                let b = lb.tokens[ib];
                let a = la.tokens[ia];
                if b.kind != a.kind || b.slice(before) != a.slice(after) {
                    return false;
                }
                prev_line_comment =
                    b.kind == JsonTokKind::Comment && b.slice(before).starts_with("//");
                ib += 1;
                ia += 1;
            }
            _ => return false,
        }
    }
}

/// Formats JSON/JSONC purely from tokens — preserving key order, duplicate keys,
/// exact number spelling, and JSONC comments, with 4-space indentation.
pub fn format_json(src: &str, base_depth: usize, eol: &str) -> Option<String> {
    if src.is_empty() {
        return None;
    }
    let lexed = lex_json(src);
    if lexed.had_error || !validate_json_grammar(src, &lexed.tokens) {
        return None;
    }
    let tokens = &lexed.tokens;
    let meaningful_indices: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter_map(|(idx, t)| t.is_meaningful().then_some(idx))
        .collect();
    if meaningful_indices.is_empty() {
        return None;
    }

    let trailing_nl = tokens.last().is_some_and(|t| t.kind == JsonTokKind::Newline);
    let mut out = String::with_capacity(src.len() + src.len() / 4);
    let mut depth = base_depth;
    let mut at_line_start = true;
    let mut pos = 0usize;

    while pos < meaningful_indices.len() {
        let ti = meaningful_indices[pos];
        let tok = tokens[ti];
        let sl = tok.slice(src);

        // Preserve at most one blank line between meaningful tokens when input had >= 2 newlines.
        if pos > 0 {
            let prev_ti = meaningful_indices[pos - 1];
            let prev_tok = tokens[prev_ti];
            let nl_count = tokens[prev_ti + 1..ti]
                .iter()
                .filter(|t| t.kind == JsonTokKind::Newline)
                .count();
            if nl_count >= 2 && at_line_start {
                out.push_str(eol);
            } else if prev_tok.kind == JsonTokKind::Comment
                && prev_tok.slice(src).starts_with("//")
                && !at_line_start
            {
                out.push_str(eol);
                at_line_start = true;
            }
        }

        match tok.kind {
            JsonTokKind::Punct if sl == "{" || sl == "[" => {
                let close = if sl == "{" { "}" } else { "]" };
                if pos + 1 < meaningful_indices.len()
                    && tokens[meaningful_indices[pos + 1]].slice(src) == close
                {
                    if at_line_start {
                        push_indent(&mut out, depth);
                        at_line_start = false;
                    }
                    out.push_str(sl);
                    out.push_str(close);
                    pos += 2;
                    continue;
                }
                if at_line_start {
                    push_indent(&mut out, depth);
                }
                out.push_str(sl);
                depth += 1;
                if let Some(next_ti) = meaningful_indices.get(pos + 1).copied() {
                    if tokens[next_ti].kind == JsonTokKind::Comment
                        && !has_newline_between(tokens, ti, next_ti)
                    {
                        out.push(' ');
                        at_line_start = false;
                        pos += 1;
                        continue;
                    }
                }
                out.push_str(eol);
                at_line_start = true;
            }
            JsonTokKind::Punct if sl == "}" || sl == "]" => {
                depth = depth.saturating_sub(1);
                if !at_line_start {
                    out.push_str(eol);
                }
                push_indent(&mut out, depth);
                out.push_str(sl);
                at_line_start = false;
            }
            JsonTokKind::Punct if sl == ":" => {
                out.push_str(": ");
                at_line_start = false;
            }
            JsonTokKind::Punct if sl == "," => {
                out.push(',');
                if let Some(next_ti) = meaningful_indices.get(pos + 1).copied() {
                    if tokens[next_ti].kind == JsonTokKind::Comment
                        && !has_newline_between(tokens, ti, next_ti)
                    {
                        out.push(' ');
                        at_line_start = false;
                        pos += 1;
                        continue;
                    }
                }
                out.push_str(eol);
                at_line_start = true;
            }
            JsonTokKind::Comment => {
                if at_line_start {
                    push_indent(&mut out, depth);
                }
                out.push_str(sl);
                if sl.starts_with("//") {
                    out.push_str(eol);
                    at_line_start = true;
                } else if let Some(next_ti) = meaningful_indices.get(pos + 1).copied() {
                    if has_newline_between(tokens, ti, next_ti) {
                        out.push_str(eol);
                        at_line_start = true;
                    } else {
                        out.push(' ');
                        at_line_start = false;
                    }
                } else {
                    at_line_start = false;
                }
            }
            _ => {
                if at_line_start {
                    push_indent(&mut out, depth);
                }
                out.push_str(sl);
                at_line_start = false;
            }
        }
        pos += 1;
    }

    if trailing_nl && !out.ends_with('\n') {
        out.push_str(eol);
    }

    if !is_safe_json(src, &out) || out == src {
        None
    } else {
        Some(out)
    }
}

fn has_newline_between(tokens: &[JsonTok], a: usize, b: usize) -> bool {
    tokens[a + 1..b]
        .iter()
        .any(|t| t.kind == JsonTokKind::Newline)
}
