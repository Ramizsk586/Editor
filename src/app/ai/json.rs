use std::collections::HashMap;

pub(in crate::app::ai) fn escape_curl_cfg(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' | '\n' | '\0' => {}
            _ => out.push(c),
        }
    }
    out
}

pub(in crate::app::ai) fn extract_response_text(val: &JsonVal) -> Option<String> {
    let obj = val.as_obj()?;
    // OpenAI-compatible: choices[0].message.content or choices[0].text
    if let Some(choices) = obj.get("choices").and_then(|v| v.as_arr()) {
        if let Some(first) = choices.first().and_then(|v| v.as_obj()) {
            if let Some(msg) = first
                .get("message")
                .and_then(|v| v.as_obj())
                .and_then(|m| m.get("content"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                return Some(msg.to_string());
            }
            if let Some(t) = first
                .get("text")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                return Some(t.to_string());
            }
        }
    }
    // OpenAI Responses API: output_text or output[i].content[j].text
    if let Some(t) = obj
        .get("output_text")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        return Some(t.to_string());
    }
    if let Some(output) = obj.get("output").and_then(|v| v.as_arr()) {
        for item in output {
            if let Some(content) = item
                .as_obj()
                .and_then(|o| o.get("content"))
                .and_then(|v| v.as_arr())
            {
                for part in content {
                    if let Some(t) = part
                        .as_obj()
                        .and_then(|c| c.get("text"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                    {
                        return Some(t.to_string());
                    }
                }
            }
        }
    }
    // Anthropic: content[i].text (skip leading thinking blocks)
    if let Some(content) = obj.get("content").and_then(|v| v.as_arr()) {
        for part in content {
            let Some(pobj) = part.as_obj() else { continue };
            if pobj.get("type").and_then(|v| v.as_str()) == Some("thinking") {
                continue;
            }
            if let Some(t) = pobj
                .get("text")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                return Some(t.to_string());
            }
        }
    }
    // Ollama /api/chat: message.content
    if let Some(t) = obj
        .get("message")
        .and_then(|v| v.as_obj())
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
    {
        return Some(t.to_string());
    }
    // Ollama /api/generate: response
    if let Some(t) = obj.get("response").and_then(|v| v.as_str()) {
        return Some(t.to_string());
    }
    // Gemini native: candidates[0].content.parts[0].text
    if let Some(cands) = obj.get("candidates").and_then(|v| v.as_arr()) {
        if let Some(parts) = cands
            .first()
            .and_then(|v| v.as_obj())
            .and_then(|c| c.get("content"))
            .and_then(|v| v.as_obj())
            .and_then(|c| c.get("parts"))
            .and_then(|v| v.as_arr())
        {
            if let Some(t) = parts
                .first()
                .and_then(|v| v.as_obj())
                .and_then(|p| p.get("text"))
                .and_then(|v| v.as_str())
            {
                return Some(t.to_string());
            }
        }
    }
    None
}

pub(in crate::app::ai) fn clean_commit_message(raw: &str) -> String {
    let mut text = raw.trim();
    if let Some(inner) = text.strip_prefix("```") {
        let inner = inner.trim_start_matches(|c: char| c.is_alphanumeric());
        text = inner.trim().trim_end_matches("```").trim();
    }
    let first = text
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let unquoted = first
        .trim_matches('"')
        .trim_matches('\'')
        .trim_matches('`')
        .trim();
    truncate_chars(unquoted, 120)
}

pub(in crate::app::ai) fn truncate_chars(s: &str, max: usize) -> String {
    let mut chars = s.chars();
    let out: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{out}...")
    } else {
        out
    }
}

pub(in crate::app::ai) fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(crate) enum JsonVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(HashMap<String, JsonVal>),
}

impl JsonVal {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s),
            _ => None,
        }
    }
    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            JsonVal::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            JsonVal::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub(crate) fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            JsonVal::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub(crate) fn as_obj(&self) -> Option<&HashMap<String, JsonVal>> {
        match self {
            JsonVal::Obj(o) => Some(o),
            _ => None,
        }
    }
}

pub(crate) fn parse_json(input: &str) -> Option<JsonVal> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    let val = parse_val(bytes, &mut pos)?;
    Some(val)
}

pub(in crate::app::ai) fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && matches!(b[*pos], b' ' | b'\n' | b'\r' | b'\t') {
        *pos += 1;
    }
}

pub(in crate::app::ai) fn parse_val(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    skip_ws(b, pos);
    let &ch = b.get(*pos)?;
    match ch {
        b'"' => parse_str(b, pos).map(JsonVal::Str),
        b'{' => parse_obj(b, pos),
        b'[' => parse_arr(b, pos),
        b't' if b[*pos..].starts_with(b"true") => {
            *pos += 4;
            Some(JsonVal::Bool(true))
        }
        b'f' if b[*pos..].starts_with(b"false") => {
            *pos += 5;
            Some(JsonVal::Bool(false))
        }
        b'n' if b[*pos..].starts_with(b"null") => {
            *pos += 4;
            Some(JsonVal::Null)
        }
        b'-' | b'0'..=b'9' => parse_num(b, pos),
        _ => None,
    }
}

pub(in crate::app::ai) fn parse_str(b: &[u8], pos: &mut usize) -> Option<String> {
    if b.get(*pos) != Some(&b'"') {
        return None;
    }
    *pos += 1;
    let mut out = Vec::new();
    while *pos < b.len() {
        let ch = b[*pos];
        *pos += 1;
        if ch == b'"' {
            return String::from_utf8(out).ok();
        }
        if ch == b'\\' {
            let esc = *b.get(*pos)?;
            *pos += 1;
            match esc {
                b'"' => out.push(b'"'),
                b'\\' => out.push(b'\\'),
                b'/' => out.push(b'/'),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'u' => {
                    let hex = std::str::from_utf8(b.get(*pos..*pos + 4)?).ok()?;
                    *pos += 4;
                    let code = u32::from_str_radix(hex, 16).ok()?;
                    if let Some(c) = char::from_u32(code) {
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                    }
                }
                _ => out.push(esc),
            }
        } else {
            out.push(ch);
        }
    }
    None
}

pub(in crate::app::ai) fn parse_num(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    let start = *pos;
    if b.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    while *pos < b.len() && matches!(b[*pos], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
        *pos += 1;
    }
    let s = std::str::from_utf8(&b[start..*pos]).ok()?;
    s.parse::<f64>().ok().map(JsonVal::Num)
}

pub(in crate::app::ai) fn parse_arr(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    *pos += 1; // skip '['
    let mut items = Vec::new();
    skip_ws(b, pos);
    if b.get(*pos) == Some(&b']') {
        *pos += 1;
        return Some(JsonVal::Arr(items));
    }
    loop {
        items.push(parse_val(b, pos)?);
        skip_ws(b, pos);
        match b.get(*pos)? {
            b',' => *pos += 1,
            b']' => {
                *pos += 1;
                return Some(JsonVal::Arr(items));
            }
            _ => return None,
        }
    }
}

pub(in crate::app::ai) fn parse_obj(b: &[u8], pos: &mut usize) -> Option<JsonVal> {
    *pos += 1; // skip '{'
    let mut map = HashMap::new();
    skip_ws(b, pos);
    if b.get(*pos) == Some(&b'}') {
        *pos += 1;
        return Some(JsonVal::Obj(map));
    }
    loop {
        skip_ws(b, pos);
        let key = parse_str(b, pos)?;
        skip_ws(b, pos);
        if *b.get(*pos)? != b':' {
            return None;
        }
        *pos += 1;
        let val = parse_val(b, pos)?;
        map.insert(key, val);
        skip_ws(b, pos);
        match b.get(*pos)? {
            b',' => *pos += 1,
            b'}' => {
                *pos += 1;
                return Some(JsonVal::Obj(map));
            }
            _ => return None,
        }
    }
}
