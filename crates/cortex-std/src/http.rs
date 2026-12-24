//! Minimal blocking HTTP/1.1 server. A Cortex handler receives a request dict
//! and returns a body string or a response dict:
//!
//! `{ "status": 200, "headers": {"Content-Type": "text/plain"}, "body": "..." }`

use std::io::{BufReader, Cursor, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use cortex_vm::{DictValue, Object, RuntimeError, Value, Vm};

use crate::{text_arg, type_error};

const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// Reads from a socket while treating `deadline` as the budget for the whole
/// response, not for each individual `read`.
struct DeadlineReader<'a> {
    stream: &'a mut TcpStream,
    deadline: Instant,
}

impl Read for DeadlineReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(std::io::Error::new(
                ErrorKind::TimedOut,
                "HTTP response exceeded the deadline",
            ));
        }
        self.stream.set_read_timeout(Some(remaining))?;
        self.stream.read(buffer)
    }
}

fn write_all_bounded(
    stream: &mut TcpStream,
    deadline: Instant,
    mut data: &[u8],
) -> Result<(), String> {
    while !data.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("HTTP request exceeded the deadline".to_string());
        }
        stream
            .set_write_timeout(Some(remaining))
            .map_err(|error| format!("could not set the write timeout: {error}"))?;
        match stream.write(data) {
            Ok(0) => return Err("could not send the request".to_string()),
            Ok(count) => data = &data[count..],
            Err(error) => return Err(format!("could not send the request: {error}")),
        }
    }
    Ok(())
}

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
    Closed,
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
            return Ok(if buffer.is_empty() {
                ReadOutcome::Closed
            } else {
                ReadOutcome::BadRequest
            });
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

fn dict_value(vm: &mut Vm, id: cortex_vm::ObjId, key: &str) -> Option<Value> {
    let key = vm.alloc_string(key.to_string());
    vm.dict_get(id, key)
}

fn tick_option(
    vm: &mut Vm,
    id: cortex_vm::ObjId,
) -> Result<Option<(Duration, Value)>, RuntimeError> {
    let Some(callback) = dict_value(vm, id, "on_tick") else {
        return Ok(None);
    };
    let interval = match dict_value(vm, id, "on_tick_ms") {
        Some(Value::Int(value)) if value > 0 => Duration::from_millis(value as u64),
        Some(_) => {
            return Err(type_error(
                vm,
                "http_listen on_tick_ms must be a positive integer",
            ));
        }
        None => Duration::from_secs(1),
    };
    Ok(Some((interval, callback)))
}

/// `http_listen(bind, handler[, on_error][, max_requests])`
///
/// Blocks while serving connections. `handler(request)` receives a dict with
/// `method`, `path`, `query`, `headers` and `body`, and returns a string or a
/// response dict. A handler error produces a 500 and the server keeps serving;
/// `on_error(message)` is called when supplied. `max_requests` is useful for
/// tests; `0` means unlimited. Binding port `0` prints `listening on <addr>`
/// to stdout so callers can learn the port the OS assigned.
pub fn listen(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    require_network(vm, "http_listen")?;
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
    let mut tick: Option<(Duration, Value)> = None;
    match args.get(2) {
        Some(Value::Int(value)) => max_requests = (*value).max(0) as usize,
        Some(Value::Null) | None => {
            if args.get(3).is_some() {
                max_requests = int_arg(vm, args, 3, "http_listen")?.max(0) as usize;
            }
        }
        Some(value) => {
            if let Value::Obj(id) = value
                && matches!(vm.heap_get(*id), Object::Dict(_))
            {
                on_error = dict_value(vm, *id, "on_error");
                if let Some(Value::Int(value)) = args.get(3) {
                    max_requests = (*value).max(0) as usize;
                }
                if let Some(Value::Int(value)) = dict_value(vm, *id, "max_requests") {
                    max_requests = value.max(0) as usize;
                }
                tick = tick_option(vm, *id)?;
            } else {
                on_error = Some(*value);
                if args.get(3).is_some() {
                    max_requests = int_arg(vm, args, 3, "http_listen")?.max(0) as usize;
                }
            }
        }
    }
    if tick.is_none()
        && let Some(Value::Obj(id)) = args.get(4)
        && matches!(vm.heap_get(*id), Object::Dict(_))
    {
        on_error = dict_value(vm, *id, "on_error").or(on_error);
        tick = tick_option(vm, *id)?;
    }
    let listener = TcpListener::bind(&bind).map_err(|error| {
        vm.runtime_error(
            "CTX302",
            format!("http_listen could not bind {bind}: {error}"),
            "تعذر بدء خادم HTTP",
        )
    })?;
    if let Ok(address) = listener.local_addr() {
        if bind.rsplit(':').next() == Some("0") {
            vm.write_output(&format!("listening on {address}\n"));
        }
        if !address.ip().is_loopback() {
            eprintln!(
                "http_listen: binding {bind} exposes this handler to the network (no authentication)"
            );
        }
    }
    // A server is long-running by design: the default batch limit does not
    // apply, but an explicit --timeout still stops it at the deadline.
    vm.clear_default_deadline();
    let _ = listener.set_nonblocking(true);
    let mut served = 0usize;
    let mut request_number = 0u64;
    let mut next_tick = tick
        .as_ref()
        .map(|(interval, _)| Instant::now() + *interval);
    loop {
        if vm.deadline_expired() {
            return Err(vm.timeout_error());
        }
        if let (Some((interval, callback)), Some(deadline)) = (&tick, next_tick)
            && Instant::now() >= deadline
        {
            let callback = *callback;
            if let Err(error) = vm.call_value(callback, Vec::new()) {
                match on_error {
                    Some(log) => {
                        let message = string(vm, format!("tick: {error}"));
                        let _ = vm.call_value(log, vec![message]);
                    }
                    None => eprintln!("http_listen[tick]: {error}"),
                }
            }
            next_tick = Some(Instant::now() + *interval);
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
        let timeout = crate::clamp_timeout(vm, Duration::from_secs(30));
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        let request = match read_request(&mut stream) {
            Ok(ReadOutcome::Request(request)) => request,
            Ok(ReadOutcome::Closed) => continue,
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

const CLIENT_MAX_BYTES: usize = 16 * 1024 * 1024;
const CLIENT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scheme {
    Http,
    Https,
}

struct ClientUrl {
    scheme: Scheme,
    host: String,
    port: u16,
    host_header: String,
    path: String,
}

struct ClientResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn parse_client_url(url: &str) -> Result<ClientUrl, String> {
    let (scheme, rest) = if let Some(rest) = url.strip_prefix("http://") {
        (Scheme::Http, rest)
    } else if let Some(rest) = url.strip_prefix("https://") {
        (Scheme::Https, rest)
    } else {
        return Err(format!("expected an http:// or https:// URL, got {url}"));
    };
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() {
        return Err("URL has no host".to_string());
    }
    if authority.contains('@') {
        return Err("userinfo in URLs is not supported".to_string());
    }
    let path = match &rest[end..] {
        "" => "/".to_string(),
        suffix if suffix.starts_with('?') => format!("/{suffix}"),
        suffix => suffix.to_string(),
    };
    if path
        .chars()
        .any(|ch| ch.is_control() || ch == ' ' || ch == '\t')
    {
        return Err("URL path contains whitespace or control characters".to_string());
    }
    let default_port = if scheme == Scheme::Https { 443 } else { 80 };
    let (host, port) = split_authority(authority, default_port)?;
    if host.chars().any(|ch| ch.is_control() || ch == ' ') {
        return Err("URL host contains whitespace or control characters".to_string());
    }
    Ok(ClientUrl {
        scheme,
        host,
        port,
        host_header: authority.to_string(),
        path,
    })
}

fn split_authority(authority: &str, default_port: u16) -> Result<(String, u16), String> {
    if let Some(rest) = authority.strip_prefix('[') {
        let end = rest
            .find(']')
            .ok_or_else(|| "unterminated IPv6 host".to_string())?;
        let host = rest[..end].to_string();
        let after = &rest[end + 1..];
        let port = if after.is_empty() {
            default_port
        } else {
            let value = after
                .strip_prefix(':')
                .ok_or_else(|| "unexpected text after the IPv6 host".to_string())?;
            parse_port(value)?
        };
        if host.is_empty() {
            return Err("URL has no host".to_string());
        }
        return Ok((host, port));
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port))
            if !host.contains(':')
                && !port.is_empty()
                && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            (host, parse_port(port)?)
        }
        _ => (authority, default_port),
    };
    if host.is_empty() {
        return Err("URL has no host".to_string());
    }
    Ok((host.to_string(), port))
}

fn parse_port(text: &str) -> Result<u16, String> {
    text.parse::<u16>()
        .map_err(|_| format!("invalid port '{text}'"))
}

fn is_http_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

fn is_reserved_request_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        "host"
            | "content-length"
            | "transfer-encoding"
            | "connection"
            | "te"
            | "trailer"
            | "upgrade"
            | "keep-alive"
    ) || name.starts_with("proxy-")
}

#[cfg(test)]
fn client_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &str,
) -> Result<ClientResponse, String> {
    client_request_with_timeout(method, url, headers, body, CLIENT_TIMEOUT)
}

fn client_request_with_timeout(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &str,
    timeout: Duration,
) -> Result<ClientResponse, String> {
    if !is_http_token(method) {
        return Err(format!("invalid HTTP method '{method}'"));
    }
    let deadline = Instant::now() + timeout;
    let parsed = parse_client_url(url)?;
    let mut request = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: cortex/4\r\n",
        parsed.path, parsed.host_header
    );
    for (name, value) in headers {
        if !is_http_token(name) {
            return Err(format!("invalid HTTP header name '{name}'"));
        }
        if is_reserved_request_header(name) {
            return Err(format!(
                "HTTP header '{name}' is managed by the client and cannot be overridden"
            ));
        }
        if value
            .chars()
            .any(|ch| ch == '\r' || ch == '\n' || (ch.is_control() && ch != '\t'))
        {
            return Err("HTTP header value contains a control character".to_string());
        }
        request.push_str(name);
        request.push_str(": ");
        request.push_str(value);
        request.push_str("\r\n");
    }
    if (method != "GET" && method != "HEAD") || !body.is_empty() {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    request.push_str(body);
    if parsed.scheme == Scheme::Https {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("HTTPS request exceeded the deadline".to_string());
            }
            return https_request(method, url, headers, body, remaining);
        }
        #[cfg(target_arch = "wasm32")]
        {
            return Err("https requires the native target".to_string());
        }
    }
    let address = (parsed.host.as_str(), parsed.port)
        .to_socket_addrs()
        .map_err(|error| format!("could not resolve {}: {error}", parsed.host))?
        .next()
        .ok_or_else(|| format!("could not resolve {}", parsed.host))?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err("HTTP request exceeded the deadline".to_string());
    }
    let mut stream = TcpStream::connect_timeout(&address, remaining)
        .map_err(|error| format!("could not connect to {}: {error}", parsed.host_header))?;
    write_all_bounded(&mut stream, deadline, request.as_bytes())?;
    read_client_response(&mut stream, deadline)
}

#[cfg(not(target_arch = "wasm32"))]
fn https_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &str,
    timeout: Duration,
) -> Result<ClientResponse, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(timeout)
        .timeout_read(timeout)
        .timeout_write(timeout)
        .build();
    let mut request = agent.request(method, url);
    for (name, value) in headers {
        request = request.set(name, value);
    }
    let result = if body.is_empty() {
        request.call()
    } else {
        request.send_string(body)
    };
    let response = match result {
        Ok(response) => response,
        Err(ureq::Error::Status(_, response)) => response,
        Err(error) => return Err(format!("https request failed: {error}")),
    };
    let status = response.status();
    let mut response_headers = Vec::new();
    for name in response.headers_names() {
        for value in response.all(&name) {
            response_headers.push((name.clone(), value.to_string()));
        }
    }
    let mut body = Vec::new();
    response
        .into_reader()
        .take((CLIENT_MAX_BYTES + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|error| format!("could not read the https response: {error}"))?;
    if body.len() > CLIENT_MAX_BYTES {
        return Err("response exceeds the 16 MiB limit".to_string());
    }
    Ok(ClientResponse {
        status,
        headers: response_headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn read_client_response(
    stream: &mut TcpStream,
    deadline: Instant,
) -> Result<ClientResponse, String> {
    let mut reader = DeadlineReader { stream, deadline };
    let mut raw = Vec::new();
    let header_end = loop {
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break (position, 4);
        }
        if let Some(position) = raw.windows(2).position(|window| window == b"\n\n") {
            break (position, 2);
        }
        if raw.len() > MAX_HEADER_BYTES {
            return Err("response headers exceed the 64 KiB limit".to_string());
        }
        let mut chunk = [0u8; 16 * 1024];
        let count = reader
            .read(&mut chunk)
            .map_err(|error| format!("could not read the response: {error}"))?;
        if count == 0 {
            return Err("connection closed before the response headers".to_string());
        }
        raw.extend_from_slice(&chunk[..count]);
        if raw.len() > CLIENT_MAX_BYTES {
            return Err("response exceeds the 16 MiB limit".to_string());
        }
    };
    let head = &raw[..header_end.0];
    let mut body = raw[header_end.0 + header_end.1..].to_vec();
    let mut lines = head
        .split(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let status_line = lines
        .next()
        .ok_or_else(|| "empty HTTP response".to_string())?;
    let status_text =
        std::str::from_utf8(status_line).map_err(|_| "status line is not UTF-8".to_string())?;
    let mut parts = status_text.split_whitespace();
    let version = parts.next().unwrap_or_default();
    if !version.starts_with("HTTP/") {
        return Err(format!("invalid HTTP status line: {status_text}"));
    }
    let status = parts
        .next()
        .ok_or_else(|| "HTTP response has no status code".to_string())?
        .parse::<u16>()
        .map_err(|_| "HTTP response has an invalid status code".to_string())?;
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(line);
        let Some((name, value)) = text.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        match headers
            .iter_mut()
            .find(|(existing, _)| existing.eq_ignore_ascii_case(name))
        {
            Some((_, existing)) => {
                if !existing.is_empty() {
                    existing.push_str(", ");
                }
                existing.push_str(value);
            }
            None => headers.push((name.to_string(), value.to_string())),
        }
    }
    let chunked = headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("transfer-encoding")
            && value.to_ascii_lowercase().contains("chunked")
    });
    if chunked {
        let mut reader = BufReader::new(Cursor::new(body).chain(&mut reader));
        body = decode_chunked_from(&mut reader)?;
    } else if let Some(length) = headers.iter().find_map(|(name, value)| {
        name.eq_ignore_ascii_case("content-length")
            .then(|| value.parse::<usize>().ok())
            .flatten()
    }) {
        if body.len() < length {
            let mut chunk = [0u8; 16 * 1024];
            while body.len() < length {
                let count = reader
                    .read(&mut chunk)
                    .map_err(|error| format!("could not read the response body: {error}"))?;
                if count == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..count]);
                if body.len() > CLIENT_MAX_BYTES {
                    return Err("response exceeds the 16 MiB limit".to_string());
                }
            }
        }
        body.truncate(length);
    } else {
        let mut chunk = [0u8; 16 * 1024];
        loop {
            let count = reader
                .read(&mut chunk)
                .map_err(|error| format!("could not read the response body: {error}"))?;
            if count == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..count]);
            if body.len() > CLIENT_MAX_BYTES {
                return Err("response exceeds the 16 MiB limit".to_string());
            }
        }
    }
    Ok(ClientResponse {
        status,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

#[cfg(test)]
fn decode_chunked(body: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = body;
    decode_chunked_from(&mut reader)
}

fn read_chunk_line(reader: &mut impl Read) -> Result<String, String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return Err("truncated chunk header".to_string()),
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) => line.push(byte[0]),
            Err(error) => return Err(format!("could not read the response: {error}")),
        }
        if line.len() > MAX_HEADER_BYTES {
            return Err("chunk header exceeds the 64 KiB limit".to_string());
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| "chunk header is not UTF-8".to_string())
}

fn decode_chunked_from(reader: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut decoded = Vec::new();
    loop {
        let header = read_chunk_line(reader)?;
        let size_text = header.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| format!("invalid chunk size '{size_text}'"))?;
        if size == 0 {
            while !read_chunk_line(reader)?.is_empty() {}
            break;
        }
        if size > CLIENT_MAX_BYTES.saturating_sub(decoded.len()) {
            return Err("response exceeds the 16 MiB limit".to_string());
        }
        let mut chunk = vec![0u8; size];
        reader
            .read_exact(&mut chunk)
            .map_err(|_| "truncated chunk body".to_string())?;
        decoded.extend_from_slice(&chunk);
        let mut terminator = [0u8; 2];
        reader
            .read_exact(&mut terminator)
            .map_err(|_| "truncated chunk body".to_string())?;
        if terminator != *b"\r\n" {
            return Err("chunk body is not followed by CRLF".to_string());
        }
    }
    Ok(decoded)
}

fn client_error(vm: &Vm, name: &str, message: impl Into<String>) -> RuntimeError {
    vm.runtime_error(
        "CTX302",
        format!("{name}: {}", message.into()),
        "فشل طلب HTTP",
    )
}

fn require_network(vm: &Vm, name: &str) -> Result<(), RuntimeError> {
    if cortex_vm::sandbox::root().is_some() {
        return Err(vm.runtime_error(
            "CTX311",
            format!("{name} is disabled by --sandbox"),
            format!("{name} معطّل داخل العزل"),
        ));
    }
    Ok(())
}

/// `http_get(url)` returns the response body for a 2xx response.
pub fn get(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    require_network(vm, "http_get")?;
    let url = text_arg(vm, args, 0, "http_get")?;
    let response = client_request_with_timeout(
        "GET",
        &url,
        &[],
        "",
        crate::clamp_timeout(vm, CLIENT_TIMEOUT),
    )
    .map_err(|error| {
        if vm.deadline_expired() {
            vm.timeout_error()
        } else {
            client_error(vm, "http_get", error)
        }
    })?;
    if !(200..300).contains(&response.status) {
        return Err(client_error(
            vm,
            "http_get",
            format!(
                "server returned {}: {}",
                response.status,
                response.body.chars().take(200).collect::<String>()
            ),
        ));
    }
    Ok(string(vm, response.body))
}

/// `http_post(url, body[, content_type])` returns the response body for a 2xx
/// response.
pub fn post(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    require_network(vm, "http_post")?;
    let url = text_arg(vm, args, 0, "http_post")?;
    let body = text_arg(vm, args, 1, "http_post")?;
    let content_type = match args.get(2) {
        Some(Value::Null) | None => "text/plain; charset=utf-8".to_string(),
        Some(_) => text_arg(vm, args, 2, "http_post")?,
    };
    let headers = vec![("Content-Type".to_string(), content_type)];
    let response = client_request_with_timeout(
        "POST",
        &url,
        &headers,
        &body,
        crate::clamp_timeout(vm, CLIENT_TIMEOUT),
    )
    .map_err(|error| {
        if vm.deadline_expired() {
            vm.timeout_error()
        } else {
            client_error(vm, "http_post", error)
        }
    })?;
    if !(200..300).contains(&response.status) {
        return Err(client_error(
            vm,
            "http_post",
            format!(
                "server returned {}: {}",
                response.status,
                response.body.chars().take(200).collect::<String>()
            ),
        ));
    }
    Ok(string(vm, response.body))
}

/// `http_request(method, url[, headers][, body])` returns
/// `{status, headers, body}` for any status code.
pub fn request(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    require_network(vm, "http_request")?;
    let method = text_arg(vm, args, 0, "http_request")?.to_ascii_uppercase();
    let url = text_arg(vm, args, 1, "http_request")?;
    let mut headers = Vec::new();
    match args.get(2) {
        Some(Value::Null) | None => {}
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::Dict(dict) => {
                for (key, value) in dict.iter() {
                    let Some(name) = text_value(vm, *key) else {
                        return Err(type_error(vm, "http_request header names must be strings"));
                    };
                    let Some(value) = text_value(vm, *value) else {
                        return Err(type_error(vm, "http_request header values must be strings"));
                    };
                    headers.push((name, value));
                }
            }
            _ => return Err(type_error(vm, "http_request headers must be a dictionary")),
        },
        Some(_) => return Err(type_error(vm, "http_request headers must be a dictionary")),
    }
    let body = match args.get(3) {
        Some(Value::Null) | None => String::new(),
        Some(_) => text_arg(vm, args, 3, "http_request")?,
    };
    let response = client_request_with_timeout(
        &method,
        &url,
        &headers,
        &body,
        crate::clamp_timeout(vm, CLIENT_TIMEOUT),
    )
    .map_err(|error| {
        if vm.deadline_expired() {
            vm.timeout_error()
        } else {
            client_error(vm, "http_request", error)
        }
    })?;
    let header_entries = response
        .headers
        .iter()
        .map(|(name, value)| (string(vm, name), string(vm, value)))
        .collect();
    let header_value = vm.alloc_object_value(Object::Dict(DictValue::new(header_entries)));
    let body = string(vm, response.body);
    Ok(dict(
        vm,
        vec![
            ("status", Value::Int(response.status as i64)),
            ("headers", header_value),
            ("body", body),
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        Scheme, client_request, client_request_with_timeout, decode_chunked, origin_form,
        parse_client_url, response_bytes,
    };
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    fn serve_parts(parts: Vec<&'static [u8]>) -> (u16, std::thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = vec![0u8; 8192];
            let count = stream.read(&mut request).unwrap();
            for part in parts {
                stream.write_all(part).unwrap();
                stream.flush().unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
            request[..count].to_vec()
        });
        (port, handle)
    }

    fn serve_once(response: &'static [u8]) -> (u16, std::thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = vec![0u8; 8192];
            let count = stream.read(&mut request).unwrap();
            stream.write_all(response).unwrap();
            request[..count].to_vec()
        });
        (port, handle)
    }

    #[test]
    fn client_urls_split_host_port_and_path() {
        let url = parse_client_url("http://example.com:8080/a?b=1").unwrap();
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, 8080);
        assert_eq!(url.path, "/a?b=1");
        let url = parse_client_url("http://example.com?q=1").unwrap();
        assert_eq!(url.path, "/?q=1");
        let url = parse_client_url("http://[::1]:9000/").unwrap();
        assert_eq!(url.host, "::1");
        assert_eq!(url.port, 9000);
        let url = parse_client_url("https://example.com/a").unwrap();
        assert_eq!(url.scheme, Scheme::Https);
        assert_eq!(url.port, 443);
        let url = parse_client_url("https://example.com:8443/").unwrap();
        assert_eq!(url.port, 8443);
        assert!(parse_client_url("http://user@example.com").is_err());
        assert!(parse_client_url("http://example.com/a b").is_err());
        assert!(client_request("GET\r\nX: y", "http://127.0.0.1:1/", &[], "").is_err());
    }

    #[test]
    fn chunked_bodies_are_decoded() {
        let decoded = decode_chunked(b"5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n").unwrap();
        assert_eq!(decoded, b"hello world");
        assert!(decode_chunked(b"5\r\nhel").is_err());
    }

    #[test]
    fn get_reads_a_content_length_response() {
        let (port, server) = serve_once(
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Type: text/plain\r\n\r\nhello",
        );
        let response =
            client_request("GET", &format!("http://127.0.0.1:{port}/x?y=1"), &[], "").unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "hello");
        let request = String::from_utf8(server.join().unwrap()).unwrap();
        assert!(request.starts_with("GET /x?y=1 HTTP/1.1\r\n"), "{request}");
        assert!(request.contains(&format!("Host: 127.0.0.1:{port}\r\n")));
    }

    #[test]
    fn post_sends_the_body_and_content_type() {
        let (port, server) = serve_once(
            b"HTTP/1.1 201 Created\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
        );
        let headers = vec![("Content-Type".to_string(), "text/plain".to_string())];
        let response = client_request(
            "POST",
            &format!("http://127.0.0.1:{port}/echo"),
            &headers,
            "hello",
        )
        .unwrap();
        assert_eq!(response.status, 201);
        assert_eq!(response.body, "hello");
        let request = String::from_utf8(server.join().unwrap()).unwrap();
        assert!(request.starts_with("POST /echo HTTP/1.1\r\n"), "{request}");
        assert!(request.contains("Content-Type: text/plain\r\n"));
        assert!(request.ends_with("\r\n\r\nhello"), "{request}");
    }

    #[test]
    fn client_rejects_reserved_request_headers() {
        for name in [
            "Host",
            "content-length",
            "Transfer-Encoding",
            "Connection",
            "TE",
            "Trailer",
            "Upgrade",
            "Keep-Alive",
            "Proxy-Authorization",
        ] {
            let headers = vec![(name.to_string(), "x".to_string())];
            let Err(error) = client_request("POST", "http://127.0.0.1:1/", &headers, "x") else {
                panic!("{name} was accepted");
            };
            assert!(error.contains("managed by the client"), "{name}: {error}");
        }
    }

    #[test]
    fn client_emits_one_host_and_content_length() {
        let (port, server) = serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        let headers = vec![("X-Test".to_string(), "1".to_string())];
        let response = client_request(
            "POST",
            &format!("http://127.0.0.1:{port}/echo"),
            &headers,
            "abc",
        )
        .unwrap();
        assert_eq!(response.body, "ok");
        let request = String::from_utf8(server.join().unwrap()).unwrap();
        assert_eq!(request.matches("Host: ").count(), 1, "{request}");
        assert_eq!(request.matches("Content-Length: ").count(), 1, "{request}");
        assert!(request.contains("Content-Length: 3\r\n"), "{request}");
        assert!(request.contains("X-Test: 1\r\n"), "{request}");
    }

    #[test]
    fn repeated_response_headers_are_combined() {
        let (port, server) = serve_once(
            b"HTTP/1.1 200 OK\r\nX-Dup: one\r\nx-dup: two\r\nContent-Length: 2\r\n\r\nok",
        );
        let response =
            client_request("GET", &format!("http://127.0.0.1:{port}/"), &[], "").unwrap();
        assert_eq!(response.body, "ok");
        let duplicates: Vec<_> = response
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("x-dup"))
            .collect();
        assert_eq!(duplicates.len(), 1, "{:?}", response.headers);
        assert_eq!(duplicates[0].1, "one, two");
        let _ = server.join();
    }

    #[test]
    fn response_deadline_covers_all_reads_not_each_read() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = vec![0u8; 8192];
            let _ = stream.read(&mut request);
            let header = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n";
            if stream.write_all(header).is_err() {
                return;
            }
            for _ in 0..100 {
                if stream.write_all(b"x").is_err() {
                    return;
                }
                let _ = stream.flush();
                std::thread::sleep(Duration::from_millis(40));
            }
        });
        let started = std::time::Instant::now();
        let error = match client_request_with_timeout(
            "GET",
            &format!("http://127.0.0.1:{port}/"),
            &[],
            "",
            Duration::from_millis(150),
        ) {
            Err(error) => error,
            Ok(response) => panic!("request succeeded with status {}", response.status),
        };
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "request took {:?}: {error}",
            started.elapsed()
        );
        let _ = server.join();
    }

    #[test]
    fn chunked_bodies_survive_split_reads() {
        for (parts, expected) in [
            (
                vec![
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n".as_slice(),
                    b"abc\r\n".as_slice(),
                    b"0\r\n\r\n".as_slice(),
                ],
                "abc",
            ),
            (
                vec![
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".as_slice(),
                    b"3".as_slice(),
                    b"\r\nabc\r\n0\r\n".as_slice(),
                    b"\r\n".as_slice(),
                ],
                "abc",
            ),
            (
                vec![
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n".as_slice(),
                    b"X-Trailer: value\r\n".as_slice(),
                    b"\r\n".as_slice(),
                ],
                "",
            ),
        ] {
            let (port, server) = serve_parts(parts);
            let response =
                client_request("GET", &format!("http://127.0.0.1:{port}/"), &[], "").unwrap();
            assert_eq!(response.body, expected);
            let _ = server.join();
        }
    }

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
