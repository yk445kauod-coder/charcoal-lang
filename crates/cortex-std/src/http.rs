//! Minimal blocking HTTP/1.1 server. A Cortex handler receives a request dict
//! and returns a body string or a response dict:
//!
//! `{ "status": 200, "headers": {"Content-Type": "text/plain"}, "body": "..." }`

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

use crate::{text_arg, type_error};

const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

fn int_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

fn string(vm: &mut Vm, text: impl Into<String>) -> Value {
    vm.alloc_string(text.into())
}

fn dict(vm: &mut Vm, entries: Vec<(&str, Value)>) -> Value {
    let entries = entries
        .into_iter()
        .map(|(key, value)| (string(vm, key), value))
        .collect();
    vm.alloc_object_value(Object::Dict(DictValue::new(entries)))
}

fn text_value(vm: &Vm, value: Value) -> Option<String> {
    match value {
        Value::Obj(id) => match vm.heap_get(id) {
            Object::Str(text) => Some(text.clone()),
            _ => None,
        },
        _ => None,
    }
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

enum ReadOutcome {
    Request(Request),
    BadRequest,
    HeadersTooLarge,
    BodyTooLarge,
    LengthRequired,
}

fn origin_form(target: &str) -> &str {
    let rest = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("https://"));
    match rest {
        Some(rest) => rest.find('/').map_or("/", |index| &rest[index..]),
        None => target,
    }
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<ReadOutcome> {
    let mut buffer = Vec::with_capacity(4096);
    let header_end = loop {
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        if buffer.len() > MAX_HEADER_BYTES {
            return Ok(ReadOutcome::HeadersTooLarge);
        }
        let mut chunk = [0u8; 4096];
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Ok(ReadOutcome::BadRequest);
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    if header_end > MAX_HEADER_BYTES {
        return Ok(ReadOutcome::HeadersTooLarge);
    }
    let header = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = header.split("\r\n");
    let Some(request_line) = lines.next() else {
        return Ok(ReadOutcome::BadRequest);
    };
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_ascii_uppercase();
    let target = parts.next().unwrap_or_default();
    let version = parts.next().unwrap_or_default();
    if method.is_empty() || target.is_empty() || !version.starts_with("HTTP/") {
        return Ok(ReadOutcome::BadRequest);
    }
    let target = origin_form(target);
    let (path, query) = target
        .split_once('?')
        .map_or((target, ""), |(path, query)| (path, query));
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Ok(ReadOutcome::BadRequest);
        };
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    let content_lengths: Vec<_> = headers
        .iter()
        .filter(|(name, _)| name == "content-length")
        .map(|(_, value)| value)
        .collect();
    if headers.iter().any(|(name, _)| name == "transfer-encoding") {
        return Ok(ReadOutcome::LengthRequired);
    }
    if content_lengths.len() > 1 {
        return Ok(ReadOutcome::BadRequest);
    }
    let content_length = match content_lengths.first() {
        Some(value) => match value.parse::<usize>() {
            Ok(length) => length,
            Err(_) => return Ok(ReadOutcome::BadRequest),
        },
        None => 0,
    };
    if content_length > MAX_BODY_BYTES {
        return Ok(ReadOutcome::BodyTooLarge);
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < content_length {
        let mut chunk = [0u8; 4096];
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length);
    Ok(ReadOutcome::Request(Request {
        method,
        path: path.to_string(),
        query: query.to_string(),
        headers,
        body,
    }))
}

fn base64_bytes(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let value = (first << 16) | (second << 8) | third;
        output.push(ALPHABET[((value >> 18) & 63) as usize] as char);
        output.push(ALPHABET[((value >> 12) & 63) as usize] as char);
        output.push(if chunk.len() > 1 {
            ALPHABET[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            ALPHABET[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    output
}

fn request_value(vm: &mut Vm, request: &Request, request_id: &str) -> Value {
    let headers = request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect::<Vec<_>>();
    let header_dict = {
        let entries = headers
            .into_iter()
            .map(|(name, value)| (string(vm, name), string(vm, value)))
            .collect();
        vm.alloc_object_value(Object::Dict(DictValue::new(entries)))
    };
    let body = string(vm, String::from_utf8_lossy(&request.body).to_string());
    let body_bytes = if request.body.len() <= 1_000_000 {
        vm.alloc_object_value(Object::List(
            request
                .body
                .iter()
                .map(|byte| Value::Int(*byte as i64))
                .collect(),
        ))
    } else {
        Value::Null
    };
    let body_base64 = string(vm, base64_bytes(&request.body));
    let method = string(vm, request.method.clone());
    let path = string(vm, request.path.clone());
    let query = string(vm, request.query.clone());
    let id = string(vm, request_id.to_string());
    dict(
        vm,
        vec![
            ("id", id),
            ("method", method),
            ("path", path),
            ("query", query),
            ("headers", header_dict),
            ("body", body),
            ("body_bytes", body_bytes),
            ("body_base64", body_base64),
        ],
    )
}

type ResponseParts = (u16, Vec<(String, String)>, String);

fn response_parts(vm: &mut Vm, value: Value) -> Result<ResponseParts, RuntimeError> {
    match value {
        Value::Null => Ok((200, Vec::new(), String::new())),
        Value::Obj(id) => match vm.heap_get(id).clone() {
            Object::Str(body) => Ok((200, Vec::new(), body)),
            Object::Dict(entries) => {
                let find = |name: &str| {
                    entries.iter().find_map(|(key, value)| {
                        (text_value(vm, *key).as_deref() == Some(name)).then_some(*value)
                    })
                };
                let status = match find("status") {
                    Some(Value::Int(status)) if (100..=599).contains(&status) => status as u16,
                    Some(_) => return Err(type_error(vm, "HTTP status must be an integer")),
                    None => 200,
                };
                let body = find("body")
                    .and_then(|value| text_value(vm, value))
                    .unwrap_or_default();
                let mut headers = Vec::new();
                if let Some(Value::Obj(header_id)) = find("headers")
                    && let Object::Dict(header_entries) = vm.heap_get(header_id)
                {
                    for (key, value) in header_entries.iter() {
                        if let (Some(name), Some(value)) =
                            (text_value(vm, *key), text_value(vm, *value))
                        {
                            headers.push((name, value));
                        }
                    }
                }
                Ok((status, headers, body))
            }
            _ => Err(type_error(
                vm,
                "HTTP handler must return a string, a response dict, or null",
            )),
        },
        _ => Err(type_error(
            vm,
            "HTTP handler must return a string, a response dict, or null",
        )),
    }
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    headers: &[(String, String)],
    body: &str,
    include_body: bool,
) -> std::io::Result<()> {
    stream.write_all(&response_bytes(status, headers, body, include_body))
}

fn response_bytes(
    status: u16,
    headers: &[(String, String)],
    body: &str,
    include_body: bool,
) -> Vec<u8> {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        _ => "Status",
    };
    let mut response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    let mut has_type = false;
    for (name, value) in headers {
        if name.contains(['\r', '\n']) || value.contains(['\r', '\n']) {
            continue;
        }
        if name.eq_ignore_ascii_case("content-type") {
            has_type = true;
        }
        response.push_str(name);
        response.push_str(": ");
        response.push_str(value);
        response.push_str("\r\n");
    }
    if !has_type {
        response.push_str("Content-Type: text/plain; charset=utf-8\r\n");
    }
    response.push_str("\r\n");
    if include_body {
        response.push_str(body);
    }
    response.into_bytes()
}

/// `http_listen(bind, handler[, on_error][, max_requests])`
///
/// Blocks while serving connections. `handler(request)` receives a dict with
/// `method`, `path`, `query`, `headers` and `body`, and returns a string or a
/// response dict. A handler error produces a 500 and the server keeps serving;
/// `on_error(message)` is called when supplied. `max_requests` is useful for
/// tests; `0` means unlimited.
pub fn listen(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let bind = text_arg(vm, args, 0, "http_listen")?;
    let handler = *args.get(1).ok_or_else(|| {
        vm.runtime_error(
            "CTX302",
            "http_listen expects a handler",
            "http_listen يحتاج معالجًا",
        )
    })?;
    let mut on_error = None;
    let mut max_requests = 0usize;
    match args.get(2) {
        Some(Value::Int(value)) => max_requests = (*value).max(0) as usize,
        Some(Value::Null) | None => {
            if args.get(3).is_some() {
                max_requests = int_arg(vm, args, 3, "http_listen")?.max(0) as usize;
            }
        }
        Some(value) => {
            on_error = Some(*value);
            if args.get(3).is_some() {
                max_requests = int_arg(vm, args, 3, "http_listen")?.max(0) as usize;
            }
        }
    }
    let listener = TcpListener::bind(&bind).map_err(|error| {
        vm.runtime_error(
            "CTX302",
            format!("http_listen could not bind {bind}: {error}"),
            "تعذر بدء خادم HTTP",
        )
    })?;
    if let Ok(address) = listener.local_addr()
        && !address.ip().is_loopback()
    {
        eprintln!(
            "http_listen: binding {bind} exposes this handler to the network (no authentication)"
        );
    }
    // A server is long-running by design: the default batch limit does not
    // apply, but an explicit --timeout still stops it at the deadline.
    vm.clear_default_deadline();
    let _ = listener.set_nonblocking(true);
    let mut served = 0usize;
    let mut request_number = 0u64;
    loop {
        if vm.deadline_expired() {
            return Err(vm.timeout_error());
        }
        let mut stream = match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                stream
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            Err(_) => continue,
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
        let request = match read_request(&mut stream) {
            Ok(ReadOutcome::Request(request)) => request,
            Ok(ReadOutcome::BadRequest) => {
                let _ = write_response(&mut stream, 400, &[], "bad request", true);
                served += 1;
                if max_requests > 0 && served >= max_requests {
                    break;
                }
                continue;
            }
            Ok(ReadOutcome::HeadersTooLarge) => {
                let _ = write_response(
                    &mut stream,
                    431,
                    &[],
                    "request headers exceed the 64 KiB limit",
                    true,
                );
                served += 1;
                if max_requests > 0 && served >= max_requests {
                    break;
                }
                continue;
            }
            Ok(ReadOutcome::BodyTooLarge) => {
                let _ = write_response(
                    &mut stream,
                    413,
                    &[],
                    "request body exceeds the 8 MiB limit",
                    true,
                );
                served += 1;
                if max_requests > 0 && served >= max_requests {
                    break;
                }
                continue;
            }
            Ok(ReadOutcome::LengthRequired) => {
                let _ = write_response(
                    &mut stream,
                    411,
                    &[],
                    "chunked requests need an explicit Content-Length",
                    true,
                );
                served += 1;
                if max_requests > 0 && served >= max_requests {
                    break;
                }
                continue;
            }
            Err(_) => continue,
        };
        request_number += 1;
        let request_id = format!("{}-{}", std::process::id(), request_number);
        let value = request_value(vm, &request, &request_id);
        let result = vm.call_value(handler, vec![value]);
        let (status, headers, body) = match result.and_then(|value| response_parts(vm, value)) {
            Ok(parts) => parts,
            Err(error) => {
                let headers = vec![("X-Request-Id".to_string(), request_id.clone())];
                let _ = write_response(
                    &mut stream,
                    500,
                    &headers,
                    &format!("internal server error (request {request_id})"),
                    true,
                );
                if let Some(log) = on_error {
                    let message = string(vm, format!("{request_id}: {error}"));
                    let _ = vm.call_value(log, vec![message]);
                } else {
                    eprintln!("http_listen[{request_id}]: handler failed: {error}");
                }
                served += 1;
                if max_requests > 0 && served >= max_requests {
                    break;
                }
                continue;
            }
        };
        let _ = write_response(
            &mut stream,
            status,
            &headers,
            &body,
            request.method != "HEAD",
        );
        served += 1;
        if max_requests > 0 && served >= max_requests {
            break;
        }
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::{origin_form, response_bytes};

    #[test]
    fn absolute_form_targets_become_origin_form() {
        assert_eq!(origin_form("http://example.com/a?b=1"), "/a?b=1");
        assert_eq!(origin_form("https://example.com"), "/");
        assert_eq!(origin_form("/a?b=1"), "/a?b=1");
    }

    #[test]
    fn head_responses_keep_content_length_but_omit_the_body() {
        let response = response_bytes(200, &[], "hello", false);
        let text = String::from_utf8(response).unwrap();
        assert!(text.contains("Content-Length: 5\r\n"));
        assert!(text.ends_with("\r\n\r\n"));
    }
}
