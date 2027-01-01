use super::LangSpec;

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

