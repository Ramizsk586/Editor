use super::{LangSpec, C_CONTROL_KW, JAVA_CONTROL_KW, JAVA_TYPES};

// ---------------- SWIFT / KOTLIN / DART ----------------
pub const SWIFT_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "guard", "switch", "case", "default", "for", "in", "while", "repeat", "break", "continue", "fallthrough", "return", "throw", "throws", "rethrows", "try", "catch", "defer", "do", "where", "async", "await", "import"],
    decl_kw: &["func", "let", "var", "class", "struct", "enum", "protocol", "extension", "actor", "typealias", "associatedtype", "init", "deinit", "subscript", "public", "private", "fileprivate", "internal", "open", "static", "final", "mutating", "nonmutating", "override", "weak", "unowned", "lazy", "self", "Self", "super", "true", "false", "nil"],
    types: &["Int", "Int8", "Int16", "Int32", "Int64", "UInt", "Float", "Double", "Bool", "String", "Character", "Array", "Dictionary", "Set", "Optional", "Result", "Void", "Any", "AnyObject", "Error", "Codable", "Identifiable", "View"],
    builtins: &["print", "debugPrint", "fatalError", "precondition", "assert", "abs", "min", "max", "zip", "stride", "map", "filter", "reduce"],
    methods: &["append", "remove", "insert", "count", "isEmpty", "contains", "map", "compactMap", "flatMap", "filter", "reduce", "forEach", "sorted", "first", "last", "joined", "split", "lowercased", "uppercased", "hasPrefix", "hasSuffix"],
    macros_or_preproc: &["@State", "@Binding", "@ObservedObject", "@Published", "@main", "@escaping", "@available", "@discardableResult", "@objc", "#if", "#else", "#endif"],
    case_insensitive: false,
};

pub const KOTLIN_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "when", "for", "in", "while", "do", "break", "continue", "return", "try", "catch", "finally", "throw", "is", "as", "import", "package", "by"],
    decl_kw: &["fun", "val", "var", "class", "object", "interface", "data", "sealed", "enum", "inner", "open", "abstract", "override", "private", "protected", "public", "internal", "companion", "suspend", "inline", "reified", "crossinline", "noinline", "lateinit", "const", "typealias", "constructor", "init", "this", "super", "true", "false", "null", "it"],
    types: &["Int", "Long", "Short", "Byte", "Float", "Double", "Boolean", "Char", "String", "Unit", "Nothing", "Any", "List", "MutableList", "Map", "MutableMap", "Set", "MutableSet", "Array", "Pair", "Triple", "Sequence", "Flow", "Result"],
    builtins: &["println", "print", "readln", "listOf", "mutableListOf", "mapOf", "mutableMapOf", "setOf", "mutableSetOf", "arrayOf", "require", "check", "error", "TODO", "run", "let", "also", "apply", "with", "repeat", "lazy", "emptyList", "emptyMap"],
    methods: &["map", "mapNotNull", "filter", "filterNot", "flatMap", "forEach", "forEachIndexed", "fold", "reduce", "find", "first", "firstOrNull", "last", "lastOrNull", "any", "all", "none", "count", "sum", "sorted", "sortedBy", "groupBy", "distinct", "take", "drop", "joinToString", "toList", "toSet", "toMap", "split", "trim", "lowercase", "uppercase", "startsWith", "endsWith", "contains", "isEmpty", "isNotEmpty", "isBlank", "size", "length"],
    macros_or_preproc: &["@Composable", "@Override", "@Deprecated", "@JvmStatic", "@Suppress", "@Test"],
    case_insensitive: false,
};

pub const DART_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "switch", "case", "default", "for", "in", "while", "do", "break", "continue", "return", "try", "on", "catch", "finally", "throw", "rethrow", "assert", "async", "await", "yield", "import", "export", "part", "show", "hide", "is", "as", "new"],
    decl_kw: &["class", "abstract", "mixin", "enum", "extension", "extends", "implements", "with", "final", "const", "var", "late", "static", "required", "factory", "get", "set", "operator", "typedef", "void", "dynamic", "this", "super", "true", "false", "null", "override"],
    types: &["int", "double", "num", "bool", "String", "List", "Map", "Set", "Iterable", "Future", "Stream", "Duration", "DateTime", "RegExp", "Object", "Function", "Symbol", "Widget", "BuildContext", "StatelessWidget", "StatefulWidget", "State", "Color", "Text", "Container", "Row", "Column"],
    builtins: &["print", "debugPrint", "main", "setState", "runApp"],
    methods: &["add", "addAll", "remove", "clear", "contains", "map", "where", "fold", "reduce", "forEach", "toList", "toSet", "join", "split", "trim", "toLowerCase", "toUpperCase", "startsWith", "endsWith", "replaceAll", "then", "catchError", "length", "isEmpty", "isNotEmpty", "build", "initState", "dispose"],
    macros_or_preproc: &["@override", "@deprecated", "@immutable", "@required", "@pragma"],
    case_insensitive: false,
};

// ---------------- PHP ----------------
pub const PHP_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "elseif", "else", "endif", "switch", "case", "default", "endswitch", "match", "for", "foreach", "as", "while", "do", "break", "continue", "return", "yield", "try", "catch", "finally", "throw", "include", "include_once", "require", "require_once", "use", "namespace", "new", "instanceof", "goto"],
    decl_kw: &["function", "fn", "class", "interface", "trait", "enum", "extends", "implements", "public", "private", "protected", "static", "final", "abstract", "readonly", "const", "var", "global", "true", "false", "null", "echo", "print"],
    types: &["int", "float", "string", "bool", "array", "object", "callable", "iterable", "mixed", "void", "never", "self", "parent", "static", "Exception", "Throwable", "DateTime", "stdClass"],
    builtins: &["echo", "print", "print_r", "var_dump", "die", "exit", "isset", "empty", "unset", "count", "strlen", "strpos", "substr", "str_replace", "str_contains", "str_starts_with", "str_ends_with", "strtolower", "strtoupper", "trim", "explode", "implode", "array_push", "array_pop", "array_map", "array_filter", "array_reduce", "array_merge", "array_keys", "array_values", "in_array", "sort", "json_encode", "json_decode", "file_get_contents", "file_put_contents", "preg_match", "preg_replace", "sprintf", "is_array", "is_string", "is_int", "is_null"],
    methods: &[],
    macros_or_preproc: &["<?php", "?>"],
    case_insensitive: false,
};

// ---------------- SHELL / POWERSHELL / BATCH ----------------
pub const SHELL_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "elif", "else", "fi", "for", "in", "do", "done", "while", "until", "case", "esac", "select", "break", "continue", "return", "exit"],
    decl_kw: &["function", "local", "export", "readonly", "declare", "typeset", "unset", "alias", "source", "eval", "exec", "trap", "shift", "true", "false"],
    types: &[],
    builtins: &["echo", "printf", "read", "cd", "pwd", "ls", "cp", "mv", "rm", "mkdir", "rmdir", "touch", "cat", "head", "tail", "less", "grep", "egrep", "fgrep", "rg", "find", "sed", "awk", "cut", "sort", "uniq", "wc", "tr", "xargs", "tee", "chmod", "chown", "ln", "tar", "zip", "unzip", "gzip", "curl", "wget", "git", "docker", "make", "cargo", "rustc", "gcc", "g++", "python3", "python", "node", "npm", "pip", "ssh", "scp", "ps", "kill", "which", "test", "sleep", "date", "env"],
    methods: &[],
    macros_or_preproc: &["#!/usr/bin/env bash", "#!/bin/bash", "#!/bin/sh"],
    case_insensitive: false,
};

pub const POWERSHELL_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "elseif", "else", "switch", "for", "foreach", "in", "while", "do", "until", "break", "continue", "return", "exit", "try", "catch", "finally", "throw", "trap"],
    decl_kw: &["function", "filter", "param", "begin", "process", "end", "class", "enum", "using", "return", "global", "local", "script", "private", "$true", "$false", "$null"],
    types: &["string", "int", "long", "double", "bool", "array", "hashtable", "pscustomobject", "datetime", "regex", "void"],
    builtins: &["Write-Host", "Write-Output", "Write-Error", "Write-Warning", "Read-Host", "Get-ChildItem", "Get-Content", "Set-Content", "Add-Content", "Remove-Item", "Copy-Item", "Move-Item", "New-Item", "Rename-Item", "Test-Path", "Get-Location", "Set-Location", "Get-Process", "Stop-Process", "Get-Service", "Select-String", "Select-Object", "Where-Object", "ForEach-Object", "Sort-Object", "Group-Object", "Measure-Object", "Format-Table", "Format-List", "ConvertFrom-Json", "ConvertTo-Json", "Invoke-RestMethod", "Invoke-WebRequest", "Start-Process", "Out-File", "Out-Null", "Join-Path", "Split-Path", "Get-Command", "Get-Help", "Get-Item"],
    methods: &["Contains", "Replace", "Split", "Join", "Trim", "ToLower", "ToUpper", "StartsWith", "EndsWith", "Substring", "Length", "Count"],
    macros_or_preproc: &[],
    case_insensitive: true,
};

pub const BATCH_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "exist", "defined", "not", "equ", "neq", "lss", "leq", "gtr", "geq", "for", "in", "do", "goto", "call", "exit", "eof", "errorlevel"],
    decl_kw: &["set", "setlocal", "endlocal", "enabledelayedexpansion", "rem", "off", "on", "shift", "pushd", "popd"],
    types: &[],
    builtins: &["echo", "cd", "chdir", "dir", "copy", "xcopy", "robocopy", "move", "del", "erase", "ren", "rename", "md", "mkdir", "rd", "rmdir", "type", "more", "find", "findstr", "cls", "pause", "timeout", "start", "taskkill", "tasklist", "where", "whoami", "path", "title", "color", "prompt", "cargo", "gcc", "g++", "python", "node", "git"],
    methods: &[],
    macros_or_preproc: &["@echo off"],
    case_insensitive: true,
};

// ---------------- SQL ----------------
pub const SQL_SPEC: LangSpec = LangSpec {
    control_kw: &["SELECT", "FROM", "WHERE", "GROUP", "BY", "HAVING", "ORDER", "ASC", "DESC", "LIMIT", "OFFSET", "FETCH", "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "OUTER", "CROSS", "ON", "USING", "UNION", "INTERSECT", "EXCEPT", "ALL", "DISTINCT", "AS", "AND", "OR", "NOT", "IN", "EXISTS", "BETWEEN", "LIKE", "ILIKE", "IS", "NULL", "CASE", "WHEN", "THEN", "ELSE", "END", "WITH", "RECURSIVE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "MERGE", "RETURNING", "OVER", "PARTITION", "BEGIN", "COMMIT", "ROLLBACK", "TRANSACTION"],
    decl_kw: &["CREATE", "ALTER", "DROP", "TRUNCATE", "TABLE", "VIEW", "INDEX", "UNIQUE", "PRIMARY", "FOREIGN", "KEY", "REFERENCES", "CONSTRAINT", "DEFAULT", "CHECK", "AUTO_INCREMENT", "AUTOINCREMENT", "SERIAL", "CASCADE", "IF", "DATABASE", "SCHEMA", "FUNCTION", "PROCEDURE", "TRIGGER", "TRUE", "FALSE", "EXPLAIN", "ANALYZE", "GRANT", "REVOKE"],
    types: &["INT", "INTEGER", "BIGINT", "SMALLINT", "TINYINT", "FLOAT", "DOUBLE", "REAL", "DECIMAL", "NUMERIC", "BOOLEAN", "BOOL", "CHAR", "VARCHAR", "TEXT", "BLOB", "BYTEA", "DATE", "TIME", "TIMESTAMP", "TIMESTAMPTZ", "INTERVAL", "UUID", "JSON", "JSONB", "ARRAY"],
    builtins: &["COUNT", "SUM", "AVG", "MIN", "MAX", "COALESCE", "NULLIF", "CAST", "CONCAT", "LENGTH", "LOWER", "UPPER", "TRIM", "SUBSTRING", "REPLACE", "ROUND", "FLOOR", "CEIL", "ABS", "NOW", "CURRENT_DATE", "CURRENT_TIMESTAMP", "ROW_NUMBER", "RANK", "DENSE_RANK", "LAG", "LEAD", "FIRST_VALUE", "LAST_VALUE", "STRING_AGG", "GROUP_CONCAT", "JSON_EXTRACT"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: true,
};

// ---------------- FUNCTIONAL & OTHER POPULAR LANGUAGES ----------------
pub const SCALA_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "match", "case", "for", "while", "do", "yield", "return", "try", "catch", "finally", "throw", "import", "package", "new"],
    decl_kw: &["def", "val", "var", "class", "object", "trait", "enum", "extends", "with", "derives", "override", "abstract", "final", "sealed", "implicit", "given", "using", "lazy", "private", "protected", "type", "this", "super", "true", "false", "null"],
    types: &["Int", "Long", "Short", "Byte", "Float", "Double", "Boolean", "Char", "String", "Unit", "Any", "Nothing", "Option", "Some", "None", "Either", "Left", "Right", "Try", "Success", "Failure", "List", "Seq", "Vector", "Map", "Set", "Future"],
    builtins: &["println", "print", "require", "assert", "main"],
    methods: &["map", "flatMap", "filter", "filterNot", "foldLeft", "foldRight", "reduce", "foreach", "find", "exists", "forall", "collect", "groupBy", "sortBy", "sorted", "distinct", "take", "drop", "mkString", "head", "headOption", "tail", "last", "getOrElse", "isEmpty", "nonEmpty", "size", "length"],
    macros_or_preproc: &["@main", "@tailrec", "@deprecated", "@unchecked"],
    case_insensitive: false,
};

pub const HASKELL_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "else", "case", "of", "do", "let", "in", "where", "import", "qualified", "as", "hiding", "deriving"],
    decl_kw: &["module", "data", "newtype", "type", "class", "instance", "forall", "infix", "infixl", "infixr", "default", "foreign"],
    types: &["Int", "Integer", "Float", "Double", "Bool", "Char", "String", "IO", "Maybe", "Just", "Nothing", "Either", "Left", "Right", "True", "False", "Ordering", "Show", "Eq", "Ord", "Num", "Functor", "Applicative", "Monad", "Foldable", "Traversable"],
    builtins: &["main", "putStrLn", "putStr", "print", "getLine", "readFile", "writeFile", "map", "fmap", "filter", "foldl", "foldr", "foldl'", "head", "tail", "init", "last", "length", "null", "reverse", "take", "drop", "zip", "zipWith", "concat", "concatMap", "elem", "sum", "product", "min", "max", "show", "read", "error", "undefined", "pure", "return", "id", "const", "flip", "maybe", "either"],
    methods: &[],
    macros_or_preproc: &["{-# LANGUAGE", "#-}"],
    case_insensitive: false,
};

pub const ELIXIR_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "unless", "cond", "case", "with", "for", "try", "rescue", "catch", "after", "do", "end", "fn", "when", "in", "and", "or", "not", "receive", "send", "raise", "throw", "import", "alias", "require", "use"],
    decl_kw: &["def", "defp", "defmodule", "defstruct", "defprotocol", "defimpl", "defmacro", "defmacrop", "defguard", "defdelegate", "true", "false", "nil"],
    types: &["IO", "Enum", "Stream", "List", "Map", "MapSet", "Keyword", "Tuple", "String", "Integer", "Float", "Atom", "Regex", "File", "Path", "GenServer", "Supervisor", "Task", "Agent", "Process", "System", "Jason"],
    builtins: &["puts", "inspect", "length", "hd", "tl", "elem", "put_elem", "is_nil", "is_atom", "is_binary", "is_list", "is_map", "is_integer", "is_tuple", "spawn", "self", "to_string"],
    methods: &["map", "filter", "reject", "reduce", "each", "find", "any?", "all?", "count", "sum", "sort", "sort_by", "group_by", "uniq", "flat_map", "join", "split", "trim", "downcase", "upcase", "starts_with?", "ends_with?", "replace", "get", "put", "delete", "fetch", "keys", "values", "merge", "puts", "inspect", "read", "write"],
    macros_or_preproc: &["@moduledoc", "@doc", "@spec", "@type", "@impl", "@behaviour", "@derive"],
    case_insensitive: false,
};

pub const R_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "for", "in", "while", "repeat", "next", "break", "return", "switch"],
    decl_kw: &["function", "library", "require", "source", "TRUE", "FALSE", "T", "F", "NULL", "NA", "NaN", "Inf"],
    types: &["numeric", "integer", "character", "logical", "complex", "list", "vector", "matrix", "array", "factor", "data.frame", "tibble"],
    builtins: &["print", "cat", "paste", "paste0", "sprintf", "c", "seq", "rep", "length", "nrow", "ncol", "dim", "names", "colnames", "rownames", "head", "tail", "summary", "str", "class", "typeof", "is.na", "na.omit", "which", "any", "all", "sum", "mean", "median", "sd", "var", "min", "max", "range", "round", "abs", "sqrt", "log", "exp", "sort", "order", "unique", "table", "apply", "lapply", "sapply", "mapply", "subset", "merge", "rbind", "cbind", "read.csv", "write.csv", "plot", "hist", "ggplot", "aes", "mutate", "filter", "select", "group_by", "summarise", "arrange"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const PERL_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "elsif", "else", "unless", "for", "foreach", "while", "until", "do", "last", "next", "redo", "return", "given", "when", "default", "use", "require", "package", "eval", "die", "warn"],
    decl_kw: &["sub", "my", "our", "local", "state", "undef", "eq", "ne", "lt", "gt", "le", "ge", "cmp", "and", "or", "not"],
    types: &[],
    builtins: &["print", "say", "printf", "sprintf", "chomp", "chop", "length", "substr", "index", "rindex", "lc", "uc", "split", "join", "push", "pop", "shift", "unshift", "splice", "sort", "reverse", "map", "grep", "keys", "values", "each", "exists", "delete", "defined", "open", "close", "read", "write", "ref", "scalar", "strict", "warnings"],
    methods: &[],
    macros_or_preproc: &["#!/usr/bin/env perl", "use strict;", "use warnings;"],
    case_insensitive: false,
};

// ---------------- SHADERS (GLSL / HLSL / WGSL) ----------------
pub const SHADER_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "switch", "case", "default", "for", "while", "do", "break", "continue", "return", "discard", "loop"],
    decl_kw: &["in", "out", "inout", "uniform", "varying", "attribute", "layout", "location", "binding", "const", "struct", "fn", "let", "var", "const", "cbuffer", "register", "precision", "highp", "mediump", "lowp", "flat", "smooth", "centroid", "true", "false"],
    types: &["void", "bool", "int", "uint", "float", "double", "f32", "i32", "u32", "vec2", "vec3", "vec4", "ivec2", "ivec3", "ivec4", "uvec2", "uvec3", "uvec4", "bvec2", "bvec3", "bvec4", "mat2", "mat3", "mat4", "mat2x2", "mat3x3", "mat4x4", "float2", "float3", "float4", "float4x4", "sampler2D", "sampler3D", "samplerCube", "texture_2d", "sampler"],
    builtins: &["main", "gl_Position", "gl_FragCoord", "gl_FragColor", "gl_VertexID", "gl_InstanceID", "abs", "sign", "floor", "ceil", "round", "fract", "mod", "min", "max", "clamp", "mix", "lerp", "step", "smoothstep", "length", "distance", "dot", "cross", "normalize", "reflect", "refract", "pow", "exp", "log", "sqrt", "inversesqrt", "sin", "cos", "tan", "asin", "acos", "atan", "radians", "degrees", "texture", "textureLod", "textureSize", "texelFetch", "dFdx", "dFdy", "fwidth", "transpose", "inverse", "determinant"],
    methods: &[],
    macros_or_preproc: &["#version 330 core", "#version 450", "#define", "#include", "#ifdef", "#ifndef", "#endif", "@vertex", "@fragment", "@compute", "@group", "@binding", "@location", "@builtin"],
    case_insensitive: false,
};

// ---------------- CSS / HTML ----------------
pub const CSS_PROPS: &[&str] = &[
    "display", "position", "top", "right", "bottom", "left", "z-index", "flex", "flex-direction",
    "flex-wrap", "justify-content", "align-items", "align-content", "gap", "row-gap", "column-gap",
    "grid", "grid-template-columns", "grid-template-rows", "grid-column", "grid-row", "width",
    "height", "min-width", "max-width", "min-height", "max-height", "margin", "margin-top",
    "margin-right", "margin-bottom", "margin-left", "padding", "padding-top", "padding-right",
    "padding-bottom", "padding-left", "border", "border-radius", "border-color", "border-width",
    "border-style", "background", "background-color", "background-image", "background-size",
    "background-position", "color", "font", "font-family", "font-size", "font-weight",
    "font-style", "line-height", "letter-spacing", "text-align", "text-decoration",
    "text-transform", "white-space", "overflow", "overflow-x", "overflow-y", "opacity",
    "box-shadow", "text-shadow", "transform", "transition", "animation", "cursor", "pointer-events",
    "user-select", "box-sizing", "object-fit", "filter", "backdrop-filter", "outline", "visibility",
];

pub const CSS_SPEC: LangSpec = LangSpec {
    control_kw: &["@media", "@import", "@keyframes", "@supports", "@layer", "@font-face", "@container", "!important", "from", "to"],
    decl_kw: &["flex", "grid", "block", "inline", "inline-block", "inline-flex", "none", "relative", "absolute", "fixed", "sticky", "center", "space-between", "space-around", "space-evenly", "flex-start", "flex-end", "column", "row", "wrap", "nowrap", "hidden", "auto", "scroll", "solid", "dashed", "dotted", "pointer", "default", "border-box", "cover", "contain", "transparent", "inherit", "initial", "unset", "currentColor"],
    types: &["px", "rem", "em", "vw", "vh", "fr", "deg", "ms", "s"],
    builtins: &["var", "calc", "min", "max", "clamp", "rgb", "rgba", "hsl", "hsla", "linear-gradient", "radial-gradient", "url", "translate", "translateX", "translateY", "scale", "rotate", "blur", "repeat", "minmax"],
    methods: &[],
    macros_or_preproc: CSS_PROPS,
    case_insensitive: false,
};

pub const HTML_TAGS: &[&str] = &[
    "html", "head", "body", "title", "meta", "link", "style", "script", "div", "span", "p", "h1",
    "h2", "h3", "h4", "h5", "h6", "a", "img", "button", "input", "textarea", "select", "option",
    "form", "label", "ul", "ol", "li", "table", "thead", "tbody", "tr", "th", "td", "header",
    "footer", "main", "nav", "section", "article", "aside", "canvas", "svg", "path", "video",
    "audio", "source", "iframe", "pre", "code", "blockquote", "hr", "br", "strong", "em", "details",
    "summary", "dialog",
];

pub const HTML_SPEC: LangSpec = LangSpec {
    control_kw: &["class", "id", "href", "src", "alt", "type", "value", "name", "placeholder", "style", "onclick", "onchange", "onsubmit", "disabled", "checked", "readonly", "required", "target", "rel", "lang", "charset", "content", "viewBox", "width", "height", "fill", "stroke"],
    decl_kw: HTML_TAGS,
    types: &[],
    builtins: &[],
    methods: &[],
    macros_or_preproc: &["<!DOCTYPE html>"],
    case_insensitive: true,
};

// ---------------- ADDITIONAL POPULAR LANGUAGES ----------------
pub const JULIA_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "elseif", "else", "for", "in", "while", "break", "continue", "return", "try", "catch", "finally", "throw", "do", "begin", "end", "using", "import", "export"],
    decl_kw: &["function", "macro", "module", "struct", "mutable", "abstract", "primitive", "type", "const", "local", "global", "let", "where", "true", "false", "nothing", "missing"],
    types: &["Int", "Int8", "Int16", "Int32", "Int64", "UInt64", "Float32", "Float64", "Bool", "Char", "String", "Symbol", "Vector", "Matrix", "Array", "Dict", "Set", "Tuple", "Any", "Nothing"],
    builtins: &["println", "print", "length", "size", "push!", "pop!", "append!", "sort", "sort!", "map", "filter", "reduce", "sum", "minimum", "maximum", "zeros", "ones", "rand", "randn", "range", "collect", "enumerate", "zip", "open", "read", "write", "parse", "typeof", "show"],
    methods: &[],
    macros_or_preproc: &["@show", "@time", "@assert", "@inbounds", "@simd", "@threads", "@testset", "@test"],
    case_insensitive: false,
};

pub const NIM_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "elif", "else", "case", "of", "for", "in", "while", "break", "continue", "return", "yield", "try", "except", "finally", "raise", "when", "block", "defer", "discard", "import", "from", "include", "export"],
    decl_kw: &["proc", "func", "method", "iterator", "template", "macro", "type", "object", "ref", "ptr", "tuple", "enum", "concept", "let", "var", "const", "result", "nil", "true", "false", "and", "or", "not", "xor", "shl", "shr", "div", "mod"],
    types: &["int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64", "float", "float32", "float64", "bool", "char", "string", "cstring", "seq", "array", "openArray", "Table", "HashSet", "Option", "void"],
    builtins: &["echo", "len", "high", "low", "add", "pop", "del", "delete", "insert", "contains", "find", "sort", "map", "filter", "fmt", "strutils", "sequtils", "tables", "os", "math", "json", "assert", "doAssert", "quit", "readFile", "writeFile", "readLine"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const ODIN_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "when", "switch", "case", "for", "in", "break", "continue", "fallthrough", "return", "defer", "or_return", "or_else", "or_break", "or_continue", "import", "package", "foreign"],
    decl_kw: &["proc", "struct", "union", "enum", "bit_set", "distinct", "dynamic", "map", "matrix", "using", "context", "cast", "auto_cast", "transmute", "true", "false", "nil"],
    types: &["bool", "int", "uint", "uintptr", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "f16", "f32", "f64", "rune", "string", "cstring", "rawptr", "any", "typeid"],
    builtins: &["main", "fmt", "os", "strings", "slice", "mem", "math", "time", "log", "println", "printfln", "printf", "make", "delete", "append", "clear", "len", "cap", "new", "free", "size_of", "align_of", "type_of", "assert", "panic"],
    methods: &[],
    macros_or_preproc: &["#assert", "#config", "#defined", "#load", "#force_inline", "#partial", "#bounds_check"],
    case_insensitive: false,
};

pub const V_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "match", "for", "in", "break", "continue", "return", "defer", "go", "spawn", "or", "assert", "import", "module"],
    decl_kw: &["fn", "pub", "mut", "const", "struct", "enum", "interface", "type", "union", "shared", "unsafe", "static", "true", "false", "none", "nil"],
    types: &["bool", "string", "rune", "i8", "i16", "int", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "f32", "f64", "usize", "isize", "voidptr", "any"],
    builtins: &["main", "println", "print", "eprintln", "panic", "exit", "len", "cap", "sizeof", "typeof", "os", "math", "strings", "json", "http", "time"],
    methods: &["len", "str", "clone", "filter", "map", "any", "all", "contains", "index", "split", "join", "trim_space", "to_lower", "to_upper", "starts_with", "ends_with", "replace", "sort", "reverse", "delete"],
    macros_or_preproc: &["$if", "$else", "$for", "$embed_file"],
    case_insensitive: false,
};

pub const SOLIDITY_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "for", "while", "do", "break", "continue", "return", "try", "catch", "revert", "require", "assert", "emit", "import", "pragma", "new", "delete"],
    decl_kw: &["contract", "interface", "library", "abstract", "function", "modifier", "event", "error", "struct", "enum", "mapping", "constructor", "fallback", "receive", "public", "private", "internal", "external", "view", "pure", "payable", "memory", "storage", "calldata", "virtual", "override", "immutable", "constant", "indexed", "returns", "true", "false", "solidity"],
    types: &["bool", "address", "string", "bytes", "bytes32", "bytes4", "int", "int256", "uint", "uint8", "uint16", "uint32", "uint64", "uint128", "uint256"],
    builtins: &["msg", "block", "tx", "abi", "keccak256", "sha256", "ecrecover", "selfdestruct", "payable", "type"],
    methods: &["sender", "value", "data", "timestamp", "number", "transfer", "send", "call", "delegatecall", "encode", "encodePacked", "decode", "push", "pop", "length"],
    macros_or_preproc: &["pragma solidity ^0.8.20;"],
    case_insensitive: false,
};

pub const PROTOBUF_SPEC: LangSpec = LangSpec {
    control_kw: &["syntax", "package", "import", "option", "public", "weak", "returns"],
    decl_kw: &["message", "enum", "service", "rpc", "stream", "oneof", "repeated", "optional", "required", "map", "reserved", "extensions", "extend", "to", "max", "true", "false"],
    types: &["double", "float", "int32", "int64", "uint32", "uint64", "sint32", "sint64", "fixed32", "fixed64", "sfixed32", "sfixed64", "bool", "string", "bytes"],
    builtins: &[],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const GRAPHQL_SPEC: LangSpec = LangSpec {
    control_kw: &["query", "mutation", "subscription", "fragment", "on", "extends", "implements"],
    decl_kw: &["type", "input", "enum", "interface", "union", "scalar", "schema", "directive", "extend", "true", "false", "null"],
    types: &["Int", "Float", "String", "Boolean", "ID"],
    builtins: &[],
    methods: &[],
    macros_or_preproc: &["@deprecated", "@include", "@skip", "@specifiedBy"],
    case_insensitive: false,
};

pub const DOCKERFILE_SPEC: LangSpec = LangSpec {
    control_kw: &["FROM", "AS", "RUN", "CMD", "ENTRYPOINT", "COPY", "ADD", "WORKDIR", "ENV", "ARG", "EXPOSE", "VOLUME", "USER", "LABEL", "HEALTHCHECK", "SHELL", "STOPSIGNAL", "ONBUILD"],
    decl_kw: &[],
    types: &[],
    builtins: &[],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: true,
};

pub const MAKEFILE_SPEC: LangSpec = LangSpec {
    control_kw: &["ifeq", "ifneq", "ifdef", "ifndef", "else", "endif", "include", "-include", "export", "unexport", "override", "define", "endef", "vpath"],
    decl_kw: &[".PHONY", ".DEFAULT", ".SUFFIXES", ".PRECIOUS", ".SILENT"],
    types: &[],
    builtins: &["wildcard", "patsubst", "subst", "filter", "filter-out", "shell", "dir", "notdir", "basename", "addprefix", "addsuffix", "foreach", "if", "call", "error", "warning", "info", "CC", "CXX", "CFLAGS", "CXXFLAGS", "LDFLAGS", "TARGET", "SRC", "OBJ"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const HCL_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "else", "endif", "for", "in", "endfor"],
    decl_kw: &["terraform", "provider", "resource", "data", "variable", "output", "locals", "module", "backend", "required_providers", "lifecycle", "dynamic", "content", "true", "false", "null"],
    types: &["string", "number", "bool", "list", "map", "set", "object", "tuple", "any"],
    builtins: &["var", "local", "each", "count", "self", "path", "merge", "concat", "flatten", "lookup", "coalesce", "format", "join", "split", "jsonencode", "jsondecode", "file", "templatefile"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const NIX_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "else", "let", "in", "with", "inherit", "assert", "rec", "import", "or"],
    decl_kw: &["true", "false", "null"],
    types: &[],
    builtins: &["pkgs", "lib", "stdenv", "mkDerivation", "mkShell", "fetchFromGitHub", "fetchurl", "builtins", "map", "filter", "foldl'", "concatStringsSep", "attrNames", "attrValues", "optional", "optionals", "mkIf", "mkOption", "mkEnableOption"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const FORTRAN_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "else", "elseif", "endif", "do", "enddo", "while", "select", "case", "exit", "cycle", "return", "stop", "call", "continue", "goto", "where", "forall"],
    decl_kw: &["program", "end", "module", "use", "implicit", "none", "subroutine", "function", "contains", "interface", "type", "integer", "real", "double", "precision", "complex", "logical", "character", "parameter", "allocatable", "pointer", "intent", "in", "out", "inout", "public", "private", "save", "dimension"],
    types: &["integer", "real", "complex", "logical", "character"],
    builtins: &["print", "write", "read", "open", "close", "allocate", "deallocate", "size", "shape", "len", "sum", "minval", "maxval", "dot_product", "matmul", "transpose", "abs", "sqrt", "sin", "cos", "exp", "log"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: true,
};

pub const PASCAL_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "else", "case", "of", "for", "to", "downto", "while", "repeat", "until", "do", "begin", "end", "with", "goto", "break", "continue", "exit", "try", "except", "finally", "raise"],
    decl_kw: &["program", "unit", "interface", "implementation", "uses", "var", "const", "type", "record", "class", "object", "array", "set", "procedure", "function", "constructor", "destructor", "property", "and", "or", "not", "xor", "div", "mod", "in", "nil", "true", "false"],
    types: &["Integer", "LongInt", "Int64", "Cardinal", "Byte", "Word", "Real", "Double", "Extended", "Boolean", "Char", "String", "Pointer"],
    builtins: &["WriteLn", "Write", "ReadLn", "Read", "Length", "High", "Low", "SetLength", "Copy", "Pos", "Inc", "Dec", "Ord", "Chr", "Abs", "Sqr", "Sqrt", "New", "Dispose", "Assign", "Reset", "Rewrite", "Close"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: true,
};

pub const MATLAB_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "elseif", "else", "for", "parfor", "while", "switch", "case", "otherwise", "break", "continue", "return", "try", "catch", "end"],
    decl_kw: &["function", "classdef", "properties", "methods", "events", "global", "persistent", "true", "false"],
    types: &["double", "single", "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "logical", "char", "string", "cell", "struct", "table"],
    builtins: &["disp", "fprintf", "sprintf", "input", "length", "size", "numel", "zeros", "ones", "eye", "rand", "randn", "linspace", "logspace", "sum", "mean", "median", "std", "min", "max", "sort", "find", "reshape", "transpose", "inv", "det", "eig", "svd", "plot", "figure", "hold", "grid", "xlabel", "ylabel", "title", "legend", "subplot", "imshow", "fft", "abs", "sqrt", "exp", "log"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const CLOJURE_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "when", "when-not", "cond", "condp", "case", "do", "let", "loop", "recur", "for", "doseq", "try", "catch", "finally", "throw", "and", "or", "not", "require", "use", "import"],
    decl_kw: &["ns", "def", "defn", "defn-", "defmacro", "defmulti", "defmethod", "defrecord", "defprotocol", "deftype", "fn", "true", "false", "nil"],
    types: &[],
    builtins: &["println", "prn", "print", "str", "map", "filter", "remove", "reduce", "apply", "comp", "partial", "first", "rest", "next", "second", "last", "cons", "conj", "assoc", "dissoc", "update", "get", "get-in", "assoc-in", "update-in", "keys", "vals", "count", "empty?", "seq", "vec", "list", "hash-map", "hash-set", "into", "range", "take", "drop", "group-by", "sort-by", "atom", "swap!", "reset!", "deref"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const ERLANG_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "case", "of", "receive", "after", "try", "catch", "throw", "when", "fun", "begin", "end", "and", "andalso", "or", "orelse", "not", "band", "bor", "bxor"],
    decl_kw: &["-module", "-export", "-import", "-record", "-define", "-include", "-ifdef", "-ifndef", "-endif", "-behaviour", "-spec", "-type", "true", "false"],
    types: &["integer", "float", "atom", "binary", "bitstring", "list", "tuple", "map", "pid", "ref", "ok", "error"],
    builtins: &["io", "lists", "maps", "string", "binary", "ets", "gen_server", "supervisor", "spawn", "spawn_link", "self", "register", "length", "hd", "tl", "element", "setelement", "tuple_to_list", "list_to_tuple", "is_atom", "is_list", "is_map", "is_integer", "format"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const OCAML_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "else", "match", "with", "when", "try", "for", "to", "downto", "while", "do", "done", "begin", "end", "function", "fun", "open", "include", "as"],
    decl_kw: &["let", "rec", "in", "and", "type", "module", "sig", "struct", "functor", "val", "external", "exception", "mutable", "ref", "class", "object", "method", "true", "false"],
    types: &["int", "float", "bool", "char", "string", "bytes", "unit", "list", "array", "option", "Some", "None", "result", "Ok", "Error"],
    builtins: &["print_endline", "print_string", "print_int", "Printf", "List", "Array", "String", "Map", "Set", "Hashtbl", "Option", "Result", "Seq", "failwith", "invalid_arg", "raise", "ignore", "fst", "snd", "string_of_int", "int_of_string"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const FSHARP_SPEC: LangSpec = LangSpec {
    control_kw: &["if", "then", "elif", "else", "match", "with", "when", "try", "finally", "for", "to", "downto", "in", "while", "do", "yield", "return", "use", "open", "and", "or", "not", "async", "task"],
    decl_kw: &["let", "rec", "mutable", "type", "module", "namespace", "member", "static", "abstract", "override", "interface", "inherit", "new", "fun", "function", "val", "true", "false", "null", "Some", "None", "Ok", "Error"],
    types: &["int", "int64", "float", "float32", "decimal", "bool", "char", "string", "unit", "list", "array", "seq", "option", "Result", "Map", "Set", "Async", "Task"],
    builtins: &["printfn", "printf", "sprintf", "failwith", "ignore", "id", "fst", "snd", "List", "Array", "Seq", "Map", "Set", "String", "Option", "Result"],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

pub const OBJC_SPEC: LangSpec = LangSpec {
    control_kw: C_CONTROL_KW,
    decl_kw: &["@interface", "@implementation", "@end", "@protocol", "@property", "@synthesize", "@dynamic", "@class", "@selector", "@autoreleasepool", "@try", "@catch", "@finally", "@throw", "id", "instancetype", "SEL", "IMP", "BOOL", "YES", "NO", "nil", "Nil", "self", "super", "nonatomic", "atomic", "strong", "weak", "copy", "assign", "readonly", "readwrite", "nullable", "nonnull", "struct", "typedef", "enum", "static", "const", "extern"],
    types: &["void", "char", "short", "int", "long", "float", "double", "NSInteger", "NSUInteger", "CGFloat", "NSObject", "NSString", "NSMutableString", "NSArray", "NSMutableArray", "NSDictionary", "NSMutableDictionary", "NSSet", "NSNumber", "NSData", "NSURL", "NSError", "NSDate", "dispatch_queue_t"],
    builtins: &["NSLog", "alloc", "init", "main", "dispatch_async", "dispatch_get_main_queue", "printf", "malloc", "free"],
    methods: &["stringWithFormat", "length", "isEqualToString", "count", "objectAtIndex", "addObject", "objectForKey", "setObject", "appendString"],
    macros_or_preproc: &["#import", "#import <Foundation/Foundation.h>", "#include", "#define", "#ifdef", "#endif", "#pragma mark"],
    case_insensitive: false,
};

pub const GROOVY_SPEC: LangSpec = LangSpec {
    control_kw: JAVA_CONTROL_KW,
    decl_kw: &["def", "class", "interface", "trait", "enum", "extends", "implements", "public", "private", "protected", "static", "final", "abstract", "void", "this", "super", "true", "false", "null", "in", "as", "it"],
    types: JAVA_TYPES,
    builtins: &["println", "print", "printf", "plugins", "dependencies", "repositories", "mavenCentral", "implementation", "testImplementation", "tasks", "android", "group", "version"],
    methods: &["each", "eachWithIndex", "collect", "findAll", "find", "any", "every", "inject", "sort", "groupBy", "join", "split", "replace", "toLowerCase", "toUpperCase", "size", "isEmpty", "contains", "put", "get", "add"],
    macros_or_preproc: &["@Override", "@Deprecated", "@CompileStatic", "@ToString", "@TupleConstructor"],
    case_insensitive: false,
};

