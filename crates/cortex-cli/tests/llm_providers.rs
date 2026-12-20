use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use assert_cmd::Command;
use predicates::prelude::*;

fn serve_two() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];
            let header_end = loop {
                let count = stream.read(&mut chunk).unwrap();
                raw.extend_from_slice(&chunk[..count]);
                if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
                    break position;
                }
            };
            let header = String::from_utf8_lossy(&raw[..header_end]).to_string();
            let length = header
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            while raw.len() < header_end + 4 + length {
                let count = stream.read(&mut chunk).unwrap();
                raw.extend_from_slice(&chunk[..count]);
            }
            let request = String::from_utf8_lossy(&raw).to_string();
            sender.send(request.clone()).unwrap();
            let body = if request.starts_with("POST /v1/chat/completions") {
                r#"{"choices":[{"message":{"content":"openai-ok"},"finish_reason":"stop"}],"usage":{"prompt_tokens":2,"completion_tokens":3,"total_tokens":5}}"#
            } else {
                r#"{"content":[{"type":"text","text":"anthropic-ok"}],"stop_reason":"end_turn","usage":{"input_tokens":2,"output_tokens":3}}"#
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
    });
    (port, receiver)
}

#[test]
fn llm_providers_normalize_openai_and_anthropic() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["pkg", "install", "llm_providers"])
        .assert()
        .success();
    let (port, requests) = serve_two();
    std::fs::write(
        project.join("main.cortex"),
        format!(
            r#"use llm_providers
set messages to [{{"role": "user", "content": "hi"}}]
set openai to llm_openai_chat("openai-key", "gpt-test", messages, {{"base_url": "http://127.0.0.1:{port}/v1"}})
show openai["text"]
show openai["usage"]["total_tokens"]
set anthropic to llm_anthropic_chat("anthropic-key", "claude-test", messages, {{"base_url": "http://127.0.0.1:{port}/v1"}})
show anthropic["text"]
show anthropic["provider"]
"#
        ),
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "openai-ok\n5\nanthropic-ok\nanthropic\n",
        ));
    let first = requests.recv().unwrap();
    let second = requests.recv().unwrap();
    assert!(first.starts_with("POST /v1/chat/completions"));
    assert!(
        first
            .to_ascii_lowercase()
            .contains("authorization: bearer openai-key")
    );
    assert!(first.contains(r#""model":"gpt-test""#));
    assert!(second.starts_with("POST /v1/messages"));
    assert!(
        second
            .to_ascii_lowercase()
            .contains("x-api-key: anthropic-key")
    );
    assert!(second.contains("anthropic-version: 2023-06-01"));
}
