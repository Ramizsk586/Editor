/// Comprehensive keyword, type, builtin, method, preprocessor, and hover-doc tables
/// for popular low-level and high-level programming languages.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Python,
    C,
    Cpp,
    Rust,
    Lua,
    JavaScript,
    TypeScript,
    Java,
    Ruby,
    Go,
    CSharp,
    Zig,
    Assembly,
    Swift,
    Kotlin,
    Dart,
    Php,
    Shell,
    PowerShell,
    Batch,
    Sql,
    Scala,
    Haskell,
    Elixir,
    R,
    Perl,
    Shader,
    Css,
    HtmlXml,
    Json,
    TomlYaml,
    Markdown,
    Dockerfile,
    Makefile,
    Protobuf,
    Graphql,
    Hcl,
    Nix,
    Julia,
    Nim,
    Odin,
    V,
    Solidity,
    Fortran,
    Pascal,
    Matlab,
    ObjectiveC,
    Groovy,
    Clojure,
    Erlang,
    OCaml,
    FSharp,
    Plain,
}

impl Language {
    #[allow(dead_code)]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Python => "Python",
            Self::C => "C",
            Self::Cpp => "C++",
            Self::Rust => "Rust",
            Self::Lua => "Lua",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::Java => "Java",
            Self::Ruby => "Ruby",
            Self::Go => "Go",
            Self::CSharp => "C#",
            Self::Zig => "Zig",
            Self::Assembly => "Assembly",
            Self::Swift => "Swift",
            Self::Kotlin => "Kotlin",
            Self::Dart => "Dart",
            Self::Php => "PHP",
            Self::Shell => "Shell",
            Self::PowerShell => "PowerShell",
            Self::Batch => "Batch",
            Self::Sql => "SQL",
            Self::Scala => "Scala",
            Self::Haskell => "Haskell",
            Self::Elixir => "Elixir",
            Self::R => "R",
            Self::Perl => "Perl",
            Self::Shader => "Shader",
            Self::Css => "CSS",
            Self::HtmlXml => "HTML/XML",
            Self::Json => "JSON",
            Self::TomlYaml => "Config",
            Self::Markdown => "Markdown",
            Self::Dockerfile => "Dockerfile",
            Self::Makefile => "Makefile",
            Self::Protobuf => "Protobuf",
            Self::Graphql => "GraphQL",
            Self::Hcl => "HCL/Terraform",
            Self::Nix => "Nix",
            Self::Julia => "Julia",
            Self::Nim => "Nim",
            Self::Odin => "Odin",
            Self::V => "V",
            Self::Solidity => "Solidity",
            Self::Fortran => "Fortran",
            Self::Pascal => "Pascal",
            Self::Matlab => "MATLAB",
            Self::ObjectiveC => "Objective-C",
            Self::Groovy => "Groovy",
            Self::Clojure => "Clojure",
            Self::Erlang => "Erlang",
            Self::OCaml => "OCaml",
            Self::FSharp => "F#",
            Self::Plain => "Plain Text",
        }
    }
}

pub struct LangSpec {
    pub control_kw: &'static [&'static str],
    pub decl_kw: &'static [&'static str],
    pub types: &'static [&'static str],
    pub builtins: &'static [&'static str],
    pub methods: &'static [&'static str],
    pub macros_or_preproc: &'static [&'static str],
    pub case_insensitive: bool,
}

pub const EMPTY_SPEC: LangSpec = LangSpec {
    control_kw: &[],
    decl_kw: &[],
    types: &[],
    builtins: &[],
    methods: &[],
    macros_or_preproc: &[],
    case_insensitive: false,
};

// ---------------- PYTHON ----------------
pub const PYTHON_CONTROL_KW: &[&str] = &[
    "import", "from", "as", "if", "elif", "else", "for", "while", "break", "continue", "return",
    "yield", "try", "except", "finally", "raise", "with", "assert", "pass", "del", "match", "case",
    "async", "await",
];
pub const PYTHON_DECL_KW: &[&str] = &[
    "def", "class", "lambda", "global", "nonlocal", "and", "or", "not", "in", "is", "True",
    "False", "None", "self", "cls",
];
pub const PYTHON_BUILTINS: &[&str] = &[
    "abs", "all", "any", "ascii", "bin", "bool", "breakpoint", "bytearray", "bytes", "callable",
    "chr", "classmethod", "compile", "complex", "delattr", "dict", "dir", "divmod", "enumerate",
    "eval", "exec", "filter", "float", "format", "frozenset", "getattr", "globals", "hasattr",
    "hash", "help", "hex", "id", "input", "int", "isinstance", "issubclass", "iter", "len", "list",
    "locals", "map", "max", "memoryview", "min", "next", "object", "oct", "open", "ord", "pow",
    "print", "property", "range", "repr", "reversed", "round", "set", "setattr", "slice", "sorted",
    "staticmethod", "str", "sum", "super", "tuple", "type", "vars", "zip", "__import__",
    "__name__", "__main__", "Exception", "ValueError", "TypeError", "KeyError", "IndexError",
    "RuntimeError", "AttributeError", "ImportError", "ZeroDivisionError", "FileNotFoundError",
    "OSError", "StopIteration", "NotImplementedError",
];
pub const PYTHON_METHODS: &[&str] = &[
    "append", "clear", "copy", "count", "extend", "index", "insert", "pop", "remove", "reverse",
    "sort", "split", "rsplit", "splitlines", "join", "strip", "lstrip", "rstrip", "replace",
    "lower", "upper", "title", "capitalize", "startswith", "endswith", "find", "rfind", "format",
    "encode", "decode", "isdigit", "isalpha", "isalnum", "isspace", "keys", "values", "items",
    "get", "update", "setdefault", "add", "discard", "union", "intersection", "difference", "read",
    "readline", "readlines", "write", "writelines", "close", "__init__", "__str__", "__repr__",
    "__len__", "__add__", "__iter__", "__next__", "__enter__", "__exit__",
];
pub const PYTHON_SPEC: LangSpec = LangSpec {
    control_kw: PYTHON_CONTROL_KW,
    decl_kw: PYTHON_DECL_KW,
    types: &["int", "float", "str", "bool", "list", "dict", "set", "tuple", "bytes", "object", "Any", "Optional", "Union", "List", "Dict", "Tuple", "Set"],
    builtins: PYTHON_BUILTINS,
    methods: PYTHON_METHODS,
    macros_or_preproc: &["@dataclass", "@property", "@staticmethod", "@classmethod", "@abstractmethod", "@lru_cache", "@override"],
    case_insensitive: false,
};

// ---------------- C ----------------
pub const C_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "case", "default", "for", "while", "do", "break", "continue", "goto",
    "return", "sizeof", "alignof", "_Alignof", "typeof",
];
pub const C_DECL_KW: &[&str] = &[
    "auto", "const", "extern", "inline", "register", "restrict", "static", "struct", "typedef",
    "union", "enum", "volatile", "signed", "unsigned", "NULL", "true", "false", "constexpr",
    "nullptr", "_Atomic", "_Bool", "_Complex", "_Generic", "_Noreturn", "_Static_assert",
    "_Thread_local",
];
pub const C_TYPES: &[&str] = &[
    "void", "char", "short", "int", "long", "float", "double", "bool", "size_t", "ssize_t",
    "ptrdiff_t", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t", "uint32_t",
    "uint64_t", "intptr_t", "uintptr_t", "FILE", "DIR", "pthread_t", "pthread_mutex_t", "time_t",
    "clock_t", "errno_t", "wchar_t", "va_list",
];
pub const C_BUILTINS: &[&str] = &[
    "main", "printf", "fprintf", "sprintf", "snprintf", "vprintf", "vfprintf", "vsnprintf",
    "scanf", "fscanf", "sscanf", "puts", "fputs", "putchar", "putc", "getchar", "getc", "fgets",
    "fopen", "fclose", "fread", "fwrite", "fseek", "ftell", "rewind", "fflush", "feof", "ferror",
    "perror", "remove", "rename", "tmpfile", "malloc", "calloc", "realloc", "free", "exit",
    "abort", "atexit", "atoi", "atof", "atol", "strtol", "strtoul", "strtoll", "strtod", "system",
    "getenv", "qsort", "bsearch", "abs", "labs", "rand", "srand", "strlen", "strcpy", "strncpy",
    "strcat", "strncat", "strcmp", "strncmp", "strchr", "strrchr", "strstr", "strtok", "strdup",
    "memcpy", "memmove", "memset", "memcmp", "memchr", "isalpha", "isdigit", "isalnum", "isspace",
    "isupper", "islower", "toupper", "tolower", "sqrt", "pow", "sin", "cos", "tan", "floor", "ceil",
    "fabs", "log", "log10", "exp", "assert", "stdin", "stdout", "stderr", "EOF", "errno",
    "EXIT_SUCCESS", "EXIT_FAILURE", "INT_MAX", "INT_MIN", "UINT32_MAX", "SIZE_MAX", "SEEK_SET",
    "SEEK_CUR", "SEEK_END", "pthread_create", "pthread_join", "pthread_mutex_lock",
    "pthread_mutex_unlock", "socket", "bind", "listen", "accept", "connect", "send", "recv",
    "close", "open", "read", "write", "fork", "execvp", "waitpid", "sleep", "usleep", "time",
    "localtime", "strftime", "offsetof", "va_start", "va_arg", "va_end",
];
pub const C_PREPROC: &[&str] = &[
    "#include", "#include <stdio.h>", "#include <stdlib.h>", "#include <string.h>",
    "#include <stdint.h>", "#include <stdbool.h>", "#include <math.h>", "#include <ctype.h>",
    "#include <errno.h>", "#include <assert.h>", "#include <time.h>", "#include <limits.h>",
    "#include <unistd.h>", "#include <pthread.h>", "#define", "#undef", "#ifdef", "#ifndef",
    "#if", "#elif", "#else", "#endif", "#pragma once", "#pragma", "#error", "#warning",
];
pub const C_SPEC: LangSpec = LangSpec {
    control_kw: C_CONTROL_KW,
    decl_kw: C_DECL_KW,
    types: C_TYPES,
    builtins: C_BUILTINS,
    methods: &[],
    macros_or_preproc: C_PREPROC,
    case_insensitive: false,
};

// ---------------- C++ ----------------
pub const CPP_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "case", "default", "for", "while", "do", "break", "continue", "goto",
    "return", "try", "catch", "throw", "co_await", "co_return", "co_yield", "sizeof", "alignof",
    "typeid", "new", "delete", "dynamic_cast", "static_cast", "const_cast", "reinterpret_cast",
    "and", "or", "not", "xor", "requires", "noexcept",
];
pub const CPP_DECL_KW: &[&str] = &[
    "auto", "class", "struct", "union", "enum", "namespace", "using", "template", "typename",
    "concept", "public", "private", "protected", "virtual", "override", "final", "explicit",
    "friend", "operator", "const", "constexpr", "consteval", "constinit", "mutable", "static",
    "extern", "inline", "volatile", "thread_local", "register", "typedef", "decltype", "export",
    "import", "module", "this", "true", "false", "nullptr", "NULL", "signed", "unsigned",
];
pub const CPP_TYPES: &[&str] = &[
    "void", "bool", "char", "char8_t", "char16_t", "char32_t", "wchar_t", "short", "int", "long",
    "float", "double", "size_t", "int8_t", "int16_t", "int32_t", "int64_t", "uint8_t", "uint16_t",
    "uint32_t", "uint64_t", "string", "string_view", "wstring", "vector", "array", "deque", "list",
    "forward_list", "set", "multiset", "unordered_set", "map", "multimap", "unordered_map",
    "stack", "queue", "priority_queue", "pair", "tuple", "optional", "variant", "any", "span",
    "unique_ptr", "shared_ptr", "weak_ptr", "function", "thread", "jthread", "mutex",
    "lock_guard", "unique_lock", "condition_variable", "atomic", "future", "promise", "exception",
    "runtime_error", "logic_error", "invalid_argument", "out_of_range", "ifstream", "ofstream",
    "fstream", "stringstream", "istringstream", "ostringstream", "istream", "ostream", "regex",
    "filesystem", "chrono", "expected",
];
pub const CPP_BUILTINS: &[&str] = &[
    "main", "std", "cout", "cin", "cerr", "clog", "endl", "getline", "printf", "fprintf",
    "snprintf", "scanf", "malloc", "free", "make_unique", "make_shared", "make_pair", "make_tuple",
    "move", "forward", "swap", "sort", "stable_sort", "find", "find_if", "count", "count_if",
    "copy", "transform", "accumulate", "for_each", "remove_if", "reverse", "min", "max", "clamp",
    "abs", "sqrt", "pow", "sin", "cos", "tan", "to_string", "stoi", "stol", "stoll", "stod",
    "stof", "begin", "end", "cbegin", "cend", "rbegin", "rend", "size", "empty", "data",
    "static_assert", "assert", "numeric_limits", "format", "print", "println", "ranges", "views",
];
pub const CPP_METHODS: &[&str] = &[
    "push_back", "emplace_back", "pop_back", "push", "pop", "top", "front", "back", "size",
    "length", "empty", "capacity", "reserve", "resize", "clear", "shrink_to_fit", "insert",
    "emplace", "erase", "find", "contains", "count", "at", "data", "c_str", "substr", "append",
    "replace", "compare", "starts_with", "ends_with", "begin", "end", "rbegin", "rend", "get",
    "reset", "release", "swap", "value", "value_or", "has_value", "join", "detach", "lock",
    "unlock", "try_lock", "open", "close", "is_open", "eof", "read", "write", "flush", "what",
    "first", "second", "str",
];
pub const CPP_PREPROC: &[&str] = &[
    "#include", "#include <iostream>", "#include <vector>", "#include <string>",
    "#include <algorithm>", "#include <map>", "#include <unordered_map>", "#include <set>",
    "#include <unordered_set>", "#include <memory>", "#include <optional>", "#include <variant>",
    "#include <fstream>", "#include <sstream>", "#include <thread>", "#include <mutex>",
    "#include <chrono>", "#include <cmath>", "#include <cstdint>", "#include <cassert>",
    "#include <functional>", "#include <ranges>", "#include <format>", "#include <filesystem>",
    "#define", "#undef", "#ifdef", "#ifndef", "#if", "#elif", "#else", "#endif", "#pragma once",
];
pub const CPP_SPEC: LangSpec = LangSpec {
    control_kw: CPP_CONTROL_KW,
    decl_kw: CPP_DECL_KW,
    types: CPP_TYPES,
    builtins: CPP_BUILTINS,
    methods: CPP_METHODS,
    macros_or_preproc: CPP_PREPROC,
    case_insensitive: false,
};

// ---------------- RUST ----------------
pub const RUST_CONTROL_KW: &[&str] = &[
    "if", "else", "match", "for", "while", "loop", "break", "continue", "return", "async", "await",
    "in", "as", "use", "where", "move", "ref", "mut", "unsafe", "dyn", "extern",
];
pub const RUST_DECL_KW: &[&str] = &[
    "fn", "let", "const", "static", "struct", "enum", "trait", "impl", "type", "mod", "pub",
    "crate", "super", "self", "Self", "true", "false",
];
pub const RUST_TYPES: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "bool", "char", "str", "String", "Vec", "Option", "Result", "Box", "Rc", "Arc", "Cell",
    "RefCell", "Mutex", "RwLock", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "VecDeque",
    "Cow", "Path", "PathBuf", "OsStr", "OsString", "Duration", "Instant", "Pin", "Future",
    "Iterator", "Display", "Debug", "Clone", "Copy", "Default", "Send", "Sync", "Sized", "Drop",
    "From", "Into", "TryFrom", "TryInto", "AsRef", "AsMut", "Ord", "PartialOrd", "Eq", "PartialEq",
    "Hash", "Error", "Some", "None", "Ok", "Err",
];
pub const RUST_BUILTINS: &[&str] = &[
    "main", "std", "core", "alloc", "fs", "io", "env", "thread", "sync", "time", "collections",
    "cmp", "fmt", "mem", "ptr", "slice", "ops", "iter", "drop", "todo", "unimplemented",
    "unreachable", "Default", "Ordering",
];
pub const RUST_METHODS: &[&str] = &[
    "unwrap", "unwrap_or", "unwrap_or_else", "unwrap_or_default", "expect", "is_some", "is_none",
    "is_ok", "is_err", "ok", "err", "as_ref", "as_mut", "as_deref", "as_str", "as_bytes",
    "as_slice", "to_string", "to_owned", "to_vec", "to_lowercase", "to_uppercase", "clone", "copy",
    "into", "from", "iter", "iter_mut", "into_iter", "map", "filter", "filter_map", "flat_map",
    "fold", "for_each", "collect", "find", "position", "any", "all", "count", "sum", "enumerate",
    "zip", "take", "skip", "rev", "cloned", "copied", "chain", "peekable", "push", "pop", "insert",
    "remove", "retain", "clear", "len", "is_empty", "contains", "contains_key", "get", "get_mut",
    "entry", "or_insert", "or_insert_with", "and_then", "or_else", "unwrap_err", "map_err",
    "split", "split_once", "lines", "trim", "trim_start", "trim_end", "starts_with", "ends_with",
    "replace", "join", "chars", "bytes", "parse", "sort", "sort_by", "sort_by_key", "dedup",
    "extend", "append", "swap", "lock", "try_lock", "read", "write", "flush", "new", "with_capacity",
    "default", "display", "file_name", "parent", "extension", "exists", "is_file", "is_dir",
];
pub const RUST_MACROS: &[&str] = &[
    "println!", "print!", "eprintln!", "eprint!", "format!", "vec!", "panic!", "assert!",
    "assert_eq!", "assert_ne!", "debug_assert!", "debug_assert_eq!", "dbg!", "todo!",
    "unimplemented!", "unreachable!", "matches!", "write!", "writeln!", "include_str!",
    "include_bytes!", "env!", "option_env!", "cfg!", "concat!", "stringify!", "macro_rules!",
    "#[derive(Debug, Clone)]", "#[allow(dead_code)]", "#[cfg(test)]", "#[test]", "#[inline]",
];
pub const RUST_SPEC: LangSpec = LangSpec {
    control_kw: RUST_CONTROL_KW,
    decl_kw: RUST_DECL_KW,
    types: RUST_TYPES,
    builtins: RUST_BUILTINS,
    methods: RUST_METHODS,
    macros_or_preproc: RUST_MACROS,
    case_insensitive: false,
};

// ---------------- LUA ----------------
pub const LUA_CONTROL_KW: &[&str] = &[
    "if", "then", "elseif", "else", "for", "while", "repeat", "until", "do", "end", "break",
    "goto", "return", "in",
];
pub const LUA_DECL_KW: &[&str] = &[
    "local", "function", "and", "or", "not", "true", "false", "nil", "self",
];
pub const LUA_BUILTINS: &[&str] = &[
    "print", "require", "pairs", "ipairs", "next", "type", "tostring", "tonumber", "pcall",
    "xpcall", "error", "assert", "select", "unpack", "rawget", "rawset", "rawequal", "rawlen",
    "getmetatable", "setmetatable", "load", "loadfile", "dofile", "collectgarbage", "_G", "_VERSION",
    "table", "string", "math", "io", "os", "coroutine", "utf8", "debug", "package", "bit32",
];
pub const LUA_METHODS: &[&str] = &[
    "insert", "remove", "sort", "concat", "move", "pack", "unpack", "sub", "gsub", "find", "match",
    "gmatch", "lower", "upper", "len", "rep", "reverse", "byte", "char", "format", "abs", "ceil",
    "floor", "sqrt", "pow", "sin", "cos", "tan", "min", "max", "random", "randomseed", "huge",
    "pi", "open", "close", "read", "write", "lines", "flush", "stdin", "stdout", "stderr", "clock",
    "date", "time", "difftime", "execute", "exit", "getenv", "create", "resume", "yield", "status",
    "wrap", "running",
];
pub const LUA_SPEC: LangSpec = LangSpec {
    control_kw: LUA_CONTROL_KW,
    decl_kw: LUA_DECL_KW,
    types: &["nil", "boolean", "number", "string", "function", "userdata", "thread", "table"],
    builtins: LUA_BUILTINS,
    methods: LUA_METHODS,
    macros_or_preproc: &[],
    case_insensitive: false,
};

// ---------------- JS / TS ----------------
pub const JS_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "case", "default", "for", "while", "do", "break", "continue", "return",
    "try", "catch", "finally", "throw", "import", "export", "from", "as", "async", "await",
    "yield", "of", "in", "new", "typeof", "instanceof", "void", "delete", "debugger", "with",
];
pub const JS_DECL_KW: &[&str] = &[
    "function", "class", "const", "let", "var", "extends", "implements", "interface", "type",
    "enum", "this", "super", "true", "false", "null", "undefined", "static", "readonly", "public",
    "private", "protected", "abstract", "override", "declare", "namespace", "module", "get", "set",
    "satisfies", "infer", "keyof", "never", "unknown", "any", "as",
];
pub const JS_TYPES: &[&str] = &[
    "string", "number", "boolean", "bigint", "symbol", "object", "void", "never", "unknown", "any",
    "Array", "Object", "String", "Number", "Boolean", "Promise", "Map", "Set", "WeakMap",
    "WeakSet", "Date", "RegExp", "Error", "TypeError", "RangeError", "SyntaxError", "Uint8Array",
    "Int32Array", "Float32Array", "ArrayBuffer", "Record", "Partial", "Required", "Readonly",
    "Pick", "Omit", "Exclude", "Extract", "ReturnType", "Parameters", "HTMLElement", "Event",
    "Response", "Request", "Headers", "URL", "URLSearchParams", "Buffer",
];
pub const JS_BUILTINS: &[&str] = &[
    "console", "window", "document", "globalThis", "process", "Math", "JSON", "Object", "Array",
    "String", "Number", "Boolean", "Promise", "Map", "Set", "Date", "RegExp", "Error", "Symbol",
    "Proxy", "Reflect", "fetch", "parseInt", "parseFloat", "isNaN", "isFinite", "setTimeout",
    "setInterval", "clearTimeout", "clearInterval", "requestAnimationFrame", "queueMicrotask",
    "encodeURIComponent", "decodeURIComponent", "atob", "btoa", "structuredClone", "require",
    "module", "exports", "__dirname", "__filename", "alert", "confirm", "prompt", "localStorage",
    "sessionStorage",
];
pub const JS_METHODS: &[&str] = &[
    "log", "error", "warn", "info", "debug", "table", "time", "timeEnd", "map", "filter", "reduce",
    "reduceRight", "forEach", "find", "findIndex", "some", "every", "includes", "indexOf",
    "lastIndexOf", "push", "pop", "shift", "unshift", "slice", "splice", "concat", "join", "flat",
    "flatMap", "sort", "reverse", "fill", "keys", "values", "entries", "from", "isArray", "assign",
    "freeze", "defineProperty", "stringify", "parse", "then", "catch", "finally", "all",
    "allSettled", "race", "any", "resolve", "reject", "split", "replace", "replaceAll", "trim",
    "trimStart", "trimEnd", "toLowerCase", "toUpperCase", "startsWith", "endsWith", "substring",
    "padStart", "padEnd", "match", "matchAll", "test", "exec", "get", "set", "has", "delete",
    "clear", "add", "toString", "valueOf", "toFixed", "querySelector", "querySelectorAll",
    "getElementById", "createElement", "appendChild", "addEventListener", "removeEventListener",
    "preventDefault", "stopPropagation", "json", "text", "blob",
];
pub const JS_SPEC: LangSpec = LangSpec {
    control_kw: JS_CONTROL_KW,
    decl_kw: JS_DECL_KW,
    types: JS_TYPES,
    builtins: JS_BUILTINS,
    methods: JS_METHODS,
    macros_or_preproc: &["@Component", "@Injectable", "@Override", "@Deprecated"],
    case_insensitive: false,
};

// ---------------- JAVA ----------------
pub const JAVA_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "case", "default", "for", "while", "do", "break", "continue", "return",
    "try", "catch", "finally", "throw", "throws", "new", "instanceof", "assert", "synchronized",
    "yield", "when", "import", "package",
];
pub const JAVA_DECL_KW: &[&str] = &[
    "public", "private", "protected", "static", "final", "abstract", "native", "strictfp",
    "transient", "volatile", "class", "interface", "enum", "record", "sealed", "non-sealed",
    "permits", "extends", "implements", "this", "super", "true", "false", "null", "var", "void",
];
pub const JAVA_TYPES: &[&str] = &[
    "boolean", "byte", "short", "char", "int", "long", "float", "double", "void", "String",
    "StringBuilder", "StringBuffer", "Object", "Class", "Integer", "Long", "Double", "Float",
    "Boolean", "Character", "Byte", "Short", "List", "ArrayList", "LinkedList", "Map", "HashMap",
    "LinkedHashMap", "TreeMap", "Set", "HashSet", "TreeSet", "Queue", "Deque", "ArrayDeque",
    "Optional", "Stream", "Collectors", "Arrays", "Collections", "Objects", "Exception",
    "RuntimeException", "IOException", "IllegalArgumentException", "NullPointerException",
    "Thread", "Runnable", "Callable", "Future", "CompletableFuture", "Path", "Files", "File",
    "Scanner", "LocalDate", "LocalDateTime", "Instant", "Duration", "BigDecimal", "BigInteger",
];
pub const JAVA_BUILTINS: &[&str] = &[
    "System", "out", "in", "err", "Math", "Arrays", "Collections", "Objects", "String", "Integer",
    "Double", "Files", "Paths", "Thread", "Runtime", "main",
];
pub const JAVA_METHODS: &[&str] = &[
    "println", "print", "printf", "format", "length", "size", "isEmpty", "isBlank", "equals",
    "equalsIgnoreCase", "hashCode", "toString", "compareTo", "charAt", "substring", "indexOf",
    "contains", "startsWith", "endsWith", "replace", "replaceAll", "split", "trim", "strip",
    "toLowerCase", "toUpperCase", "append", "add", "addAll", "get", "set", "put", "putIfAbsent",
    "remove", "clear", "containsKey", "containsValue", "keySet", "values", "entrySet", "getOrDefault",
    "stream", "parallelStream", "map", "filter", "flatMap", "reduce", "forEach", "collect", "toList",
    "sorted", "distinct", "limit", "skip", "findFirst", "findAny", "anyMatch", "allMatch", "count",
    "orElse", "orElseThrow", "isPresent", "isEmpty", "ifPresent", "nextLine", "nextInt", "close",
    "parseInt", "parseDouble", "valueOf", "sort", "copyOf", "of",
];
pub const JAVA_SPEC: LangSpec = LangSpec {
    control_kw: JAVA_CONTROL_KW,
    decl_kw: JAVA_DECL_KW,
    types: JAVA_TYPES,
    builtins: JAVA_BUILTINS,
    methods: JAVA_METHODS,
    macros_or_preproc: &["@Override", "@Deprecated", "@SuppressWarnings", "@FunctionalInterface", "@Test", "@Nullable", "@NonNull"],
    case_insensitive: false,
};

// ---------------- RUBY ----------------
pub const RUBY_CONTROL_KW: &[&str] = &[
    "if", "elsif", "else", "unless", "case", "when", "in", "for", "while", "until", "do", "end",
    "break", "next", "redo", "retry", "return", "yield", "begin", "rescue", "ensure", "raise",
    "then", "and", "or", "not", "require", "require_relative", "load", "include", "extend",
    "prepend",
];
pub const RUBY_DECL_KW: &[&str] = &[
    "def", "class", "module", "alias", "undef", "defined?", "super", "self", "true", "false",
    "nil", "public", "private", "protected", "attr_reader", "attr_writer", "attr_accessor",
    "lambda", "proc",
];
pub const RUBY_TYPES: &[&str] = &[
    "String", "Integer", "Float", "Numeric", "Symbol", "Array", "Hash", "Range", "Regexp", "Proc",
    "Lambda", "Method", "Object", "BasicObject", "Class", "Module", "Enumerable", "Comparable",
    "File", "Dir", "IO", "Time", "Thread", "Fiber", "Exception", "StandardError", "RuntimeError",
    "ArgumentError", "TypeError", "NoMethodError", "KeyError", "IndexError", "Struct", "Set",
    "JSON", "YAML",
];
pub const RUBY_BUILTINS: &[&str] = &[
    "puts", "print", "p", "pp", "gets", "chomp", "require", "require_relative", "raise", "fail",
    "catch", "throw", "loop", "sleep", "exit", "abort", "system", "spawn", "exec", "rand", "srand",
    "open", "eval", "send", "respond_to?", "is_a?", "kind_of?", "instance_of?", "nil?", "empty?",
    "freeze", "frozen?", "dup", "clone", "ARGV", "ENV", "STDIN", "STDOUT", "STDERR", "__FILE__",
    "__dir__", "__LINE__",
];
pub const RUBY_METHODS: &[&str] = &[
    "each", "each_with_index", "each_with_object", "map", "collect", "select", "filter", "reject",
    "find", "detect", "reduce", "inject", "any?", "all?", "none?", "one?", "count", "sum", "min",
    "max", "minmax", "sort", "sort_by", "uniq", "flatten", "compact", "reverse", "group_by",
    "partition", "take", "drop", "first", "last", "push", "pop", "shift", "unshift", "append",
    "delete", "delete_if", "include?", "key?", "has_key?", "value?", "keys", "values", "merge",
    "merge!", "fetch", "dig", "slice", "split", "join", "strip", "chomp", "gsub", "sub", "match",
    "downcase", "upcase", "capitalize", "start_with?", "end_with?", "length", "size", "to_s",
    "to_i", "to_f", "to_a", "to_h", "to_sym", "inspect", "nil?", "empty?", "zero?", "times",
    "upto", "downto", "step", "new", "initialize", "call",
];
pub const RUBY_SPEC: LangSpec = LangSpec {
    control_kw: RUBY_CONTROL_KW,
    decl_kw: RUBY_DECL_KW,
    types: RUBY_TYPES,
    builtins: RUBY_BUILTINS,
    methods: RUBY_METHODS,
    macros_or_preproc: &[],
    case_insensitive: false,
};

// ---------------- GO ----------------
pub const GO_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "case", "default", "select", "for", "range", "break", "continue",
    "goto", "fallthrough", "return", "defer", "go", "import", "package",
];
pub const GO_DECL_KW: &[&str] = &[
    "func", "var", "const", "type", "struct", "interface", "map", "chan", "true", "false", "nil",
    "iota",
];
pub const GO_TYPES: &[&str] = &[
    "bool", "byte", "complex64", "complex128", "error", "float32", "float64", "int", "int8",
    "int16", "int32", "int64", "rune", "string", "uint", "uint8", "uint16", "uint32", "uint64",
    "uintptr", "any", "comparable",
];
pub const GO_BUILTINS: &[&str] = &[
    "main", "append", "cap", "clear", "close", "complex", "copy", "delete", "imag", "len", "make",
    "max", "min", "new", "panic", "print", "println", "real", "recover", "fmt", "os", "io", "net",
    "http", "json", "strings", "strconv", "bytes", "bufio", "time", "context", "sync", "errors",
    "log", "math", "sort", "slices", "maps", "filepath", "regexp", "testing",
];
pub const GO_METHODS: &[&str] = &[
    "Println", "Printf", "Print", "Sprintf", "Fprintf", "Errorf", "Scan", "Scanln", "Error",
    "Open", "Create", "ReadFile", "WriteFile", "Read", "Write", "Close", "Flush", "Wait", "Done",
    "Add", "Lock", "Unlock", "RLock", "RUnlock", "Contains", "HasPrefix", "HasSuffix", "Split",
    "Join", "Replace", "ReplaceAll", "TrimSpace", "ToLower", "ToUpper", "Atoi", "Itoa", "Marshal",
    "Unmarshal", "NewEncoder", "NewDecoder", "Encode", "Decode", "HandleFunc", "ListenAndServe",
    "Background", "TODO", "WithCancel", "WithTimeout", "Now", "Since", "Sleep", "String",
];
pub const GO_SPEC: LangSpec = LangSpec {
    control_kw: GO_CONTROL_KW,
    decl_kw: GO_DECL_KW,
    types: GO_TYPES,
    builtins: GO_BUILTINS,
    methods: GO_METHODS,
    macros_or_preproc: &[],
    case_insensitive: false,
};

// ---------------- C# ----------------
pub const CSHARP_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "case", "default", "for", "foreach", "in", "while", "do", "break",
    "continue", "goto", "return", "yield", "try", "catch", "finally", "throw", "when", "using",
    "await", "lock", "checked", "unchecked", "is", "as", "new", "typeof", "sizeof", "nameof",
];
pub const CSHARP_DECL_KW: &[&str] = &[
    "namespace", "class", "struct", "record", "interface", "enum", "delegate", "event", "public",
    "private", "protected", "internal", "static", "readonly", "const", "volatile", "abstract",
    "virtual", "override", "sealed", "partial", "extern", "async", "unsafe", "ref", "out",
    "params", "var", "dynamic", "get", "set", "init", "required", "this", "base", "true", "false",
    "null", "void", "where", "select", "from", "orderby", "groupby", "join",
];
pub const CSHARP_TYPES: &[&str] = &[
    "bool", "byte", "sbyte", "char", "decimal", "double", "float", "int", "uint", "nint", "nuint",
    "long", "ulong", "short", "ushort", "object", "string", "void", "List", "Dictionary",
    "HashSet", "Queue", "Stack", "Array", "IEnumerable", "IList", "IDictionary", "Task",
    "ValueTask", "Action", "Func", "Span", "Memory", "Guid", "DateTime", "TimeSpan", "Exception",
    "StringBuilder", "File", "Path", "Directory",
];
pub const CSHARP_BUILTINS: &[&str] = &[
    "Console", "Main", "Math", "Convert", "Environment", "Task", "String", "File", "Directory",
    "Path", "JsonSerializer", "Regex", "Enumerable", "Debug", "GC",
];
pub const CSHARP_METHODS: &[&str] = &[
    "WriteLine", "Write", "ReadLine", "ReadKey", "ToString", "Equals", "GetHashCode", "Parse",
    "TryParse", "Add", "AddRange", "Remove", "Contains", "ContainsKey", "TryGetValue", "Clear",
    "Count", "Length", "Select", "Where", "OrderBy", "OrderByDescending", "GroupBy", "First",
    "FirstOrDefault", "Single", "SingleOrDefault", "Any", "All", "Sum", "Min", "Max", "ToList",
    "ToArray", "ToDictionary", "Split", "Join", "Replace", "Trim", "ToLower", "ToUpper",
    "StartsWith", "EndsWith", "Substring", "Append", "ReadAllText", "WriteAllText", "Exists",
    "WhenAll", "WhenAny", "Delay", "Run", "ConfigureAwait",
];
pub const CSHARP_SPEC: LangSpec = LangSpec {
    control_kw: CSHARP_CONTROL_KW,
    decl_kw: CSHARP_DECL_KW,
    types: CSHARP_TYPES,
    builtins: CSHARP_BUILTINS,
    methods: CSHARP_METHODS,
    macros_or_preproc: &["#region", "#endregion", "#if", "#else", "#endif", "#nullable", "#pragma"],
    case_insensitive: false,
};

// ---------------- ZIG ----------------
pub const ZIG_CONTROL_KW: &[&str] = &[
    "if", "else", "switch", "for", "while", "break", "continue", "return", "defer", "errdefer",
    "try", "catch", "orelse", "unreachable", "suspend", "resume", "async", "await", "nosuspend",
    "and", "or",
];
pub const ZIG_DECL_KW: &[&str] = &[
    "fn", "pub", "const", "var", "struct", "enum", "union", "opaque", "error", "errset", "test",
    "comptime", "inline", "noinline", "extern", "export", "packed", "align", "allowzero",
    "volatile", "threadlocal", "linksection", "callconv", "anytype", "anyframe", "true", "false",
    "null", "undefined", "usingnamespace",
];
pub const ZIG_TYPES: &[&str] = &[
    "bool", "void", "noreturn", "type", "anyerror", "comptime_int", "comptime_float", "usize",
    "isize", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "f16", "f32",
    "f64", "f80", "f128", "c_char", "c_short", "c_int", "c_long", "c_longlong", "c_uint",
    "Allocator", "ArrayList", "StringHashMap", "AutoHashMap",
];
pub const ZIG_BUILTINS: &[&str] = &[
    "std", "main", "debug", "print", "mem", "fmt", "fs", "io", "os", "math", "heap", "testing",
    "expect", "expectEqual", "expectEqualStrings", "GeneralPurposeAllocator", "ArenaAllocator",
    "page_allocator", "FixedBufferAllocator",
];
pub const ZIG_MACROS: &[&str] = &[
    "@import", "@as", "@intCast", "@floatFromInt", "@intFromFloat", "@ptrCast", "@alignCast",
    "@sizeOf", "@alignOf", "@TypeOf", "@typeInfo", "@compileError", "@compileLog", "@embedFile",
    "@memcpy", "@memset", "@truncate", "@bitCast", "@enumFromInt", "@intFromEnum", "@field",
    "@hasField", "@This", "@src", "@panic", "@export", "@extern", "@min", "@max",
];
pub const ZIG_SPEC: LangSpec = LangSpec {
    control_kw: ZIG_CONTROL_KW,
    decl_kw: ZIG_DECL_KW,
    types: ZIG_TYPES,
    builtins: ZIG_BUILTINS,
    methods: &["init", "deinit", "append", "appendSlice", "pop", "items", "len", "put", "get", "remove", "free", "alloc", "create", "destroy", "print", "writer", "reader", "openFile", "createFile", "close"],
    macros_or_preproc: ZIG_MACROS,
    case_insensitive: false,
};

// ---------------- ASSEMBLY ----------------
pub const ASM_CONTROL_KW: &[&str] = &[
    "jmp", "je", "jne", "jz", "jnz", "jg", "jge", "jl", "jle", "ja", "jae", "jb", "jbe", "call",
    "ret", "iret", "loop", "syscall", "sysenter", "int", "hlt", "nop", "b", "bl", "bx", "beq",
    "bne", "blt", "bgt", "ble", "bge", "cbz", "cbnz", "svc",
];
pub const ASM_DECL_KW: &[&str] = &[
    "section", "segment", "global", "globl", "extern", "db", "dw", "dd", "dq", "resb", "resw",
    "resd", "resq", "equ", "times", "align", "bits", "use16", "use32", "use64", "default", "rel",
    "proc", "endp", "macro", "endm", "byte", "word", "dword", "qword", "ptr", "offset",
];
pub const ASM_BUILTINS: &[&str] = &[
    "mov", "movzx", "movsx", "movsxd", "lea", "push", "pop", "pusha", "popa", "add", "sub", "inc",
    "dec", "mul", "imul", "div", "idiv", "neg", "not", "and", "or", "xor", "shl", "shr", "sal",
    "sar", "rol", "ror", "cmp", "test", "xchg", "cmove", "cmovne", "sete", "setne", "cdq", "cqo",
    "ldr", "str", "stp", "ldp", "adr", "adrp", "tst", "cset", "madd", "msub",
];
pub const ASM_REGISTERS: &[&str] = &[
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rsp", "rbp", "rip", "r8", "r9", "r10", "r11", "r12",
    "r13", "r14", "r15", "eax", "ebx", "ecx", "edx", "esi", "edi", "esp", "ebp", "ax", "bx", "cx",
    "dx", "al", "ah", "bl", "bh", "cl", "ch", "dl", "dh", "xmm0", "xmm1", "xmm2", "xmm3", "ymm0",
    "cs", "ds", "es", "fs", "gs", "ss", "x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8",
    "x29", "x30", "sp", "lr", "pc", "w0", "w1", "w2", "w3",
];
pub const ASM_SPEC: LangSpec = LangSpec {
    control_kw: ASM_CONTROL_KW,
    decl_kw: ASM_DECL_KW,
    types: ASM_REGISTERS,
    builtins: ASM_BUILTINS,
    methods: &[],
    macros_or_preproc: &[".text", ".data", ".bss", ".rodata", ".global", ".globl", ".extern", ".section", ".align", ".asciz", ".ascii", ".byte", ".word", ".long", ".quad", ".space", "%define", "%include"],
    case_insensitive: true,
};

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

pub fn spec_for(lang: Language) -> &'static LangSpec {
    match lang {
        Language::Python => &PYTHON_SPEC,
        Language::C => &C_SPEC,
        Language::Cpp => &CPP_SPEC,
        Language::Rust => &RUST_SPEC,
        Language::Lua => &LUA_SPEC,
        Language::JavaScript | Language::TypeScript => &JS_SPEC,
        Language::Java => &JAVA_SPEC,
        Language::Ruby => &RUBY_SPEC,
        Language::Go => &GO_SPEC,
        Language::CSharp => &CSHARP_SPEC,
        Language::Zig => &ZIG_SPEC,
        Language::Assembly => &ASM_SPEC,
        Language::Swift => &SWIFT_SPEC,
        Language::Kotlin => &KOTLIN_SPEC,
        Language::Dart => &DART_SPEC,
        Language::Php => &PHP_SPEC,
        Language::Shell => &SHELL_SPEC,
        Language::PowerShell => &POWERSHELL_SPEC,
        Language::Batch => &BATCH_SPEC,
        Language::Sql => &SQL_SPEC,
        Language::Scala => &SCALA_SPEC,
        Language::Haskell => &HASKELL_SPEC,
        Language::Elixir => &ELIXIR_SPEC,
        Language::R => &R_SPEC,
        Language::Perl => &PERL_SPEC,
        Language::Shader => &SHADER_SPEC,
        Language::Css => &CSS_SPEC,
        Language::HtmlXml => &HTML_SPEC,
        Language::Julia => &JULIA_SPEC,
        Language::Nim => &NIM_SPEC,
        Language::Odin => &ODIN_SPEC,
        Language::V => &V_SPEC,
        Language::Solidity => &SOLIDITY_SPEC,
        Language::Protobuf => &PROTOBUF_SPEC,
        Language::Graphql => &GRAPHQL_SPEC,
        Language::Dockerfile => &DOCKERFILE_SPEC,
        Language::Makefile => &MAKEFILE_SPEC,
        Language::Hcl => &HCL_SPEC,
        Language::Nix => &NIX_SPEC,
        Language::Fortran => &FORTRAN_SPEC,
        Language::Pascal => &PASCAL_SPEC,
        Language::Matlab => &MATLAB_SPEC,
        Language::ObjectiveC => &OBJC_SPEC,
        Language::Groovy => &GROOVY_SPEC,
        Language::Clojure => &CLOJURE_SPEC,
        Language::Erlang => &ERLANG_SPEC,
        Language::OCaml => &OCAML_SPEC,
        Language::FSharp => &FSHARP_SPEC,
        Language::Json | Language::TomlYaml | Language::Markdown | Language::Plain => &EMPTY_SPEC,
    }
}

pub fn builtin_hover_doc(lang: Language, symbol: &str) -> Option<&'static str> {
    match lang {
        Language::Python => match symbol {
            "print" => Some("print(*values, sep=' ', end='\\n', file=None, flush=False)\nPrints values to a stream, or to sys.stdout by default."),
            "len" => Some("len(obj) -> int\nReturn the number of items in a container."),
            "range" => Some("range(start, stop[, step]) -> range\nReturn an object that produces a sequence of integers."),
            "enumerate" => Some("enumerate(iterable, start=0)\nYields (index, value) pairs from an iterable."),
            "zip" => Some("zip(*iterables, strict=False)\nIterate over several iterables in parallel."),
            "sorted" => Some("sorted(iterable, key=None, reverse=False) -> list\nReturn a new sorted list from the items in iterable."),
            "open" => Some("open(file, mode='r', encoding=None)\nOpen file and return a corresponding file object."),
            "isinstance" => Some("isinstance(obj, class_or_tuple) -> bool\nReturn whether an object is an instance of a class."),
            "input" => Some("input(prompt='') -> str\nRead a string from standard input."),
            "sum" => Some("sum(iterable, start=0)\nReturn the sum of a 'start' value plus an iterable of numbers."),
            "min" => Some("min(iterable, *[, key, default])\nReturn the smallest item in an iterable."),
            "max" => Some("max(iterable, *[, key, default])\nReturn the largest item in an iterable."),
            "int" => Some("int(x=0, base=10) -> int\nConvert a number or string to an integer."),
            "str" => Some("str(object='') -> str\nCreate a new string object from the given object."),
            "list" => Some("list(iterable=()) -> list\nBuilt-in mutable sequence."),
            "dict" => Some("dict(**kwargs) -> dict\nBuilt-in mapping (key -> value)."),
            "set" => Some("set(iterable=()) -> set\nBuilt-in unordered collection of unique elements."),
            "tuple" => Some("tuple(iterable=()) -> tuple\nBuilt-in immutable sequence."),
            "type" => Some("type(object) -> type\nReturn the type of an object."),
            _ => None,
        },
        Language::C | Language::Cpp | Language::ObjectiveC => match symbol {
            "printf" => Some("int printf(const char *fmt, ...)\nWrite formatted output to stdout."),
            "fprintf" => Some("int fprintf(FILE *stream, const char *fmt, ...)\nWrite formatted output to a file stream."),
            "snprintf" => Some("int snprintf(char *buf, size_t n, const char *fmt, ...)\nWrite up to n-1 formatted characters safely into buf."),
            "scanf" => Some("int scanf(const char *fmt, ...)\nRead formatted input from stdin."),
            "malloc" => Some("void *malloc(size_t size)\nAllocate size bytes of uninitialized heap memory."),
            "calloc" => Some("void *calloc(size_t count, size_t size)\nAllocate zero-initialized heap memory for an array."),
            "realloc" => Some("void *realloc(void *ptr, size_t new_size)\nResize a previously allocated heap block."),
            "free" => Some("void free(void *ptr)\nRelease heap memory allocated by malloc/calloc/realloc."),
            "memcpy" => Some("void *memcpy(void *dst, const void *src, size_t n)\nCopy n bytes from non-overlapping memory src to dst."),
            "memset" => Some("void *memset(void *dst, int value, size_t n)\nFill n bytes of dst with the byte value."),
            "strlen" => Some("size_t strlen(const char *s)\nReturn length of null-terminated string s."),
            "strcmp" => Some("int strcmp(const char *a, const char *b)\nCompare two null-terminated strings lexicographically."),
            "fopen" => Some("FILE *fopen(const char *path, const char *mode)\nOpen a file stream (\"r\", \"w\", \"a\", \"rb\", \"wb\")."),
            "fclose" => Some("int fclose(FILE *stream)\nFlush and close an open file stream."),
            "sizeof" => Some("sizeof(type_or_expr) -> size_t\nCompile-time size in bytes of a type or expression."),
            "cout" => Some("std::ostream std::cout\nStandard character output stream (<iostream>)."),
            "cin" => Some("std::istream std::cin\nStandard character input stream (<iostream>)."),
            "vector" => Some("std::vector<T>\nDynamic contiguous array container (<vector>)."),
            "unique_ptr" => Some("std::unique_ptr<T>\nExclusive-ownership smart pointer (<memory>)."),
            "shared_ptr" => Some("std::shared_ptr<T>\nReference-counted shared smart pointer (<memory>)."),
            _ => None,
        },
        Language::Rust => match symbol {
            "println" | "println!" => Some("println!(fmt, ...)\nPrint formatted text to stdout followed by a newline."),
            "eprintln" | "eprintln!" => Some("eprintln!(fmt, ...)\nPrint formatted text to stderr followed by a newline."),
            "format" | "format!" => Some("format!(fmt, ...) -> String\nCreate a formatted String."),
            "vec" | "vec!" => Some("vec![elem, ...] -> Vec<T>\nCreate a Vec containing the arguments."),
            "Vec" => Some("std::vec::Vec<T>\nContiguous growable array type."),
            "Option" => Some("enum Option<T> { Some(T), None }\nRepresents an optional value."),
            "Result" => Some("enum Result<T, E> { Ok(T), Err(E) }\nRepresents either success (Ok) or failure (Err)."),
            "HashMap" => Some("std::collections::HashMap<K, V>\nHash map implemented with quadratic probing."),
            "unwrap" => Some("fn unwrap(self) -> T\nReturns the contained value or panics on None/Err."),
            "expect" => Some("fn expect(self, msg: &str) -> T\nReturns the contained value or panics with msg."),
            _ => None,
        },
        Language::JavaScript | Language::TypeScript => match symbol {
            "console" => Some("console.{log,warn,error,info,table}(...)\nDebugging output interface."),
            "fetch" => Some("fetch(url, options?) -> Promise<Response>\nPerform an asynchronous HTTP request."),
            "Promise" => Some("Promise<T>\nRepresents eventual completion or failure of an async operation."),
            "setTimeout" => Some("setTimeout(fn, ms, ...args) -> id\nRun fn once after ms milliseconds."),
            "setInterval" => Some("setInterval(fn, ms, ...args) -> id\nRun fn repeatedly every ms milliseconds."),
            "JSON" => Some("JSON.parse(str) / JSON.stringify(val, replacer?, space?)\nJSON serialization utilities."),
            "map" => Some("arr.map((item, idx) => newItem)\nCreate a new array by transforming every element."),
            "filter" => Some("arr.filter((item, idx) => bool)\nCreate a new array keeping matching elements."),
            "reduce" => Some("arr.reduce((acc, item) => nextAcc, initial)\nReduce array elements to a single value."),
            _ => None,
        },
        Language::Lua => match symbol {
            "print" => Some("print(...)\nPrint values separated by tabs to stdout with a newline."),
            "pairs" => Some("pairs(t)\nIterate over all key-value pairs in table t."),
            "ipairs" => Some("ipairs(t)\nIterate sequentially over integer keys 1, 2, ... in table t."),
            "require" => Some("require(modname)\nLoad and cache a Lua module."),
            "pcall" => Some("pcall(f, ...) -> ok, result_or_err\nCall function f in protected mode."),
            "tonumber" => Some("tonumber(e [, base]) -> number | nil\nConvert value to a number."),
            "tostring" => Some("tostring(v) -> string\nConvert value to a string."),
            _ => None,
        },
        Language::Java => match symbol {
            "println" => Some("System.out.println(x)\nPrint value followed by a newline."),
            "ArrayList" => Some("java.util.ArrayList<E>\nResizable-array implementation of List."),
            "HashMap" => Some("java.util.HashMap<K, V>\nHash table implementation of Map."),
            "Optional" => Some("java.util.Optional<T>\nContainer that may or may not hold a non-null value."),
            _ => None,
        },
        Language::Ruby => match symbol {
            "puts" => Some("puts(*objs)\nWrite each object followed by a newline to stdout."),
            "print" => Some("print(*objs)\nWrite each object to stdout without adding a newline."),
            "require" => Some("require(name) -> bool\nLoad a Ruby library once."),
            "attr_accessor" => Some("attr_accessor(*symbols)\nGenerate getter and setter methods for instance variables."),
            _ => None,
        },
        Language::Go => match symbol {
            "Println" => Some("fmt.Println(a ...any) (int, error)\nFormat operands separated by spaces and append a newline."),
            "Printf" => Some("fmt.Printf(format string, a ...any) (int, error)\nFormat according to a format specifier and write to stdout."),
            "make" => Some("make(t Type, size ...IntegerType) Type\nAllocate and initialize a slice, map, or channel."),
            "append" => Some("append(slice []T, elems ...T) []T\nAppend elements to the end of a slice."),
            _ => None,
        },
        _ => None,
    }
}
