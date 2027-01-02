use std::path::Path;

pub mod brace;
pub mod css;
pub mod json;
pub mod lexer;
pub mod markup;
pub mod profile;
pub mod safety;

#[cfg(test)]
mod tests;

pub const INDENT: &str = "    ";
/// Skip re-indenting a `<script>` or `<style>` element when its entire body
/// exceeds 512 KB, so formatting stays fast and giant embedded payloads stay untouched.
pub const MAX_BEAUTIFY_SCRIPT_BYTES: usize = 512 * 1024;

pub fn is_formattable_ext(ext_low: &str) -> bool {
    matches!(
        ext_low,
        "html"
            | "htm"
            | "xml"
            | "svg"
            | "css"
            | "scss"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "mts"
            | "cts"
            | "jsx"
            | "tsx"
            | "json"
            | "c"
            | "h"
            | "cpp"
            | "cc"
            | "cxx"
            | "hpp"
            | "hh"
            | "hxx"
            | "rs"
            | "go"
            | "java"
            | "cs"
            | "zig"
            | "php"
    )
}

/// Rewrites messy/minified source files into clean, human-readable indentation.
/// Returns `None` for unsupported file types, unsafe/ambiguous input, or unchanged output.
pub fn beautify_file(path: &Path, text: &str) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (bom, body) = split_bom(text);
    let eol = detect_eol(body);
    let out: Option<String> = match ext.as_str() {
        "json" => json::format_json(body, 0, eol),
        "html" | "htm" => markup::format_html(body, eol),
        "xml" => markup::format_xml(body, false, eol),
        "svg" => markup::format_xml(body, true, eol),
        "css" => css::format_css(body, false, 0, eol),
        "scss" => css::format_css(body, true, 0, eol),
        _ => {
            let prof = profile::LangProfile::from_ext(&ext)?;
            brace::format_brace(body, prof, 0, eol)
        }
    };
    let formatted = out?;
    let full = if bom.is_empty() {
        formatted
    } else {
        let mut s = String::with_capacity(bom.len() + formatted.len());
        s.push_str(bom);
        s.push_str(&formatted);
        s
    };
    if full == text {
        None
    } else {
        Some(full)
    }
}

pub fn split_bom(text: &str) -> (&str, &str) {
    if let Some(rest) = text.strip_prefix('\u{feff}') {
        ("\u{feff}", rest)
    } else {
        ("", text)
    }
}

/// Detects dominant line ending style (`"\r\n"` when CRLF exists and is >= bare LF, else `"\n"`).
pub fn detect_eol(text: &str) -> &'static str {
    let bytes = text.as_bytes();
    let mut crlf = 0usize;
    let mut lf = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            crlf += 1;
            i += 2;
        } else if bytes[i] == b'\n' {
            lf += 1;
            i += 1;
        } else {
            i += 1;
        }
    }
    if crlf > 0 && crlf >= lf {
        "\r\n"
    } else {
        "\n"
    }
}

#[allow(dead_code)]
pub fn push_indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str(INDENT);
    }
}
