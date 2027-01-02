use super::brace;
use super::css;
use super::json;
use super::lexer::next_char_len;
use super::profile::{Lang, LangProfile};
use super::{push_indent, MAX_BEAUTIFY_SCRIPT_BYTES};

// ===========================================================================
// XML / SVG formatter (completely separate from HTML)
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum XmlTokKind {
    ProcInst,
    Doctype,
    Comment,
    CData,
    OpenTag,
    SelfCloseTag,
    CloseTag,
    Text,
}

#[derive(Clone, Copy, Debug)]
struct XmlTok {
    kind: XmlTokKind,
    start: usize,
    end: usize,
}

impl XmlTok {
    #[inline]
    fn slice<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start..self.end]
    }
}

struct XmlLexResult {
    tokens: Vec<XmlTok>,
    had_error: bool,
}

fn lex_xml(src: &str) -> XmlLexResult {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::new();
    let mut had_error = false;
    let mut stack: Vec<String> = Vec::new();
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'<' {
            // Comment <!-- ... --> (start searching after <!-- so <!---> cannot overlap)
            if bytes[i..].starts_with(b"<!--") {
                let s = i;
                i += 4;
                let mut closed = false;
                while i < len {
                    if bytes[i..].starts_with(b"-->") {
                        i += 3;
                        closed = true;
                        break;
                    }
                    i += next_char_len(src, i);
                }
                if !closed {
                    had_error = true;
                }
                tokens.push(XmlTok {
                    kind: XmlTokKind::Comment,
                    start: s,
                    end: i,
                });
                continue;
            }
            // CDATA <![CDATA[ ... ]]>
            if bytes[i..].starts_with(b"<![CDATA[") {
                let s = i;
                i += 9;
                let mut closed = false;
                while i < len {
                    if bytes[i..].starts_with(b"]]>") {
                        i += 3;
                        closed = true;
                        break;
                    }
                    i += next_char_len(src, i);
                }
                if !closed {
                    had_error = true;
                }
                tokens.push(XmlTok {
                    kind: XmlTokKind::CData,
                    start: s,
                    end: i,
                });
                continue;
            }
            // Processing instruction <? ... ?>
            if bytes[i..].starts_with(b"<?") {
                let s = i;
                i += 2;
                let mut closed = false;
                while i < len {
                    if bytes[i..].starts_with(b"?>") {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += next_char_len(src, i);
                }
                if !closed {
                    had_error = true;
                }
                tokens.push(XmlTok {
                    kind: XmlTokKind::ProcInst,
                    start: s,
                    end: i,
                });
                continue;
            }
            // DOCTYPE <!DOCTYPE ...> (supports [...] internal subset)
            if bytes[i..].starts_with(b"<!") {
                let s = i;
                let (end, err) = scan_doctype(src, i);
                if err {
                    had_error = true;
                }
                tokens.push(XmlTok {
                    kind: XmlTokKind::Doctype,
                    start: s,
                    end,
                });
                i = end;
                continue;
            }
            // Open / self-close / close tag
            let s = i;
            if let Some((kind, end, name)) = scan_tag(src, i, false) {
                match kind {
                    TagScanKind::Open => stack.push(name),
                    TagScanKind::SelfClose => {}
                    TagScanKind::Close => {
                        if stack.pop().as_deref() != Some(name.as_str()) {
                            had_error = true;
                        }
                    }
                }
                let xk = match kind {
                    TagScanKind::Open => XmlTokKind::OpenTag,
                    TagScanKind::SelfClose => XmlTokKind::SelfCloseTag,
                    TagScanKind::Close => XmlTokKind::CloseTag,
                };
                tokens.push(XmlTok {
                    kind: xk,
                    start: s,
                    end,
                });
                i = end;
                continue;
            }
            // Bare/malformed `<` in XML is invalid -> bail out safely.
            had_error = true;
            break;
        }
        let s = i;
        while i < len && bytes[i] != b'<' {
            i += next_char_len(src, i);
        }
        tokens.push(XmlTok {
            kind: XmlTokKind::Text,
            start: s,
            end: i,
        });
    }

    if !stack.is_empty() {
        had_error = true;
    }
    XmlLexResult { tokens, had_error }
}

fn is_ascii_ws_only(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

fn trim_trailing_ascii_hspace(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
}

fn is_safe_xml(before: &str, after: &str) -> bool {
    let lb = lex_xml(before);
    let la = lex_xml(after);
    if lb.had_error || la.had_error {
        return false;
    }
    let mb: Vec<&XmlTok> = lb
        .tokens
        .iter()
        .filter(|t| !(t.kind == XmlTokKind::Text && is_ascii_ws_only(t.slice(before))))
        .collect();
    let ma: Vec<&XmlTok> = la
        .tokens
        .iter()
        .filter(|t| !(t.kind == XmlTokKind::Text && is_ascii_ws_only(t.slice(after))))
        .collect();
    if mb.len() != ma.len() {
        return false;
    }
    mb.iter().zip(ma.iter()).all(|(b, a)| {
        b.kind == a.kind && b.slice(before) == a.slice(after)
    })
}

/// Formats XML (and SVG, which is XML with NO HTML void tags or raw-text `<script>` traps).
pub fn format_xml(src: &str, _is_svg: bool, eol: &str) -> Option<String> {
    if src.is_empty() {
        return None;
    }
    let lexed = lex_xml(src);
    if lexed.had_error || lexed.tokens.is_empty() {
        return None;
    }
    let tokens = &lexed.tokens;
    let trailing_nl = src.ends_with('\n');
    let mut out = String::with_capacity(src.len() + src.len() / 5);
    let mut depth = 0usize;
    let mut i = 0usize;
    // Track elements whose interior is mixed content (emitted verbatim without injected breaks).
    let mut mixed_depth: Option<usize> = None;

    while i < tokens.len() {
        let tok = tokens[i];
        let sl = tok.slice(src);

        if let Some(md) = mixed_depth {
            out.push_str(sl);
            match tok.kind {
                XmlTokKind::OpenTag => depth += 1,
                XmlTokKind::CloseTag => {
                    depth = depth.saturating_sub(1);
                    if depth == md {
                        mixed_depth = None;
                        out.push_str(eol);
                    }
                }
                _ => {}
            }
            i += 1;
            continue;
        }

        match tok.kind {
            XmlTokKind::Text => {
                if !is_ascii_ws_only(sl) {
                    push_indent(&mut out, depth);
                    out.push_str(sl);
                    out.push_str(eol);
                }
                i += 1;
            }
            XmlTokKind::OpenTag => {
                // Keep `<tag>single text</tag>` compact on one line when safe & short.
                if i + 2 < tokens.len()
                    && tokens[i + 1].kind == XmlTokKind::Text
                    && tokens[i + 2].kind == XmlTokKind::CloseTag
                {
                    let inner = tokens[i + 1].slice(src);
                    if !inner.contains('\n') && inner.len() <= 100 {
                        push_indent(&mut out, depth);
                        out.push_str(sl);
                        out.push_str(inner);
                        out.push_str(tokens[i + 2].slice(src));
                        out.push_str(eol);
                        i += 3;
                        continue;
                    }
                }
                // Check if this element contains mixed content (non-ASCII-ws text alongside child tags).
                if element_has_mixed_content(src, tokens, i) {
                    push_indent(&mut out, depth);
                    out.push_str(sl);
                    mixed_depth = Some(depth);
                    depth += 1;
                    i += 1;
                    continue;
                }
                push_indent(&mut out, depth);
                out.push_str(sl);
                out.push_str(eol);
                depth += 1;
                i += 1;
            }
            XmlTokKind::CloseTag => {
                depth = depth.saturating_sub(1);
                push_indent(&mut out, depth);
                out.push_str(sl);
                out.push_str(eol);
                i += 1;
            }
            XmlTokKind::SelfCloseTag
            | XmlTokKind::Comment
            | XmlTokKind::CData
            | XmlTokKind::ProcInst
            | XmlTokKind::Doctype => {
                push_indent(&mut out, depth);
                out.push_str(sl);
                out.push_str(eol);
                i += 1;
            }
        }
    }

    if !trailing_nl {
        while out.ends_with('\n') || out.ends_with('\r') {
            out.pop();
        }
    }
    if !is_safe_xml(src, &out) || out == src {
        None
    } else {
        Some(out)
    }
}

fn element_has_mixed_content(src: &str, tokens: &[XmlTok], open_idx: usize) -> bool {
    let mut rel_depth = 0usize;
    let mut has_child_elem = false;
    let mut has_text = false;
    for tok in &tokens[open_idx + 1..] {
        match tok.kind {
            XmlTokKind::OpenTag => {
                if rel_depth == 0 {
                    has_child_elem = true;
                }
                rel_depth += 1;
            }
            XmlTokKind::SelfCloseTag => {
                if rel_depth == 0 {
                    has_child_elem = true;
                }
            }
            XmlTokKind::CloseTag => {
                if rel_depth == 0 {
                    return has_child_elem && has_text;
                }
                rel_depth -= 1;
            }
            XmlTokKind::Text if rel_depth == 0 && !is_ascii_ws_only(tok.slice(src)) => {
                has_text = true;
            }
            XmlTokKind::CData if rel_depth == 0 => {
                has_child_elem = true;
            }
            _ => {}
        }
    }
    false
}

// ===========================================================================
// HTML formatter (HTML5 optional closing tags, inline preservation, raw blocks)
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RawKind {
    Preformatted,
    ScriptJs,
    ScriptJson,
    ScriptOther,
    StyleCss,
    StyleOther,
}

#[derive(Clone, Debug)]
enum HtmlTok {
    Doctype { start: usize, end: usize },
    Comment { start: usize, end: usize },
    CData { start: usize, end: usize },
    ProcInst { start: usize, end: usize },
    OpenTag { start: usize, end: usize, name: String },
    SelfCloseTag { start: usize, end: usize, name: String },
    CloseTag { start: usize, end: usize, name: String },
    RawElem {
        open_start: usize,
        open_end: usize,
        body_start: usize,
        body_end: usize,
        close_start: usize,
        close_end: usize,
        kind: RawKind,
    },
    Text { start: usize, end: usize },
}

fn is_html_void_tag(name_low: &str) -> bool {
    matches!(
        name_low,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn is_inline_html_tag(name_low: &str) -> bool {
    matches!(
        name_low,
        "a" | "abbr"
            | "b"
            | "bdi"
            | "bdo"
            | "br"
            | "button"
            | "cite"
            | "code"
            | "data"
            | "dfn"
            | "em"
            | "i"
            | "img"
            | "input"
            | "kbd"
            | "label"
            | "mark"
            | "meter"
            | "output"
            | "progress"
            | "q"
            | "rp"
            | "rt"
            | "ruby"
            | "s"
            | "samp"
            | "select"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "textarea"
            | "time"
            | "u"
            | "var"
            | "wbr"
    )
}

fn is_p_closer(name_low: &str) -> bool {
    matches!(
        name_low,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "details"
            | "div"
            | "dl"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
    )
}

fn apply_optional_close(open_stack: &mut Vec<String>, opening: &str) {
    while let Some(top) = open_stack.last().map(String::as_str) {
        let should_close = match opening {
            "li" => top == "li",
            "dt" | "dd" => matches!(top, "dt" | "dd"),
            "tr" => top == "tr",
            "td" | "th" => matches!(top, "td" | "th"),
            "thead" | "tbody" | "tfoot" => matches!(top, "thead" | "tbody" | "tfoot"),
            "option" => top == "option",
            "optgroup" => matches!(top, "option" | "optgroup"),
            "rt" | "rp" => matches!(top, "rt" | "rp"),
            _ => top == "p" && is_p_closer(opening),
        };
        if should_close {
            open_stack.pop();
        } else {
            break;
        }
    }
}

fn lex_html(src: &str) -> (Vec<HtmlTok>, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::new();
    let mut had_error = false;
    let mut foreign_stack: Vec<String> = Vec::new();
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'<' {
            // Comment <!-- ... -->
            if bytes[i..].starts_with(b"<!--") {
                let s = i;
                i += 4;
                let mut closed = false;
                while i < len {
                    if bytes[i..].starts_with(b"-->") {
                        i += 3;
                        closed = true;
                        break;
                    }
                    i += next_char_len(src, i);
                }
                if !closed {
                    had_error = true;
                }
                tokens.push(HtmlTok::Comment { start: s, end: i });
                continue;
            }
            // CDATA <![CDATA[ ... ]]>
            if bytes[i..].starts_with(b"<![CDATA[") {
                let s = i;
                i += 9;
                let mut closed = false;
                while i < len {
                    if bytes[i..].starts_with(b"]]>") {
                        i += 3;
                        closed = true;
                        break;
                    }
                    i += next_char_len(src, i);
                }
                if !closed {
                    had_error = true;
                }
                tokens.push(HtmlTok::CData { start: s, end: i });
                continue;
            }
            // Processing instruction <? ... ?>
            if bytes[i..].starts_with(b"<?") {
                let s = i;
                i += 2;
                let mut closed = false;
                while i < len {
                    if bytes[i..].starts_with(b"?>") {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += next_char_len(src, i);
                }
                if !closed {
                    had_error = true;
                }
                tokens.push(HtmlTok::ProcInst { start: s, end: i });
                continue;
            }
            // DOCTYPE <!doctype ...>
            if bytes[i..].starts_with(b"<!") {
                let s = i;
                let (end, err) = scan_doctype(src, i);
                if err {
                    had_error = true;
                }
                tokens.push(HtmlTok::Doctype { start: s, end });
                i = end;
                continue;
            }

            if let Some((kind, end, name)) = scan_tag(src, i, true) {
                let in_foreign = !foreign_stack.is_empty();
                match kind {
                    TagScanKind::SelfClose => {
                        tokens.push(HtmlTok::SelfCloseTag {
                            start: i,
                            end,
                            name,
                        });
                        i = end;
                        continue;
                    }
                    TagScanKind::Close => {
                        if foreign_stack.last().is_some_and(|f| f == &name) {
                            foreign_stack.pop();
                        }
                        tokens.push(HtmlTok::CloseTag {
                            start: i,
                            end,
                            name,
                        });
                        i = end;
                        continue;
                    }
                    TagScanKind::Open => {
                        if name == "svg" || name == "math" {
                            foreign_stack.push(name.clone());
                            tokens.push(HtmlTok::OpenTag {
                                start: i,
                                end,
                                name,
                            });
                            i = end;
                            continue;
                        }
                        let raw_kind = if !in_foreign {
                            match name.as_str() {
                                "pre" | "textarea" | "xmp" | "listing" => {
                                    Some(RawKind::Preformatted)
                                }
                                "script" => Some(classify_script_type(&src[i..end])),
                                "style" => Some(classify_style_type(&src[i..end])),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        if let Some(rk) = raw_kind {
                            if let Some((body_end, close_end)) =
                                find_raw_close_tag(src, end, &name, rk)
                            {
                                tokens.push(HtmlTok::RawElem {
                                    open_start: i,
                                    open_end: end,
                                    body_start: end,
                                    body_end,
                                    close_start: body_end,
                                    close_end,
                                    kind: rk,
                                });
                                i = close_end;
                                continue;
                            } else {
                                had_error = true;
                            }
                        }
                        tokens.push(HtmlTok::OpenTag {
                            start: i,
                            end,
                            name,
                        });
                        i = end;
                        continue;
                    }
                }
            }

            // Stray `<` inside text (e.g. `<p>x <aé</p>` or `1 < 2`) -> plain text byte (UTF-8 safe).
            tokens.push(HtmlTok::Text {
                start: i,
                end: i + 1,
            });
            i += 1;
            continue;
        }
        let s = i;
        while i < len && bytes[i] != b'<' {
            i += next_char_len(src, i);
        }
        tokens.push(HtmlTok::Text { start: s, end: i });
    }

    (tokens, had_error)
}

fn classify_script_type(open_tag: &str) -> RawKind {
    let Some(val) = extract_attr_value_ci(open_tag, "type") else {
        return RawKind::ScriptJs;
    };
    let low = val.trim().to_ascii_lowercase();
    if low.is_empty()
        || low == "module"
        || low == "text/javascript"
        || low == "application/javascript"
        || low == "text/ecmascript"
        || low == "application/ecmascript"
    {
        RawKind::ScriptJs
    } else if low == "application/json"
        || low == "application/ld+json"
        || low == "importmap"
        || low == "speculationrules"
        || low.ends_with("+json")
    {
        RawKind::ScriptJson
    } else {
        RawKind::ScriptOther
    }
}

fn classify_style_type(open_tag: &str) -> RawKind {
    let Some(val) = extract_attr_value_ci(open_tag, "type") else {
        return RawKind::StyleCss;
    };
    let low = val.trim().to_ascii_lowercase();
    if low.is_empty() || low == "text/css" {
        RawKind::StyleCss
    } else {
        RawKind::StyleOther
    }
}

fn extract_attr_value_ci(tag: &str, attr_name_low: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let len = bytes.len();
    let mut i = 1;
    // Skip tag name
    while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/' {
        i += next_char_len(tag, i);
    }
    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] == b'>' || bytes[i] == b'/' {
            break;
        }
        let ns = i;
        while i < len
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b'=' | b'>' | b'/')
        {
            i += next_char_len(tag, i);
        }
        let aname = &tag[ns..i];
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut aval = "";
        if i < len && bytes[i] == b'=' {
            i += 1;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < len && matches!(bytes[i], b'"' | b'\'') {
                let q = bytes[i];
                i += 1;
                let vs = i;
                while i < len && bytes[i] != q {
                    i += next_char_len(tag, i);
                }
                aval = &tag[vs..i];
                if i < len {
                    i += 1;
                }
            } else {
                let vs = i;
                while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += next_char_len(tag, i);
                }
                aval = &tag[vs..i];
            }
        }
        if aname.eq_ignore_ascii_case(attr_name_low) {
            return Some(aval.to_string());
        }
    }
    None
}

/// Finds `</tag_name>` case-insensitively with UTF-8 safety, ASCII boundary checks,
/// and string/comment awareness for `<script>` / `<style>` blocks so `"</script>"`
/// inside a JS string never ends the script early.
fn find_raw_close_tag(src: &str, start: usize, tag_name_low: &str, kind: RawKind) -> Option<(usize, usize)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let needle_len = 2 + tag_name_low.len(); // "</" + name
    let mut i = start;
    let mut quote: Option<u8> = None;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    let respect_strings = matches!(kind, RawKind::ScriptJs | RawKind::ScriptJson | RawKind::StyleCss);
    let respect_slash_comments = matches!(kind, RawKind::ScriptJs);
    let respect_block_comments = matches!(kind, RawKind::ScriptJs | RawKind::StyleCss);

    while i < len {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' || b == b'\r' {
                in_line_comment = false;
            }
            i += next_char_len(src, i);
            continue;
        }
        if in_block_comment {
            if bytes[i..].starts_with(b"*/") {
                in_block_comment = false;
                i += 2;
                continue;
            }
            i += next_char_len(src, i);
            continue;
        }
        if let Some(q) = quote {
            if b == b'\\' {
                i += 1;
                if i < len {
                    i += next_char_len(src, i);
                }
                continue;
            }
            if b == q {
                quote = None;
            }
            i += next_char_len(src, i);
            continue;
        }

        if respect_slash_comments && bytes[i..].starts_with(b"//") {
            in_line_comment = true;
            i += 2;
            continue;
        }
        if respect_block_comments && bytes[i..].starts_with(b"/*") {
            in_block_comment = true;
            i += 2;
            continue;
        }
        if respect_strings && (b == b'"' || (b == b'\'' && kind != RawKind::ScriptJson) || (b == b'`' && kind == RawKind::ScriptJs)) {
            quote = Some(b);
            i += 1;
            continue;
        }

        if b == b'<'
            && i + needle_len <= len
            && bytes[i + 1] == b'/'
            && bytes[i + 2..i + needle_len].eq_ignore_ascii_case(tag_name_low.as_bytes())
        {
            let after_idx = i + needle_len;
            if after_idx < len
                && matches!(bytes[after_idx], b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n')
            {
                let mut ce = after_idx;
                while ce < len && bytes[ce] != b'>' {
                    ce += next_char_len(src, ce);
                }
                if ce < len && bytes[ce] == b'>' {
                    return Some((i, ce + 1));
                }
            }
        }
        i += next_char_len(src, i);
    }
    None
}

fn collapse_ascii_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        // Collapse ONLY ASCII whitespace — preserve U+00A0 and all other non-ASCII chars verbatim!
        if matches!(ch, ' ' | '\t' | '\n' | '\r' | '\x0c') {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

fn is_safe_html(before: &str, after: &str) -> bool {
    let (tb, eb) = lex_html(before);
    let (ta, ea) = lex_html(after);
    if eb || ea {
        return false;
    }
    // Verify structural tokens and non-ASCII text content strictly.
    let mut ib = 0usize;
    let mut ia = 0usize;
    loop {
        while ib < tb.len() {
            if let HtmlTok::Text { start, end } = tb[ib] {
                if is_ascii_ws_only(&before[start..end]) {
                    ib += 1;
                    continue;
                }
            }
            break;
        }
        while ia < ta.len() {
            if let HtmlTok::Text { start, end } = ta[ia] {
                if is_ascii_ws_only(&after[start..end]) {
                    ia += 1;
                    continue;
                }
            }
            break;
        }
        match (ib < tb.len(), ia < ta.len()) {
            (false, false) => return true,
            (true, true) => {
                match (&tb[ib], &ta[ia]) {
                    (
                        HtmlTok::Doctype { start: sb, end: eb },
                        HtmlTok::Doctype { start: sa, end: ea },
                    )
                    | (
                        HtmlTok::Comment { start: sb, end: eb },
                        HtmlTok::Comment { start: sa, end: ea },
                    )
                    | (
                        HtmlTok::CData { start: sb, end: eb },
                        HtmlTok::CData { start: sa, end: ea },
                    )
                    | (
                        HtmlTok::ProcInst { start: sb, end: eb },
                        HtmlTok::ProcInst { start: sa, end: ea },
                    )
                    | (
                        HtmlTok::OpenTag { start: sb, end: eb, .. },
                        HtmlTok::OpenTag { start: sa, end: ea, .. },
                    )
                    | (
                        HtmlTok::SelfCloseTag { start: sb, end: eb, .. },
                        HtmlTok::SelfCloseTag { start: sa, end: ea, .. },
                    )
                    | (
                        HtmlTok::CloseTag { start: sb, end: eb, .. },
                        HtmlTok::CloseTag { start: sa, end: ea, .. },
                    ) => {
                        if before[*sb..*eb] != after[*sa..*ea] {
                            return false;
                        }
                    }
                    (
                        HtmlTok::RawElem {
                            open_start: osb,
                            open_end: oeb,
                            body_start: bsb,
                            body_end: beb,
                            close_start: csb,
                            close_end: ceb,
                            kind: kb,
                        },
                        HtmlTok::RawElem {
                            open_start: osa,
                            open_end: oea,
                            body_start: bsa,
                            body_end: bea,
                            close_start: csa,
                            close_end: cea,
                            kind: ka,
                        },
                    ) => {
                        if kb != ka
                            || before[*osb..*oeb] != after[*osa..*oea]
                            || before[*csb..*ceb] != after[*csa..*cea]
                        {
                            return false;
                        }
                        let bb = &before[*bsb..*beb];
                        let ba = &after[*bsa..*bea];
                        let body_ok = match kb {
                            RawKind::Preformatted
                            | RawKind::ScriptOther
                            | RawKind::StyleOther => bb == ba,
                            RawKind::ScriptJs => {
                                bb == ba
                                    || super::safety::is_safe_brace(
                                        LangProfile::for_lang(Lang::Js),
                                        bb,
                                        ba,
                                    )
                            }
                            RawKind::ScriptJson => bb == ba || json::is_safe_json(bb, ba),
                            RawKind::StyleCss => bb == ba || css::is_safe_css(false, bb, ba),
                        };
                        if !body_ok {
                            return false;
                        }
                    }
                    (
                        HtmlTok::Text { start: sb, end: eb },
                        HtmlTok::Text { start: sa, end: ea },
                    ) => {
                        // Collect consecutive non-merged text segments (e.g. stray `<` emitted as 1-byte Text).
                        let mut cb = String::new();
                        while ib < tb.len() {
                            if let HtmlTok::Text { start, end } = tb[ib] {
                                cb.push_str(&before[start..end]);
                                ib += 1;
                            } else {
                                break;
                            }
                        }
                        let mut ca = String::new();
                        while ia < ta.len() {
                            if let HtmlTok::Text { start, end } = ta[ia] {
                                ca.push_str(&after[start..end]);
                                ia += 1;
                            } else {
                                break;
                            }
                        }
                        let _ = (sb, eb, sa, ea);
                        if collapse_ascii_ws(cb.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')))
                            != collapse_ascii_ws(ca.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')))
                        {
                            return false;
                        }
                        continue;
                    }
                    _ => return false,
                }
                ib += 1;
                ia += 1;
            }
            _ => return false,
        }
    }
}

pub fn format_html(src: &str, eol: &str) -> Option<String> {
    if src.is_empty() {
        return None;
    }
    let (tokens, had_error) = lex_html(src);
    if had_error || tokens.is_empty() {
        return None;
    }
    let trailing_nl = src.ends_with('\n');
    let mut out = String::with_capacity(src.len() + src.len() / 5);
    let mut open_stack: Vec<String> = Vec::new();
    let mut foreign_stack: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut inline_mode = false;

    while i < tokens.len() {
        let tok = &tokens[i];
        match tok {
            HtmlTok::Text { start, end } => {
                let sl = &src[*start..*end];
                if inline_mode {
                    out.push_str(&collapse_ascii_ws(sl));
                } else if !is_ascii_ws_only(sl) {
                    push_indent(&mut out, open_stack.len());
                    out.push_str(&collapse_ascii_ws(sl.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c'))));
                    inline_mode = true;
                }
                i += 1;
            }
            HtmlTok::Comment { start, end }
            | HtmlTok::CData { start, end }
            | HtmlTok::Doctype { start, end }
            | HtmlTok::ProcInst { start, end } => {
                if inline_mode {
                    trim_trailing_ascii_hspace(&mut out);
                    out.push_str(eol);
                    inline_mode = false;
                }
                push_indent(&mut out, open_stack.len());
                out.push_str(&src[*start..*end]);
                out.push_str(eol);
                i += 1;
            }
            HtmlTok::RawElem {
                open_start,
                open_end,
                body_start,
                body_end,
                close_start,
                close_end,
                kind,
            } => {
                if inline_mode {
                    out.push_str(&src[*open_start..*open_end]);
                    out.push_str(&src[*body_start..*body_end]);
                    out.push_str(&src[*close_start..*close_end]);
                    i += 1;
                    continue;
                }
                let depth = open_stack.len();
                let open_sl = &src[*open_start..*open_end];
                let body_sl = &src[*body_start..*body_end];
                let close_sl = &src[*close_start..*close_end];

                push_indent(&mut out, depth);
                out.push_str(open_sl);
                if matches!(kind, RawKind::Preformatted | RawKind::ScriptOther | RawKind::StyleOther)
                    || body_sl.is_empty()
                    || body_sl.len() > MAX_BEAUTIFY_SCRIPT_BYTES
                {
                    out.push_str(body_sl);
                    out.push_str(close_sl);
                    out.push_str(eol);
                } else {
                    let formatted = match kind {
                        RawKind::ScriptJs => brace::format_brace(
                            body_sl,
                            LangProfile::for_lang(Lang::Js),
                            depth + 1,
                            eol,
                        ),
                        RawKind::ScriptJson => json::format_json(body_sl, depth + 1, eol),
                        RawKind::StyleCss => css::format_css(body_sl, false, depth + 1, eol),
                        _ => None,
                    };
                    if let Some(f) = formatted {
                        out.push_str(eol);
                        out.push_str(&f);
                        if !f.ends_with('\n') {
                            out.push_str(eol);
                        }
                        push_indent(&mut out, depth);
                        out.push_str(close_sl);
                        out.push_str(eol);
                    } else {
                        out.push_str(body_sl);
                        out.push_str(close_sl);
                        out.push_str(eol);
                    }
                }
                i += 1;
            }
            HtmlTok::SelfCloseTag { start, end, name } => {
                if inline_mode || (!foreign_stack.is_empty() && name != "svg") {
                    if !inline_mode {
                        push_indent(&mut out, open_stack.len());
                    }
                    out.push_str(&src[*start..*end]);
                    if !inline_mode {
                        out.push_str(eol);
                    }
                } else {
                    push_indent(&mut out, open_stack.len());
                    out.push_str(&src[*start..*end]);
                    out.push_str(eol);
                }
                i += 1;
            }
            HtmlTok::OpenTag { start, end, name } => {
                let in_foreign = !foreign_stack.is_empty();
                let is_void = !in_foreign && is_html_void_tag(name);
                let is_inline = !in_foreign && is_inline_html_tag(name);

                if is_inline && inline_mode {
                    out.push_str(&src[*start..*end]);
                    if !is_void {
                        open_stack.push(name.clone());
                    }
                    i += 1;
                    continue;
                }

                if !in_foreign {
                    apply_optional_close(&mut open_stack, name);
                }
                if inline_mode {
                    trim_trailing_ascii_hspace(&mut out);
                    out.push_str(eol);
                    inline_mode = false;
                }

                let depth = open_stack.len();
                push_indent(&mut out, depth);
                out.push_str(&src[*start..*end]);
                if is_void {
                    out.push_str(eol);
                    i += 1;
                    continue;
                }

                if name == "svg" || name == "math" {
                    foreign_stack.push(name.clone());
                }
                open_stack.push(name.clone());

                // Keep phrasing elements (`<p>Hello <b>world</b>.</p>`, `<li>a`, `<title>Hi</title>`)
                // on one line when next token is inline/text!
                if !in_foreign && next_starts_inline_content(src, &tokens, i + 1) {
                    inline_mode = true;
                } else {
                    out.push_str(eol);
                }
                i += 1;
            }
            HtmlTok::CloseTag { start, end, name } => {
                let in_foreign = !foreign_stack.is_empty();
                let is_inline = !in_foreign && is_inline_html_tag(name);

                if is_inline && inline_mode {
                    if let Some(pos) = open_stack.iter().rposition(|n| n == name) {
                        open_stack.truncate(pos);
                    }
                    out.push_str(&src[*start..*end]);
                    i += 1;
                    continue;
                }

                // If closing tag matches the tag currently in inline_mode (e.g. </p> at end of <p>Hello <b>world</b>.</p>)
                if inline_mode && open_stack.last().is_some_and(|n| n == name) {
                    open_stack.pop();
                    out.push_str(&src[*start..*end]);
                    out.push_str(eol);
                    inline_mode = false;
                    i += 1;
                    continue;
                }

                if inline_mode {
                    trim_trailing_ascii_hspace(&mut out);
                    out.push_str(eol);
                    inline_mode = false;
                }

                if foreign_stack.last().is_some_and(|f| f == name) {
                    foreign_stack.pop();
                }
                if let Some(pos) = open_stack.iter().rposition(|n| n == name) {
                    open_stack.truncate(pos);
                }
                push_indent(&mut out, open_stack.len());
                out.push_str(&src[*start..*end]);
                out.push_str(eol);
                i += 1;
            }
        }
    }

    if !trailing_nl {
        while out.ends_with('\n') || out.ends_with('\r') {
            out.pop();
        }
    }
    if !is_safe_html(src, &out) || out == src {
        None
    } else {
        Some(out)
    }
}

fn next_starts_inline_content(src: &str, tokens: &[HtmlTok], idx: usize) -> bool {
    let Some(tok) = tokens.get(idx) else {
        return false;
    };
    match tok {
        HtmlTok::Text { start, end } => {
            let sl = &src[*start..*end];
            !is_ascii_ws_only(sl)
        }
        HtmlTok::OpenTag { name, .. } | HtmlTok::SelfCloseTag { name, .. } => {
            is_inline_html_tag(name)
        }
        _ => false,
    }
}

// ===========================================================================
// Shared tag / doctype scanners (UTF-8 safe)
// ===========================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum TagScanKind {
    Open,
    SelfClose,
    Close,
}

fn scan_doctype(src: &str, start: usize) -> (usize, bool) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 2;
    let mut quote: Option<u8> = None;
    let mut bracket_depth = 0usize;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += next_char_len(src, i);
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'[' {
            bracket_depth += 1;
            i += 1;
            continue;
        }
        if b == b']' && bracket_depth > 0 {
            bracket_depth -= 1;
            i += 1;
            continue;
        }
        if b == b'>' && bracket_depth == 0 {
            return (i + 1, false);
        }
        i += next_char_len(src, i);
    }
    (len, true)
}

fn scan_tag(src: &str, start: usize, lowercase_name: bool) -> Option<(TagScanKind, usize, String)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    if i >= len {
        return None;
    }
    let is_close = if bytes[i] == b'/' {
        i += 1;
        true
    } else {
        false
    };
    if i >= len || !bytes[i].is_ascii_alphabetic() {
        return None;
    }
    let name_start = i;
    i += 1;
    while i < len
        && (bytes[i].is_ascii_alphanumeric()
            || matches!(bytes[i], b'-' | b'_' | b':' | b'.'))
    {
        i += 1;
    }
    // Reject tags like `<aé` where non-ASCII bytes immediately abut the tag name.
    if i < len && bytes[i] >= 0x80 {
        return None;
    }
    let raw_name = &src[name_start..i];
    let name = if lowercase_name {
        raw_name.to_ascii_lowercase()
    } else {
        raw_name.to_string()
    };

    let mut quote: Option<u8> = None;
    let mut last_non_ws = b' ';
    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
                last_non_ws = b;
            }
            i += next_char_len(src, i);
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'>' {
            let kind = if is_close {
                TagScanKind::Close
            } else if last_non_ws == b'/' {
                TagScanKind::SelfClose
            } else {
                TagScanKind::Open
            };
            return Some((kind, i + 1, name));
        }
        if !b.is_ascii_whitespace() {
            last_non_ws = b;
        }
        i += next_char_len(src, i);
    }
    None
}
