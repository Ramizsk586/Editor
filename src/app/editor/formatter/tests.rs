use std::path::Path;

use super::{beautify_file, is_formattable_ext};

fn fmt(ext: &str, src: &str) -> Option<String> {
    let name = format!("test.{ext}");
    beautify_file(Path::new(&name), src)
}

fn fmt_or_same(ext: &str, src: &str) -> String {
    fmt(ext, src).unwrap_or_else(|| src.to_string())
}

fn assert_idempotent(ext: &str, src: &str) {
    if let Some(once) = fmt(ext, src) {
        let twice = fmt(ext, &once);
        assert_eq!(
            twice, None,
            "not idempotent for .{ext}:\n--- once ---\n{once}\n--- twice ---\n{twice:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 1. Confirmed crashes (must never panic on any valid UTF-8)
// ---------------------------------------------------------------------------

#[test]
fn crash_html_script_multibyte_chars() {
    let input = "<script>s = '<b>€€';</script>";
    let out = fmt_or_same("html", input);
    assert!(out.contains("'<b>€€'"), "got:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn crash_html_inline_close_multibyte() {
    let input = "<p>x <aé</p>";
    let _ = fmt_or_same("html", input);
    assert_idempotent("html", input);
}

#[test]
fn crash_escape_before_multibyte_in_strings() {
    for (ext, src) in [
        ("js", "const s = \"\\€\";"),
        ("css", "a { content: \"\\€\"; }"),
        ("rs", "let s = \"\\é\";"),
    ] {
        let out = fmt_or_same(ext, src);
        assert!(out.contains("\\€") || out.contains("\\é"), "ext={ext} got:\n{out}");
        assert_idempotent(ext, src);
    }
}

#[test]
fn crash_html_script_close_scan_multibyte() {
    let input = "<script>let s = \"<€€€€€€€€\";</script>";
    let out = fmt_or_same("html", input);
    assert!(out.contains("<€€€€€€€€"), "got:\n{out}");
    assert_idempotent("html", input);
}

// ---------------------------------------------------------------------------
// 2. Confirmed code-breaking bugs
// ---------------------------------------------------------------------------

#[test]
fn go_never_joins_lines() {
    let input = "package main\nimport \"fmt\"\n";
    let out = fmt_or_same("go", input);
    assert!(out.contains("package main\nimport \"fmt\""), "got:\n{out}");
    assert_idempotent("go", input);
}

#[test]
fn js_asi_never_joins_lines() {
    let input = "const a = 1\nconst b = 2\n";
    let out = fmt_or_same("js", input);
    assert!(out.contains("const a = 1\nconst b = 2"), "got:\n{out}");
    assert_idempotent("js", input);
}

#[test]
fn c_preprocessor_lines_preserved() {
    let input = "#include <stdio.h>\n#define N 5\nint x = N;\n";
    let out = fmt_or_same("c", input);
    assert!(
        out.contains("#include <stdio.h>\n#define N 5\nint x = N;"),
        "got:\n{out}"
    );
    assert_idempotent("c", input);
}

#[test]
fn php_hash_comment_keeps_newline() {
    let input = "<?php\n# note\n$x = 1;\n";
    let out = fmt_or_same("php", input);
    assert!(out.contains("# note\n$x = 1;"), "got:\n{out}");
    assert_idempotent("php", input);
}

#[test]
fn scss_line_comment_keeps_newline() {
    let input = "// note\ncolor: red;\n";
    let out = fmt_or_same("scss", input);
    assert!(out.contains("// note\ncolor: red;"), "got:\n{out}");
    assert_idempotent("scss", input);
}

#[test]
fn js_regex_literal_not_split() {
    let input = "s.replace(/{/g, \"\");";
    let out = fmt_or_same("js", input);
    assert!(out.contains("/{/g"), "got:\n{out}");
    assert_idempotent("js", input);
}

#[test]
fn rust_raw_string_preserved_verbatim() {
    let input = "let s = r#\"say \"{hi;}\" now\"#;\n";
    let out = fmt_or_same("rs", input);
    assert!(out.contains("r#\"say \"{hi;}\" now\"#"), "got:\n{out}");
    assert_idempotent("rs", input);
}

// ---------------------------------------------------------------------------
// 3. Markup, CSS, and JSON bugs
// ---------------------------------------------------------------------------

#[test]
fn css_pseudo_class_inside_media_not_spaced() {
    let input = "@media (min-width: 600px) {\n    a:hover { color: red; }\n}\n";
    let out = fmt_or_same("css", input);
    assert!(out.contains("a:hover"), "got:\n{out}");
    assert!(!out.contains("a: hover"), "got:\n{out}");
    assert_idempotent("css", input);
}

#[test]
fn css_pseudo_element_inside_media_not_spaced() {
    let input = "@media (min-width: 600px) {\n    p::before { content: \"\"; }\n}\n";
    let out = fmt_or_same("css", input);
    assert!(out.contains("p::before"), "got:\n{out}");
    assert!(!out.contains("p:: before"), "got:\n{out}");
    assert_idempotent("css", input);
}

#[test]
fn css_url_data_uri_preserved_verbatim() {
    let input = "body{background:url(data:image/png;base64,AAAA);}";
    let out = fmt_or_same("css", input);
    assert!(out.contains("url(data:image/png;base64,AAAA)"), "got:\n{out}");
    assert_idempotent("css", input);
}

#[test]
fn html_pre_whitespace_preserved() {
    let input = "<pre>  one\n    two</pre>";
    let out = fmt_or_same("html", input);
    assert!(out.contains("<pre>  one\n    two</pre>"), "got:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn html_nbsp_preserved() {
    let input = "<p>hello\u{00a0}world</p>";
    let out = fmt_or_same("html", input);
    assert!(out.contains("hello\u{00a0}world"), "got:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn svg_self_closing_script_tag() {
    let input = "<svg><script href=\"a.js\"/><rect/><script>x()</script></svg>";
    let out = fmt_or_same("svg", input);
    let first_script = out.lines().find(|l| l.contains("href=\"a.js\"")).unwrap_or("");
    let rect_line = out.lines().find(|l| l.contains("<rect/>")).unwrap_or("");
    let s1_indent = first_script.len() - first_script.trim_start().len();
    let rect_indent = rect_line.len() - rect_line.trim_start().len();
    assert_eq!(s1_indent, rect_indent, "rect drifted inside script:\n{out}");
    assert!(out.contains("<script href=\"a.js\"/>"), "got:\n{out}");
    assert!(out.contains("<rect/>"), "got:\n{out}");
    assert!(out.contains("x()"), "got:\n{out}");
    assert_idempotent("svg", input);
}

#[test]
fn html_optional_closing_tags_no_drift() {
    let input = "<ul><li>a<li>b</ul><p>after</p>";
    let out = fmt_or_same("html", input);
    let p_line = out.lines().find(|l| l.contains("<p>")).unwrap_or("");
    assert!(p_line.starts_with("<p>"), "unexpected indent for <p>:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn xml_link_is_not_void() {
    let input = "<root><link>http://x.io</link><next/></root>";
    let out = fmt_or_same("xml", input);
    let link_line = out.lines().find(|l| l.contains("<link>")).unwrap_or("");
    let next_line = out.lines().find(|l| l.contains("<next/>")).unwrap_or("");
    let link_indent = link_line.len() - link_line.trim_start().len();
    let next_indent = next_line.len() - next_line.trim_start().len();
    assert_eq!(link_indent, next_indent, "got:\n{out}");
    assert_idempotent("xml", input);
}

#[test]
fn xml_cdata_preserved_verbatim() {
    let input = "<root><![CDATA[x>1  &&  y]]></root>";
    let out = fmt_or_same("xml", input);
    assert!(out.contains("<![CDATA[x>1  &&  y]]>"), "got:\n{out}");
    assert_idempotent("xml", input);
}

#[test]
fn json_preserves_order_precision_and_4space_indent() {
    let input = "{\"z\":1,\"a\":12345678901234567890123}";
    let expected = "{\n    \"z\": 1,\n    \"a\": 12345678901234567890123\n}";
    assert_eq!(fmt("json", input).as_deref(), Some(expected));
    assert_idempotent("json", input);
}

// ---------------------------------------------------------------------------
// 4. Layout quality
// ---------------------------------------------------------------------------

#[test]
fn js_block_inside_parens_breaks_statements() {
    let input = "run(function(){ a(); b(); });";
    let out = fmt_or_same("js", input);
    let a_line = out.lines().find(|l| l.contains("a();")).unwrap_or("");
    let b_line = out.lines().find(|l| l.contains("b();")).unwrap_or("");
    assert_ne!(a_line, b_line, "a(); and b(); stayed on same line:\n{out}");
    assert_idempotent("js", input);
}

#[test]
fn js_for_loop_no_double_spaces() {
    let input = "for (i = 0; i < n; i++) { a(); b(); }";
    let out = fmt_or_same("js", input);
    assert!(out.contains("for (i = 0; i < n; i++)"), "got:\n{out}");
    assert!(!out.contains(";  "), "double space found:\n{out}");
    assert_idempotent("js", input);
}

#[test]
fn rustfmt_original_formatter_returns_none() {
    let path = Path::new(
        r"C:\Users\skabd\.gemini\antigravity\brain\0d9051c5-dea1-4311-8c6c-54eef986f4f0\scratch\orig_formatter_rustfmt.rs",
    );
    let Ok(src) = std::fs::read_to_string(path) else {
        panic!("reference file missing: {}", path.display());
    };
    let out = beautify_file(Path::new("formatter.rs"), &src);
    if let Some(ref changed) = out {
        let mut diffs = Vec::new();
        for (idx, (a, b)) in src.lines().zip(changed.lines()).enumerate() {
            if a != b {
                diffs.push(format!("L{}: {:?} -> {:?}", idx + 1, a, b));
                if diffs.len() >= 10 {
                    break;
                }
            }
        }
        panic!(
            "expected None on rustfmt output (orig lines={}, out lines={}):\n{}",
            src.lines().count(),
            changed.lines().count(),
            diffs.join("\n")
        );
    }
}

// ---------------------------------------------------------------------------
// 5. Further problems from prompt + audit findings
// ---------------------------------------------------------------------------

#[test]
fn c_define_with_braces_and_semicolons_not_split() {
    let input = "#define F(x) { a(); b(); }\nint y = 1;\n";
    let out = fmt_or_same("c", input);
    assert!(out.contains("#define F(x) { a(); b(); }\n"), "got:\n{out}");
    assert_idempotent("c", input);
}

#[test]
fn cpp_raw_string_preserved() {
    let input = "const char* s = R\"tag(a{b;c})tag\";\n";
    let out = fmt_or_same("cpp", input);
    assert!(out.contains("R\"tag(a{b;c})tag\""), "got:\n{out}");
    assert_idempotent("cpp", input);
}

#[test]
fn csharp_verbatim_string_preserved() {
    let input = "string s = @\"a\"\"b{c;}\";\n";
    let out = fmt_or_same("cs", input);
    assert!(out.contains("@\"a\"\"b{c;}\""), "got:\n{out}");
    assert_idempotent("cs", input);
}

#[test]
fn go_backtick_string_ending_in_backslash() {
    let input = "package main\nfunc f() string { return `foo\\` }\n";
    let out = fmt_or_same("go", input);
    assert!(out.contains("`foo\\`"), "got:\n{out}");
    assert_idempotent("go", input);
}

#[test]
fn zig_multiline_string_preserved() {
    let input = "const s =\n    \\\\hello { world; }\n;\n";
    let out = fmt_or_same("zig", input);
    assert!(out.contains("\\\\hello { world; }"), "got:\n{out}");
    assert_idempotent("zig", input);
}

#[test]
fn js_nested_template_literal_preserved() {
    let input = "const s = `a ${`b ${x ? `{;}` : 1}`} c`;\n";
    let out = fmt_or_same("js", input);
    assert!(out.contains("`a ${`b ${x ? `{;}` : 1}`} c`"), "got:\n{out}");
    assert_idempotent("js", input);
}

#[test]
fn html_textarea_and_non_js_script_preserved() {
    let input = "<textarea>  keep\n    me  </textarea>\n<script type=\"text/template\">{{a;b}}</script>\n";
    let out = fmt_or_same("html", input);
    assert!(out.contains("<textarea>  keep\n    me  </textarea>"), "got:\n{out}");
    assert!(out.contains("{{a;b}}"), "got:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn html_script_json_type_not_js_formatted() {
    let input = "<script type=\"application/ld+json\">{\"z\":1,\"a\":12345678901234567890123}</script>";
    let out = fmt_or_same("html", input);
    assert!(out.contains("\"z\": 1") || out.contains("\"z\":1"), "got:\n{out}");
    assert!(out.contains("12345678901234567890123"), "got:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn js_elsewhere_not_treated_as_else() {
    let input = "if (a) { f(); }elsewhere();\n";
    let out = fmt_or_same("js", input);
    assert!(!out.contains("} elsewhere"), "got:\n{out}");
    assert_idempotent("js", input);
}

#[test]
fn crlf_line_endings_preserved() {
    let input = "const a = 1;\r\nconst b = 2;\r\n";
    let out = fmt_or_same("js", input);
    assert!(
        !out.bytes().enumerate().any(|(i, b)| b == b'\n' && (i == 0 || out.as_bytes()[i - 1] != b'\r')),
        "found bare LF in CRLF file: {out:?}"
    );
    assert_idempotent("js", input);
}

#[test]
fn py_is_not_formattable_ext() {
    assert!(!is_formattable_ext("py"));
}

#[test]
fn html_script_close_tag_inside_string_and_suffix() {
    let input = "<script>const s = \"</script>\"; const t = \"</scriptx>\";</script>";
    let out = fmt_or_same("html", input);
    assert!(out.contains("\"</script>\""), "got:\n{out}");
    assert!(out.contains("\"</scriptx>\""), "got:\n{out}");
    assert_idempotent("html", input);
}

#[test]
fn html_inline_elements_do_not_gain_breaks() {
    let input = "<p>Hello <b>world</b>.</p>";
    let out = fmt_or_same("html", input);
    assert_eq!(out, input);
    assert_idempotent("html", input);
}

#[test]
fn rust_lifetimes_and_nested_block_comments() {
    let input = "/* outer /* inner */ still */\nfn foo<'a>(x: &'a str) -> &'a str {\n    x\n}\n";
    assert_eq!(fmt("rs", input), None);
    assert_idempotent("rs", input);
}

#[test]
fn jsonc_comments_and_duplicate_keys_preserved() {
    let input = "{\n    // note\n    \"a\": 1,\n    \"a\": 2\n}\n";
    assert_eq!(fmt("json", input), None);
    assert_idempotent("json", input);
}

#[test]
fn invalid_json_and_unbalanced_braces_return_none() {
    assert_eq!(fmt("json", "{ invalid json"), None);
    assert_eq!(fmt("js", "function f() { a();"), None);
    assert_eq!(fmt("css", "a { color: red;"), None);
}

#[test]
fn php_attributes_and_close_tag_in_comment() {
    let input = "<?php\n#[Route('/home')]\nfunction f() {\n    // comment ?><b>hi</b>\n<?php\n    return 1;\n}\n";
    let out = fmt_or_same("php", input);
    assert!(out.contains("#[Route('/home')]\nfunction f()"), "got:\n{out}");
    assert!(out.contains("// comment ?><b>hi</b>"), "got:\n{out}");
    assert_idempotent("php", input);
}

#[test]
fn bom_and_single_blank_line_preserved() {
    let input = "\u{feff}{\"a\":1}";
    assert_eq!(fmt("json", input).as_deref(), Some("\u{feff}{\n    \"a\": 1\n}"));
    let rs = "fn a() {\n    1;\n}\n\nfn b() {\n    2;\n}\n";
    assert_eq!(fmt("rs", rs), None);
}

#[test]
fn method_chain_preserved() {
    let input = "let x = path\n    .extension()\n    .and_then(|e| e.to_str())\n    .unwrap_or(\"\");\n";
    assert_eq!(fmt("rs", input), None);
}

// ---------------------------------------------------------------------------
// 6. Stage 4: Property / fuzz tests across every supported language
// ---------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next_u64() as usize) % items.len()]
    }
}

#[test]
fn property_fuzz_no_panic_safe_and_idempotent_all_languages() {
    let mut rng = Rng(0x5EED_CAFE_BABE_1234);
    let common_pieces = [
        " ", "  ", "\t", "\n", "\r\n", "\u{00a0}", "a", "fn", "if", "else", "elsewhere",
        "return", "const", "let", "for", "while", "match", "package", "import", "main",
        "(", ")", "[", "]", "{", "}", ";", ",", ".", ":", "::", "->", "=>", "|", "&&", "||",
        "=", "+", "-", "*", "/", "%", "?", "<", ">", "!", "~", "&", "^",
        "\"hi\"", "\"\\€\"", "\"a\\\"b\"", "'x'", "'é'", "'a", "`raw\\`", "`a ${`b ${1}`}`",
        "r#\"hi{;}\"#", "R\"tag(a{b;})tag\"", "@\"a\"\"b\"", "\\\\zig { ; }\n",
        "// cmt\n", "// cmt\r\n", "# php\n", "#[Attr]\n", "/* blk */", "/* a /* b */ c */",
        "#define F(x) { a(); b(); }\n", "#include <stdio.h>\n", "/{/g", "/a[\\]]b/gi",
        "€", "é", "中", "🦀", "<?php ", "?>", "<<<EOT\nbody\nEOT;",
        "url(data:image/png;base64,AAAA)", "a:hover", "p::before", "@media (min-width:600px)",
        "<p>", "</p>", "<li>", "<ul>", "</ul>", "<br>", "<div class=\"x\">", "</div>",
        "<pre>  a\n  b</pre>", "<textarea>  t  </textarea>", "<script>s = '€€';</script>",
        "<script href=\"a.js\"/>", "<rect/>", "<link>http://x.io</link>",
        "<![CDATA[x>1  &&  y]]>", "<!-- cmt -->", "<?xml version=\"1.0\"?>", "<aé",
        "12345678901234567890123", "1.00", "1e+5", "true", "false", "null", "1'000",
    ];
    let exts = [
        "rs", "js", "ts", "jsx", "c", "cpp", "go", "java", "cs", "zig", "php",
        "json", "css", "scss", "html", "xml", "svg",
    ];

    for ext in exts {
        for case in 0..500 {
            let mut src = String::new();
            if case % 17 == 0 {
                src.push('\u{feff}');
            }
            let n = 1 + ((rng.next_u64() as usize) % 24);
            for _ in 0..n {
                src.push_str(rng.pick(&common_pieces));
            }
            if let Some(once) = fmt(ext, &src) {
                if src.starts_with('\u{feff}') {
                    assert!(once.starts_with('\u{feff}'), "BOM dropped for .{ext}");
                }
                let twice = fmt(ext, &once);
                assert_eq!(
                    twice, None,
                    "fuzz not idempotent for .{ext} case {case}:\n--- src ---\n{src:?}\n--- once ---\n{once:?}\n--- twice ---\n{twice:?}"
                );
            }
        }
    }
}

#[test]
fn property_structured_code_preserves_tokens_and_idempotence() {
    let mut rng = Rng(0xDEAD_BEEF_9001_5555);
    let stmts = [
        "a();",
        "b = \"\\€\";",
        "const c = 1\n",
        "x = /{/g;",
        "r#\"say {;}\"#;",
        "for (i = 0; i < n; i++) { a(); b(); }",
        "run(function(){ a(); b(); });",
        "if (a) { f(); }elsewhere();",
        "/* cmt */",
        "// line\n",
        "\n",
    ];
    for ext in ["js", "ts", "go", "c", "cpp", "rs", "java", "cs", "zig"] {
        let prof = super::profile::LangProfile::from_ext(ext).unwrap();
        for case in 0..50 {
            let mut src = String::new();
            let n = 1 + ((rng.next_u64() as usize) % 10);
            for _ in 0..n {
                src.push_str(rng.pick(&stmts));
            }
            if let Some(once) = fmt(ext, &src) {
                assert!(
                    super::safety::is_safe_brace(prof, &src, &once),
                    "safety check failed for .{ext} case {case}:\n{src:?}\n->\n{once:?}"
                );
                assert_idempotent(ext, &src);
            }
        }
    }
}

#[test]
fn property_json_roundtrip_tokens_and_idempotence() {
    let inputs = [
        "{\"b\":1,\"a\":2,\"b\":3}",
        "{\"big\":99999999999999999999999999999,\"f\":1.00,\"e\":1e+10}",
        "[1,[2,{\"k\":\"v\\n\\u00e9\"}],{},[]]",
        "{\r\n    // cmt\r\n    \"a\": 1,\r\n}\r\n",
        "\u{feff}{\"x\":true,\"y\":null,\"z\":false}",
        "{\"nested\":/* inline */{\"a\":1,\"b\":2}}",
    ];
    for src in inputs {
        if let Some(once) = fmt("json", src) {
            let b_body = super::split_bom(src).1;
            let o_body = super::split_bom(&once).1;
            assert!(
                super::json::is_safe_json(b_body, o_body),
                "json safety failed:\n{src:?}\n->\n{once:?}"
            );
            assert_eq!(fmt("json", &once), None, "json not idempotent:\n{once:?}");
        }
    }
}

#[test]
fn large_script_body_over_512kb_is_left_untouched() {
    let big = "a();".repeat((super::MAX_BEAUTIFY_SCRIPT_BYTES / 4) + 10);
    let html = format!("<script>{big}</script>");
    let out = fmt_or_same("html", &html);
    assert!(out.contains(&big), "giant script body was modified");
    assert_idempotent("html", &html);
}

#[test]
fn deep_nesting_does_not_stack_overflow() {
    let depth = 400;
    let json = format!("{}{}{}", "[".repeat(depth), "1", "]".repeat(depth));
    let _ = fmt("json", &json);
    let js = format!("{}{}{}", "{".repeat(depth), "a();b();", "}".repeat(depth));
    let _ = fmt("js", &js);
}

// ---------------------------------------------------------------------------
// 7. Real-sample compile / parse verification using installed toolchains
// ---------------------------------------------------------------------------

fn has_tool(name: &str) -> bool {
    std::process::Command::new(name)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}

fn write_temp(name: &str, contents: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("rusty_coder_fmt_test_{name}"));
    std::fs::write(&p, contents).unwrap();
    p
}

#[test]
fn real_sample_rust_compiles_after_format() {
    if !has_tool("rustc") {
        return;
    }
    let src = "/* outer /* inner */ comment */ pub fn f<'a>(s: &'a str) -> &'a str { let r = r#\"a{b;c}\"#; let _ = r.len(); s }\n";
    let formatted = fmt_or_same("rs", src);
    assert_idempotent("rs", src);
    let p = write_temp("sample.rs", &formatted);
    let out = std::env::temp_dir().join("rusty_coder_fmt_test_sample.rlib");
    let status = std::process::Command::new("rustc")
        .args(["--edition", "2021", "--crate-type", "lib", "-o"])
        .arg(&out)
        .arg(&p)
        .status()
        .unwrap();
    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_file(&out);
    assert!(status.success(), "rustc failed on:\n{formatted}");
}

#[test]
fn real_sample_js_parses_after_format() {
    if !has_tool("node") {
        return;
    }
    let src = "const a = 1\nconst b = 2\nconst s = `hi ${`nested ${a ? `{;}` : b}`}`;\nfunction f(x){return x.replace(/{/g,'');}\nfor (let i = 0;  i < 3;  i++) { f(s); f(String(i)); }\nrun(function(){ f('a'); f('b'); });\nfunction run(cb){cb();}\n";
    let formatted = fmt_or_same("js", src);
    assert_idempotent("js", src);
    let p = write_temp("sample.js", &formatted);
    let status = std::process::Command::new("node")
        .args(["--check"])
        .arg(&p)
        .status()
        .unwrap();
    let _ = std::fs::remove_file(&p);
    assert!(status.success(), "node --check failed on:\n{formatted}");
}

#[test]
fn real_sample_go_parses_after_format() {
    let go_ok = std::process::Command::new("go")
        .arg("version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok();
    if !go_ok {
        return;
    }
    let src = "package main\nimport \"fmt\"\nfunc main() { s := `foo\\`; fmt.Println(s); }\n";
    let formatted = fmt_or_same("go", src);
    assert_idempotent("go", src);
    let p = write_temp("sample.go", &formatted);
    let status = std::process::Command::new("gofmt")
        .args(["-e"])
        .arg(&p)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    let _ = std::fs::remove_file(&p);
    assert!(status.success(), "gofmt -e failed on:\n{formatted}");
}

#[test]
fn real_sample_c_compiles_after_format() {
    if !has_tool("gcc") {
        return;
    }
    let src = "#include <stdio.h>\n#define DO_IT(x) { (void)(x); }\nint f(int n){ int s=0; for(int i=0;  i<n;  i++){ DO_IT(i); s+=i; } return s; }\n";
    let formatted = fmt_or_same("c", src);
    assert_idempotent("c", src);
    let p = write_temp("sample.c", &formatted);
    let status = std::process::Command::new("gcc")
        .args(["-fsyntax-only"])
        .arg(&p)
        .status()
        .unwrap();
    let _ = std::fs::remove_file(&p);
    assert!(status.success(), "gcc -fsyntax-only failed on:\n{formatted}");
}

#[test]
fn real_sample_json_xml_svg_parse_after_format() {
    let json_in = "{\"z\":1,\"a\":12345678901234567890123,\"z\":2,\"arr\":[1,2,{}]}";
    let json_out = fmt_or_same("json", json_in);
    assert!(serde_json::from_str::<serde_json::Value>(&json_out).is_ok());
    assert!(json_out.contains("12345678901234567890123"));
    assert_idempotent("json", json_in);

    if has_tool("python") {
        for (ext, src) in [
            ("xml", "<root><link>http://x.io</link><![CDATA[x>1  &&  y]]><empty/></root>"),
            ("svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"><script href=\"a.js\"/><rect/><script>x()</script></svg>"),
        ] {
            let formatted = fmt_or_same(ext, src);
            assert_idempotent(ext, src);
            let p = write_temp(&format!("sample.{ext}"), &formatted);
            let status = std::process::Command::new("python")
                .args([
                    "-c",
                    "import sys, xml.etree.ElementTree as ET; ET.parse(sys.argv[1])",
                ])
                .arg(&p)
                .status()
                .unwrap();
            let _ = std::fs::remove_file(&p);
            assert!(status.success(), "python XML parse failed for .{ext}:\n{formatted}");
        }
    }
}

