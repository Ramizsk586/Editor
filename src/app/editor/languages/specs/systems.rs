use super::LangSpec;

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

