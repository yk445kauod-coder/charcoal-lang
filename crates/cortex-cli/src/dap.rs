//! Minimal Debug Adapter Protocol server for the Cortex VM.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use cortex_engine::Project;
use cortex_runtime::{RunOptions, compile_source, new_vm};
use cortex_vm::{Host, Vm};
use serde_json::{Value, json};

use crate::debug::LineMap;
use crate::eval::{evaluate_condition, evaluate_display, evaluate_text, parse_expression};

const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
struct Breakpoint {
    line: u32,
    condition: Option<String>,
    hit_condition: Option<String>,
    log_message: Option<String>,
    hits: u64,
    verified: bool,
    message: Option<String>,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    None,
    In,
    Over { depth: usize },
    Out { depth: usize },
}

fn path_matches(file: &str, path: &Path) -> bool {
    let file_path = Path::new(file);
    if file_path == path || path.ends_with(file_path) {
        return true;
    }
    match (file_path.canonicalize(), path.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn hit_condition_met(condition: &str, hits: u64) -> Result<bool, String> {
    let condition = condition.trim();
    let (operator, value) = if let Some(value) = condition.strip_prefix(">=") {
        (">=", value)
    } else if let Some(value) = condition.strip_prefix("<=") {
        ("<=", value)
    } else if let Some(value) = condition.strip_prefix('>') {
        (">", value)
    } else if let Some(value) = condition.strip_prefix('<') {
        ("<", value)
    } else if let Some(value) = condition.strip_prefix('%') {
        ("%", value)
    } else {
        ("=", condition)
    };
    let value = value
        .trim()
        .parse::<u64>()
        .map_err(|_| format!("invalid hit condition '{condition}'"))?;
    if operator == "%" && value == 0 {
        return Err(format!("invalid hit condition '{condition}'"));
    }
    Ok(match operator {
        ">=" => hits >= value,
        "<=" => hits <= value,
        ">" => hits > value,
        "<" => hits < value,
        "%" => value != 0 && hits.is_multiple_of(value),
        _ => hits == value,
    })
}

#[derive(Clone)]
struct DapOut {
    writer: Arc<Mutex<BufWriter<io::Stdout>>>,
    seq: Arc<Mutex<i64>>,
}

impl DapOut {
    fn new() -> Self {
        Self {
            writer: Arc::new(Mutex::new(BufWriter::new(io::stdout()))),
            seq: Arc::new(Mutex::new(1)),
        }
    }

    fn send(&self, mut message: Value) {
        let seq = {
            let mut seq = self.seq.lock().unwrap();
            let value = *seq;
            *seq += 1;
            value
        };
        message["seq"] = json!(seq);
        let Ok(body) = serde_json::to_vec(&message) else {
            return;
        };
        if let Ok(mut writer) = self.writer.lock() {
            let _ = write!(writer, "Content-Length: {}\r\n\r\n", body.len());
            let _ = writer.write_all(&body);
            let _ = writer.flush();
        }
    }

    fn response(&self, request_seq: i64, command: &str, body: Value) {
        self.send(json!({
            "type": "response",
            "request_seq": request_seq,
            "success": true,
            "command": command,
            "body": body
        }));
    }

    fn error(&self, request_seq: i64, command: &str, message: &str) {
        self.send(json!({
            "type": "response",
            "request_seq": request_seq,
            "success": false,
            "command": command,
            "message": message
        }));
    }

    fn event(&self, event: &str, body: Value) {
        self.send(json!({ "type": "event", "event": event, "body": body }));
    }
}

struct DapHost {
    out: DapOut,
}

impl Host for DapHost {
    fn write(&mut self, text: &str) {
        self.out
            .event("output", json!({ "category": "stdout", "output": text }));
    }

    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

enum ReaderEvent {
    Message(Value),
    ParseError(String),
}

pub fn run_stdio() -> i32 {
    let out = DapOut::new();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        loop {
            match read_message(&mut reader) {
                Ok(Some(body)) => {
                    let event = match serde_json::from_slice(&body) {
                        Ok(message) => ReaderEvent::Message(message),
                        Err(error) => ReaderEvent::ParseError(error.to_string()),
                    };
                    if tx.send(event).is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    eprintln!("cortex-dap: {error}");
                    break;
                }
            }
        }
    });

    let mut breakpoints: BTreeMap<PathBuf, Vec<Breakpoint>> = BTreeMap::new();
    let mut program = None;
    let mut stop_on_entry = false;
    while let Ok(event) = rx.recv() {
        let message = match event {
            ReaderEvent::Message(message) => message,
            ReaderEvent::ParseError(error) => {
                out.error(0, "", &format!("Parse error: {error}"));
                continue;
            }
        };
        let Some(command) = message.get("command").and_then(Value::as_str) else {
            continue;
        };
        let request_seq = message.get("seq").and_then(Value::as_i64).unwrap_or(0);
        let arguments = message.get("arguments").cloned().unwrap_or(Value::Null);
        match command {
            "initialize" => {
                out.response(
                    request_seq,
                    command,
                    json!({
                        "supportsConfigurationDoneRequest": true,
                        "supportsTerminateRequest": true,
                        "supportsSetVariable": true,
                        "supportsConditionalBreakpoints": true,
                        "supportsHitConditionalBreakpoints": true,
                        "supportsLogPoints": true,
                        "supportsEvaluateForHovers": true,
                        "supportsPauseRequest": true
                    }),
                );
                out.event("initialized", json!({}));
            }
            "launch" => {
                program = arguments
                    .get("program")
                    .and_then(Value::as_str)
                    .map(PathBuf::from);
                stop_on_entry = arguments
                    .get("stopOnEntry")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if program.is_none() {
                    out.error(request_seq, command, "launch requires a program path");
                } else {
                    out.response(request_seq, command, json!({}));
                }
            }
            "setBreakpoints" => {
                let source = arguments
                    .pointer("/source/path")
                    .and_then(Value::as_str)
                    .map(PathBuf::from);
                let requested = arguments
                    .get("breakpoints")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut list = Vec::new();
                for item in requested {
                    let Some(line) = item.get("line").and_then(Value::as_u64) else {
                        continue;
                    };
                    let condition = item
                        .get("condition")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|text| !text.is_empty())
                        .map(str::to_string);
                    let hit_condition = item
                        .get("hitCondition")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|text| !text.is_empty())
                        .map(str::to_string);
                    let log_message = item
                        .get("logMessage")
                        .and_then(Value::as_str)
                        .filter(|text| !text.is_empty())
                        .map(str::to_string);
                    let mut message = None;
                    let mut verified = line > 0;
                    if verified
                        && let Some(condition) = &condition
                        && let Err(error) = parse_expression(condition)
                    {
                        verified = false;
                        message = Some(error.to_string());
                    }
                    if verified
                        && let Some(hit_condition) = &hit_condition
                        && let Err(error) = hit_condition_met(hit_condition, 0)
                    {
                        verified = false;
                        message = Some(error);
                    }
                    list.push(Breakpoint {
                        line: line as u32,
                        condition,
                        hit_condition,
                        log_message,
                        hits: 0,
                        verified,
                        message,
                    });
                }
                if let Some(source) = source {
                    breakpoints.insert(source, list.clone());
                }
                let response: Vec<_> = list
                    .iter()
                    .map(|breakpoint| {
                        let mut item = json!({
                            "line": breakpoint.line,
                            "verified": breakpoint.verified
                        });
                        if let Some(message) = &breakpoint.message {
                            item["message"] = json!(message);
                        }
                        item
                    })
                    .collect();
                out.response(request_seq, command, json!({ "breakpoints": response }));
            }
            "configurationDone" => {
                out.response(request_seq, command, json!({}));
                let code = run_debuggee(
                    program.clone(),
                    breakpoints.clone(),
                    stop_on_entry,
                    rx,
                    out.clone(),
                );
                out.event("terminated", json!({}));
                out.event("exited", json!({ "exitCode": code }));
                return code;
            }
            "threads" => {
                out.response(
                    request_seq,
                    command,
                    json!({ "threads": [{ "id": 1, "name": "main" }] }),
                );
            }
            "disconnect" | "terminate" => {
                out.response(request_seq, command, json!({}));
                out.event("terminated", json!({}));
                out.event("exited", json!({ "exitCode": 0 }));
                return 0;
            }
            _ => out.error(request_seq, command, "unsupported request"),
        }
    }
    0
}

fn run_debuggee(
    program: Option<PathBuf>,
    mut breakpoints: BTreeMap<PathBuf, Vec<Breakpoint>>,
    stop_on_entry: bool,
    rx: Receiver<ReaderEvent>,
    out: DapOut,
) -> i32 {
    let Some(path) = program else {
        out.event(
            "output",
            json!({ "category": "stderr", "output": "no program to debug\n" }),
        );
        return 1;
    };
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            out.event(
                "output",
                json!({ "category": "stderr", "output": format!("{}: {error}\n", path.display()) }),
            );
            return 1;
        }
    };
    let name = path.display().to_string();
    let (code, map, _entry_file) = match Project::open(&path) {
        Ok(project) => {
            let label = project.relative(&path).display().to_string();
            match project.expand_source(&source, &label) {
                Ok(expanded) => {
                    let code = expanded.source.clone();
                    (
                        code,
                        LineMap::Project {
                            expanded,
                            root: project.root().to_path_buf(),
                        },
                        label,
                    )
                }
                Err(error) => {
                    out.event(
                        "output",
                        json!({ "category": "stderr", "output": format!("{error}\n") }),
                    );
                    return 1;
                }
            }
        }
        Err(_) => (
            source.clone(),
            LineMap::Identity {
                file: name.clone(),
                source,
            },
            name.clone(),
        ),
    };
    let module = match compile_source(&code, &name) {
        Ok(module) => module,
        Err(diagnostics) => {
            let text = diagnostics
                .iter()
                .map(|diagnostic| format!("{}: {}\n", diagnostic.code, diagnostic.message_en))
                .collect::<String>();
            out.event("output", json!({ "category": "stderr", "output": text }));
            return 1;
        }
    };
    let mut vm = new_vm(module, Box::new(DapHost { out: out.clone() }));
    let limits = RunOptions::from_env();
    vm.set_memory_limit(limits.max_heap_bytes);
    vm.set_deadline(limits.timeout.map(|timeout| Instant::now() + timeout));
    let mut step = if stop_on_entry { Step::In } else { Step::None };
    let mut first_stop = stop_on_entry;
    let mut last_line = None;
    let mut ticks = 0u64;
    let mut pause_requested = false;
    let hook_out = out.clone();
    let hook = Box::new(move |vm: &mut Vm, _function: u32, line: u32| {
        ticks += 1;
        if ticks.is_multiple_of(128) {
            while let Ok(event) = rx.try_recv() {
                let request = match event {
                    ReaderEvent::Message(request) => request,
                    ReaderEvent::ParseError(error) => {
                        hook_out.error(0, "", &format!("Parse error: {error}"));
                        continue;
                    }
                };
                let Some(command) = request.get("command").and_then(Value::as_str) else {
                    continue;
                };
                let request_seq = request.get("seq").and_then(Value::as_i64).unwrap_or(0);
                match command {
                    "pause" => {
                        pause_requested = true;
                        hook_out.response(request_seq, command, json!({}));
                    }
                    "disconnect" | "terminate" => {
                        hook_out.response(request_seq, command, json!({}));
                        return false;
                    }
                    "threads" => hook_out.response(
                        request_seq,
                        command,
                        json!({ "threads": [{ "id": 1, "name": "main" }] }),
                    ),
                    _ => hook_out.error(request_seq, command, "program is running"),
                }
            }
        }
        let (file, mapped_line) = map.locate(line);
        if mapped_line == 0 {
            last_line = Some((file, mapped_line));
            return true;
        }
        let location = (file.clone(), mapped_line);
        let same_line = last_line.as_ref() == Some(&location);
        let depth = vm.frame_depth();
        let step_here = match step {
            Step::None => false,
            Step::In => !same_line,
            Step::Over { depth: start } => !same_line && depth <= start,
            Step::Out { depth: start } => depth < start,
        };
        let mut breakpoint_stop = false;
        if !same_line {
            for (path, list) in breakpoints.iter_mut() {
                if !path_matches(&file, path.as_path()) {
                    continue;
                }
                for breakpoint in list.iter_mut() {
                    if !breakpoint.verified || breakpoint.line != mapped_line {
                        continue;
                    }
                    breakpoint.hits += 1;
                    if let Some(condition) = &breakpoint.condition {
                        let result = parse_expression(condition)
                            .and_then(|expression| evaluate_condition(vm, &expression));
                        match result {
                            Ok(true) => {}
                            Ok(false) => continue,
                            Err(error) => {
                                hook_out.event(
                                    "output",
                                    json!({
                                        "category": "console",
                                        "output": format!("breakpoint condition failed: {error}\n")
                                    }),
                                );
                                continue;
                            }
                        }
                    }
                    if let Some(hit_condition) = &breakpoint.hit_condition {
                        match hit_condition_met(hit_condition, breakpoint.hits) {
                            Ok(true) => {}
                            Ok(false) => continue,
                            Err(error) => {
                                hook_out.event(
                                    "output",
                                    json!({
                                        "category": "console",
                                        "output": format!("breakpoint hit condition failed: {error}\n")
                                    }),
                                );
                                continue;
                            }
                        }
                    }
                    if let Some(log_message) = &breakpoint.log_message {
                        let text = expand_log_message(vm, log_message);
                        hook_out.event(
                            "output",
                            json!({ "category": "console", "output": format!("{text}\n") }),
                        );
                        continue;
                    }
                    breakpoint_stop = true;
                }
            }
        }
        let reason = if pause_requested {
            Some("pause")
        } else if breakpoint_stop {
            Some("breakpoint")
        } else if step_here {
            Some(if first_stop { "entry" } else { "step" })
        } else {
            None
        };
        let Some(reason) = reason else {
            last_line = Some(location);
            return true;
        };
        pause_requested = false;
        step = Step::None;
        first_stop = false;
        last_line = Some(location);
        hook_out.event(
            "stopped",
            json!({
                "reason": reason,
                "threadId": 1,
                "allThreadsStopped": true
            }),
        );
        loop {
            let Ok(event) = rx.recv() else {
                return false;
            };
            let request = match event {
                ReaderEvent::Message(request) => request,
                ReaderEvent::ParseError(error) => {
                    hook_out.error(0, "", &format!("Parse error: {error}"));
                    continue;
                }
            };
            let Some(command) = request.get("command").and_then(Value::as_str) else {
                continue;
            };
            let request_seq = request.get("seq").and_then(Value::as_i64).unwrap_or(0);
            match command {
                "continue" => {
                    step = Step::None;
                    hook_out.response(request_seq, command, json!({ "allThreadsContinued": true }));
                    return true;
                }
                "next" => {
                    step = Step::Over {
                        depth: vm.frame_depth(),
                    };
                    hook_out.response(request_seq, command, json!({}));
                    return true;
                }
                "stepIn" => {
                    step = Step::In;
                    hook_out.response(request_seq, command, json!({}));
                    return true;
                }
                "stepOut" => {
                    let depth = vm.frame_depth();
                    step = if depth <= 1 {
                        Step::None
                    } else {
                        Step::Out { depth }
                    };
                    hook_out.response(request_seq, command, json!({}));
                    return true;
                }
                "pause" => hook_out.response(request_seq, command, json!({})),
                "threads" => hook_out.response(
                    request_seq,
                    command,
                    json!({ "threads": [{ "id": 1, "name": "main" }] }),
                ),
                "stackTrace" => {
                    let frames = vm
                        .backtrace()
                        .iter()
                        .rev()
                        .enumerate()
                        .map(|(index, name)| {
                            json!({
                                "id": index,
                                "name": name,
                                "line": if index == 0 { mapped_line } else { 1 },
                                "column": 1,
                                "source": { "name": file, "path": file }
                            })
                        })
                        .collect::<Vec<_>>();
                    hook_out.response(
                        request_seq,
                        command,
                        json!({ "stackFrames": frames, "totalFrames": frames.len() }),
                    );
                }
                "scopes" => hook_out.response(
                    request_seq,
                    command,
                    json!({
                        "scopes": [
                            { "name": "Locals", "variablesReference": 1, "expensive": false },
                            { "name": "Globals", "variablesReference": 2, "expensive": false }
                        ]
                    }),
                ),
                "evaluate" => {
                    let expression = request
                        .pointer("/arguments/expression")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    match evaluate_display(vm, expression) {
                        Ok((result, kind)) => hook_out.response(
                            request_seq,
                            command,
                            json!({
                                "result": result,
                                "type": kind,
                                "variablesReference": 0
                            }),
                        ),
                        Err(error) => hook_out.error(request_seq, command, &error.to_string()),
                    }
                }
                "setVariable" => {
                    let reference = request
                        .pointer("/arguments/variablesReference")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let name = request
                        .pointer("/arguments/name")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let value_text = request
                        .pointer("/arguments/value")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let result = evaluate_text(vm, value_text).and_then(|value| {
                        let changed = if reference == 2 {
                            vm.set_global_value(name, value)
                        } else if reference == 1 {
                            parse_local_slot(name)
                                .is_some_and(|index| vm.set_local_value(index, value))
                        } else {
                            false
                        };
                        if changed {
                            Ok(value)
                        } else {
                            Err(crate::eval::EvalError {
                                message: format!("cannot set '{name}'"),
                            })
                        }
                    });
                    match result {
                        Ok(value) => hook_out.response(
                            request_seq,
                            command,
                            json!({
                                "value": vm.value_to_string(value),
                                "type": vm.type_name(value),
                                "variablesReference": 0
                            }),
                        ),
                        Err(error) => hook_out.error(request_seq, command, &error.to_string()),
                    }
                }
                "variables" => {
                    let reference = request
                        .pointer("/arguments/variablesReference")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let variables: Vec<_> = if reference == 1 {
                        vm.locals_values_snapshot()
                            .into_iter()
                            .map(|(index, value)| {
                                json!({
                                    "name": format!("local_{index}"),
                                    "value": vm.value_to_string(value),
                                    "type": vm.type_name(value),
                                    "variablesReference": 0
                                })
                            })
                            .collect()
                    } else if reference == 2 {
                        vm.globals_values_snapshot()
                            .into_iter()
                            .map(|(name, value)| {
                                json!({
                                    "name": name,
                                    "value": vm.value_to_string(value),
                                    "type": vm.type_name(value),
                                    "variablesReference": 0
                                })
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    hook_out.response(request_seq, command, json!({ "variables": variables }));
                }
                "disconnect" | "terminate" => {
                    hook_out.response(request_seq, command, json!({}));
                    return false;
                }
                _ => hook_out.error(request_seq, command, "unsupported request while stopped"),
            }
        }
    });
    vm.set_debug_hook(hook);
    match vm.run() {
        Ok(_) => 0,
        Err(error) if error.code == "CTX303" => 0,
        Err(error) => {
            out.event(
                "output",
                json!({
                    "category": "stderr",
                    "output": format!("{}: {} (line {})\n", error.code, error.message_en, error.line)
                }),
            );
            1
        }
    }
}

fn expand_log_message(vm: &mut Vm, message: &str) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let expression = &after[..close];
        match evaluate_display(vm, expression) {
            Ok((value, _)) => out.push_str(&value),
            Err(_) => {
                out.push('{');
                out.push_str(expression);
                out.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

fn parse_local_slot(name: &str) -> Option<usize> {
    name.strip_prefix("local_")
        .or_else(|| name.strip_prefix('$'))
        .or_else(|| name.strip_prefix('#'))
        .and_then(|text| text.parse().ok())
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
