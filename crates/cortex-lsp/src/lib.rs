#![forbid(unsafe_code)]

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};

const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

const KEYWORDS: &[&str] = &[
    "and",
    "async",
    "at",
    "await",
    "be",
    "break",
    "catch",
    "finally",
    "class",
    "continue",
    "each",
    "elif",
    "else",
    "equals",
    "false",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "greater",
    "if",
    "in",
    "inherit",
    "input",
    "is",
    "lambda",
    "least",
    "less",
    "let",
    "loop",
    "match",
    "me",
    "method",
    "more",
    "most",
    "not",
    "null",
    "or",
    "otherwise",
    "pass",
    "property",
    "raise",
    "repeat",
    "ret",
    "return",
    "set",
    "show",
    "test",
    "than",
    "then",
    "throw",
    "time",
    "times",
    "to",
    "true",
    "try",
    "use",
    "while",
];

const BUILTINS: &[&str] = &[
    "abs",
    "assert",
    "assert_eq",
    "atan",
    "atan2",
    "base64_decode",
    "base64_encode",
    "bool",
    "camel",
    "capitalize",
    "cbrt",
    "ceil",
    "char_at",
    "char_code_at",
    "chars",
    "chunk",
    "chr",
    "clamp_num",
    "code_point_count",
    "concat",
    "contains",
    "cos",
    "count_text",
    "deg",
    "drop",
    "e",
    "ends_with",
    "enumerate",
    "exp",
    "factorial",
    "fib",
    "find",
    "first",
    "flatten",
    "float",
    "floor",
    "format",
    "gcd",
    "get",
    "has_key",
    "hex_decode",
    "hex_encode",
    "html_escape",
    "html_unescape",
    "hypot",
    "index_of",
    "int",
    "is_alpha",
    "is_digit",
    "is_prime",
    "is_space",
    "join",
    "json_escape",
    "json_parse",
    "json_stringify",
    "json_unescape",
    "kebab",
    "keys",
    "last",
    "lcm",
    "len",
    "lerp",
    "lines",
    "log",
    "log10",
    "lower",
    "matches",
    "max",
    "max_list",
    "min",
    "min_list",
    "now_ms",
    "now_s",
    "ord",
    "pad_left",
    "pad_right",
    "pi",
    "pop",
    "print",
    "push",
    "rad",
    "random",
    "random_int",
    "range",
    "range_step",
    "repeat_list",
    "repeat_text",
    "replace",
    "reverse",
    "reverse_text",
    "round",
    "set_diff",
    "set_intersect",
    "set_union",
    "shift_left",
    "shift_right",
    "sign",
    "sin",
    "slice",
    "slug",
    "snake",
    "sort",
    "sort_desc",
    "split",
    "sqrt",
    "starts_with",
    "str",
    "strip_prefix",
    "strip_suffix",
    "sum_list",
    "take",
    "tan",
    "title",
    "trim",
    "type",
    "unique",
    "upper",
    "url_decode",
    "url_encode",
    "values",
    "words",
    "zip",
];

#[derive(Default)]
pub struct Server {
    documents: HashMap<String, String>,
}

impl Server {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle(&mut self, message: &Value) -> Vec<Value> {
        let id = message.get("id").cloned();
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        match method {
            "initialize" => respond(
                id,
                json!({
                    "capabilities": {
                        "textDocumentSync": 1,
                        "completionProvider": { "triggerCharacters": ["."] },
                        "definitionProvider": true,
                        "hoverProvider": true,
                        "referencesProvider": true,
                        "renameProvider": true,
                        "documentFormattingProvider": true,
                        "codeActionProvider": {
                            "codeActionKinds": ["source.fixAll", "source.organizeImports"]
                        },
                        "semanticTokensProvider": {
                            "legend": {
                                "tokenTypes": ["keyword", "function", "class", "property", "variable", "string", "number", "operator"],
                                "tokenModifiers": []
                            },
                            "full": true
                        }
                    },
                    "serverInfo": {
                        "name": "cortex-lsp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ),
            "initialized" | "textDocument/didSave" | "$/cancelRequest" => Vec::new(),
            "shutdown" => respond(id, Value::Null),
            "textDocument/didOpen" => {
                let uri = pointer_str(&params, "/textDocument/uri");
                let text = pointer_str(&params, "/textDocument/text");
                match (uri, text) {
                    (Some(uri), Some(text)) => {
                        self.documents.insert(uri.to_string(), text.to_string());
                        vec![diagnostics_notification(uri, text)]
                    }
                    _ => Vec::new(),
                }
            }
            "textDocument/didChange" => {
                let uri = pointer_str(&params, "/textDocument/uri");
                let text = params
                    .get("contentChanges")
                    .and_then(Value::as_array)
                    .and_then(|changes| changes.last())
                    .and_then(|change| change.get("text"))
                    .and_then(Value::as_str);
                match (uri, text) {
                    (Some(uri), Some(text)) => {
                        self.documents.insert(uri.to_string(), text.to_string());
                        vec![diagnostics_notification(uri, text)]
                    }
                    _ => Vec::new(),
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = pointer_str(&params, "/textDocument/uri") {
                    self.documents.remove(uri);
                    vec![json!({
                        "jsonrpc": "2.0",
                        "method": "textDocument/publishDiagnostics",
                        "params": { "uri": uri, "diagnostics": [] }
                    })]
                } else {
                    Vec::new()
                }
            }
            "textDocument/completion" => {
                let result = self.completion(&params);
                respond(id, result)
            }
            "textDocument/definition" => {
                let result = self.definition(&params);
                respond(id, result)
            }
            "textDocument/hover" => {
                let result = self.hover(&params);
                respond(id, result)
            }
            "textDocument/references" => {
                let result = self.references(&params);
                respond(id, result)
            }
            "textDocument/rename" => {
                let result = self.rename(&params);
                respond(id, result)
            }
            "textDocument/formatting" => {
                let result = self.formatting(&params);
                respond(id, result)
            }
            "textDocument/semanticTokens/full" => {
                let result = self.semantic_tokens(&params);
                respond(id, result)
            }
            "textDocument/codeAction" => {
                let result = self.code_actions(&params);
                respond(id, result)
            }
            _ => match id {
                Some(id) => error(id, -32601, "method not found"),
                None => Vec::new(),
            },
        }
    }

    fn completion(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return json!([]);
        };
        let Some(text) = self.documents.get(uri) else {
            return json!([]);
        };
        let position = position_from(params);
        let prefix = word_prefix(text, position);
        let mut names = BTreeSet::new();
        for keyword in KEYWORDS {
            names.insert((*keyword, 14, "keyword"));
        }
        for builtin in BUILTINS {
            names.insert((*builtin, 3, "builtin"));
        }
        for identifier in identifiers(text) {
            names.insert((identifier, 6, "identifier"));
        }
        let items: Vec<Value> = names
            .into_iter()
            .filter(|(name, _, _)| name.starts_with(&prefix))
            .map(|(name, kind, detail)| json!({ "label": name, "kind": kind, "detail": detail }))
            .collect();
        Value::Array(items)
    }

    fn definition(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return Value::Null;
        };
        let Some(text) = self.documents.get(uri) else {
            return Value::Null;
        };
        let position = position_from(params);
        let Some(word) = word_at(text, position) else {
            return Value::Null;
        };
        if let Some((start, end)) = find_definition(text, &word) {
            return json!({
                "uri": uri,
                "range": range_for_span(text, start, end)
            });
        }
        match imported_definition(uri, text, &word) {
            Some((path, start, end, source)) => json!({
                "uri": path_to_uri(&path),
                "range": range_for_span(&source, start, end)
            }),
            None => Value::Null,
        }
    }

    fn hover(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return Value::Null;
        };
        let Some(text) = self.documents.get(uri) else {
            return Value::Null;
        };
        let position = position_from(params);
        let Some(word) = word_at(text, position) else {
            return Value::Null;
        };
        if let Some(documentation) = keyword_documentation(&word) {
            return hover_markdown(&format!("**{word}** — {documentation}"));
        }
        if let Some(documentation) = builtin_documentation(&word) {
            return hover_markdown(&format!("**{word}** — {documentation}"));
        }
        if let Some((start, end)) = find_definition(text, &word) {
            let line = definition_line(text, start, end);
            return hover_code(&line);
        }
        if let Some((_, start, end, source)) = imported_definition(uri, text, &word) {
            let line = definition_line(&source, start, end);
            return hover_code(&line);
        }
        Value::Null
    }

    fn references(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return json!([]);
        };
        let Some(text) = self.documents.get(uri) else {
            return json!([]);
        };
        let position = position_from(params);
        let Some(word) = word_at(text, position) else {
            return json!([]);
        };
        Value::Array(all_references(uri, text, &word))
    }

    fn semantic_tokens(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return json!({ "data": [] });
        };
        let Some(text) = self.documents.get(uri) else {
            return json!({ "data": [] });
        };
        let lexed = cortex_syntax::lex(text, 0);
        let mut data = Vec::new();
        let mut previous_line = 0u32;
        let mut previous_character = 0u32;
        let mut pending = None;
        for token in lexed.tokens {
            let token_type = match token.kind {
                cortex_syntax::token::TokenKind::Keyword(keyword) => {
                    use cortex_syntax::token::Keyword;
                    pending = match keyword {
                        Keyword::Func => Some(1),
                        Keyword::Class => Some(2),
                        Keyword::Property => Some(3),
                        Keyword::Set
                        | Keyword::Let
                        | Keyword::For
                        | Keyword::Input
                        | Keyword::Catch => Some(4),
                        _ => None,
                    };
                    Some(0)
                }
                cortex_syntax::token::TokenKind::Ident(name) => {
                    let token_type = pending.take().unwrap_or_else(|| {
                        if BUILTINS.contains(&name.as_str()) {
                            1
                        } else {
                            4
                        }
                    });
                    Some(token_type)
                }
                cortex_syntax::token::TokenKind::Str(_)
                | cortex_syntax::token::TokenKind::FStr(_) => Some(5),
                cortex_syntax::token::TokenKind::Int(_)
                | cortex_syntax::token::TokenKind::Float(_) => Some(6),
                cortex_syntax::token::TokenKind::Op(_) => Some(7),
                _ => {
                    pending = None;
                    None
                }
            };
            let Some(token_type) = token_type else {
                continue;
            };
            let start = offset_to_position(text, token.span.start as usize);
            let end = offset_to_position(text, token.span.end as usize);
            if end.line != start.line {
                continue;
            }
            let delta_line = start.line - previous_line;
            let delta_start = if delta_line == 0 {
                start.character - previous_character
            } else {
                start.character
            };
            data.extend([
                delta_line as u64,
                delta_start as u64,
                (end.character - start.character) as u64,
                token_type,
                0,
            ]);
            previous_line = start.line;
            previous_character = start.character;
        }
        json!({ "data": data })
    }

    fn formatting(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return json!([]);
        };
        self.format_edit(uri)
            .map(|edit| json!([edit]))
            .unwrap_or_else(|| json!([]))
    }

    fn format_edit(&self, uri: &str) -> Option<Value> {
        let text = self.documents.get(uri)?;
        let formatted = cortex_syntax::format_source(text);
        if formatted == *text {
            return None;
        }
        let line = text.matches('\n').count() as u64;
        let character = text.rsplit('\n').next().unwrap_or_default().chars().count() as u64;
        Some(json!({
            "range": {
                "start": { "line": 0, "character": 0 },
                "end": { "line": line, "character": character }
            },
            "newText": formatted
        }))
    }

    fn code_actions(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return json!([]);
        };
        let mut actions = Vec::new();
        if let Some(edit) = self.format_edit(uri) {
            actions.push(code_action(uri, "Format document", "source.fixAll", edit));
        }
        if let Some(edit) = self.organize_imports_edit(uri) {
            actions.push(code_action(
                uri,
                "Organize imports",
                "source.organizeImports",
                edit,
            ));
        }
        let style_warning = params
            .pointer("/context/diagnostics")
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items.iter().any(|item| {
                    matches!(
                        item.get("code").and_then(Value::as_str),
                        Some("CTX900" | "CTX901" | "CTX902")
                    )
                })
            });
        if style_warning && let Some(edit) = self.format_edit(uri) {
            actions.push(code_action(uri, "Fix style issues", "quickfix", edit));
        }
        let missing_brace = params
            .pointer("/context/diagnostics")
            .and_then(Value::as_array)
            .and_then(|items| {
                items.iter().find(|item| {
                    item.get("code").and_then(Value::as_str) == Some("CTX002")
                        && item
                            .get("message")
                            .and_then(Value::as_str)
                            .is_some_and(|message| message.contains("expected '}'"))
                })
            })
            .and_then(|item| item.get("range"))
            .cloned();
        if let Some(range) = missing_brace {
            let edit = json!({ "range": range, "newText": "}" });
            actions.push(code_action(uri, "Insert missing '}'", "quickfix", edit));
        }
        json!(actions)
    }

    fn organize_imports_edit(&self, uri: &str) -> Option<Value> {
        let text = self.documents.get(uri)?;
        let lines: Vec<&str> = text.split('\n').collect();
        let first = lines.iter().position(|line| !line.trim().is_empty())?;
        if !lines[first].trim_start().starts_with("use ") {
            return None;
        }
        let mut last = first;
        let mut imports = Vec::new();
        for (index, line) in lines.iter().enumerate().skip(first) {
            let trimmed = line.trim();
            if trimmed.starts_with("use ") {
                imports.push(trimmed.to_string());
                last = index;
            } else if !trimmed.is_empty() {
                break;
            }
        }
        let mut organized = imports.clone();
        organized.sort();
        organized.dedup();
        if organized == imports {
            return None;
        }
        let mut end = line_bounds(text, last as u32)?.1;
        let mut new_text = organized.join("\n");
        if end < text.len() && text.as_bytes()[end] == b'\n' {
            end += 1;
            new_text.push('\n');
        }
        let end_position = offset_to_position(text, end);
        Some(json!({
            "range": {
                "start": { "line": first as u32, "character": 0 },
                "end": { "line": end_position.line, "character": end_position.character }
            },
            "newText": new_text
        }))
    }

    fn rename(&self, params: &Value) -> Value {
        let Some(uri) = pointer_str(params, "/textDocument/uri") else {
            return Value::Null;
        };
        let Some(text) = self.documents.get(uri) else {
            return Value::Null;
        };
        let Some(new_name) = pointer_str(params, "/newName") else {
            return Value::Null;
        };
        if !valid_identifier(new_name) || KEYWORDS.contains(&new_name) {
            return Value::Null;
        }
        let position = position_from(params);
        let Some(word) = word_at(text, position) else {
            return Value::Null;
        };
        let mut changes = serde_json::Map::new();
        for location in all_references(uri, text, &word) {
            let Some(uri) = location["uri"].as_str() else {
                continue;
            };
            let edits = changes
                .entry(uri.to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Some(edits) = edits.as_array_mut() {
                edits.push(json!({
                    "range": location["range"],
                    "newText": new_name
                }));
            }
        }
        json!({ "changes": changes })
    }
}

fn all_references(uri: &str, text: &str, word: &str) -> Vec<Value> {
    let mut locations = reference_locations(text, uri, word);
    if let Some(path) = uri_to_path(uri) {
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let root = project_root(&base).unwrap_or_else(|| base.clone());
        let mut visited = HashSet::new();
        collect_import_references(text, &base, &root, word, &mut visited, 0, &mut locations);
    }
    locations
}

fn valid_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    matches!(characters.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn hover_markdown(text: &str) -> Value {
    json!({ "contents": { "kind": "markdown", "value": text } })
}

fn hover_code(text: &str) -> Value {
    hover_markdown(&format!("```cortex\n{text}\n```"))
}

fn keyword_documentation(word: &str) -> Option<&'static str> {
    Some(match word {
        "fn" | "func" | "function" | "method" => "declares a function",
        "ret" | "return" => "returns a value from a function",
        "set" | "let" => "binds a name to a value",
        "if" | "elif" | "else" | "otherwise" => "conditional branch",
        "while" | "loop" | "repeat" => "loop control",
        "for" | "each" | "in" => "iteration",
        "try" | "catch" | "throw" | "raise" => "exception handling",
        "match" => "runs the first arm whose literal matches",
        "show" => "prints a value",
        "use" => "imports a module",
        "class" | "property" | "inherit" => "class definition",
        "async" | "await" => "cooperative future syntax",
        "true" | "false" | "null" => "literal value",
        "and" | "or" | "not" => "boolean operator",
        "is" | "equals" | "greater" | "less" | "least" | "most" | "more" => "comparison",
        _ => return None,
    })
}

fn builtin_documentation(word: &str) -> Option<&'static str> {
    Some(match word {
        "abs" => "absolute value",
        "assert" => "raises CTX306 when the condition is false",
        "assert_eq" => "raises CTX306 when the two values differ",
        "len" => "number of characters, items or entries",
        "upper" | "lower" | "trim" => "text case and whitespace helpers",
        "split" | "join" | "words" => "text/list conversion helpers",
        "keys" | "values" | "has_key" | "get" => "dictionary helpers",
        "push" | "pop" | "first" | "last" | "sort" => "list helpers",
        "json_parse" | "json_stringify" => "JSON conversion",
        "base64_encode" | "base64_decode" => "Base64 conversion",
        "hex_encode" | "hex_decode" => "hexadecimal conversion",
        "int" | "float" | "bool" | "type" => "type conversion or inspection",
        "range" | "enumerate" | "zip" => "iteration helpers",
        "sin" | "cos" | "tan" | "sqrt" | "floor" | "ceil" => "math helper",
        "print" | "show" => "prints a value",
        _ => return None,
    })
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn is_code_position(text: &str, position: usize) -> bool {
    let mut in_string = false;
    let mut escaped = false;
    let mut in_comment = false;
    for (index, character) in text.char_indices() {
        if index >= position {
            break;
        }
        if in_comment {
            if character == '\n' {
                in_comment = false;
            }
        } else if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
        } else if character == '#' {
            in_comment = true;
        } else if character == '"' {
            in_string = true;
        }
    }
    !in_string && !in_comment
}

fn reference_locations(text: &str, uri: &str, word: &str) -> Vec<Value> {
    let mut locations = Vec::new();
    let mut start = 0;
    while let Some(found) = text[start..].find(word) {
        let begin = start + found;
        let end = begin + word.len();
        let before = text[..begin].chars().next_back();
        let after = text[end..].chars().next();
        if before.map(is_word_char).unwrap_or(false)
            || after.map(is_word_char).unwrap_or(false)
            || !is_code_position(text, begin)
        {
            start = end;
            continue;
        }
        locations.push(json!({
            "uri": uri,
            "range": range_for_span(text, begin, end)
        }));
        start = end;
    }
    locations
}

fn collect_import_references(
    text: &str,
    base: &Path,
    root: &Path,
    word: &str,
    visited: &mut HashSet<PathBuf>,
    depth: usize,
    locations: &mut Vec<Value>,
) {
    if depth > 16 {
        return;
    }
    for import in imports_of(text) {
        let Some(path) = resolve_import(import, base, root) else {
            continue;
        };
        let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !visited.insert(canonical) {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        locations.extend(reference_locations(&source, &path_to_uri(&path), word));
        collect_import_references(
            &source,
            path.parent().unwrap_or(base),
            root,
            word,
            visited,
            depth + 1,
            locations,
        );
    }
}

fn definition_line(text: &str, start: usize, _end: usize) -> String {
    let line_start = text[..start]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let line_end = text[start..]
        .find('\n')
        .map(|index| start + index)
        .unwrap_or(text.len());
    text[line_start..line_end].trim().to_string()
}

pub fn run_stdio() -> i32 {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    let mut server = Server::new();
    loop {
        let body = match read_message(&mut reader) {
            Ok(Some(body)) => body,
            Ok(None) => return 0,
            Err(error) => {
                eprintln!("cortex-lsp: {error}");
                return 1;
            }
        };
        let message = match serde_json::from_slice::<Value>(&body) {
            Ok(message) => message,
            Err(error) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {error}") }
                });
                if let Err(error) = write_message(&mut writer, &response) {
                    eprintln!("cortex-lsp: {error}");
                    return 1;
                }
                continue;
            }
        };
        let exit = message.get("method").and_then(Value::as_str) == Some("exit");
        for response in server.handle(&message) {
            if let Err(error) = write_message(&mut writer, &response) {
                eprintln!("cortex-lsp: {error}");
                return 1;
            }
        }
        if exit {
            return 0;
        }
    }
}

fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let length = length
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length"))?;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_message<W: Write>(writer: &mut W, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()
}

fn respond(id: Option<Value>, result: Value) -> Vec<Value> {
    id.into_iter()
        .map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": result }))
        .collect()
}

fn error(id: Value, code: i64, message: &str) -> Vec<Value> {
    vec![json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })]
}

fn diagnostics_notification(uri: &str, text: &str) -> Value {
    let mut diagnostics = Vec::new();
    if let Err(items) = cortex_runtime::compile_source(text, "<lsp>") {
        diagnostics.extend(items.iter().map(|diagnostic| {
            json!({
                "range": range_for_span(text, diagnostic.span.start as usize, diagnostic.span.end as usize),
                "severity": match diagnostic.severity {
                    cortex_syntax::Severity::Error => 1,
                    cortex_syntax::Severity::Warning => 2,
                },
                "code": diagnostic.code,
                "source": "cortex",
                "message": format!("{}\n{}", diagnostic.message_en, diagnostic.message_ar)
            })
        }));
    }
    for issue in cortex_syntax::lint_source(text) {
        diagnostics.push(json!({
            "range": lint_range(text, issue.line, issue.column),
            "severity": 2,
            "code": issue.code,
            "source": "cortex",
            "message": issue.message
        }));
    }
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": { "uri": uri, "diagnostics": diagnostics }
    })
}

fn lint_range(text: &str, line: u32, column: u32) -> Value {
    let start = position_to_offset(
        text,
        Position {
            line: line.saturating_sub(1),
            character: column.saturating_sub(1),
        },
    )
    .unwrap_or(text.len());
    let end = text[start..]
        .chars()
        .next()
        .map(|ch| start + ch.len_utf8())
        .unwrap_or(start);
    range_for_span(text, start, end)
}

fn pointer_str<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
}

fn code_action(uri: &str, title: &str, kind: &str, edit: Value) -> Value {
    let mut changes = serde_json::Map::new();
    changes.insert(uri.to_string(), json!([edit]));
    json!({
        "title": title,
        "kind": kind,
        "edit": { "changes": changes }
    })
}
fn position_from(params: &Value) -> Position {
    Position {
        line: params
            .pointer("/position/line")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
        character: params
            .pointer("/position/character")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32,
    }
}

#[derive(Clone, Copy)]
struct Position {
    line: u32,
    character: u32,
}

fn line_bounds(text: &str, line: u32) -> Option<(usize, usize)> {
    let mut start = 0;
    for _ in 0..line {
        start += text[start..].find('\n')? + 1;
    }
    let end = text[start..]
        .find('\n')
        .map(|offset| start + offset)
        .unwrap_or(text.len());
    Some((start, end))
}

fn position_to_offset(text: &str, position: Position) -> Option<usize> {
    let (start, end) = line_bounds(text, position.line)?;
    let mut utf16 = 0;
    let mut offset = start;
    for ch in text[start..end].chars() {
        if utf16 >= position.character {
            break;
        }
        utf16 += ch.len_utf16() as u32;
        offset += ch.len_utf8();
    }
    Some(offset)
}

fn offset_to_position(text: &str, offset: usize) -> Position {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let line = text[..offset].matches('\n').count() as u32;
    let line_start = text[..offset]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let character = text[line_start..offset]
        .chars()
        .map(|ch| ch.len_utf16() as u32)
        .sum();
    Position { line, character }
}

fn range_for_span(text: &str, start: usize, end: usize) -> Value {
    let start = start.min(text.len());
    let end = end.max(start).min(text.len());
    let start = offset_to_position(text, start);
    let end = offset_to_position(text, end);
    json!({
        "start": { "line": start.line, "character": start.character },
        "end": { "line": end.line, "character": end.character }
    })
}

fn is_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

fn word_prefix(text: &str, position: Position) -> String {
    let Some(offset) = position_to_offset(text, position) else {
        return String::new();
    };
    let mut start = offset;
    while start > 0 {
        let Some(ch) = text[..start].chars().next_back() else {
            break;
        };
        if !is_ident_char(ch) {
            break;
        }
        start -= ch.len_utf8();
    }
    text[start..offset].to_string()
}

fn word_at(text: &str, position: Position) -> Option<String> {
    let offset = position_to_offset(text, position)?;
    let mut start = offset;
    while start > 0 {
        let ch = text[..start].chars().next_back()?;
        if !is_ident_char(ch) {
            break;
        }
        start -= ch.len_utf8();
    }
    let mut end = offset;
    while end < text.len() {
        let ch = text[end..].chars().next()?;
        if !is_ident_char(ch) {
            break;
        }
        end += ch.len_utf8();
    }
    (start < end).then(|| text[start..end].to_string())
}

fn identifiers(text: &str) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    let mut start = None;
    for (index, ch) in text.char_indices() {
        if is_ident_char(ch) {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take() {
            names.insert(&text[begin..index]);
        }
    }
    if let Some(begin) = start {
        names.insert(&text[begin..]);
    }
    names
}

fn find_definition(text: &str, word: &str) -> Option<(usize, usize)> {
    for (line_index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        for prefix in [
            "func ",
            "function ",
            "method ",
            "fn ",
            "class ",
            "property ",
        ] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let name = take_identifier(rest);
                if name == word {
                    let start = line_start(text, line_index) + indent + prefix.len();
                    return Some((start, start + name.len()));
                }
            }
        }
        for prefix in ["set ", "let "] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let name = take_identifier(rest);
                let after = rest[name.len()..].trim_start();
                if name == word && (after.starts_with("to ") || after.starts_with("be ")) {
                    let start = line_start(text, line_index) + indent + prefix.len();
                    return Some((start, start + name.len()));
                }
            }
        }
        let name = take_identifier(trimmed);
        if name == word {
            let after = trimmed[name.len()..].trim_start();
            if after.starts_with('=') && !after.starts_with("==") {
                let start = line_start(text, line_index) + indent;
                return Some((start, start + name.len()));
            }
        }
    }
    None
}

fn take_identifier(text: &str) -> &str {
    let end = text
        .char_indices()
        .find(|(_, ch)| !is_ident_char(*ch))
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    &text[..end]
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(rest.len());
    let mut chars = rest.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let high = chars.next()?;
            let low = chars.next()?;
            let text = [high, low];
            let text = std::str::from_utf8(&text).ok()?;
            bytes.push(u8::from_str_radix(text, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

fn path_to_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b':' | b'-' | b'_' | b'.');
        if keep {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

fn project_root(start: &Path) -> Option<PathBuf> {
    let mut current = start;
    loop {
        if current.join("cortex.toml").is_file() {
            return Some(current.to_path_buf());
        }
        current = current.parent()?;
    }
}

fn resolve_import(name: &str, base: &Path, root: &Path) -> Option<PathBuf> {
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_alphanumeric() || "._/-".contains(character))
    {
        return None;
    }
    let relative = name.replace('.', "/");
    let relative_path = Path::new(&relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::RootDir))
    {
        return None;
    }
    let candidates = [
        base.join(format!("{relative}.cortex")),
        root.join("packages").join(format!("{relative}.cortex")),
        root.join("packages").join(&relative).join("main.cortex"),
        root.join("plugins").join(format!("{relative}.cortex")),
        root.join("plugins").join(&relative).join("main.cortex"),
        root.join(format!("{relative}.cortex")),
        root.join(&relative).join("main.cortex"),
    ];
    let root = fs::canonicalize(root).ok()?;
    candidates.into_iter().find(|path| {
        fs::canonicalize(path)
            .map(|path| path.starts_with(&root))
            .unwrap_or(false)
    })
}

fn imports_of(text: &str) -> Vec<&str> {
    let mut imports = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some(name) = trimmed.strip_prefix("use ") else {
            break;
        };
        let name = name.trim().trim_end_matches(';').trim();
        if !name.is_empty() {
            imports.push(name);
        }
    }
    imports
}

fn imported_definition(
    uri: &str,
    text: &str,
    word: &str,
) -> Option<(PathBuf, usize, usize, String)> {
    let path = uri_to_path(uri)?;
    let base = path.parent()?.to_path_buf();
    let root = project_root(&base).unwrap_or_else(|| base.clone());
    let mut visited = HashSet::new();
    visited.insert(fs::canonicalize(&path).unwrap_or(path.clone()));
    find_in_imports(text, &base, &root, word, &mut visited, 0)
}

fn find_in_imports(
    text: &str,
    base: &Path,
    root: &Path,
    word: &str,
    visited: &mut HashSet<PathBuf>,
    depth: usize,
) -> Option<(PathBuf, usize, usize, String)> {
    if depth > 16 {
        return None;
    }
    for import in imports_of(text) {
        let Some(path) = resolve_import(import, base, root) else {
            continue;
        };
        let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !visited.insert(canonical) {
            continue;
        }
        let source = fs::read_to_string(&path).ok()?;
        if let Some((start, end)) = find_definition(&source, word) {
            return Some((path, start, end, source));
        }
        if let Some(found) = find_in_imports(
            &source,
            path.parent().unwrap_or(base),
            root,
            word,
            visited,
            depth + 1,
        ) {
            return Some(found);
        }
    }
    None
}

fn line_start(text: &str, line: usize) -> usize {
    text.match_indices('\n')
        .take(line)
        .last()
        .map(|(index, _)| index + 1)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(server: &mut Server, text: &str) -> Vec<Value> {
        open_at(server, "file:///test.cortex", text)
    }

    fn open_at(server: &mut Server, uri: &str, text: &str) -> Vec<Value> {
        server.handle(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": { "uri": uri, "text": text }
            }
        }))
    }

    #[test]
    fn initialize_advertises_sync_completion_and_definition() {
        let mut server = Server::new();
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }));
        let capabilities = &response[0]["result"]["capabilities"];
        assert_eq!(capabilities["textDocumentSync"], 1);
        assert_eq!(capabilities["definitionProvider"], true);
        assert_eq!(capabilities["hoverProvider"], true);
        assert_eq!(capabilities["referencesProvider"], true);
        assert_eq!(capabilities["renameProvider"], true);
        assert_eq!(capabilities["documentFormattingProvider"], true);
        assert_eq!(
            capabilities["codeActionProvider"]["codeActionKinds"][0],
            "source.fixAll"
        );
        assert_eq!(
            capabilities["semanticTokensProvider"]["legend"]["tokenTypes"][0],
            "keyword"
        );
        assert_eq!(
            capabilities["completionProvider"]["triggerCharacters"][0],
            "."
        );
    }

    #[test]
    fn did_open_publishes_diagnostics() {
        let mut server = Server::new();
        let messages = open(&mut server, "show )\n");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["method"], "textDocument/publishDiagnostics");
        assert!(
            !messages[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn did_open_accepts_valid_source() {
        let mut server = Server::new();
        let messages = open(&mut server, "show \"ok\"\n");
        assert!(
            messages[0]["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn completion_filters_by_prefix() {
        let mut server = Server::new();
        open(&mut server, "sh\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "textDocument/completion",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "position": { "line": 0, "character": 2 }
            }
        }));
        let labels: Vec<&str> = response[0]["result"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["label"].as_str())
            .collect();
        assert!(labels.contains(&"show"));
        assert!(!labels.contains(&"while"));
    }

    #[test]
    fn hover_explains_keywords_builtins_and_functions() {
        let mut server = Server::new();
        let source = "func greet name {\n  return name\n}\nshow len(\"Ali\")\ngreet(\"Ali\")\n";
        open(&mut server, source);
        for (line, character, expected) in
            [(3, 1, "prints"), (3, 6, "number"), (4, 1, "func greet")]
        {
            let response = server.handle(&json!({
                "jsonrpc": "2.0",
                "id": 7,
                "method": "textDocument/hover",
                "params": {
                    "textDocument": { "uri": "file:///test.cortex" },
                    "position": { "line": line, "character": character }
                }
            }));
            let value = response[0]["result"]["contents"]["value"]
                .as_str()
                .unwrap_or_default();
            assert!(value.contains(expected), "{value}");
        }
    }

    #[test]
    fn references_find_all_uses_in_the_document() {
        let mut server = Server::new();
        let source = "set total to 1\nshow total\nshow total + total\n";
        open(&mut server, source);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "textDocument/references",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "position": { "line": 1, "character": 6 }
            }
        }));
        let locations = response[0]["result"].as_array().unwrap();
        assert_eq!(locations.len(), 4);
        let lines: Vec<u64> = locations
            .iter()
            .map(|location| location["range"]["start"]["line"].as_u64().unwrap())
            .collect();
        assert_eq!(lines, vec![0, 1, 2, 2]);
    }

    #[test]
    fn semantic_tokens_classify_keywords_names_and_literals() {
        let mut server = Server::new();
        open(&mut server, "func greet name {\n  show \"hi\" 1\n}\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 15,
            "method": "textDocument/semanticTokens/full",
            "params": { "textDocument": { "uri": "file:///test.cortex" } }
        }));
        let data = response[0]["result"]["data"].as_array().unwrap();
        assert_eq!(data.len() % 5, 0);
        assert_eq!(data[0], 0);
        assert_eq!(data[1], 0);
        assert_eq!(data[2], 4);
        assert_eq!(data[3], 0);
        assert_eq!(data[5], 0);
        assert_eq!(data[6], 5);
        assert_eq!(data[7], 5);
        assert_eq!(data[8], 1);
        assert_eq!(data[13], 4);
    }

    #[test]
    fn semantic_token_lengths_use_utf16_units() {
        let mut server = Server::new();
        open(&mut server, "show \"😀\"\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 16,
            "method": "textDocument/semanticTokens/full",
            "params": { "textDocument": { "uri": "file:///test.cortex" } }
        }));
        let data = response[0]["result"]["data"].as_array().unwrap();
        assert_eq!(data[2], 4);
        assert_eq!(data[3], 0);
        assert_eq!(data[7], 4);
        assert_eq!(data[8], 5);
    }

    #[test]
    fn code_actions_offer_formatting_for_dirty_documents() {
        let mut server = Server::new();
        open(&mut server, "show 1  \r\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 17,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                "context": { "diagnostics": [] }
            }
        }));
        let actions = response[0]["result"].as_array().unwrap();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0]["kind"], "source.fixAll");
        assert_eq!(
            actions[0]["edit"]["changes"]["file:///test.cortex"][0]["newText"],
            "show 1\n"
        );
    }

    #[test]
    fn code_actions_are_empty_for_clean_documents() {
        let mut server = Server::new();
        open(&mut server, "show 1\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 18,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                "context": { "diagnostics": [] }
            }
        }));
        assert_eq!(response[0]["result"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn diagnostics_include_style_warnings() {
        let mut server = Server::new();
        let messages = open(&mut server, "show 1  \n");
        let diagnostics = messages[0]["params"]["diagnostics"].as_array().unwrap();
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic["code"] == "CTX902" && diagnostic["severity"] == 2
            })
        );
    }

    #[test]
    fn style_diagnostics_offer_a_quick_fix() {
        let mut server = Server::new();
        open(&mut server, "show 1  \n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 21,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                "context": { "diagnostics": [{ "code": "CTX902" }] }
            }
        }));
        let actions = response[0]["result"].as_array().unwrap();
        assert!(actions.iter().any(|action| action["kind"] == "quickfix"));
    }

    #[test]
    fn missing_brace_diagnostic_offers_a_quick_fix() {
        let mut server = Server::new();
        open(&mut server, "func f {\n  show 1\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 22,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "range": { "start": { "line": 2, "character": 0 }, "end": { "line": 2, "character": 0 } },
                "context": { "diagnostics": [{
                    "code": "CTX002",
                    "message": "expected '}'",
                    "range": { "start": { "line": 2, "character": 0 }, "end": { "line": 2, "character": 0 } }
                }] }
            }
        }));
        let actions = response[0]["result"].as_array().unwrap();
        let action = actions
            .iter()
            .find(|action| action["title"] == "Insert missing '}'")
            .expect("missing-brace quick fix");
        assert_eq!(action["kind"], "quickfix");
        assert_eq!(
            action["edit"]["changes"]["file:///test.cortex"][0]["newText"],
            "}"
        );
    }

    #[test]
    fn code_actions_organize_leading_imports() {
        let mut server = Server::new();
        open(&mut server, "use zeta\nuse alpha\nuse zeta\nshow 1\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 19,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                "context": { "diagnostics": [] }
            }
        }));
        let actions = response[0]["result"].as_array().unwrap();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0]["kind"], "source.organizeImports");
        assert_eq!(
            actions[0]["edit"]["changes"]["file:///test.cortex"][0]["newText"],
            "use alpha\nuse zeta\n"
        );
    }

    #[test]
    fn organize_imports_is_a_noop_when_already_sorted() {
        let mut server = Server::new();
        open(&mut server, "use alpha\nuse zeta\nshow 1\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "textDocument/codeAction",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } },
                "context": { "diagnostics": [] }
            }
        }));
        assert_eq!(response[0]["result"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn formatting_returns_a_full_document_edit() {
        let mut server = Server::new();
        open(&mut server, "show 1  \r\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "textDocument/formatting",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "options": { "tabSize": 2, "insertSpaces": true }
            }
        }));
        let edits = response[0]["result"].as_array().unwrap();
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0]["newText"], "show 1\n");
        assert_eq!(edits[0]["range"]["start"]["line"], 0);
    }

    #[test]
    fn formatting_returns_no_edits_when_already_clean() {
        let mut server = Server::new();
        open(&mut server, "show 1\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "textDocument/formatting",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "options": {}
            }
        }));
        assert_eq!(response[0]["result"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn rename_returns_edits_for_all_references() {
        let mut server = Server::new();
        let source = "set total to 1\nshow total\n";
        open(&mut server, source);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "textDocument/rename",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "position": { "line": 1, "character": 6 },
                "newName": "sum"
            }
        }));
        let edits = response[0]["result"]["changes"]["file:///test.cortex"]
            .as_array()
            .unwrap();
        assert_eq!(edits.len(), 2);
        assert!(edits.iter().all(|edit| edit["newText"] == "sum"));
    }

    #[test]
    fn rename_rejects_keywords_and_invalid_names() {
        let mut server = Server::new();
        open(&mut server, "set total to 1\nshow total\n");
        for new_name in ["if", "1bad", "has space"] {
            let response = server.handle(&json!({
                "jsonrpc": "2.0",
                "id": 11,
                "method": "textDocument/rename",
                "params": {
                    "textDocument": { "uri": "file:///test.cortex" },
                    "position": { "line": 1, "character": 6 },
                    "newName": new_name
                }
            }));
            assert_eq!(response[0]["result"], Value::Null);
        }
    }

    #[test]
    fn references_skip_strings_and_comments() {
        let mut server = Server::new();
        let source = "set total to 1\nshow \"total\"\n# total\nshow total\n";
        open(&mut server, source);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "textDocument/references",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "position": { "line": 3, "character": 6 }
            }
        }));
        assert_eq!(response[0]["result"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn references_include_imported_modules() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cortex.toml"), "name = \"demo\"\n").unwrap();
        std::fs::write(
            dir.path().join("lib.cortex"),
            "func greet name {\n  return name\n}\n",
        )
        .unwrap();
        let main = dir.path().join("main.cortex");
        let text = "use lib\ngreet(\"Ali\")\n";
        std::fs::write(&main, text).unwrap();
        let uri = path_to_uri(&main);
        let mut server = Server::new();
        open_at(&mut server, &uri, text);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "textDocument/references",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": 1, "character": 1 }
            }
        }));
        let locations = response[0]["result"].as_array().unwrap();
        assert_eq!(locations.len(), 2);
        assert!(
            locations
                .iter()
                .any(|location| location["uri"].as_str().unwrap().ends_with("lib.cortex"))
        );
    }

    #[test]
    fn definition_finds_function() {
        let mut server = Server::new();
        let source = "func greet name {\n  return name\n}\ngreet(\"Ali\")\n";
        open(&mut server, source);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "position": { "line": 3, "character": 1 }
            }
        }));
        assert_eq!(response[0]["result"]["range"]["start"]["line"], 0);
        assert_eq!(response[0]["result"]["range"]["start"]["character"], 5);
    }

    #[test]
    fn definition_finds_assignment() {
        let mut server = Server::new();
        let source = "set total to 1\nshow total\n";
        open(&mut server, source);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": "file:///test.cortex" },
                "position": { "line": 1, "character": 6 }
            }
        }));
        assert_eq!(response[0]["result"]["range"]["start"]["line"], 0);
        assert_eq!(response[0]["result"]["range"]["start"]["character"], 4);
    }

    #[test]
    fn definition_resolves_an_imported_module() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cortex.toml"), "name = \"demo\"\n").unwrap();
        std::fs::write(
            dir.path().join("lib.cortex"),
            "func greet name {\n  return name\n}\n",
        )
        .unwrap();
        let main = dir.path().join("main.cortex");
        std::fs::write(&main, "use lib\ngreet(\"Ali\")\n").unwrap();
        let uri = path_to_uri(&main);
        let mut server = Server::new();
        open_at(&mut server, &uri, "use lib\ngreet(\"Ali\")\n");
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": 1, "character": 1 }
            }
        }));
        let result = &response[0]["result"];
        assert!(result["uri"].as_str().unwrap().ends_with("lib.cortex"));
        assert_eq!(result["range"]["start"]["line"], 0);
        assert_eq!(result["range"]["start"]["character"], 5);
    }

    #[test]
    fn definition_ignores_escaping_imports() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cortex.toml"), "name = \"demo\"\n").unwrap();
        let outside = dir.path().parent().unwrap().join("outside-lsp.cortex");
        std::fs::write(&outside, "func secret {\n  return 1\n}\n").unwrap();
        let main = dir.path().join("main.cortex");
        let text = "use ../outside-lsp\nsecret()\n";
        std::fs::write(&main, text).unwrap();
        let uri = path_to_uri(&main);
        let mut server = Server::new();
        open_at(&mut server, &uri, text);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": uri },
                "position": { "line": 1, "character": 1 }
            }
        }));
        assert_eq!(response[0]["result"], Value::Null);
        let _ = std::fs::remove_file(outside);
    }

    #[test]
    fn uri_round_trips_spaces() {
        let path = PathBuf::from("/tmp/char cortex/main.cortex");
        assert_eq!(uri_to_path(&path_to_uri(&path)).unwrap(), path);
    }

    #[test]
    fn positions_use_utf16_columns() {
        let text = "show \"مرحبا\"\nshow 1\n";
        let position = offset_to_position(text, "show \"مرحبا\"".len());
        assert_eq!(position.line, 0);
        assert_eq!(position.character, 12);
        let offset = position_to_offset(text, position).unwrap();
        assert_eq!(offset, "show \"مرحبا\"".len());
    }

    #[test]
    fn read_message_rejects_missing_length() {
        let mut input = io::Cursor::new(b"X-Test: 1\r\n\r\n".to_vec());
        assert!(read_message(&mut input).is_err());
    }

    #[test]
    fn read_message_reads_framed_body() {
        let mut input = io::Cursor::new(b"Content-Length: 2\r\n\r\n{}".to_vec());
        assert_eq!(read_message(&mut input).unwrap().unwrap(), b"{}");
    }
}
