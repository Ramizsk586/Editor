use super::lexer::{lex, Token, TokenKind};
use super::profile::LangProfile;

/// Verifies that formatting a brace-language source did not alter any meaningful
/// token, drop a required newline, or break comment/preprocessor line termination.
pub fn is_safe_brace(profile: LangProfile, before: &str, after: &str) -> bool {
    let lb = lex(before, profile);
    let la = lex(after, profile);
    if lb.had_error || la.had_error {
        return false;
    }
    verify_brace_tokens(profile, before, &lb.tokens, after, &la.tokens)
}

pub fn verify_brace_tokens(
    profile: LangProfile,
    before: &str,
    tb: &[Token],
    after: &str,
    ta: &[Token],
) -> bool {
    let mut ib = 0usize;
    let mut ia = 0usize;
    let mut prev_kind: Option<TokenKind> = None;
    let mut prev_slice: &str = "";

    loop {
        let mut nl_b = false;
        while ib < tb.len() && !tb[ib].is_meaningful() {
            if tb[ib].kind == TokenKind::Newline {
                nl_b = true;
            }
            ib += 1;
        }
        let mut nl_a = false;
        while ia < ta.len() && !ta[ia].is_meaningful() {
            if ta[ia].kind == TokenKind::Newline {
                nl_a = true;
            }
            ia += 1;
        }

        // Line breaks that must NEVER be removed:
        // - After any line comment (// or #), preprocessor directive, or Zig \\ string
        // - Between any two meaningful tokens in newline-significant languages
        if let Some(pk) = prev_kind {
            let must_keep_nl = (profile.newlines_significant && nl_b)
                || (nl_b && is_line_terminated_token(pk, prev_slice));
            if must_keep_nl && !nl_a {
                return false;
            }
        }

        match (ib < tb.len(), ia < ta.len()) {
            (false, false) => return true,
            (true, true) => {
                let b = tb[ib];
                let a = ta[ia];
                if b.kind != a.kind || b.slice(before) != a.slice(after) {
                    return false;
                }
                prev_kind = Some(b.kind);
                prev_slice = b.slice(before);
                ib += 1;
                ia += 1;
            }
            _ => return false,
        }
    }
}

fn is_line_terminated_token(kind: TokenKind, slice: &str) -> bool {
    match kind {
        TokenKind::Preprocessor => true,
        TokenKind::Comment => slice.starts_with("//") || slice.starts_with('#'),
        TokenKind::StringLit => slice.starts_with("\\\\"),
        _ => false,
    }
}
