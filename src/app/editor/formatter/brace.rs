use super::lexer::{lex, lex_php_block, Token, TokenKind};
use super::profile::{Lang, LangProfile};
use super::push_indent;
use super::safety::is_safe_brace;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Delim {
    Brace,
    Paren,
    Square,
}

#[derive(Clone, Copy)]
struct Frame {
    kind: Delim,
    open_indent: usize,
    inner_indent: usize,
}

#[derive(Clone, Copy)]
struct LineInfo {
    expand: bool,
    has_preprocessor: bool,
    has_zig_multiline: bool,
}

/// Formats brace-family code. Returns `None` on lex/balance error, safety-net
/// rejection, or when output equals input.
pub fn format_brace(src: &str, profile: LangProfile, base_depth: usize, eol: &str) -> Option<String> {
    if src.is_empty() {
        return None;
    }
    let out = if profile.lang == Lang::Php && contains_php_open_tag(src) {
        format_php_mixed(src, profile, base_depth, eol)?
    } else {
        format_brace_segment(src, profile, base_depth, eol)?
    };
    if out == src {
        None
    } else {
        Some(out)
    }
}

fn contains_php_open_tag(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'<' && bytes[i + 1] == b'?' {
            if bytes[i..].len() >= 5 && bytes[i..i + 5].eq_ignore_ascii_case(b"<?xml") {
                i += 2;
                continue;
            }
            return true;
        }
        i += 1;
    }
    false
}

fn format_php_mixed(src: &str, profile: LangProfile, base_depth: usize, eol: &str) -> Option<String> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + len / 8);
    let mut i = 0usize;
    let mut changed = false;

    while i < len {
        let mut next_tag = None;
        let mut k = i;
        while k + 1 < len {
            if bytes[k] == b'<' && bytes[k + 1] == b'?' {
                if k + 5 <= len && bytes[k..k + 5].eq_ignore_ascii_case(b"<?xml") {
                    k += 2;
                    continue;
                }
                next_tag = Some(k);
                break;
            }
            k += 1;
        }
        let Some(tag_start) = next_tag else {
            out.push_str(&src[i..]);
            break;
        };
        out.push_str(&src[i..tag_start]);

        let (open_end, is_echo) = if tag_start + 5 <= len
            && bytes[tag_start..tag_start + 5].eq_ignore_ascii_case(b"<?php")
            && (tag_start + 5 == len
                || !bytes[tag_start + 5].is_ascii_alphanumeric() && bytes[tag_start + 5] != b'_')
        {
            (tag_start + 5, false)
        } else if tag_start + 3 <= len && &bytes[tag_start..tag_start + 3] == b"<?=" {
            (tag_start + 3, true)
        } else {
            (tag_start + 2, false)
        };

        out.push_str(&src[tag_start..open_end]);
        let rest = &src[open_end..];
        let lexed = lex_php_block(rest, profile);
        let code_end = lexed.php_close_at.unwrap_or(rest.len());
        let code = &rest[..code_end];

        if !is_echo && !lexed.had_error {
            if let Some(formatted) = format_brace_segment(code, profile, base_depth, eol) {
                out.push_str(&formatted);
                changed = true;
            } else {
                out.push_str(code);
            }
        } else {
            out.push_str(code);
        }

        if let Some(close_rel) = lexed.php_close_at {
            out.push_str("?>");
            i = open_end + close_rel + 2;
        } else {
            i = len;
        }
    }

    if changed {
        Some(out)
    } else {
        None
    }
}

fn format_brace_segment(
    src: &str,
    profile: LangProfile,
    base_depth: usize,
    eol: &str,
) -> Option<String> {
    let lexed = lex(src, profile);
    if lexed.had_error {
        return None;
    }
    let tokens = &lexed.tokens;
    if tokens.is_empty() {
        return None;
    }

    let lines = split_lines(tokens);
    let line_infos = analyze_lines(src, tokens, &lines);

    let mut out = String::with_capacity(src.len() + src.len() / 6);
    let mut stack: Vec<Frame> = Vec::new();
    let mut blank_run = 0usize;
    let mut prev_line_last_meaningful: Option<Token> = None;
    let mut prev_line_ended_clean = true;
    let mut prev_line_had_assign = false;
    let mut continuation_active = false;
    let mut had_any_output = false;
    let mut prev_line_had_tokens = false;

    for (li, &(t_start, t_end, has_nl)) in lines.iter().enumerate() {
        let info = line_infos[li];
        let mut first = t_start;
        while first < t_end && tokens[first].kind == TokenKind::Space {
            first += 1;
        }
        let mut last = t_end;
        while last > first && tokens[last - 1].kind == TokenKind::Space {
            last -= 1;
        }

        if first == last {
            if had_any_output {
                blank_run += 1;
                if blank_run == 1 && has_nl {
                    out.push_str(eol);
                }
            }
            if has_nl && prev_line_had_tokens && !had_any_output {
                out.push_str(eol);
            }
            prev_line_had_tokens = false;
            continue;
        }
        blank_run = 0;

        let mut leading_closes = 0usize;
        for tok in &tokens[first..last] {
            if tok.kind == TokenKind::Space {
                continue;
            }
            if tok.kind == TokenKind::Punct && matches!(tok.slice(src), "}" | ")" | "]") {
                leading_closes += 1;
            } else {
                break;
            }
        }

        let first_tok = tokens[first];
        let first_slice = first_tok.slice(src);
        let is_preproc = info.has_preprocessor && first_tok.kind == TokenKind::Preprocessor;
        let is_zig_ml = info.has_zig_multiline && first_tok.kind == TokenKind::StringLit;

        // Compute base indent using frame `open_indent` / `inner_indent` so opening
        // `(` and `{` on the same line (like `run(function() {`) adds only +1 indent.
        let base_line_depth = if leading_closes > 0 {
            let pop_idx = stack.len().saturating_sub(leading_closes);
            if pop_idx < stack.len() {
                stack[pop_idx].open_indent
            } else {
                base_depth
            }
        } else {
            stack.last().map_or(base_depth, |f| f.inner_indent)
        };

        // Keep multi-line Rust `match` arm pattern continuations (`| "hpp" =>`) aligned
        // with the arm start when directly inside a Brace frame with no `=` on previous line.
        let is_match_or_arm_cont = first_slice == "|"
            && stack.last().is_some_and(|f| f.kind == Delim::Brace)
            && !prev_line_had_assign
            && !continuation_active;

        let starts_cont = is_continuation_start(first_tok.kind, first_slice);
        let prev_ended_cont = prev_line_last_meaningful
            .is_some_and(|t| is_continuation_end(t.kind, t.slice(src)));
        let is_close_only_start = leading_closes > 0;
        let is_cont_line = !is_preproc
            && !is_zig_ml
            && !is_close_only_start
            && !is_match_or_arm_cont
            && first_tok.kind != TokenKind::Comment
            && ((!prev_line_ended_clean && (starts_cont || prev_ended_cont))
                || (continuation_active && !prev_line_ended_clean && starts_cont));

        if is_cont_line {
            continuation_active = true;
        } else if prev_line_ended_clean || is_close_only_start {
            continuation_active = false;
        }

        let indent_depth = if is_preproc {
            0
        } else {
            base_line_depth + usize::from(is_cont_line)
        };

        if !info.expand {
            if is_preproc {
                emit_line_tokens_preserved(
                    src,
                    &tokens[t_start..last],
                    indent_depth,
                    &mut stack,
                    &mut out,
                );
            } else {
                push_indent(&mut out, indent_depth);
                emit_line_tokens_preserved(
                    src,
                    &tokens[first..last],
                    indent_depth,
                    &mut stack,
                    &mut out,
                );
            }
            if has_nl {
                out.push_str(eol);
            }
        } else {
            emit_line_expanded(
                src,
                &tokens[first..last],
                &mut stack,
                base_depth,
                indent_depth,
                eol,
                &mut out,
            );
            if has_nl {
                out.push_str(eol);
            }
        }

        let last_meaningful = tokens[first..last]
            .iter()
            .rev()
            .copied()
            .find(|t| !matches!(t.kind, TokenKind::Space | TokenKind::Comment));
        if let Some(lm) = last_meaningful {
            let ls = lm.slice(src);
            prev_line_ended_clean = lm.kind == TokenKind::Preprocessor
                || (lm.kind == TokenKind::Punct
                    && matches!(ls, "{" | "}" | ";" | "," | "(" | "["));
            prev_line_last_meaningful = Some(lm);
            prev_line_had_assign = tokens[first..last]
                .iter()
                .any(|t| t.kind == TokenKind::Punct && t.slice(src) == "=");
        }
        if prev_line_ended_clean {
            continuation_active = false;
        }
        had_any_output = true;
        prev_line_had_tokens = true;
    }

    if !is_safe_brace(profile, src, &out) {
        return None;
    }
    if out == src {
        None
    } else {
        Some(out)
    }
}

fn split_lines(tokens: &[Token]) -> Vec<(usize, usize, bool)> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if t.kind == TokenKind::Newline {
            lines.push((start, i, true));
            start = i + 1;
        }
    }
    if start < tokens.len() {
        lines.push((start, tokens.len(), false));
    }
    lines
}

fn analyze_lines(src: &str, tokens: &[Token], lines: &[(usize, usize, bool)]) -> Vec<LineInfo> {
    let mut infos = Vec::with_capacity(lines.len());
    let mut stack: Vec<Delim> = Vec::new();

    for &(s, e, _) in lines {
        let mut has_preprocessor = false;
        let mut has_zig_multiline = false;
        let mut brace_semis = 0usize;
        let mut has_brace_open = false;
        let mut line_chars = 0usize;

        let mut line_tokens = &tokens[s..e];
        while let Some((first, rest)) = line_tokens.split_first() {
            if first.kind == TokenKind::Space {
                line_tokens = rest;
            } else {
                break;
            }
        }
        while let Some((last, rest)) = line_tokens.split_last() {
            if last.kind == TokenKind::Space {
                line_tokens = rest;
            } else {
                break;
            }
        }
        for (idx, tok) in line_tokens.iter().enumerate() {
            let sl = tok.slice(src);
            line_chars += sl.len();
            match tok.kind {
                TokenKind::Preprocessor => has_preprocessor = true,
                TokenKind::StringLit if sl.starts_with("\\\\") => has_zig_multiline = true,
                TokenKind::Punct => match sl {
                    "(" => stack.push(Delim::Paren),
                    "[" => stack.push(Delim::Square),
                    "{" => {
                        let next_m = line_tokens[idx + 1..]
                            .iter()
                            .find(|t| t.kind != TokenKind::Space);
                        if !matches!(next_m, Some(t) if t.kind == TokenKind::Punct && t.slice(src) == "}")
                        {
                            has_brace_open = true;
                        }
                        stack.push(Delim::Brace);
                    }
                    ")" | "]" | "}" => {
                        stack.pop();
                    }
                    ";" => {
                        if matches!(stack.last(), None | Some(Delim::Brace)) {
                            brace_semis += 1;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }

        let expand = !has_preprocessor
            && !has_zig_multiline
            && (brace_semis >= 2 || (line_chars > 120 && (has_brace_open || brace_semis >= 1)));

        infos.push(LineInfo {
            expand,
            has_preprocessor,
            has_zig_multiline,
        });
    }

    infos
}

fn is_continuation_start(kind: TokenKind, slice: &str) -> bool {
    kind == TokenKind::Punct
        && matches!(
            slice,
            "." | "?."
                | "&&"
                | "||"
                | "??"
                | "|"
                | "&"
                | "^"
                | "+"
                | "-"
                | "*"
                | "/"
                | "%"
                | "=="
                | "!="
                | "==="
                | "!=="
                | "<"
                | ">"
                | "<="
                | ">="
                | "?"
                | ":"
                | "->"
                | "=>"
        )
}

fn is_continuation_end(kind: TokenKind, slice: &str) -> bool {
    kind == TokenKind::Punct
        && matches!(
            slice,
            "=" | "+="
                | "-="
                | "*="
                | "/="
                | "%="
                | "&="
                | "|="
                | "^="
                | "&&="
                | "||="
                | "??="
                | "&&"
                | "||"
                | "??"
                | "+"
                | "-"
                | "*"
                | "/"
                | "%"
                | "?"
                | ":"
                | "->"
                | "=>"
        )
}

fn emit_line_tokens_preserved(
    src: &str,
    line_tokens: &[Token],
    line_indent: usize,
    stack: &mut Vec<Frame>,
    out: &mut String,
) {
    let mut prev_meaningful: Option<&str> = None;
    let mut pending_space: Option<&str> = None;

    for tok in line_tokens {
        if tok.kind == TokenKind::Space {
            pending_space = Some(tok.slice(src));
            continue;
        }
        let sl = tok.slice(src);
        if let Some(sp) = pending_space.take() {
            if prev_meaningful == Some(";")
                && stack.last().is_some_and(|f| f.kind == Delim::Paren)
                && sp.len() > 1
                && sp.bytes().all(|b| b == b' ')
            {
                out.push(' ');
            } else {
                out.push_str(sp);
            }
        }
        out.push_str(sl);
        if tok.kind == TokenKind::Punct {
            match sl {
                "{" => stack.push(Frame {
                    kind: Delim::Brace,
                    open_indent: line_indent,
                    inner_indent: line_indent + 1,
                }),
                "(" => stack.push(Frame {
                    kind: Delim::Paren,
                    open_indent: line_indent,
                    inner_indent: line_indent + 1,
                }),
                "[" => stack.push(Frame {
                    kind: Delim::Square,
                    open_indent: line_indent,
                    inner_indent: line_indent + 1,
                }),
                "}" | ")" | "]" => {
                    stack.pop();
                }
                _ => {}
            }
        }
        if tok.kind != TokenKind::Comment {
            prev_meaningful = Some(sl);
        }
    }
}

fn emit_line_expanded(
    src: &str,
    line_tokens: &[Token],
    stack: &mut Vec<Frame>,
    base_depth: usize,
    first_indent: usize,
    eol: &str,
    out: &mut String,
) {
    let mut need_indent = false;
    let mut current_indent = first_indent;
    let mut pending_space: Option<&str> = None;
    let mut prev_meaningful: Option<&str> = None;
    let mut i = 0usize;

    push_indent(out, current_indent);

    while i < line_tokens.len() {
        let tok = line_tokens[i];
        if tok.kind == TokenKind::Space {
            pending_space = Some(tok.slice(src));
            i += 1;
            continue;
        }
        let sl = tok.slice(src);

        if tok.kind == TokenKind::Punct && sl == "{" {
            let next_idx = next_non_space(line_tokens, i + 1);
            if let Some(ni) = next_idx {
                if line_tokens[ni].kind == TokenKind::Punct
                    && line_tokens[ni].slice(src) == "}"
                {
                    if need_indent {
                        push_indent(out, current_indent);
                        need_indent = false;
                    } else if let Some(sp) = pending_space.take() {
                        out.push_str(sp);
                    }
                    out.push_str("{}");
                    prev_meaningful = Some("}");
                    i = ni + 1;
                    pending_space = None;
                    continue;
                }
            }
            if need_indent {
                push_indent(out, current_indent);
                need_indent = false;
            } else if let Some(sp) = pending_space.take() {
                if sp.is_empty() {
                    out.push(' ');
                } else {
                    out.push_str(sp);
                }
            } else if !out.ends_with(' ') && !out.ends_with('\n') && !out.ends_with('(') {
                out.push(' ');
            }
            out.push('{');
            let frame_open = current_indent;
            stack.push(Frame {
                kind: Delim::Brace,
                open_indent: frame_open,
                inner_indent: frame_open + 1,
            });
            pending_space = None;
            prev_meaningful = Some("{");
            if next_idx.is_some() {
                out.push_str(eol);
                current_indent = frame_open + 1;
                need_indent = true;
            }
            i += 1;
            continue;
        }

        if tok.kind == TokenKind::Punct && sl == "}" {
            let popped_open = stack.pop().map_or(base_depth, |f| f.open_indent);
            current_indent = popped_open;
            if !need_indent && !out.ends_with('\n') && !out.is_empty() {
                trim_trailing_hspaces(out);
                out.push_str(eol);
            }
            push_indent(out, current_indent);
            out.push('}');
            need_indent = false;
            pending_space = None;
            prev_meaningful = Some("}");

            if let Some(ni) = next_non_space(line_tokens, i + 1) {
                let nt = line_tokens[ni];
                let ns = nt.slice(src);
                if nt.kind == TokenKind::Punct && matches!(ns, ";" | "," | ")" | "]") {
                    // Keep `});` / `},` together.
                } else if nt.kind == TokenKind::Word
                    && matches!(ns, "else" | "catch" | "finally" | "while")
                {
                    out.push(' ');
                    i = ni;
                    continue;
                } else {
                    out.push_str(eol);
                    current_indent = stack.last().map_or(base_depth, |f| f.inner_indent);
                    need_indent = true;
                }
            }
            i += 1;
            continue;
        }

        if tok.kind == TokenKind::Punct && sl == ";" {
            pending_space = None;
            if need_indent {
                push_indent(out, current_indent);
                need_indent = false;
            }
            out.push(';');
            prev_meaningful = Some(";");
            if matches!(stack.last().map(|f| f.kind), None | Some(Delim::Brace)) {
                if let Some(ni) = next_non_space(line_tokens, i + 1) {
                    if line_tokens[ni].kind == TokenKind::Comment {
                        out.push(' ');
                        i = ni;
                        continue;
                    }
                    out.push_str(eol);
                    current_indent = stack.last().map_or(base_depth, |f| f.inner_indent);
                    need_indent = true;
                }
            } else if stack.last().is_some_and(|f| f.kind == Delim::Paren) {
                if let Some(ni) = next_non_space(line_tokens, i + 1) {
                    if line_tokens[ni].slice(src) != ")" {
                        out.push(' ');
                        i = ni;
                        continue;
                    }
                }
            }
            i += 1;
            continue;
        }

        if need_indent {
            push_indent(out, current_indent);
            need_indent = false;
            pending_space = None;
        } else if let Some(sp) = pending_space.take() {
            if prev_meaningful == Some(";")
                && stack.last().is_some_and(|f| f.kind == Delim::Paren)
                && sp.len() > 1
                && sp.bytes().all(|b| b == b' ')
            {
                out.push(' ');
            } else {
                out.push_str(sp);
            }
        }

        out.push_str(sl);
        if tok.kind == TokenKind::Punct {
            match sl {
                "(" => stack.push(Frame {
                    kind: Delim::Paren,
                    open_indent: current_indent,
                    inner_indent: current_indent + 1,
                }),
                "[" => stack.push(Frame {
                    kind: Delim::Square,
                    open_indent: current_indent,
                    inner_indent: current_indent + 1,
                }),
                ")" | "]" => {
                    stack.pop();
                }
                _ => {}
            }
        }
        if tok.kind == TokenKind::Comment && sl.starts_with("//") {
            if next_non_space(line_tokens, i + 1).is_some() {
                out.push_str(eol);
                current_indent = stack.last().map_or(base_depth, |f| f.inner_indent);
                need_indent = true;
            }
        } else if tok.kind != TokenKind::Comment {
            prev_meaningful = Some(sl);
        }
        i += 1;
    }
}

fn next_non_space(tokens: &[Token], mut idx: usize) -> Option<usize> {
    while idx < tokens.len() {
        if tokens[idx].kind != TokenKind::Space {
            return Some(idx);
        }
        idx += 1;
    }
    None
}

fn trim_trailing_hspaces(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
}
