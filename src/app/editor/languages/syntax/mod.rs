mod highlight;
mod intel;

pub use highlight::{
    highlight_code, highlight_code_for, highlight_code_minimap_for,
    highlight_code_minimap_with_lang,
};
pub use intel::*;

pub use crate::app::editor::languages::specs::Language;
use crate::app::ui::theme;
use eframe::egui::Color32;
use std::path::Path;

pub fn detect_language(path: &Path) -> Language {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match fname.as_str() {
        "dockerfile" | "containerfile" => return Language::Dockerfile,
        "makefile" | "gnumakefile" | "cmakelists.txt" => return Language::Makefile,
        ".bashrc" | ".bash_profile" | ".zshrc" | ".profile" | ".shrc" => return Language::Shell,
        ".gitignore" | ".gitattributes" | ".editorconfig" | ".env" | ".env.local"
        | ".env.example" | ".env.production" | ".env.development" => return Language::TomlYaml,
        "gemfile" | "rakefile" | "podfile" | "vagrantfile" => return Language::Ruby,
        "justfile" => return Language::Makefile,
        _ => {}
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        // Python
        "py" | "pyi" | "pyw" | "pyx" | "pxd" => Language::Python,
        // C & headers
        "c" | "h" => Language::C,
        // C++ & CUDA / Arduino
        "cpp" | "cc" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "h++" | "ipp" | "tpp" | "ino"
        | "cu" | "cuh" => Language::Cpp,
        // Rust
        "rs" => Language::Rust,
        // Lua / Luau
        "lua" | "luau" => Language::Lua,
        // JavaScript
        "js" | "jsx" | "mjs" | "cjs" => Language::JavaScript,
        // TypeScript
        "ts" | "tsx" | "mts" | "cts" => Language::TypeScript,
        // Java
        "java" => Language::Java,
        // Ruby
        "rb" | "rake" | "gemspec" | "ru" | "erb" => Language::Ruby,
        // Go
        "go" => Language::Go,
        // C#
        "cs" | "csx" => Language::CSharp,
        // Zig
        "zig" | "zon" => Language::Zig,
        // Assembly
        "asm" | "s" | "nasm" | "inc" => Language::Assembly,
        // Swift
        "swift" => Language::Swift,
        // Kotlin
        "kt" | "kts" => Language::Kotlin,
        // Dart
        "dart" => Language::Dart,
        // PHP
        "php" | "phtml" | "php5" | "php8" => Language::Php,
        // Shell
        "sh" | "bash" | "zsh" | "fish" | "ksh" => Language::Shell,
        // PowerShell
        "ps1" | "psm1" | "psd1" => Language::PowerShell,
        // Batch / CMD
        "bat" | "cmd" => Language::Batch,
        // SQL
        "sql" | "sqlite" | "psql" | "ddl" | "dml" => Language::Sql,
        // Scala
        "scala" | "sc" | "sbt" => Language::Scala,
        // Haskell
        "hs" | "lhs" => Language::Haskell,
        // Elixir
        "ex" | "exs" | "heex" => Language::Elixir,
        // R
        "r" | "rmd" => Language::R,
        // Perl
        "pl" | "pm" | "pod" => Language::Perl,
        // Shaders
        "glsl" | "vert" | "frag" | "geom" | "comp" | "tesc" | "tese" | "hlsl" | "fx" | "wgsl" => {
            Language::Shader
        }
        // Styles
        "css" | "scss" | "sass" | "less" => Language::Css,
        // Markup
        "html" | "htm" | "xhtml" | "xml" | "svg" | "vue" | "svelte" | "astro" | "plist" => {
            Language::HtmlXml
        }
        // Data & Config
        "json" | "jsonc" | "json5" | "ipynb" => Language::Json,
        "toml" | "ini" | "cfg" | "conf" | "env" | "yaml" | "yml" | "properties" | "lock" => {
            Language::TomlYaml
        }
        // Docs
        "md" | "markdown" | "mdx" => Language::Markdown,
        // DevOps / Build / Schema
        "dockerfile" => Language::Dockerfile,
        "mk" | "cmake" => Language::Makefile,
        "proto" => Language::Protobuf,
        "graphql" | "gql" => Language::Graphql,
        "tf" | "tfvars" | "hcl" => Language::Hcl,
        "nix" => Language::Nix,
        // Additional popular languages
        "jl" => Language::Julia,
        "nim" | "nims" => Language::Nim,
        "odin" => Language::Odin,
        "v" | "vsh" => Language::V,
        "sol" => Language::Solidity,
        "f" | "f90" | "f95" | "f03" | "f08" | "for" => Language::Fortran,
        "pas" | "pp" | "dpr" => Language::Pascal,
        "m" | "mm" => {
            if ext == "mm" {
                Language::ObjectiveC
            } else {
                Language::Matlab
            }
        }
        "groovy" | "gradle" => Language::Groovy,
        "clj" | "cljs" | "cljc" | "edn" => Language::Clojure,
        "erl" | "hrl" => Language::Erlang,
        "ml" | "mli" => Language::OCaml,
        "fs" | "fsi" | "fsx" => Language::FSharp,
        _ => {
            if fname.starts_with("dockerfile.") {
                Language::Dockerfile
            } else if fname.ends_with(".cmake") {
                Language::Makefile
            } else {
                Language::Plain
            }
        }
    }
}

pub(in crate::app::editor::languages::syntax) struct SyntaxColors {
    text: Color32,
    var: Color32,
    keyword: Color32,
    decl_kw: Color32,
    builtin: Color32,
    string: Color32,
    comment: Color32,
    number: Color32,
    func: Color32,
    decorator: Color32,
    op: Color32,
    brackets: [Color32; 3],
}

pub(in crate::app::editor::languages::syntax) fn syntax_colors() -> SyntaxColors {
    if theme::palette().is_light {
        SyntaxColors {
            text: Color32::from_rgb(31, 41, 55),
            var: Color32::from_rgb(0, 16, 128),
            keyword: Color32::from_rgb(175, 0, 219),
            decl_kw: Color32::from_rgb(0, 0, 255),
            builtin: Color32::from_rgb(38, 127, 153),
            string: Color32::from_rgb(163, 21, 21),
            comment: Color32::from_rgb(0, 128, 0),
            number: Color32::from_rgb(9, 134, 88),
            func: Color32::from_rgb(121, 94, 38),
            decorator: Color32::from_rgb(121, 94, 38),
            op: Color32::from_rgb(55, 65, 81),
            brackets: [
                Color32::from_rgb(4, 49, 250),
                Color32::from_rgb(175, 0, 219),
                Color32::from_rgb(49, 147, 49),
            ],
        }
    } else {
        SyntaxColors {
            text: Color32::from_rgb(212, 212, 206),
            var: Color32::from_rgb(156, 220, 254),
            keyword: Color32::from_rgb(197, 134, 192),
            decl_kw: Color32::from_rgb(86, 156, 214),
            builtin: Color32::from_rgb(78, 201, 176),
            string: Color32::from_rgb(206, 145, 120),
            comment: Color32::from_rgb(106, 153, 85),
            number: Color32::from_rgb(181, 206, 168),
            func: Color32::from_rgb(220, 220, 170),
            decorator: Color32::from_rgb(220, 220, 170),
            op: Color32::from_rgb(208, 208, 200),
            brackets: [
                Color32::from_rgb(255, 215, 0),
                Color32::from_rgb(218, 112, 214),
                Color32::from_rgb(86, 156, 214),
            ],
        }
    }
}

pub(in crate::app::editor::languages::syntax) fn contains_word(list: &[&str], word: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        list.iter().any(|w| w.eq_ignore_ascii_case(word))
    } else {
        list.contains(&word)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_requested_languages() {
        assert_eq!(detect_language(Path::new("Hello.c")), Language::C);
        assert_eq!(detect_language(Path::new("main.cpp")), Language::Cpp);
        assert_eq!(detect_language(Path::new("lib.rs")), Language::Rust);
        assert_eq!(detect_language(Path::new("script.lua")), Language::Lua);
        assert_eq!(detect_language(Path::new("app.js")), Language::JavaScript);
        assert_eq!(detect_language(Path::new("app.ts")), Language::TypeScript);
        assert_eq!(detect_language(Path::new("Main.java")), Language::Java);
        assert_eq!(detect_language(Path::new("run.rb")), Language::Ruby);
        assert_eq!(detect_language(Path::new("main.go")), Language::Go);
        assert_eq!(detect_language(Path::new("Program.cs")), Language::CSharp);
        assert_eq!(detect_language(Path::new("main.zig")), Language::Zig);
        assert_eq!(detect_language(Path::new("boot.asm")), Language::Assembly);
        assert_eq!(detect_language(Path::new("query.sql")), Language::Sql);
        assert_eq!(detect_language(Path::new("Dockerfile")), Language::Dockerfile);
        assert_eq!(detect_language(Path::new("Makefile")), Language::Makefile);
    }

    #[test]
    fn suggestions_are_scoped_to_file_type() {
        let c_hits: Vec<String> = suggest_completions_for(
            Path::new("Hello.c"),
            "",
            "pri",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(c_hits.contains(&"printf".to_string()));
        assert!(!c_hits.contains(&"println!".to_string()));

        let rs_hits: Vec<String> = suggest_completions_for(
            Path::new("main.rs"),
            "",
            "pri",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(rs_hits.contains(&"println!".to_string()));
        assert!(!rs_hits.contains(&"printf".to_string()));

        let rb_hits: Vec<String> = suggest_completions_for(
            Path::new("app.rb"),
            "",
            "pu",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(rb_hits.contains(&"puts".to_string()));

        let lua_hits: Vec<String> = suggest_completions_for(
            Path::new("init.lua"),
            "",
            "loc",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(lua_hits.contains(&"local".to_string()));

        let java_hits: Vec<String> = suggest_completions_for(
            Path::new("Main.java"),
            "",
            "Sys",
            false,
            false,
            false,
            false,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(java_hits.contains(&"System".to_string()));

        let c_inc: Vec<String> = suggest_completions_for(
            Path::new("Hello.c"),
            "",
            "inc",
            false,
            false,
            false,
            true,
            false,
            false,
        )
        .into_iter()
        .map(|(w, _)| w)
        .collect();
        assert!(c_inc.iter().any(|s| s.starts_with("#include")));
    }

    #[test]
    fn c_hello_highlights_printf_and_string() {
        let job = highlight_code_for(Path::new("Hello.c"), "printf(\"Hello\")", 13.0, f32::INFINITY);
        assert!(job.sections.len() >= 3);
        let colors: Vec<Color32> = job.sections.iter().map(|s| s.format.color).collect();
        assert!(colors.iter().any(|c| *c != colors[0]));
    }
}
