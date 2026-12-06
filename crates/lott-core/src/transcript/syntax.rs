//! Syntax highlighting for the 17 languages of the `themes` language table.

use super::style::{SpanRole, SpanStyle, TranscriptSpan};

/// A language of the one language table of `lott` (`themes` capability).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Go,
    C,
    Cpp,
    Java,
    Json,
    Toml,
    Yaml,
    Markdown,
    Bash,
    Html,
    Css,
    Sql,
    Diff,
}

impl Language {
    /// Match a code fence label by language name or alias, case-insensitively.
    pub fn from_label(label: &str) -> Option<Self> {
        let lower = label.trim().to_ascii_lowercase();
        match lower.as_str() {
            "rust" | "rs" => Some(Language::Rust),
            "python" | "py" => Some(Language::Python),
            "javascript" | "js" | "jsx" => Some(Language::JavaScript),
            "typescript" | "ts" | "tsx" => Some(Language::TypeScript),
            "go" | "golang" => Some(Language::Go),
            "c" | "h" => Some(Language::C),
            "cpp" | "c++" | "cc" | "cxx" | "hpp" => Some(Language::Cpp),
            "java" => Some(Language::Java),
            "json" | "jsonc" => Some(Language::Json),
            "toml" => Some(Language::Toml),
            "yaml" | "yml" => Some(Language::Yaml),
            "markdown" | "md" => Some(Language::Markdown),
            "bash" | "sh" | "shell" | "zsh" => Some(Language::Bash),
            "html" | "htm" => Some(Language::Html),
            "css" => Some(Language::Css),
            "sql" => Some(Language::Sql),
            "diff" | "patch" => Some(Language::Diff),
            _ => None,
        }
    }

    /// Match a file path or URI by its file extension, case-insensitively.
    pub fn from_uri_or_path(uri: &str) -> Option<Self> {
        let without_frag = uri.split('#').next().unwrap_or(uri);
        let without_query = without_frag.split('?').next().unwrap_or(without_frag);
        let file_name = without_query.rsplit('/').next().unwrap_or(without_query);
        let dot = file_name.rfind('.')?;
        let ext = file_name[dot..].to_ascii_lowercase();
        match ext.as_str() {
            ".rs" => Some(Language::Rust),
            ".py" => Some(Language::Python),
            ".js" | ".mjs" | ".cjs" | ".jsx" => Some(Language::JavaScript),
            ".ts" | ".tsx" => Some(Language::TypeScript),
            ".go" => Some(Language::Go),
            ".c" | ".h" => Some(Language::C),
            ".cpp" | ".cc" | ".cxx" | ".hpp" => Some(Language::Cpp),
            ".java" => Some(Language::Java),
            ".json" | ".jsonc" => Some(Language::Json),
            ".toml" => Some(Language::Toml),
            ".yaml" | ".yml" => Some(Language::Yaml),
            ".md" => Some(Language::Markdown),
            ".sh" | ".bash" | ".zsh" => Some(Language::Bash),
            ".html" | ".htm" => Some(Language::Html),
            ".css" => Some(Language::Css),
            ".sql" => Some(Language::Sql),
            ".diff" | ".patch" => Some(Language::Diff),
            _ => None,
        }
    }
}

/// Tokenise `code` (already cleaned for display) into one span list per line.
pub(crate) fn highlight_code(
    code: &str,
    lang: Option<Language>,
    base: SpanStyle,
) -> Vec<Vec<TranscriptSpan>> {
    let Some(lang) = lang else {
        return code
            .split('\n')
            .map(|line| vec![TranscriptSpan::new(line, base)])
            .collect();
    };
    match lang {
        Language::Diff => highlight_diff(code, base),
        Language::Markdown => highlight_markdown_code(code, base),
        Language::Html => highlight_html(code, base),
        _ => highlight_lexical(code, lang, base),
    }
}

fn with_role(base: SpanStyle, role: SpanRole) -> SpanStyle {
    let mut s = base;
    s.role = role;
    if role == SpanRole::SyntaxComment {
        s.dim = true;
        s.italic = true;
    }
    s
}

fn push_span(out: &mut Vec<TranscriptSpan>, text: &str, style: SpanStyle) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.style == style
    {
        last.text.push_str(text);
        return;
    }
    out.push(TranscriptSpan::new(text, style));
}

fn highlight_diff(code: &str, base: SpanStyle) -> Vec<Vec<TranscriptSpan>> {
    code.split('\n')
        .map(|line| {
            let role = if line.starts_with("+++") || line.starts_with("---") {
                SpanRole::SyntaxComment
            } else if line.starts_with("@@") {
                SpanRole::SyntaxConstant
            } else if line.starts_with('+') {
                SpanRole::SyntaxString
            } else if line.starts_with('-') {
                SpanRole::SyntaxKeyword
            } else {
                SpanRole::Text
            };
            vec![TranscriptSpan::new(line, with_role(base, role))]
        })
        .collect()
}

fn highlight_markdown_code(code: &str, base: SpanStyle) -> Vec<Vec<TranscriptSpan>> {
    code.split('\n')
        .map(|line| {
            let trimmed = line.trim_start();
            let role = if trimmed.starts_with('#') {
                SpanRole::SyntaxKeyword
            } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                SpanRole::SyntaxString
            } else if trimmed.starts_with('>') {
                SpanRole::SyntaxComment
            } else if trimmed.starts_with("- ")
                || trimmed.starts_with("* ")
                || trimmed.starts_with("+ ")
            {
                SpanRole::SyntaxPunctuation
            } else {
                SpanRole::Text
            };
            vec![TranscriptSpan::new(line, with_role(base, role))]
        })
        .collect()
}

fn highlight_html(code: &str, base: SpanStyle) -> Vec<Vec<TranscriptSpan>> {
    let mut in_comment = false;
    code.split('\n')
        .map(|line| {
            let mut spans = Vec::new();
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if in_comment {
                    if let Some(end) = line[i..].find("-->") {
                        let stop = i + end + 3;
                        push_span(
                            &mut spans,
                            &line[i..stop],
                            with_role(base, SpanRole::SyntaxComment),
                        );
                        i = stop;
                        in_comment = false;
                    } else {
                        push_span(
                            &mut spans,
                            &line[i..],
                            with_role(base, SpanRole::SyntaxComment),
                        );
                        break;
                    }
                    continue;
                }
                if line[i..].starts_with("<!--") {
                    in_comment = true;
                    continue;
                }
                if bytes[i] == b'<' {
                    let start = i;
                    i += 1;
                    if i < bytes.len() && (bytes[i] == b'/' || bytes[i] == b'!') {
                        i += 1;
                    }
                    push_span(
                        &mut spans,
                        &line[start..i],
                        with_role(base, SpanRole::SyntaxPunctuation),
                    );
                    let tag_start = i;
                    while i < bytes.len()
                        && (bytes[i].is_ascii_alphanumeric()
                            || bytes[i] == b'-'
                            || bytes[i] == b':')
                    {
                        i += 1;
                    }
                    push_span(
                        &mut spans,
                        &line[tag_start..i],
                        with_role(base, SpanRole::SyntaxKeyword),
                    );
                    while i < bytes.len() && bytes[i] != b'>' {
                        if bytes[i] == b'"' || bytes[i] == b'\'' {
                            let q = bytes[i];
                            let s = i;
                            i += 1;
                            while i < bytes.len() && bytes[i] != q {
                                i += 1;
                            }
                            if i < bytes.len() {
                                i += 1;
                            }
                            push_span(
                                &mut spans,
                                &line[s..i],
                                with_role(base, SpanRole::SyntaxString),
                            );
                        } else if bytes[i] == b'=' {
                            push_span(&mut spans, "=", with_role(base, SpanRole::SyntaxOperator));
                            i += 1;
                        } else {
                            let ch = line[i..].chars().next().unwrap();
                            let next = i + ch.len_utf8();
                            let role = if ch.is_ascii_alphabetic() || ch == '-' {
                                SpanRole::SyntaxType
                            } else {
                                SpanRole::Text
                            };
                            push_span(&mut spans, &line[i..next], with_role(base, role));
                            i = next;
                        }
                    }
                    if i < bytes.len() && bytes[i] == b'>' {
                        push_span(
                            &mut spans,
                            ">",
                            with_role(base, SpanRole::SyntaxPunctuation),
                        );
                        i += 1;
                    }
                } else {
                    let next = line[i..].find('<').map_or(line.len(), |p| i + p);
                    push_span(&mut spans, &line[i..next], with_role(base, SpanRole::Text));
                    i = next;
                }
            }
            if spans.is_empty() {
                spans.push(TranscriptSpan::new("", base));
            }
            spans
        })
        .collect()
}

fn highlight_lexical(code: &str, lang: Language, base: SpanStyle) -> Vec<Vec<TranscriptSpan>> {
    let mut in_block_comment = false;
    let mut multiline_str: Option<&'static str> = None;

    code.split('\n')
        .map(|line| {
            let mut spans = Vec::new();
            let mut i = 0;
            let bytes = line.as_bytes();
            let mut prev_keyword_decl = false;

            while i < bytes.len() {
                if in_block_comment {
                    if let Some(end) = line[i..].find("*/") {
                        let stop = i + end + 2;
                        push_span(
                            &mut spans,
                            &line[i..stop],
                            with_role(base, SpanRole::SyntaxComment),
                        );
                        i = stop;
                        in_block_comment = false;
                    } else {
                        push_span(
                            &mut spans,
                            &line[i..],
                            with_role(base, SpanRole::SyntaxComment),
                        );
                        break;
                    }
                    continue;
                }

                if let Some(delim) = multiline_str {
                    if let Some(end) = line[i..].find(delim) {
                        let stop = i + end + delim.len();
                        push_span(
                            &mut spans,
                            &line[i..stop],
                            with_role(base, SpanRole::SyntaxString),
                        );
                        i = stop;
                        multiline_str = None;
                    } else {
                        push_span(
                            &mut spans,
                            &line[i..],
                            with_role(base, SpanRole::SyntaxString),
                        );
                        break;
                    }
                    continue;
                }

                // Line comments.
                if supports_slash_comments(lang) && line[i..].starts_with("//") {
                    push_span(
                        &mut spans,
                        &line[i..],
                        with_role(base, SpanRole::SyntaxComment),
                    );
                    break;
                }
                if supports_block_comments(lang) && line[i..].starts_with("/*") {
                    in_block_comment = true;
                    continue;
                }
                if supports_hash_comments(lang) && bytes[i] == b'#' {
                    push_span(
                        &mut spans,
                        &line[i..],
                        with_role(base, SpanRole::SyntaxComment),
                    );
                    break;
                }
                if lang == Language::Sql && line[i..].starts_with("--") {
                    push_span(
                        &mut spans,
                        &line[i..],
                        with_role(base, SpanRole::SyntaxComment),
                    );
                    break;
                }

                // Triple-quoted strings in Python / TOML.
                if matches!(lang, Language::Python | Language::Toml) {
                    if line[i..].starts_with("\"\"\"") {
                        let s = i;
                        i += 3;
                        if let Some(end) = line[i..].find("\"\"\"") {
                            i += end + 3;
                            push_span(
                                &mut spans,
                                &line[s..i],
                                with_role(base, SpanRole::SyntaxString),
                            );
                        } else {
                            multiline_str = Some("\"\"\"");
                            push_span(
                                &mut spans,
                                &line[s..],
                                with_role(base, SpanRole::SyntaxString),
                            );
                            break;
                        }
                        continue;
                    }
                    if line[i..].starts_with("'''") {
                        let s = i;
                        i += 3;
                        if let Some(end) = line[i..].find("'''") {
                            i += end + 3;
                            push_span(
                                &mut spans,
                                &line[s..i],
                                with_role(base, SpanRole::SyntaxString),
                            );
                        } else {
                            multiline_str = Some("'''");
                            push_span(
                                &mut spans,
                                &line[s..],
                                with_role(base, SpanRole::SyntaxString),
                            );
                            break;
                        }
                        continue;
                    }
                }

                // Strings (double, single, backtick where applicable).
                if bytes[i] == b'"'
                    || (bytes[i] == b'\'' && !is_rust_lifetime(&line[i..], lang))
                    || (bytes[i] == b'`'
                        && matches!(
                            lang,
                            Language::Go
                                | Language::JavaScript
                                | Language::TypeScript
                                | Language::Sql
                        ))
                {
                    let quote = bytes[i];
                    let start = i;
                    i += 1;
                    while i < bytes.len() {
                        if bytes[i] == b'\\' && quote != b'`' {
                            let step = line[i + 1..].chars().next().map_or(1, |c| 1 + c.len_utf8());
                            i = (i + step).min(bytes.len());
                            continue;
                        }
                        if bytes[i] == quote {
                            i += 1;
                            break;
                        }
                        let ch = line[i..].chars().next().unwrap();
                        i += ch.len_utf8();
                    }
                    push_span(
                        &mut spans,
                        &line[start..i],
                        with_role(base, SpanRole::SyntaxString),
                    );
                    prev_keyword_decl = false;
                    continue;
                }

                // Whitespace.
                if bytes[i].is_ascii_whitespace() {
                    let start = i;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    push_span(&mut spans, &line[start..i], with_role(base, SpanRole::Text));
                    continue;
                }

                // Numbers.
                if bytes[i].is_ascii_digit() {
                    let start = i;
                    i += 1;
                    while i < bytes.len()
                        && (bytes[i].is_ascii_alphanumeric()
                            || bytes[i] == b'.'
                            || bytes[i] == b'_')
                    {
                        i += 1;
                    }
                    push_span(
                        &mut spans,
                        &line[start..i],
                        with_role(base, SpanRole::SyntaxNumber),
                    );
                    prev_keyword_decl = false;
                    continue;
                }

                // Identifiers / keywords / types / constants / functions.
                let ch = line[i..].chars().next().unwrap();
                if ch.is_alphabetic()
                    || ch == '_'
                    || (ch == '$'
                        && matches!(
                            lang,
                            Language::Bash | Language::JavaScript | Language::TypeScript
                        ))
                {
                    let start = i;
                    i += ch.len_utf8();
                    while i < bytes.len() {
                        let c = line[i..].chars().next().unwrap();
                        if c.is_alphanumeric() || c == '_' || (c == '-' && lang == Language::Css) {
                            i += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let word = &line[start..i];
                    let rest = line[i..].trim_start();
                    let role = classify_word(word, rest, lang, prev_keyword_decl);
                    prev_keyword_decl = is_fn_decl_keyword(word, lang);
                    push_span(&mut spans, word, with_role(base, role));
                    continue;
                }

                // Punctuation & operators.
                prev_keyword_decl = false;
                let next = i + ch.len_utf8();
                let role = if matches!(ch, ';' | ',' | '.' | '(' | ')' | '{' | '}' | '[' | ']') {
                    SpanRole::SyntaxPunctuation
                } else if matches!(
                    ch,
                    '=' | '+'
                        | '-'
                        | '*'
                        | '/'
                        | '%'
                        | '<'
                        | '>'
                        | '!'
                        | '&'
                        | '|'
                        | '^'
                        | '~'
                        | ':'
                        | '?'
                ) {
                    SpanRole::SyntaxOperator
                } else {
                    SpanRole::Text
                };
                push_span(&mut spans, &line[i..next], with_role(base, role));
                i = next;
            }

            if spans.is_empty() {
                spans.push(TranscriptSpan::new("", base));
            }
            spans
        })
        .collect()
}

fn is_rust_lifetime(rest: &str, lang: Language) -> bool {
    if lang != Language::Rust || !rest.starts_with('\'') {
        return false;
    }
    let mut chars = rest[1..].chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    // `'a'` is a char literal; `'a` not followed by `'` after ident is a lifetime.
    for c in chars {
        if c == '\'' {
            return false;
        }
        if !(c.is_ascii_alphanumeric() || c == '_') {
            return true;
        }
    }
    true
}

fn supports_slash_comments(lang: Language) -> bool {
    matches!(
        lang,
        Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Go
            | Language::C
            | Language::Cpp
            | Language::Java
            | Language::Json
            | Language::Css
    )
}

fn supports_block_comments(lang: Language) -> bool {
    supports_slash_comments(lang) || lang == Language::Sql
}

fn supports_hash_comments(lang: Language) -> bool {
    matches!(
        lang,
        Language::Python | Language::Bash | Language::Toml | Language::Yaml
    ) || matches!(lang, Language::C | Language::Cpp)
}

fn is_fn_decl_keyword(word: &str, lang: Language) -> bool {
    matches!(
        (lang, word),
        (Language::Rust, "fn")
            | (Language::Python, "def")
            | (Language::Go, "func")
            | (Language::JavaScript | Language::TypeScript, "function")
    )
}

fn classify_word(word: &str, rest: &str, lang: Language, after_fn_kw: bool) -> SpanRole {
    if lang == Language::Sql {
        let upper = word.to_ascii_uppercase();
        if matches!(upper.as_str(), "TRUE" | "FALSE" | "NULL") {
            return SpanRole::SyntaxConstant;
        }
        if matches!(
            upper.as_str(),
            "INT" | "INTEGER" | "TEXT" | "VARCHAR" | "BOOLEAN" | "BIGINT" | "FLOAT" | "TIMESTAMP"
        ) {
            return SpanRole::SyntaxType;
        }
        if matches!(
            upper.as_str(),
            "SELECT"
                | "FROM"
                | "WHERE"
                | "INSERT"
                | "INTO"
                | "VALUES"
                | "UPDATE"
                | "SET"
                | "DELETE"
                | "CREATE"
                | "TABLE"
                | "DROP"
                | "ALTER"
                | "JOIN"
                | "LEFT"
                | "RIGHT"
                | "INNER"
                | "ON"
                | "AND"
                | "OR"
                | "NOT"
                | "AS"
                | "ORDER"
                | "BY"
                | "GROUP"
                | "LIMIT"
                | "HAVING"
                | "DISTINCT"
        ) {
            return SpanRole::SyntaxKeyword;
        }
    }

    if is_constant(word, lang) {
        return SpanRole::SyntaxConstant;
    }
    if is_keyword(word, lang) {
        return SpanRole::SyntaxKeyword;
    }
    if is_builtin_type(word, lang) {
        return SpanRole::SyntaxType;
    }
    if after_fn_kw || rest.starts_with('(') {
        return SpanRole::SyntaxFunction;
    }
    if matches!(lang, Language::Yaml | Language::Toml) && rest.starts_with([':', '=']) {
        return SpanRole::SyntaxKeyword;
    }
    if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        if word
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && word.len() > 1
        {
            return SpanRole::SyntaxConstant;
        }
        return SpanRole::SyntaxType;
    }
    SpanRole::Text
}

fn is_constant(word: &str, lang: Language) -> bool {
    match lang {
        Language::Python => matches!(word, "True" | "False" | "None"),
        Language::Go => matches!(word, "true" | "false" | "nil" | "iota"),
        _ => matches!(
            word,
            "true" | "false" | "null" | "NULL" | "nullptr" | "undefined"
        ),
    }
}

fn is_keyword(word: &str, lang: Language) -> bool {
    match lang {
        Language::Rust => matches!(
            word,
            "as" | "async"
                | "await"
                | "break"
                | "const"
                | "continue"
                | "crate"
                | "dyn"
                | "else"
                | "enum"
                | "extern"
                | "fn"
                | "for"
                | "if"
                | "impl"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "move"
                | "mut"
                | "pub"
                | "ref"
                | "return"
                | "self"
                | "Self"
                | "static"
                | "struct"
                | "super"
                | "trait"
                | "type"
                | "unsafe"
                | "use"
                | "where"
                | "while"
        ),
        Language::Python => matches!(
            word,
            "and"
                | "as"
                | "assert"
                | "async"
                | "await"
                | "break"
                | "class"
                | "continue"
                | "def"
                | "del"
                | "elif"
                | "else"
                | "except"
                | "finally"
                | "for"
                | "from"
                | "global"
                | "if"
                | "import"
                | "in"
                | "is"
                | "lambda"
                | "nonlocal"
                | "not"
                | "or"
                | "pass"
                | "raise"
                | "return"
                | "try"
                | "while"
                | "with"
                | "yield"
        ),
        Language::JavaScript | Language::TypeScript => matches!(
            word,
            "async"
                | "await"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "finally"
                | "for"
                | "from"
                | "function"
                | "if"
                | "implements"
                | "import"
                | "in"
                | "instanceof"
                | "interface"
                | "let"
                | "new"
                | "of"
                | "private"
                | "protected"
                | "public"
                | "readonly"
                | "return"
                | "static"
                | "super"
                | "switch"
                | "this"
                | "throw"
                | "try"
                | "type"
                | "typeof"
                | "var"
                | "void"
                | "while"
                | "yield"
        ),
        Language::Go => matches!(
            word,
            "break"
                | "case"
                | "chan"
                | "const"
                | "continue"
                | "default"
                | "defer"
                | "else"
                | "fallthrough"
                | "for"
                | "func"
                | "go"
                | "goto"
                | "if"
                | "import"
                | "interface"
                | "map"
                | "package"
                | "range"
                | "return"
                | "select"
                | "struct"
                | "switch"
                | "type"
                | "var"
        ),
        Language::C | Language::Cpp | Language::Java => matches!(
            word,
            "auto"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "constexpr"
                | "continue"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "explicit"
                | "extends"
                | "final"
                | "finally"
                | "for"
                | "if"
                | "implements"
                | "import"
                | "inline"
                | "interface"
                | "namespace"
                | "new"
                | "noexcept"
                | "override"
                | "package"
                | "private"
                | "protected"
                | "public"
                | "return"
                | "sizeof"
                | "static"
                | "struct"
                | "super"
                | "switch"
                | "template"
                | "this"
                | "throw"
                | "throws"
                | "try"
                | "typedef"
                | "typename"
                | "union"
                | "using"
                | "virtual"
                | "volatile"
                | "while"
        ),
        Language::Bash => matches!(
            word,
            "if" | "then"
                | "else"
                | "elif"
                | "fi"
                | "for"
                | "in"
                | "do"
                | "done"
                | "case"
                | "esac"
                | "while"
                | "until"
                | "function"
                | "local"
                | "export"
                | "return"
                | "exit"
        ),
        Language::Css => matches!(word, "important" | "media" | "import" | "keyframes"),
        _ => false,
    }
}

fn is_builtin_type(word: &str, lang: Language) -> bool {
    match lang {
        Language::Rust => matches!(
            word,
            "bool"
                | "char"
                | "str"
                | "u8"
                | "u16"
                | "u32"
                | "u64"
                | "u128"
                | "usize"
                | "i8"
                | "i16"
                | "i32"
                | "i64"
                | "i128"
                | "isize"
                | "f32"
                | "f64"
        ),
        Language::Go => matches!(
            word,
            "bool"
                | "byte"
                | "error"
                | "float32"
                | "float64"
                | "int"
                | "int8"
                | "int16"
                | "int32"
                | "int64"
                | "rune"
                | "string"
                | "uint"
                | "uint8"
                | "uint16"
                | "uint32"
                | "uint64"
                | "uintptr"
        ),
        Language::TypeScript => matches!(
            word,
            "any" | "boolean" | "never" | "number" | "object" | "string" | "symbol" | "unknown"
        ),
        Language::C | Language::Cpp | Language::Java => matches!(
            word,
            "bool"
                | "boolean"
                | "byte"
                | "char"
                | "double"
                | "float"
                | "int"
                | "long"
                | "short"
                | "signed"
                | "size_t"
                | "unsigned"
                | "void"
        ),
        Language::Python => matches!(word, "int" | "str" | "float" | "bool" | "list" | "dict"),
        _ => false,
    }
}
