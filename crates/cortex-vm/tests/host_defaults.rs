use std::fs;

use cortex_vm::{FileStat, Host, WebRequest};
use tempfile::tempdir;

struct BareHost;

impl Host for BareHost {
    fn write(&mut self, _text: &str) {}
    fn read_line(&mut self, _prompt: &str) -> Option<String> {
        None
    }
}

#[test]
fn host_defaults_are_safe_with_and_without_a_sandbox() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("note.txt");
    let mut host = BareHost;

    host.write_file(file.to_str().unwrap(), "hello").unwrap();
    host.append_file(file.to_str().unwrap(), " world").unwrap();
    assert_eq!(
        host.read_file(file.to_str().unwrap()).unwrap(),
        "hello world"
    );
    assert!(host.file_exists(file.to_str().unwrap()));
    assert!(!host.file_exists(dir.path().join("missing").to_str().unwrap()));
    assert_eq!(
        host.read_dir(dir.path().to_str().unwrap()).unwrap(),
        vec!["note.txt".to_string()]
    );
    let stat: FileStat = host.stat(file.to_str().unwrap()).unwrap();
    assert_eq!(stat.kind, "file");
    assert_eq!(stat.size, 11);
    assert_eq!(host.args(), Vec::<String>::new());
    assert!(host.process_name().is_none());
    assert!(host.exit_code().is_none());
    host.set_exit_code(3);
    assert!(host.exit_code().is_none());
    assert!(host.env("CORTEX_TEST_VARIABLE_THAT_IS_NOT_SET").is_none());
    let mut random = [0u8; 4];
    assert!(host.random_bytes(&mut random).is_err());
    assert!(host.present(&[0; 4], 1, 1));
    assert!(!host.window_open());
    assert!(!host.key_down("a"));
    assert!(!host.key_pressed("a"));
    assert_eq!(host.mouse_x(), 0.0);
    assert_eq!(host.mouse_y(), 0.0);
    assert!(!host.mouse_down(1));
    assert_eq!(host.mouse_wheel(), 0.0);
    host.web_render("<p>x</p>");
    host.web_title("title");
    host.web_css("body{}");
    assert_eq!(host.web_route(), "");
    assert!(host.web_storage_get("k").is_none());
    host.web_storage_set("k", "v");
    host.web_fetch("/", "ok", "err");
    host.web_request(WebRequest {
        method: "GET",
        url: "/",
        headers: "",
        body: "",
        timeout_ms: 1,
        on_success: "ok",
        on_error: "err",
    });

    cortex_vm::sandbox::set_root(dir.path().to_path_buf());
    host.write_file("inside.txt", "ok").unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("inside.txt")).unwrap(),
        "ok"
    );
    host.append_file("inside.txt", "!").unwrap();
    assert_eq!(host.read_file("inside.txt").unwrap(), "ok!");
    assert!(host.file_exists("inside.txt"));
    assert_eq!(host.stat("inside.txt").unwrap().kind, "file");
    assert!(host.read_file("../escape.txt").is_err());
    assert!(host.append_file("../escape.txt", "bad").is_err());
    let absolute = file.to_str().unwrap();
    assert_eq!(host.stat(absolute).unwrap().kind, "file");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&file, dir.path().join("link.txt")).unwrap();
        assert_eq!(host.stat("link.txt").unwrap().kind, "symlink");
        std::os::unix::fs::symlink("/etc/passwd", dir.path().join("escape-link")).unwrap();
        assert!(host.stat("escape-link").is_err());
    }
}
