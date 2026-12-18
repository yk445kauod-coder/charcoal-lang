use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tempfile::tempdir;

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn wait_for_port(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("HTTP server did not start on port {port}");
}

fn request(port: u16, raw: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(raw.as_bytes()).unwrap();
    let mut response = String::new();
    if let Err(error) = stream.read_to_string(&mut response) {
        assert!(
            !response.is_empty(),
            "read failed before a response: {error}"
        );
    }
    response
}

#[test]
fn http_example_serves_get_and_post() {
    let port = free_port();
    let dir = tempdir().unwrap();
    let script = dir.path().join("server.cortex");
    std::fs::write(
        &script,
        format!(
            r#"func handle request {{
  if request.method == "POST" {{
    return {{"status": 201, "headers": {{"Content-Type": "text/plain"}}, "body": "posted: " + request.body}}
  }}
  if request.path == "/health" {{
    return "ok"
  }}
  return "Hello from Cortex!"
}}
http_listen("127.0.0.1:{port}", handle)
"#
        ),
    )
    .unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _server = Server(child);
    wait_for_port(port);

    let get = request(
        port,
        "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(get.starts_with("HTTP/1.1 200 OK"), "{get}");
    assert!(get.contains("Hello from Cortex!"), "{get}");

    let health = request(
        port,
        "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(health.starts_with("HTTP/1.1 200 OK"), "{health}");
    assert!(health.ends_with("ok"), "{health}");

    let post = request(
        port,
        "POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
    );
    assert!(post.starts_with("HTTP/1.1 201 Created"), "{post}");
    assert!(post.contains("posted: hello"), "{post}");
}

#[test]
fn http_server_survives_handler_and_request_errors() {
    let port = free_port();
    let dir = tempdir().unwrap();
    let script = dir.path().join("server.cortex");
    std::fs::write(
        &script,
        format!(
            r#"func handle request {{
  if request.path == "/health" {{
    return "ok"
  }}
  if request.path == "/boom" {{
    return int("not a number")
  }}
  if request.path == "/inject" {{
    return {{"headers": {{"X-Test": "a\r\nX-Evil: 1"}}, "body": "ok"}}
  }}
  return "Hello from Cortex!"
}}
http_listen("127.0.0.1:{port}", handle)
"#
        ),
    )
    .unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _server = Server(child);
    wait_for_port(port);

    let boom = request(
        port,
        "GET /boom HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(boom.starts_with("HTTP/1.1 500"), "{boom}");

    let health = request(
        port,
        "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(health.starts_with("HTTP/1.1 200"), "{health}");
    assert!(health.ends_with("ok"), "{health}");

    let big_headers = format!(
        "GET / HTTP/1.1\r\nHost: localhost\r\nX-Big: {}\r\n\r\n",
        "a".repeat(70_000)
    );
    let too_large = request(port, &big_headers);
    assert!(too_large.starts_with("HTTP/1.1 431"), "{too_large}");

    let too_big = request(
        port,
        "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 8388609\r\n\r\n",
    );
    assert!(too_big.starts_with("HTTP/1.1 413"), "{too_big}");

    let chunked = request(
        port,
        "POST / HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
    );
    assert!(chunked.starts_with("HTTP/1.1 411"), "{chunked}");

    let garbage = request(port, "GARBAGE\r\n\r\n");
    assert!(garbage.starts_with("HTTP/1.1 400"), "{garbage}");

    let injected = request(
        port,
        "GET /inject HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(injected.starts_with("HTTP/1.1 200"), "{injected}");
    assert!(!injected.contains("X-Evil"), "{injected}");

    let still_alive = request(
        port,
        "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(still_alive.starts_with("HTTP/1.1 200"), "{still_alive}");
}

#[test]
fn http_listen_accepts_error_handler_and_request_limit_together() {
    let port = free_port();
    let dir = tempdir().unwrap();
    let script = dir.path().join("server.cortex");
    std::fs::write(
        &script,
        format!(
            r#"func handle request {{
  if request.path == "/boom" {{
    return int("not a number")
  }}
  return "ok"
}}
func log_error message {{
  show "handler error: " + message
}}
http_listen("127.0.0.1:{port}", handle, log_error, 4)
"#
        ),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for_port(port);

    let boom = request(
        port,
        "GET /boom HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(boom.starts_with("HTTP/1.1 500"), "{boom}");
    for _ in 0..2 {
        let ok = request(
            port,
            "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "server did not stop after 4 requests"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status:?}");
    let mut output = String::new();
    use std::io::Read as _;
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut output)
        .unwrap();
    assert!(
        output.contains("handler error:"),
        "on_error was not called: {output}"
    );
}
