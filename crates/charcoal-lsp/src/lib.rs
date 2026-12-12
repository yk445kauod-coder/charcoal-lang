#![forbid(unsafe_code)]

use std::collections::{BTreeSet, HashMap};
use std::io::{self, BufRead, Write};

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
                        "definitionProvider": true
                    },
                    "serverInfo": {
                        "name": "charcoal-lsp",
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
        match find_definition(text, &word) {
            Some((start, end)) => json!({
                "uri": uri,
                "range": range_for_span(text, start, end)
            }),
            None => Value::Null,
        }
    }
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
                eprintln!("charcoal-lsp: {error}");
                return 1;
            }
        };
        let Ok(message) = serde_json::from_slice::<Value>(&body) else {
            continue;
        };
        let exit = message.get("method").and_then(Value::as_str) == Some("exit");
        for response in server.handle(&message) {
            if let Err(error) = write_message(&mut writer, &response) {
                eprintln!("charcoal-lsp: {error}");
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
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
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
    let diagnostics = match charcoal_runtime::compile_source(text, "<lsp>") {
        Ok(_) => Vec::new(),
        Err(items) => items
            .iter()
            .map(|diagnostic| {
                json!({
                    "range": range_for_span(text, diagnostic.span.start as usize, diagnostic.span.end as usize),
                    "severity": match diagnostic.severity {
                        charcoal_syntax::Severity::Error => 1,
                        charcoal_syntax::Severity::Warning => 2,
                    },
                    "code": diagnostic.code,
                    "source": "charcoal",
                    "message": format!("{}\n{}", diagnostic.message_en, diagnostic.message_ar)
                })
            })
            .collect(),
    };
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": { "uri": uri, "diagnostics": diagnostics }
    })
}

fn pointer_str<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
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
        server.handle(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": { "uri": "file:///test.coal", "text": text }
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
                "textDocument": { "uri": "file:///test.coal" },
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
    fn definition_finds_function() {
        let mut server = Server::new();
        let source = "func greet name {\n  return name\n}\ngreet(\"Ali\")\n";
        open(&mut server, source);
        let response = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": "file:///test.coal" },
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
                "textDocument": { "uri": "file:///test.coal" },
                "position": { "line": 1, "character": 6 }
            }
        }));
        assert_eq!(response[0]["result"]["range"]["start"]["line"], 0);
        assert_eq!(response[0]["result"]["range"]["start"]["character"], 4);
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
