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
    stream.read_to_string(&mut response).unwrap();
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
