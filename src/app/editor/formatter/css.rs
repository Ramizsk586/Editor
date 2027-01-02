use super::lexer::next_char_len;
use super::push_indent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CssTokKind {
    Word,
    Punct,
    StringLit,
    Comment,
    Url,
    Newline,
    Space,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CssTok {
    pub kind: CssTokKind,
    pub start: usize,
    pub end: usize,
}

impl CssTok {
    #[inline]
    pub fn slice<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }

    #[inline]
    pub fn is_meaningful(&self) -> bool {
        !matches!(self.kind, CssTokKind::Newline | CssTokKind::Space)
    }
}

pub struct CssLexResult {
    pub tokens: Vec<CssTok>,
    pub had_error: bool,
}

pub fn lex_css(src: &str, is_scss: bool) -> CssLexResult {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::with_capacity((len / 4).max(16));
    let mut had_error = false;
    let mut i = 0usize;
    let mut stack: Vec<u8> = Vec::new();
    let mut prev_was_ident_cont = false;

    while i < len {
        let b = bytes[i];
        if b == b'\r' || b == b'\n' {
            let s = i;
            if b == b'\r' && i + 1 < len && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            tokens.push(CssTok {
                kind: CssTokKind::Newline,
                start: s,
                end: i,
            });
            prev_was_ident_cont = false;
            continue;
        }
        if matches!(b, b' ' | b'\t' | b'\x0c') {
            let s = i;
            while i < len && matches!(bytes[i], b' ' | b'\t' | b'\x0c') {
                i += 1;
            }
            tokens.push(CssTok {
                kind: CssTokKind::Space,
                start: s,
                end: i,
            });
            prev_was_ident_cont = false;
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
            tokens.push(CssTok {
                kind: CssTokKind::Comment,
                start: s,
                end: i,
            });
            prev_was_ident_cont = false;
            continue;
        }
        if is_scss && bytes[i..].starts_with(b"//") {
            let s = i;
            i += 2;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += next_char_len(src, i);
            }
            tokens.push(CssTok {
                kind: CssTokKind::Comment,
                start: s,
                end: i,
            });
            prev_was_ident_cont = false;
            continue;
        }
        if b == b'"' || b == b'\'' {
            let s = i;
            let q = b;
            i += 1;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' {
                    i += 1;
                    if i < len {
                        if bytes[i] == b'\r' && i + 1 < len && bytes[i + 1] == b'\n' {
                            i += 2;
                        } else {
                            i += next_char_len(src, i);
                        }
                    }
                    continue;
                }
                if c == q {
                    i += 1;
                    closed = true;
                    break;
                }
                i += next_char_len(src, i);
            }
            if !closed {
                had_error = true;
            }
            tokens.push(CssTok {
                kind: CssTokKind::StringLit,
                start: s,
                end: i,
            });
            prev_was_ident_cont = false;
            continue;
        }
        // Treat `url(...)` as a single opaque token so data URIs and semicolons stay untouched.
        if !prev_was_ident_cont
            && i + 4 <= len
            && bytes[i..i + 4].eq_ignore_ascii_case(b"url(")
        {
            let s = i;
            let (end, err) = scan_css_url(src, i);
            if err {
                had_error = true;
            }
            tokens.push(CssTok {
                kind: CssTokKind::Url,
                start: s,
                end,
            });
            i = end;
            prev_was_ident_cont = false;
            continue;
        }
        // SCSS interpolation `#{...}` balanced with brace stack
        if is_scss && bytes[i..].starts_with(b"#{") {
            tokens.push(CssTok {
                kind: CssTokKind::Punct,
                start: i,
                end: i + 2,
            });
            stack.push(b'{');
            i += 2;
            prev_was_ident_cont = false;
            continue;
        }
        if bytes[i..].starts_with(b"::") {
            tokens.push(CssTok {
                kind: CssTokKind::Punct,
                start: i,
                end: i + 2,
            });
            i += 2;
            prev_was_ident_cont = false;
            continue;
        }
        if matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b':' | b',') {
            match b {
                b'{' | b'(' | b'[' => stack.push(b),
                b'}' => {
                    if stack.pop() != Some(b'{') {
                        had_error = true;
                    }
                }
                b')' => {
                    if stack.pop() != Some(b'(') {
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
            tokens.push(CssTok {
                kind: CssTokKind::Punct,
                start: i,
                end: i + 1,
            });
            i += 1;
            prev_was_ident_cont = false;
            continue;
        }

        // Word / selector / value chunk up to whitespace, punctuation, quote, or comment.
        let s = i;
        while i < len {
            let c = bytes[i];
            if matches!(
                c,
                b' ' | b'\t'
                    | b'\x0c'
                    | b'\r'
                    | b'\n'
                    | b'{'
                    | b'}'
                    | b'('
                    | b')'
                    | b'['
                    | b']'
                    | b';'
                    | b':'
                    | b','
                    | b'"'
                    | b'\''
            ) {
                break;
            }
            if bytes[i..].starts_with(b"/*") || (is_scss && bytes[i..].starts_with(b"//")) {
                break;
            }
            if is_scss && bytes[i..].starts_with(b"#{") {
                break;
            }
            i += next_char_len(src, i);
        }
        if i == s {
            i += next_char_len(src, i);
        }
        let last_b = bytes[i - 1];
        prev_was_ident_cont = last_b.is_ascii_alphanumeric() || last_b == b'_' || last_b == b'-';
        tokens.push(CssTok {
            kind: CssTokKind::Word,
            start: s,
            end: i,
        });
    }

    if !stack.is_empty() {
        had_error = true;
    }
    CssLexResult { tokens, had_error }
}

fn scan_css_url(src: &str, start: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 4; // after "url("
    while i < len && bytes[i].is_ascii_whitespace() {
        i += next_char_len(src, i);
    }
    if i < len && matches!(bytes[i], b'"' | b'\'') {
        let q = bytes[i];
        i += 1;
        let mut closed_q = false;
        while i < len {
            if bytes[i] == b'\\' {
                i += 1;
                if i < len {
                    i += next_char_len(src, i);
                }
                continue;
            }
            if bytes[i] == q {
                i += 1;
                closed_q = true;
                break;
            }
            i += next_char_len(src, i);
        }
        if !closed_q {
            return (len, true);
        }
        while i < len && bytes[i].is_ascii_whitespace() {
            i += next_char_len(src, i);
        }
        if i < len && bytes[i] == b')' {
            return (i + 1, false);
        }
        return (len, true);
    }
    while i < len {
        let c = bytes[i];
        if c == b'\\' {
            i += 1;
            if i < len {
                i += next_char_len(src, i);
            }
            continue;
        }
        if c == b')' {
            return (i + 1, false);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

/// Computes in one linear pass whether each token belongs to a rule/at-rule header
/// (ends with `{`) rather than a property declaration (ends with `;` or `}`).
fn classify_statements(src: &str, tokens: &[CssTok]) -> Vec<bool> {
    let mut is_rule = vec![false; tokens.len()];
    let mut stmt_bufs: Vec<Vec<usize>> = vec![Vec::new()];
    let mut paren_depth = 0usize;

    for (idx, tok) in tokens.iter().enumerate() {
        if !tok.is_meaningful() || tok.kind == CssTokKind::Comment {
            continue;
        }
        let sl = tok.slice(src);
        if tok.kind == CssTokKind::Punct {
            match sl {
                "(" | "[" => {
                    paren_depth += 1;
                    if let Some(buf) = stmt_bufs.last_mut() {
                        buf.push(idx);
                    }
                    continue;
                }
                ")" | "]" => {
                    paren_depth = paren_depth.saturating_sub(1);
                    if let Some(buf) = stmt_bufs.last_mut() {
                        buf.push(idx);
                    }
                    continue;
                }
                "{" | "#{" if paren_depth == 0 => {
                    if let Some(buf) = stmt_bufs.last_mut() {
                        for ti in buf.drain(..) {
                            is_rule[ti] = true;
                        }
                    }
                    is_rule[idx] = true;
                    stmt_bufs.push(Vec::new());
                    continue;
                }
                ";" if paren_depth == 0 => {
                    if let Some(buf) = stmt_bufs.last_mut() {
                        buf.clear();
                    }
                    continue;
                }
                "}" if paren_depth == 0 => {
                    if let Some(buf) = stmt_bufs.pop() {
                        drop(buf);
                    }
                    if stmt_bufs.is_empty() {
                        stmt_bufs.push(Vec::new());
                    }
                    continue;
                }
                _ => {}
            }
        }
        if let Some(buf) = stmt_bufs.last_mut() {
            buf.push(idx);
        }
    }
    is_rule
}

pub fn is_safe_css(is_scss: bool, before: &str, after: &str) -> bool {
    let lb = lex_css(before, is_scss);
    let la = lex_css(after, is_scss);
    if lb.had_error || la.had_error {
        return false;
    }
    let mut ib = 0usize;
    let mut ia = 0usize;
    let mut prev_line_comment = false;

    loop {
        let mut nl_b = false;
        while ib < lb.tokens.len() && !lb.tokens[ib].is_meaningful() {
            if lb.tokens[ib].kind == CssTokKind::Newline {
                nl_b = true;
            }
            ib += 1;
        }
        let mut nl_a = false;
        while ia < la.tokens.len() && !la.tokens[ia].is_meaningful() {
            if la.tokens[ia].kind == CssTokKind::Newline {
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
                    is_scss && b.kind == CssTokKind::Comment && b.slice(before).starts_with("//");
                ib += 1;
                ia += 1;
            }
            _ => return false,
        }
    }
}

pub fn format_css(src: &str, is_scss: bool, base_depth: usize, eol: &str) -> Option<String> {
    if src.is_empty() {
        return None;
    }
    let lexed = lex_css(src, is_scss);
    if lexed.had_error {
        return None;
    }
    let tokens = &lexed.tokens;
    if tokens.is_empty() {
        return None;
    }

    let stmt_is_rule = classify_statements(src, tokens);
    let lines = split_css_lines(tokens);

    let mut out = String::with_capacity(src.len() + src.len() / 4);
    let mut depth = base_depth;
    let mut paren_depth = 0usize;
    let mut blank_run = 0usize;
    let mut had_any = false;
    let mut seen_decl_colon = false;

    for &(t_start, t_end, has_nl) in &lines {
        let mut first = t_start;
        while first < t_end && tokens[first].kind == CssTokKind::Space {
            first += 1;
        }
        let mut last = t_end;
        while last > first && tokens[last - 1].kind == CssTokKind::Space {
            last -= 1;
        }
        if first == last {
            if had_any {
                blank_run += 1;
                if blank_run == 1 && has_nl {
                    out.push_str(eol);
                }
            }
            continue;
        }
        blank_run = 0;

        let line_tokens = &tokens[first..last];
        // Expand clearly minified CSS lines (containing `{` with body or `;` followed by tokens).
        let expand = should_expand_css_line(src, line_tokens);

        if !expand {
            let leading_close =
                line_tokens[0].kind == CssTokKind::Punct && line_tokens[0].slice(src) == "}";
            let line_depth = if leading_close {
                depth.saturating_sub(1)
            } else {
                depth
            };
            push_indent(&mut out, line_depth);
            let mut pending_space: Option<&str> = None;
            for (rel, tok) in line_tokens.iter().enumerate() {
                let abs_idx = first + rel;
                if tok.kind == CssTokKind::Space {
                    pending_space = Some(tok.slice(src));
                    continue;
                }
                let sl = tok.slice(src);
                if let Some(sp) = pending_space.take() {
                    out.push_str(sp);
                }
                out.push_str(sl);
                if tok.kind == CssTokKind::Punct {
                    match sl {
                        "(" | "[" => paren_depth += 1,
                        ")" | "]" => paren_depth = paren_depth.saturating_sub(1),
                        "{" | "#{" if paren_depth == 0 => {
                            depth += 1;
                            seen_decl_colon = false;
                        }
                        "}" if paren_depth == 0 => {
                            depth = depth.saturating_sub(1);
                            seen_decl_colon = false;
                        }
                        ";" if paren_depth == 0 => {
                            seen_decl_colon = false;
                        }
                        ":" if paren_depth == 0 && !stmt_is_rule[abs_idx] && !seen_decl_colon => {
                            seen_decl_colon = true;
                            if let Some(next_tok) = next_meaningful_css(line_tokens, rel + 1) {
                                if next_tok.kind != CssTokKind::Space {
                                    // Handled below via pending_space when absent
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            if has_nl {
                out.push_str(eol);
            }
        } else {
            let mut need_indent = true;
            let mut pending_space: Option<&str> = None;
            let mut i = 0usize;
            while i < line_tokens.len() {
                let tok = line_tokens[i];
                let abs_idx = first + i;
                if tok.kind == CssTokKind::Space {
                    pending_space = Some(tok.slice(src));
                    i += 1;
                    continue;
                }
                let sl = tok.slice(src);
                if tok.kind == CssTokKind::Punct && paren_depth == 0 && sl == "{" {
                    if need_indent {
                        push_indent(&mut out, depth);
                    } else if !out.ends_with(' ') && !out.ends_with('\n') {
                        out.push(' ');
                    }
                    out.push('{');
                    depth += 1;
                    seen_decl_colon = false;
                    pending_space = None;
                    if i + 1 < line_tokens.len() {
                        out.push_str(eol);
                        need_indent = true;
                    } else {
                        need_indent = false;
                    }
                    i += 1;
                    continue;
                }
                if tok.kind == CssTokKind::Punct && paren_depth == 0 && sl == "}" {
                    depth = depth.saturating_sub(1);
                    seen_decl_colon = false;
                    if !need_indent && !out.ends_with('\n') && !out.is_empty() {
                        while out.ends_with(' ') || out.ends_with('\t') {
                            out.pop();
                        }
                        out.push_str(eol);
                    }
                    push_indent(&mut out, depth);
                    out.push('}');
                    pending_space = None;
                    if i + 1 < line_tokens.len() {
                        out.push_str(eol);
                        need_indent = true;
                    } else {
                        need_indent = false;
                    }
                    i += 1;
                    continue;
                }
                if tok.kind == CssTokKind::Punct && paren_depth == 0 && sl == ";" {
                    if need_indent {
                        push_indent(&mut out, depth);
                    }
                    out.push(';');
                    seen_decl_colon = false;
                    pending_space = None;
                    if let Some(ni) = next_non_space_css(line_tokens, i + 1) {
                        if line_tokens[ni].kind == CssTokKind::Comment {
                            out.push(' ');
                            i = ni;
                            need_indent = false;
                            continue;
                        }
                        out.push_str(eol);
                        need_indent = true;
                    } else {
                        need_indent = false;
                    }
                    i += 1;
                    continue;
                }
                if need_indent {
                    push_indent(&mut out, depth);
                    need_indent = false;
                    pending_space = None;
                } else if let Some(sp) = pending_space.take() {
                    out.push_str(sp);
                }
                out.push_str(sl);
                if tok.kind == CssTokKind::Punct {
                    match sl {
                        "(" | "[" => paren_depth += 1,
                        ")" | "]" => paren_depth = paren_depth.saturating_sub(1),
                        "#{" if paren_depth == 0 => {
                            depth += 1;
                            seen_decl_colon = false;
                        }
                        ":" if paren_depth == 0 && !stmt_is_rule[abs_idx] && !seen_decl_colon => {
                            seen_decl_colon = true;
                            if let Some(ni) = next_non_space_css(line_tokens, i + 1) {
                                out.push(' ');
                                pending_space = None;
                                i = ni;
                                continue;
                            }
                        }
                        _ => {}
                    }
                }
                if is_scss
                    && tok.kind == CssTokKind::Comment
                    && sl.starts_with("//")
                    && i + 1 < line_tokens.len()
                {
                    out.push_str(eol);
                    need_indent = true;
                }
                i += 1;
            }
            if has_nl {
                out.push_str(eol);
            }
        }
        had_any = true;
    }

    if !is_safe_css(is_scss, src, &out) || out == src {
        None
    } else {
        Some(out)
    }
}

fn split_css_lines(tokens: &[CssTok]) -> Vec<(usize, usize, bool)> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if t.kind == CssTokKind::Newline {
            lines.push((start, i, true));
            start = i + 1;
        }
    }
    if start < tokens.len() {
        lines.push((start, tokens.len(), false));
    }
    lines
}

fn should_expand_css_line(src: &str, line_tokens: &[CssTok]) -> bool {
    let mut paren_depth = 0usize;
    let mut saw_open_with_after = false;
    let mut saw_semi_with_after = false;
    for (i, tok) in line_tokens.iter().enumerate() {
        if tok.kind != CssTokKind::Punct {
            continue;
        }
        match tok.slice(src) {
            "(" | "[" => paren_depth += 1,
            ")" | "]" => paren_depth = paren_depth.saturating_sub(1),
            "{" if paren_depth == 0 => {
                if let Some(ni) = next_non_space_css(line_tokens, i + 1) {
                    if line_tokens[ni].slice(src) != "}" {
                        saw_open_with_after = true;
                    }
                }
            }
            ";" if paren_depth == 0 => {
                if let Some(ni) = next_non_space_css(line_tokens, i + 1) {
                    if line_tokens[ni].kind != CssTokKind::Comment {
                        saw_semi_with_after = true;
                    }
                }
            }
            _ => {}
        }
    }
    saw_open_with_after || saw_semi_with_after
}

fn next_non_space_css(tokens: &[CssTok], mut idx: usize) -> Option<usize> {
    while idx < tokens.len() {
        if tokens[idx].kind != CssTokKind::Space {
            return Some(idx);
        }
        idx += 1;
    }
    None
}

fn next_meaningful_css(tokens: &[CssTok], idx: usize) -> Option<&CssTok> {
    next_non_space_css(tokens, idx).map(|i| &tokens[i])
}
