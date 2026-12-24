use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tempfile::tempdir;

struct Server {
    child: Child,
    output: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(script: &Path) -> (Self, u16) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cortex"))
            .args(["run", script.to_str().unwrap()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                sink.lock().unwrap().push(line);
            }
        });
        let banner = wait_for_output(&output, "listening on ", Duration::from_secs(15));
        let port = banner
            .rsplit(':')
            .next()
            .and_then(|value| value.parse().ok())
            .expect("server did not report the port it bound");
        (Self { child, output }, port)
    }

    fn try_exit(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().unwrap()
    }

    fn wait_for_exit(&mut self, timeout: Duration) -> ExitStatus {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.try_exit() {
                return status;
            }
            assert!(Instant::now() < deadline, "server did not exit in time");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn output(&self) -> String {
        self.output.lock().unwrap().join("\n")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait_for_output(output: &Arc<Mutex<Vec<String>>>, needle: &str, timeout: Duration) -> String {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(line) = output
            .lock()
            .unwrap()
            .iter()
            .find(|line| line.contains(needle))
            .cloned()
        {
            return line;
        }
        assert!(Instant::now() < deadline, "server never printed {needle:?}");
        std::thread::sleep(Duration::from_millis(25));
    }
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
fn http_listen_runs_periodic_ticks() {
    let dir = tempdir().unwrap();
    let script = dir.path().join("tick.cortex");
    std::fs::write(
        &script,
        format!(
            r#"counter = 0
func tick {{
  counter = counter + 1
}}
func handle request {{
  return str(counter)
}}
http_listen("127.0.0.1:{port}", handle, {{"on_tick_ms": 20, "on_tick": tick}})
"#,
            port = 0
        ),
    )
    .unwrap();
    let (_server, port) = Server::start(&script);
    std::thread::sleep(Duration::from_millis(200));
    let response = request(
        port,
        "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    let body = response.split("\r\n\r\n").nth(1).unwrap_or_default();
    let ticks: i64 = body.trim().parse().unwrap();
    assert!(ticks >= 1, "tick did not run: {response}");
}

#[test]
fn http_example_serves_get_and_post() {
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
"#,
            port = 0
        ),
    )
    .unwrap();
    let (_server, port) = Server::start(&script);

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
"#,
            port = 0
        ),
    )
    .unwrap();
    let (_server, port) = Server::start(&script);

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
http_listen("127.0.0.1:{port}", handle, log_error, 3)
"#,
            port = 0
        ),
    )
    .unwrap();
    let (mut server, port) = Server::start(&script);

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

    let status = server.wait_for_exit(Duration::from_secs(10));
    assert!(status.success(), "{status:?}");
    let output = server.output();
    assert!(
        output.contains("handler error:"),
        "on_error was not called: {output}"
    );
}

#[test]
fn http_client_natives_call_a_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut requests = Vec::new();
        while requests.len() < 3 {
            let mut stream = match listener.accept() {
                Ok((stream, _)) => stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "client did not connect");
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(error) => panic!("accept failed: {error}"),
            };
            // macOS accepts inherit O_NONBLOCK from the listener; Linux does not.
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut buffer = [0u8; 4096];
            let count = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..count]).to_string();
            let body = if request.starts_with("POST") {
                "posted"
            } else {
                "hello"
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).unwrap();
            requests.push(request);
        }
        requests
    });
    let dir = tempdir().unwrap();
    let script = dir.path().join("client.cortex");
    std::fs::write(
        &script,
        format!(
            r#"show http_get("http://127.0.0.1:{port}/a")
show http_post("http://127.0.0.1:{port}/b", "data")
show http_request("GET", "http://127.0.0.1:{port}/c").status
"#
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "hello\nposted\n200\n"
    );
    let requests = server.join().unwrap();
    assert!(requests[0].starts_with("GET /a HTTP/1.1\r\n"));
    assert!(requests[1].starts_with("POST /b HTTP/1.1\r\n"));
    assert!(requests[1].contains("Content-Length: 4\r\n"));
    assert!(requests[2].starts_with("GET /c HTTP/1.1\r\n"));
}

#[test]
fn tcp_client_natives_round_trip() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut buffer = [0u8; 4];
        stream.read_exact(&mut buffer).unwrap();
        assert_eq!(&buffer, b"ping");
        stream.write_all(b"pong").unwrap();
        stream.shutdown(std::net::Shutdown::Both).unwrap();
    });
    let dir = tempdir().unwrap();
    let script = dir.path().join("tcp.cortex");
    std::fs::write(
        &script,
        format!(
            r#"socket = tcp_connect("127.0.0.1", {port})
show tcp_send(socket, "ping")
show tcp_recv(socket)
tcp_close(socket)
"#
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", script.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "4\npong\n");
    server.join().unwrap();
}

#[test]
fn http_listen_options_honor_positional_max_requests() {
    let dir = tempdir().unwrap();
    let script = dir.path().join("max.cortex");
    std::fs::write(
        &script,
        format!(
            r#"func tick {{ return null }}
func handle request {{ return "ok" }}
http_listen("127.0.0.1:{port}", handle, {{"on_tick": tick, "on_tick_ms": 20}}, 1)
"#,
            port = 0
        ),
    )
    .unwrap();
    let (mut server, port) = Server::start(&script);
    let response = request(
        port,
        "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if server.try_exit().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("server kept running after max_requests=1");
}

#[test]
fn timeout_interrupts_a_slow_http_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            std::thread::sleep(Duration::from_secs(5));
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        }
    });
    let dir = tempdir().unwrap();
    let script = dir.path().join("slow.cortex");
    std::fs::write(
        &script,
        format!("show http_get(\"http://127.0.0.1:{port}/\")\n"),
    )
    .unwrap();
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", "--timeout", "1", script.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("CTX313"), "{stderr}");
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "http_get ignored --timeout: {:?}",
        started.elapsed()
    );
}
