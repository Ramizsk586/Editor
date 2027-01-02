use super::profile::LangProfile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Word,
    Punct,
    StringLit,
    Comment,
    Regex,
    Preprocessor,
    Newline,
    Space,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

impl Token {
    #[inline]
    pub fn slice<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }

    #[inline]
    pub fn is_meaningful(&self) -> bool {
        !matches!(self.kind, TokenKind::Newline | TokenKind::Space)
    }
}

pub struct LexResult {
    pub tokens: Vec<Token>,
    pub had_error: bool,
    /// Byte offset where an unquoted `?>` was encountered in PHP mode, if `stop_at_php_close` is set.
    pub php_close_at: Option<usize>,
}

/// Returns the UTF-8 byte length of the character starting at `i`.
/// Caller must ensure `i` is a char boundary and `i < s.len()`.
#[inline]
pub fn next_char_len(s: &str, i: usize) -> usize {
    let b = s.as_bytes()[i];
    if b < 0x80 {
        1
    } else {
        s[i..].chars().next().map_or(1, char::len_utf8)
    }
}

#[inline]
fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$'
}

#[inline]
fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RegexState {
    Allow,
    Disallow,
    MaybeAfterCloseBrace,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StackKind {
    Brace,
    CondParen,
    Paren,
    Bracket,
}

#[derive(Clone, Copy)]
enum TemplateMode {
    Text,
    Expr { brace_depth: usize, last_non_ws: u8 },
}

pub fn lex(src: &str, profile: LangProfile) -> LexResult {
    lex_inner(src, profile, false)
}

pub fn lex_php_block(src: &str, profile: LangProfile) -> LexResult {
    lex_inner(src, profile, true)
}

fn lex_inner(src: &str, profile: LangProfile, stop_at_php_close: bool) -> LexResult {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::with_capacity((len / 4).max(16));
    let mut had_error = false;
    let mut php_close_at = None;
    let mut i = 0usize;
    let mut at_line_start = true;
    let mut regex_state = RegexState::Allow;
    let mut prev_word: Option<&str> = None;
    let mut stack: Vec<StackKind> = Vec::new();

    while i < len {
        let b = bytes[i];

        // Newlines
        if b == b'\r' || b == b'\n' {
            let s = i;
            if b == b'\r' && i + 1 < len && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Newline,
                start: s,
                end: i,
            });
            at_line_start = true;
            continue;
        }

        // Horizontal ASCII whitespace
        if matches!(b, b' ' | b'\t' | b'\x0c' | b'\x0b') {
            let s = i;
            while i < len && matches!(bytes[i], b' ' | b'\t' | b'\x0c' | b'\x0b') {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Space,
                start: s,
                end: i,
            });
            continue;
        }

        // PHP closing tag `?>` ends PHP block lexing
        if stop_at_php_close && bytes[i..].starts_with(b"?>") {
            php_close_at = Some(i);
            break;
        }

        // Preprocessor line (#... with backslash line continuations)
        if profile.preprocessor_hash && at_line_start && b == b'#' {
            let s = i;
            let (end, err) = scan_preprocessor(src, i);
            if err {
                had_error = true;
            }
            i = end;
            tokens.push(Token {
                kind: TokenKind::Preprocessor,
                start: s,
                end: i,
            });
            at_line_start = false;
            prev_word = None;
            continue;
        }

        // Zig multiline string `\\...` to end of line
        if profile.zig_multiline_strings && bytes[i..].starts_with(b"\\\\") {
            let s = i;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += next_char_len(src, i);
            }
            tokens.push(Token {
                kind: TokenKind::StringLit,
                start: s,
                end: i,
            });
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // Line comment `//`
        if profile.line_comment_slash && bytes[i..].starts_with(b"//") {
            let s = i;
            i += 2;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                if stop_at_php_close && bytes[i..].starts_with(b"?>") {
                    break;
                }
                i += next_char_len(src, i);
            }
            tokens.push(Token {
                kind: TokenKind::Comment,
                start: s,
                end: i,
            });
            at_line_start = false;
            continue;
        }

        // PHP `#` line comment (NOT PHP 8 attribute `#[...]`)
        if profile.line_comment_hash && b == b'#' && !bytes[i..].starts_with(b"#[") {
            let s = i;
            i += 1;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                if stop_at_php_close && bytes[i..].starts_with(b"?>") {
                    break;
                }
                i += next_char_len(src, i);
            }
            tokens.push(Token {
                kind: TokenKind::Comment,
                start: s,
                end: i,
            });
            at_line_start = false;
            continue;
        }

        // Block comment `/* ... */` (optionally nested for Rust)
        if profile.block_comment && bytes[i..].starts_with(b"/*") {
            let s = i;
            let (end, err) = scan_block_comment(src, i, profile.nested_block_comment);
            if err {
                had_error = true;
            }
            i = end;
            tokens.push(Token {
                kind: TokenKind::Comment,
                start: s,
                end: i,
            });
            at_line_start = false;
            continue;
        }

        // PHP heredoc / nowdoc `<<<IDENT` / `<<<'IDENT'` / `<<<"IDENT"`
        if profile.php_syntax && bytes[i..].starts_with(b"<<<") {
            if let Some((end, err)) = scan_php_heredoc(src, i) {
                if err {
                    had_error = true;
                }
                tokens.push(Token {
                    kind: TokenKind::StringLit,
                    start: i,
                    end,
                });
                i = end;
                at_line_start = false;
                regex_state = RegexState::Disallow;
                prev_word = None;
                continue;
            }
        }

        // Rust raw/byte/C strings and raw identifiers
        if profile.rust_strings {
            if let Some((kind, end, err)) = try_scan_rust_prefix(src, i) {
                if err {
                    had_error = true;
                }
                tokens.push(Token {
                    kind,
                    start: i,
                    end,
                });
                i = end;
                at_line_start = false;
                regex_state = RegexState::Disallow;
                prev_word = None;
                continue;
            }
        }

        // C++ raw strings R"delim(...)delim" (with optional u8/u/U/L prefix)
        if profile.cpp_raw_strings {
            if let Some((end, err)) = try_scan_cpp_raw_string(src, i) {
                if err {
                    had_error = true;
                }
                tokens.push(Token {
                    kind: TokenKind::StringLit,
                    start: i,
                    end,
                });
                i = end;
                at_line_start = false;
                regex_state = RegexState::Disallow;
                prev_word = None;
                continue;
            }
        }

        // C# verbatim / interpolated / raw string literals
        if profile.csharp_strings {
            if let Some((end, err)) = try_scan_csharp_string(src, i) {
                if err {
                    had_error = true;
                }
                tokens.push(Token {
                    kind: TokenKind::StringLit,
                    start: i,
                    end,
                });
                i = end;
                at_line_start = false;
                regex_state = RegexState::Disallow;
                prev_word = None;
                continue;
            }
        }

        // Zig @"..." quoted identifier
        if profile.zig_multiline_strings && bytes[i..].starts_with(b"@\"") {
            let (end, err) = scan_quoted_string(src, i + 1, b'"', true);
            if err {
                had_error = true;
            }
            tokens.push(Token {
                kind: TokenKind::Word,
                start: i,
                end,
            });
            i = end;
            at_line_start = false;
            prev_word = None;
            continue;
        }

        // Go raw backtick string (no backslash escapes)
        if profile.go_backtick_strings && b == b'`' {
            let (end, err) = scan_quoted_string(src, i, b'`', false);
            if err {
                had_error = true;
            }
            tokens.push(Token {
                kind: TokenKind::StringLit,
                start: i,
                end,
            });
            i = end;
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // JS/TS template literal (supports arbitrary nested `${ ... }` and nested templates)
        if profile.js_template_literals && b == b'`' {
            let (end, err) = scan_js_template(src, i);
            if err {
                had_error = true;
            }
            tokens.push(Token {
                kind: TokenKind::StringLit,
                start: i,
                end,
            });
            i = end;
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // Double-quoted string
        if profile.double_quote && b == b'"' {
            let (end, err) = scan_quoted_string(src, i, b'"', true);
            if err {
                had_error = true;
            }
            tokens.push(Token {
                kind: TokenKind::StringLit,
                start: i,
                end,
            });
            i = end;
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // Single-quoted string / char literal / Rust lifetime
        if profile.single_quote && b == b'\'' {
            if profile.rust_strings {
                let (kind, end, err) = scan_rust_tick(src, i);
                if err {
                    had_error = true;
                }
                tokens.push(Token {
                    kind,
                    start: i,
                    end,
                });
                i = end;
                at_line_start = false;
                regex_state = RegexState::Disallow;
                prev_word = None;
                continue;
            }
            // PHP single-quoted strings only escape \\ and \'
            let (end, err) = if profile.php_syntax {
                scan_php_single_quote(src, i)
            } else {
                scan_quoted_string(src, i, b'\'', true)
            };
            if err {
                had_error = true;
            }
            tokens.push(Token {
                kind: TokenKind::StringLit,
                start: i,
                end,
            });
            i = end;
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // JS/TS regex literal (disambiguated from division)
        if profile.js_regex_literals && b == b'/' {
            let next_b = bytes.get(i + 1).copied();
            if !matches!(next_b, Some(b'/') | Some(b'*') | Some(b'=') | None) {
                let try_regex = match regex_state {
                    RegexState::Allow => true,
                    RegexState::Disallow => false,
                    RegexState::MaybeAfterCloseBrace => {
                        !matches!(next_b, Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r'))
                    }
                };
                if try_regex {
                    if let Some((end, err)) = scan_js_regex(src, i, regex_state == RegexState::Allow)
                    {
                        if err {
                            had_error = true;
                        }
                        tokens.push(Token {
                            kind: TokenKind::Regex,
                            start: i,
                            end,
                        });
                        i = end;
                        at_line_start = false;
                        regex_state = RegexState::Disallow;
                        prev_word = None;
                        continue;
                    }
                }
            }
        }

        // Numbers (handles C++14 digit separators like 1'000'000)
        if b.is_ascii_digit() {
            let s = i;
            i += 1;
            while i < len {
                let c = bytes[i];
                if c.is_ascii_alphanumeric()
                    || c == b'_'
                    || (profile.cpp_digit_sep
                        && c == b'\''
                        && bytes.get(i + 1).is_some_and(u8::is_ascii_alphanumeric))
                {
                    i += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Word,
                start: s,
                end: i,
            });
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // Identifiers / keywords
        if is_ident_start(b) {
            let s = i;
            i += 1;
            while i < len && is_ident_cont(bytes[i]) {
                i += 1;
            }
            let w = &src[s..i];
            tokens.push(Token {
                kind: TokenKind::Word,
                start: s,
                end: i,
            });
            at_line_start = false;
            if profile.js_regex_literals {
                regex_state = if is_js_regex_prefix_kw(w) {
                    RegexState::Allow
                } else {
                    RegexState::Disallow
                };
            }
            prev_word = Some(w);
            continue;
        }

        // Non-ASCII characters (including non-breaking space U+00A0 or Unicode idents)
        if b >= 0x80 {
            let s = i;
            i += next_char_len(src, i);
            while i < len && bytes[i] >= 0x80 {
                i += next_char_len(src, i);
            }
            tokens.push(Token {
                kind: TokenKind::Word,
                start: s,
                end: i,
            });
            at_line_start = false;
            regex_state = RegexState::Disallow;
            prev_word = None;
            continue;
        }

        // Brackets & structural single-character punctuation
        if matches!(
            b,
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b';' | b',' | b'.' | b':' | b'?'
        ) {
            let s = i;
            i += 1;
            tokens.push(Token {
                kind: TokenKind::Punct,
                start: s,
                end: i,
            });
            at_line_start = false;
            match b {
                b'(' => {
                    let is_cond = matches!(prev_word, Some("if" | "while" | "for" | "with"));
                    stack.push(if is_cond {
                        StackKind::CondParen
                    } else {
                        StackKind::Paren
                    });
                    regex_state = RegexState::Allow;
                }
                b')' => match stack.pop() {
                    Some(StackKind::CondParen) => regex_state = RegexState::Allow,
                    Some(StackKind::Paren) => regex_state = RegexState::Disallow,
                    _ => {
                        had_error = true;
                        regex_state = RegexState::Disallow;
                    }
                },
                b'[' => {
                    stack.push(StackKind::Bracket);
                    regex_state = RegexState::Allow;
                }
                b']' => {
                    if stack.pop() != Some(StackKind::Bracket) {
                        had_error = true;
                    }
                    regex_state = RegexState::Disallow;
                }
                b'{' => {
                    stack.push(StackKind::Brace);
                    regex_state = RegexState::Allow;
                }
                b'}' => {
                    if stack.pop() != Some(StackKind::Brace) {
                        had_error = true;
                    }
                    regex_state = RegexState::MaybeAfterCloseBrace;
                }
                b'.' => regex_state = RegexState::Disallow,
                _ => regex_state = RegexState::Allow,
            }
            prev_word = None;
            continue;
        }

        // Other ASCII punctuation / operators (grouped safely when multi-char)
        let s = i;
        let op = scan_operator(bytes, i);
        i = op;
        let slice = &src[s..i];
        tokens.push(Token {
            kind: TokenKind::Punct,
            start: s,
            end: i,
        });
        at_line_start = false;
        if profile.js_regex_literals {
            regex_state = if matches!(slice, "++" | "--") {
                RegexState::Disallow
            } else {
                RegexState::Allow
            };
        }
        prev_word = None;
    }

    if !stack.is_empty() {
        had_error = true;
    }

    LexResult {
        tokens,
        had_error,
        php_close_at,
    }
}

fn scan_operator(bytes: &[u8], i: usize) -> usize {
    let rest = &bytes[i..];
    for multi in [
        b">>>=".as_slice(),
        b"===",
        b"!==",
        b">>>",
        b"<<=",
        b">>=",
        b"&&=",
        b"||=",
        b"??=",
        b"<=>",
        b"->*",
        b"...",
        b"::",
        b"->",
        b"=>",
        b"&&",
        b"||",
        b"??",
        b"==",
        b"!=",
        b"<=",
        b">=",
        b"<<",
        b">>",
        b"++",
        b"--",
        b"+=",
        b"-=",
        b"*=",
        b"/=",
        b"%=",
        b"&=",
        b"|=",
        b"^=",
        b"**",
        b".*",
        b"..",
    ] {
        if rest.starts_with(multi) {
            return i + multi.len();
        }
    }
    i + 1
}

fn is_js_regex_prefix_kw(w: &str) -> bool {
    matches!(
        w,
        "return"
            | "throw"
            | "case"
            | "delete"
            | "void"
            | "typeof"
            | "yield"
            | "await"
            | "in"
            | "instanceof"
            | "new"
            | "of"
            | "else"
            | "do"
    )
}

fn scan_preprocessor(src: &str, start: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start;
    let mut quote: Option<u8> = None;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < len {
                let nb = bytes[i + 1];
                if nb == b'\r' {
                    i += if i + 2 < len && bytes[i + 2] == b'\n' {
                        3
                    } else {
                        2
                    };
                    continue;
                }
                if nb == b'\n' {
                    i += 2;
                    continue;
                }
                i += 1;
                i += next_char_len(src, i);
                continue;
            }
            if b == q {
                quote = None;
                i += 1;
                continue;
            }
            if b == b'\n' || b == b'\r' {
                return (i, true);
            }
            i += next_char_len(src, i);
            continue;
        }

        if b == b'\\' {
            let mut k = i + 1;
            while k < len && matches!(bytes[k], b' ' | b'\t') {
                k += 1;
            }
            if k < len && bytes[k] == b'\r' {
                i = if k + 1 < len && bytes[k + 1] == b'\n' {
                    k + 2
                } else {
                    k + 1
                };
                continue;
            }
            if k < len && bytes[k] == b'\n' {
                i = k + 1;
                continue;
            }
        }
        if b == b'\n' || b == b'\r' {
            break;
        }
        if bytes[i..].starts_with(b"//") {
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                if bytes[i] == b'\\' {
                    let mut k = i + 1;
                    while k < len && matches!(bytes[k], b' ' | b'\t') {
                        k += 1;
                    }
                    if k < len && bytes[k] == b'\r' {
                        i = if k + 1 < len && bytes[k + 1] == b'\n' {
                            k + 2
                        } else {
                            k + 1
                        };
                        continue;
                    }
                    if k < len && bytes[k] == b'\n' {
                        i = k + 1;
                        continue;
                    }
                }
                i += next_char_len(src, i);
            }
            break;
        }
        if bytes[i..].starts_with(b"/*") {
            let (end, err) = scan_block_comment(src, i, false);
            if err {
                return (end, true);
            }
            i = end;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        i += next_char_len(src, i);
    }
    (i, false)
}

fn scan_block_comment(src: &str, start: usize, nested: bool) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 2;
    let mut depth = 1usize;

    while i < len {
        if nested && bytes[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
            continue;
        }
        if bytes[i..].starts_with(b"*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return (i, false);
            }
            continue;
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_quoted_string(src: &str, start: usize, quote: u8, allow_escape: bool) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    while i < len {
        let b = bytes[i];
        if allow_escape && b == b'\\' {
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
        if b == quote {
            return (i + 1, false);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_php_single_quote(src: &str, start: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    while i < len {
        let b = bytes[i];
        if b == b'\\' && i + 1 < len && matches!(bytes[i + 1], b'\\' | b'\'') {
            i += 2;
            continue;
        }
        if b == b'\'' {
            return (i + 1, false);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_php_heredoc(src: &str, start: usize) -> Option<(usize, bool)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 3;
    while i < len && matches!(bytes[i], b' ' | b'\t') {
        i += 1;
    }
    let quote = if i < len && matches!(bytes[i], b'\'' | b'"') {
        let q = bytes[i];
        i += 1;
        Some(q)
    } else {
        None
    };
    let label_start = i;
    if i >= len || !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
        return None;
    }
    i += 1;
    while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    let label = &bytes[label_start..i];
    if let Some(q) = quote {
        if i >= len || bytes[i] != q {
            return None;
        }
        i += 1;
    }
    if i < len && bytes[i] == b'\r' {
        i += 1;
    }
    if i >= len || bytes[i] != b'\n' {
        return None;
    }
    i += 1;

    while i < len {
        let line_start = i;
        while i < len && matches!(bytes[i], b' ' | b'\t') {
            i += 1;
        }
        if bytes[i..].starts_with(label) {
            let after = i + label.len();
            let valid_end = after == len
                || matches!(
                    bytes[after],
                    b'\r' | b'\n' | b';' | b',' | b')' | b']'
                );
            if valid_end {
                return Some((after, false));
            }
        }
        i = line_start;
        while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
            i += next_char_len(src, i);
        }
        if i < len && bytes[i] == b'\r' {
            i += 1;
        }
        if i < len && bytes[i] == b'\n' {
            i += 1;
        }
    }
    Some((len, true))
}

fn try_scan_rust_prefix(src: &str, start: usize) -> Option<(TokenKind, usize, bool)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    // Ensure not in the middle of an identifier (we are always called at token start)
    let rest = &bytes[start..];

    // Raw string: r#"..."#, br#"..."#, cr#"..."# (and 0+ `#`s)
    let prefix_len = if rest.starts_with(b"br") || rest.starts_with(b"cr") {
        2
    } else if rest.starts_with(b"r") {
        1
    } else {
        0
    };
    if prefix_len > 0 {
        let mut k = start + prefix_len;
        let mut hashes = 0usize;
        while k < len && bytes[k] == b'#' {
            hashes += 1;
            k += 1;
        }
        if k < len && bytes[k] == b'"' {
            let mut i = k + 1;
            while i < len {
                if bytes[i] == b'"' {
                    let mut h = 0usize;
                    while h < hashes && i + 1 + h < len && bytes[i + 1 + h] == b'#' {
                        h += 1;
                    }
                    if h == hashes {
                        return Some((TokenKind::StringLit, i + 1 + hashes, false));
                    }
                }
                i += next_char_len(src, i);
            }
            return Some((TokenKind::StringLit, len, true));
        }
        // Raw identifier r#ident
        if prefix_len == 1 && hashes == 1 && k < len && is_ident_start(bytes[k]) {
            let mut i = k + 1;
            while i < len && is_ident_cont(bytes[i]) {
                i += 1;
            }
            return Some((TokenKind::Word, i, false));
        }
    }

    // Byte / C string: b"...", c"..."
    if (rest.starts_with(b"b\"") || rest.starts_with(b"c\"")) && start + 1 < len {
        let (end, err) = scan_quoted_string(src, start + 1, b'"', true);
        return Some((TokenKind::StringLit, end, err));
    }

    // Byte char literal: b'...'
    if rest.starts_with(b"b'") && start + 1 < len {
        let (end, err) = scan_quoted_string(src, start + 1, b'\'', true);
        return Some((TokenKind::StringLit, end, err));
    }

    None
}

fn scan_rust_tick(src: &str, start: usize) -> (TokenKind, usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let i = start + 1;
    if i >= len {
        return (TokenKind::StringLit, len, true);
    }
    if bytes[i] == b'\\' {
        let (end, err) = scan_quoted_string(src, start, b'\'', true);
        return (TokenKind::StringLit, end, err);
    }
    let ch_len = next_char_len(src, i);
    let after = i + ch_len;
    if after < len && bytes[after] == b'\'' {
        return (TokenKind::StringLit, after + 1, false);
    }
    // Otherwise Rust lifetime: 'ident
    if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
        let mut k = i + 1;
        while k < len && (bytes[k].is_ascii_alphanumeric() || bytes[k] == b'_') {
            k += 1;
        }
        return (TokenKind::Word, k, false);
    }
    (TokenKind::StringLit, after, true)
}

fn try_scan_cpp_raw_string(src: &str, start: usize) -> Option<(usize, bool)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let rest = &bytes[start..];
    let pfx = if rest.starts_with(b"u8R\"") {
        3
    } else if rest.starts_with(b"uR\"")
        || rest.starts_with(b"UR\"")
        || rest.starts_with(b"LR\"")
    {
        2
    } else if rest.starts_with(b"R\"") {
        1
    } else {
        return None;
    };
    let delim_start = start + pfx + 1;
    let mut k = delim_start;
    while k < len && bytes[k] != b'(' {
        let c = bytes[k];
        if c == b')' || c == b'\\' || c.is_ascii_whitespace() || k - delim_start > 16 {
            return None;
        }
        k += 1;
    }
    if k >= len || bytes[k] != b'(' {
        return None;
    }
    let delim = &bytes[delim_start..k];
    let mut i = k + 1;
    while i < len {
        if bytes[i] == b')'
            && i + 1 + delim.len() < len
            && &bytes[i + 1..i + 1 + delim.len()] == delim
            && bytes[i + 1 + delim.len()] == b'"'
        {
            return Some((i + 1 + delim.len() + 1, false));
        }
        i += next_char_len(src, i);
    }
    Some((len, true))
}

fn try_scan_csharp_string(src: &str, start: usize) -> Option<(usize, bool)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let rest = &bytes[start..];

    // Raw string literals """...""" (3+ quotes). Mark interpolated raw `$"""` as error (bail safely).
    if rest.starts_with(b"$\"\"\"") || rest.starts_with(b"$$\"\"\"") {
        let mut q_start = start;
        while q_start < len && bytes[q_start] == b'$' {
            q_start += 1;
        }
        let mut q_cnt = 0;
        while q_start + q_cnt < len && bytes[q_start + q_cnt] == b'"' {
            q_cnt += 1;
        }
        return Some((scan_csharp_raw(src, q_start, q_cnt).0, true));
    }
    if rest.starts_with(b"\"\"\"") {
        let mut q_cnt = 0;
        while start + q_cnt < len && bytes[start + q_cnt] == b'"' {
            q_cnt += 1;
        }
        return Some(scan_csharp_raw(src, start, q_cnt));
    }

    // Verbatim string @"..." ("" escapes quote, \ is literal)
    if rest.starts_with(b"@\"") {
        return Some(scan_csharp_verbatim(src, start + 1));
    }

    // Interpolated verbatim $@"..." or @$"..."
    if rest.starts_with(b"$@\"") || rest.starts_with(b"@$\"") {
        // Conservatively scan; if interpolation contains braces, mark had_error so we leave untouched
        let (end, err) = scan_csharp_verbatim_interp(src, start + 2);
        return Some((end, err));
    }

    // Interpolated $"..."
    if rest.starts_with(b"$\"") {
        let (end, err) = scan_csharp_interp(src, start + 1);
        return Some((end, err));
    }

    None
}

fn scan_csharp_raw(src: &str, start: usize, q_cnt: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + q_cnt;
    while i < len {
        if bytes[i] == b'"' {
            let mut run = 0;
            while i + run < len && bytes[i + run] == b'"' {
                run += 1;
            }
            if run >= q_cnt {
                return (i + run, false);
            }
            i += run;
            continue;
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_csharp_verbatim(src: &str, quote_pos: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = quote_pos + 1;
    while i < len {
        if bytes[i] == b'"' {
            if i + 1 < len && bytes[i + 1] == b'"' {
                i += 2;
                continue;
            }
            return (i + 1, false);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_csharp_verbatim_interp(src: &str, quote_pos: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = quote_pos + 1;
    let mut saw_interp = false;
    while i < len {
        let b = bytes[i];
        if b == b'{' {
            if i + 1 < len && bytes[i + 1] == b'{' {
                i += 2;
                continue;
            }
            saw_interp = true;
        }
        if b == b'"' {
            if i + 1 < len && bytes[i + 1] == b'"' {
                i += 2;
                continue;
            }
            return (i + 1, saw_interp);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_csharp_interp(src: &str, quote_pos: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = quote_pos + 1;
    let mut saw_interp = false;
    while i < len {
        let b = bytes[i];
        if b == b'\\' {
            i += 1;
            if i < len {
                i += next_char_len(src, i);
            }
            continue;
        }
        if b == b'{' {
            if i + 1 < len && bytes[i + 1] == b'{' {
                i += 2;
                continue;
            }
            saw_interp = true;
        }
        if b == b'"' {
            return (i + 1, saw_interp);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

/// Scans an entire JS/TS template literal (including nested `${ ... }` and nested template literals)
/// iteratively without recursion.
fn scan_js_template(src: &str, start: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    let mut stack = vec![TemplateMode::Text];

    while i < len {
        let mode = *stack.last().unwrap();
        let b = bytes[i];
        match mode {
            TemplateMode::Text => {
                if b == b'\\' {
                    i += 1;
                    if i < len {
                        i += next_char_len(src, i);
                    }
                    continue;
                }
                if bytes[i..].starts_with(b"${") {
                    stack.push(TemplateMode::Expr {
                        brace_depth: 0,
                        last_non_ws: b'{',
                    });
                    i += 2;
                    continue;
                }
                if b == b'`' {
                    stack.pop();
                    i += 1;
                    if stack.is_empty() {
                        return (i, false);
                    }
                    continue;
                }
                i += next_char_len(src, i);
            }
            TemplateMode::Expr {
                brace_depth,
                last_non_ws,
            } => {
                if bytes[i..].starts_with(b"//") {
                    i += 2;
                    while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                        i += next_char_len(src, i);
                    }
                    continue;
                }
                if bytes[i..].starts_with(b"/*") {
                    let (end, err) = scan_block_comment(src, i, false);
                    if err {
                        return (len, true);
                    }
                    i = end;
                    continue;
                }
                if b == b'"' || b == b'\'' {
                    let (end, err) = scan_quoted_string(src, i, b, true);
                    if err {
                        return (len, true);
                    }
                    i = end;
                    if let Some(TemplateMode::Expr { last_non_ws: lw, .. }) = stack.last_mut() {
                        *lw = b;
                    }
                    continue;
                }
                if b == b'/'
                    && !matches!(bytes.get(i + 1), Some(b'/') | Some(b'*') | Some(b'=') | None)
                    && matches!(
                        last_non_ws,
                        b'(' | b'[' | b'{' | b',' | b';' | b':' | b'=' | b'?' | b'!' | b'&' | b'|'
                    )
                {
                    if let Some((end, false)) = scan_js_regex(src, i, false) {
                        i = end;
                        if let Some(TemplateMode::Expr { last_non_ws: lw, .. }) = stack.last_mut() {
                            *lw = b'r';
                        }
                        continue;
                    }
                }
                if b == b'`' {
                    if let Some(TemplateMode::Expr { last_non_ws: lw, .. }) = stack.last_mut() {
                        *lw = b'`';
                    }
                    stack.push(TemplateMode::Text);
                    i += 1;
                    continue;
                }
                if b == b'{' {
                    if let Some(TemplateMode::Expr {
                        brace_depth: d,
                        last_non_ws: lw,
                    }) = stack.last_mut()
                    {
                        *d += 1;
                        *lw = b'{';
                    }
                    i += 1;
                    continue;
                }
                if b == b'}' {
                    if brace_depth == 0 {
                        stack.pop();
                    } else if let Some(TemplateMode::Expr {
                        brace_depth: d,
                        last_non_ws: lw,
                    }) = stack.last_mut()
                    {
                        *d -= 1;
                        *lw = b'}';
                    }
                    i += 1;
                    continue;
                }
                if !matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                    if let Some(TemplateMode::Expr { last_non_ws: lw, .. }) = stack.last_mut() {
                        *lw = b;
                    }
                }
                i += next_char_len(src, i);
            }
        }
    }
    (len, true)
}

fn scan_js_regex(src: &str, start: usize, strict_allow: bool) -> Option<(usize, bool)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    let mut in_class = false;

    while i < len {
        let b = bytes[i];
        if b == b'\n' || b == b'\r' {
            return if strict_allow {
                Some((i, true))
            } else {
                None
            };
        }
        if b == b'\\' {
            i += 1;
            if i >= len || bytes[i] == b'\n' || bytes[i] == b'\r' {
                return if strict_allow {
                    Some((i, true))
                } else {
                    None
                };
            }
            i += next_char_len(src, i);
            continue;
        }
        if b == b'[' {
            in_class = true;
            i += 1;
            continue;
        }
        if b == b']' && in_class {
            in_class = false;
            i += 1;
            continue;
        }
        if b == b'/' && !in_class {
            i += 1;
            let mut seen_flags = 0u16;
            while i < len && bytes[i].is_ascii_alphabetic() {
                let bit = match bytes[i] {
                    b'd' => 1 << 0,
                    b'g' => 1 << 1,
                    b'i' => 1 << 2,
                    b'm' => 1 << 3,
                    b's' => 1 << 4,
                    b'u' => 1 << 5,
                    b'v' => 1 << 6,
                    b'y' => 1 << 7,
                    _ => return None,
                };
                if seen_flags & bit != 0 {
                    return None;
                }
                seen_flags |= bit;
                i += 1;
            }
            if !strict_allow && i < len && is_ident_cont(bytes[i]) {
                return None;
            }
            return Some((i, false));
        }
        i += next_char_len(src, i);
    }
    if strict_allow {
        Some((len, true))
    } else {
        None
    }
}
