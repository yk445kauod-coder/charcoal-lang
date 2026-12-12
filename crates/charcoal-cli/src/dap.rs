//! Minimal Debug Adapter Protocol server for the CharCoal VM.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use charcoal_engine::Project;
use charcoal_runtime::compile_source;
use charcoal_vm::{Host, Vm};
use serde_json::{Value, json};

use crate::debug::LineMap;

const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;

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

pub fn run_stdio() -> i32 {
    let out = DapOut::new();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        while let Ok(Some(message)) = read_message(&mut reader) {
            if tx.send(message).is_err() {
                break;
            }
        }
    });

    let mut breakpoints: BTreeMap<PathBuf, BTreeSet<u32>> = BTreeMap::new();
    let mut program = None;
    let mut stop_on_entry = false;
    while let Ok(message) = rx.recv() {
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
                        "supportsSetVariable": false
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
                let lines = arguments
                    .get("breakpoints")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|item| item.get("line").and_then(Value::as_u64))
                            .map(|line| line as u32)
                            .collect::<BTreeSet<_>>()
                    })
                    .unwrap_or_default();
                if let Some(source) = source {
                    breakpoints.insert(source, lines);
                }
                let verified: Vec<_> = breakpoints
                    .values()
                    .flatten()
                    .map(|line| json!({ "line": line, "verified": true }))
                    .collect();
                out.response(request_seq, command, json!({ "breakpoints": verified }));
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
    breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>,
    stop_on_entry: bool,
    rx: Receiver<Value>,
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
    let mut vm = Vm::new(module, Box::new(DapHost { out: out.clone() }));
    let mut stepping = stop_on_entry;
    let mut last_line = None;
    let hook_out = out.clone();
    let hook = Box::new(move |vm: &mut Vm, _function: u32, line: u32| {
        let (file, mapped_line) = map.locate(line);
        if mapped_line == 0 {
            last_line = Some((file, mapped_line));
            return true;
        }
        let location = (file.clone(), mapped_line);
        let same_line = last_line.as_ref() == Some(&location);
        let break_here = breakpoints.iter().any(|(path, lines)| {
            lines.contains(&mapped_line)
                && (Path::new(&file) == path.as_path() || path.ends_with(&file))
        });
        if !(stepping && !same_line) && !(break_here && !same_line) {
            last_line = Some(location);
            return true;
        }
        stepping = false;
        last_line = Some(location);
        hook_out.event(
            "stopped",
            json!({
                "reason": if break_here { "breakpoint" } else { "step" },
                "threadId": 1,
                "allThreadsStopped": true
            }),
        );
        loop {
            let Ok(request) = rx.recv() else {
                return false;
            };
            let Some(command) = request.get("command").and_then(Value::as_str) else {
                continue;
            };
            let request_seq = request.get("seq").and_then(Value::as_i64).unwrap_or(0);
            match command {
                "continue" => {
                    hook_out.response(request_seq, command, json!({ "allThreadsContinued": true }));
                    return true;
                }
                "next" | "stepIn" | "stepOut" => {
                    stepping = true;
                    hook_out.response(request_seq, command, json!({}));
                    return true;
                }
                "threads" => hook_out.response(
                    request_seq,
                    command,
                    json!({ "threads": [{ "id": 1, "name": "main" }] }),
                ),
                "stackTrace" => {
                    let frames = vm
                        .backtrace()
                        .iter()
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
                    match vm
                        .globals_snapshot()
                        .into_iter()
                        .find(|(name, _)| name == expression)
                    {
                        Some((_, value)) => hook_out.response(
                            request_seq,
                            command,
                            json!({ "result": value, "variablesReference": 0 }),
                        ),
                        None => hook_out.error(request_seq, command, "unknown expression"),
                    }
                }
                "variables" => {
                    let reference = request
                        .pointer("/arguments/variablesReference")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let variables: Vec<_> = if reference == 1 {
                        vm.locals_snapshot()
                            .into_iter()
                            .map(|(index, value)| {
                                json!({ "name": format!("local_{index}"), "value": value, "variablesReference": 0 })
                            })
                            .collect()
                    } else if reference == 2 {
                        vm.globals_snapshot()
                            .into_iter()
                            .map(|(name, value)| {
                                json!({ "name": name, "value": value, "variablesReference": 0 })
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
        Err(error) if error.code == "CHC303" => 0,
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

fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Value>> {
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
    let message = serde_json::from_slice(&body)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(Some(message))
}
