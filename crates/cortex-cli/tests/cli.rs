use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, ChildStdout, Stdio};

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};

#[test]
fn run_hello_prints_and_exits_zero() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "examples/hello.cortex"]);
    cmd.assert().success().stdout("Hello, Cortex!\n");
}

#[test]
fn debug_pauses_at_a_breakpoint_and_quits() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show 1\nshow 2\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["debug", "--break", "2", file.to_str().unwrap()])
        .write_stdin("c\nq\n");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains(":2 --"))
        .stdout(predicate::str::contains("(cortex-debug)"));
}

#[test]
fn fmt_check_then_write_normalizes_whitespace() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show 1  \r\n").unwrap();
    let mut check = Command::cargo_bin("cortex").unwrap();
    check.args(["fmt", "--check", file.to_str().unwrap()]);
    check
        .assert()
        .code(1)
        .stdout(predicate::str::contains("would format"));
    let mut format = Command::cargo_bin("cortex").unwrap();
    format.args(["fmt", file.to_str().unwrap()]);
    format.assert().success();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "show 1\n");
    let mut clean = Command::cargo_bin("cortex").unwrap();
    clean.args(["fmt", "--check", file.to_str().unwrap()]);
    clean.assert().success();
}

#[test]
fn lint_reports_style_issues_as_text_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show 1  ").unwrap();
    let mut text = Command::cargo_bin("cortex").unwrap();
    text.args(["lint", file.to_str().unwrap()]);
    text.assert()
        .code(1)
        .stdout(predicate::str::contains("CTX901"))
        .stdout(predicate::str::contains("CTX902"));
    let mut json = Command::cargo_bin("cortex").unwrap();
    json.args(["lint", "--json", file.to_str().unwrap()]);
    json.assert()
        .code(1)
        .stdout(predicate::str::contains("\"code\":\"CTX901\""));
}

#[test]
fn lsp_initializes_over_stdio() {
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
    let exit = r#"{"jsonrpc":"2.0","method":"exit"}"#;
    let input = format!(
        "Content-Length: {}\r\n\r\n{initialize}Content-Length: {}\r\n\r\n{exit}",
        initialize.len(),
        exit.len()
    );
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["lsp"]).write_stdin(input);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("textDocumentSync"));
}

#[test]
fn version_reports_cli_and_bytecode_format() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["version", "--json"]);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("\"bytecode_format\":6"))
        .stdout(predicate::str::contains("\"catalog_revision\":"))
        .stdout(predicate::str::contains("\"commit\":"));
}

#[test]
fn check_reports_json_diagnostic_and_exit_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.cortex");
    std::fs::write(&file, "show 1\nshow 2\nshow )\n").unwrap();
    let output = Command::cargo_bin("cortex")
        .unwrap()
        .args(["check", "--json", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let diagnostics: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(diagnostics[0]["code"], "CTX002");
    assert_eq!(diagnostics[0]["line"], 3);
}

#[test]
fn exit_native_sets_process_status() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("bye.cortex");
    std::fs::write(&src, "show \"bye\"\nexit(3)\nshow \"unreachable\"\n").unwrap();
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.args(["run", src.to_str().unwrap()]);
    run.assert().code(3).stdout("bye\n");
}

#[test]
fn build_command_produces_standalone_executable() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.cortex");
    std::fs::write(&src, "show \"built\"\n").unwrap();
    let app = dir.path().join("app");
    let mut build = Command::cargo_bin("cortex").unwrap();
    build.args(["build", src.to_str().unwrap(), "-o", app.to_str().unwrap()]);
    build.assert().success();
    let mut run = Command::new(&app);
    run.assert().success().stdout("built\n");
}

#[test]
fn build_bytecode_and_run_it() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("hello.cortex");
    std::fs::write(&src, "show \"bytecode\"\n").unwrap();
    let out = dir.path().join("hello.cortexc");
    let mut build = Command::cargo_bin("cortex").unwrap();
    build.args([
        "build",
        "--emit",
        "bytecode",
        src.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    build.assert().success();
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.args(["run", out.to_str().unwrap()]);
    run.assert().success().stdout("bytecode\n");
}

#[test]
fn new_project_creates_runnable_main() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "hello"]);
    new.assert().success();
    assert!(dir.path().join("hello/main.cortex").is_file());
    assert!(dir.path().join("hello/cortex.toml").is_file());
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.current_dir(dir.path()).args(["run", "hello"]);
    run.assert().success().stdout("Hello from hello!\n");
}

#[test]
fn new_project_rejects_parent_directory_traversal() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "../escape"]);
    new.assert()
        .failure()
        .stderr(predicate::str::contains("must be relative"));
    assert!(!dir.path().parent().unwrap().join("escape").exists());
}

#[test]
fn sandbox_blocks_reads_outside_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    std::fs::write(&secret, "top secret").unwrap();
    // Forward slashes keep the literal valid on Windows, where backslashes
    // would be consumed as escape sequences by the Cortex lexer.
    let secret_path = secret.display().to_string().replace('\\', "/");
    std::fs::write(
        dir.path().join("main.cortex"),
        format!("show read_file(\"{secret_path}\")\n"),
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("sandbox"));
}

#[test]
fn sandbox_allows_appends_inside_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.txt"), "inside").unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "append_file(\"data.txt\", \"!\")\nshow read_file(\"data.txt\")\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert().success().stdout("inside!\n");
}

#[test]
fn sandbox_blocks_appends_outside_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("escape.txt");
    let target_path = target.display().to_string().replace('\\', "/");
    std::fs::write(
        dir.path().join("main.cortex"),
        format!("append_file(\"{target_path}\", \"bad\")\n"),
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["run", "--sandbox", "main.cortex"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("sandbox"));
    assert!(!target.exists());
}

#[test]
fn sandbox_allows_reads_inside_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.txt"), "inside").unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show read_file(\"data.txt\")\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert().success().stdout("inside\n");
}

#[test]
fn sandbox_flag_blocks_reads_outside_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    std::fs::write(&secret, "top secret").unwrap();
    let secret_path = secret.display().to_string().replace('\\', "/");
    std::fs::write(
        dir.path().join("main.cortex"),
        format!("show read_file(\"{secret_path}\")\n"),
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["run", "--sandbox", "main.cortex"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("sandbox"));
}

#[test]
fn sandbox_flag_allows_reads_inside_the_project_root() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.txt"), "inside").unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show read_file(\"data.txt\")\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["run", "--sandbox", "main.cortex"]);
    cmd.assert().success().stdout("inside\n");
}

#[test]
fn every_framework_scaffolds_and_runs() {
    let frameworks = [
        ("blank", "Hello from {project}!"),
        ("cli", "Cortex CLI framework"),
        ("web", "Web framework ready"),
        ("ai", "AI framework ready"),
        ("robotics", "Robotics framework ready"),
        ("game", "Game framework ready"),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (framework, banner) in frameworks {
        let project = format!("app-{framework}");
        let mut new = Command::cargo_bin("cortex").unwrap();
        new.current_dir(dir.path())
            .args(["new", &project, "--framework", framework]);
        new.assert().success();
        if framework == "web" {
            Command::cargo_bin("cortex")
                .unwrap()
                .current_dir(dir.path())
                .args(["build", &format!("{project}/main.cortex"), "--emit", "web"])
                .assert()
                .success();
            continue;
        }
        let mut run = Command::cargo_bin("cortex").unwrap();
        run.current_dir(dir.path()).args(["run", &project]);
        run.assert().success().stdout(predicate::str::contains(
            banner.replace("{project}", &project),
        ));
    }
}

#[test]
fn modules_resolve_from_base_packages_plugins_and_dotted_paths() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("lib")).unwrap();
    std::fs::create_dir_all(dir.path().join("packages")).unwrap();
    std::fs::create_dir_all(dir.path().join("plugins")).unwrap();
    std::fs::write(dir.path().join("cortex.toml"), "name = \"demo\"\n").unwrap();
    std::fs::write(
        dir.path().join("lib/util.cortex"),
        "func util_value {\n  return 3\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("packages/helpers.cortex"),
        "func helpers_value {\n  return 4\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("plugins/tools.cortex"),
        "func tools_value {\n  return 5\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "use lib.util\nuse helpers\nuse tools\nshow util_value() + helpers_value() + tools_value()\n",
    )
    .unwrap();
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.current_dir(dir.path()).arg("run");
    run.assert().success().stdout("12\n");
}

#[test]
fn compile_error_renders_code_frame() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.cortex");
    std::fs::write(&file, "show 1\nx = \n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stderr(predicate::str::contains("error[CTX002]"))
        .stderr(predicate::str::contains("-->"))
        .stderr(predicate::str::contains("^"))
        .stderr(predicate::str::contains("= Arabic:"));
}

#[test]
fn runtime_error_reports_line_and_stack() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("runtime.cortex");
    std::fs::write(&file, "show \"a\"\nshow 1 / 0\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stderr(predicate::str::contains("error[CTX301]"))
        .stderr(predicate::str::contains(":2:6"))
        .stderr(predicate::str::contains("stack: main"));
}

#[test]
fn run_from_nested_directory_uses_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "hello"]);
    new.assert().success();
    let nested = dir.path().join("hello/src/nested");
    std::fs::create_dir_all(&nested).unwrap();
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.current_dir(&nested).arg("run");
    run.assert().success().stdout("Hello from hello!\n");
}

#[test]
fn manifest_entry_is_used() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"demo\"\nentry = \"src/app.cortex\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("src/app.cortex"), "show \"entry\"\n").unwrap();
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.current_dir(dir.path()).arg("run");
    run.assert().success().stdout("entry\n");
}

#[test]
fn test_command_runs_passing_tests() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "hello"]);
    new.assert().success();
    std::fs::create_dir_all(dir.path().join("hello/tests")).unwrap();
    std::fs::write(
        dir.path().join("hello/tests/math.cortex"),
        "assert_eq(1 + 1, 2)\n",
    )
    .unwrap();
    let mut test = Command::cargo_bin("cortex").unwrap();
    test.current_dir(dir.path()).args(["test", "hello"]);
    test.assert()
        .success()
        .stdout(predicate::str::contains("test tests/math.cortex ... ok"))
        .stdout(predicate::str::contains("1 passed; 0 failed"));
}

#[test]
fn test_command_fails_on_assertion() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "hello"]);
    new.assert().success();
    std::fs::create_dir_all(dir.path().join("hello/tests")).unwrap();
    std::fs::write(
        dir.path().join("hello/tests/fail.cortex"),
        "assert(false)\n",
    )
    .unwrap();
    let mut test = Command::cargo_bin("cortex").unwrap();
    test.current_dir(dir.path()).args(["test", "hello"]);
    test.assert()
        .code(1)
        .stdout(predicate::str::contains("FAILED"))
        .stdout(predicate::str::contains("0 passed; 1 failed"))
        .stderr(predicate::str::contains("CTX306"));
}

#[test]
fn runtime_error_preserves_output_written_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("before.cortex");
    std::fs::write(&file, "show \"before\"\nshow 1 / 0\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stdout("before\n")
        .stderr(predicate::str::contains("CTX301"));
}

#[test]
fn run_stats_reports_wall_time_on_success() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("stats.cortex");
    std::fs::write(&file, "show \"ok\"\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap(), "--stats"]);
    cmd.assert()
        .code(0)
        .stdout("ok\n")
        .stderr(predicate::str::contains("stats: wall_ms="));
}

#[test]
fn try_catch_recovers_from_runtime_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("try.cortex");
    std::fs::write(
        &file,
        "try {\n  show 1 / 0\n} catch err {\n  show \"caught: \" + err\n}\nshow \"done\"\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout("caught: CTX301: division by zero\ndone\n");
}

#[test]
fn run_reads_input_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("input.cortex");
    std::fs::write(&src, "input name\nshow \"Hello \" + name\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", src.to_str().unwrap()]);
    cmd.write_stdin("Youssef\n")
        .assert()
        .success()
        .stdout("Hello Youssef\n");
}

#[test]
fn lsp_reports_malformed_json_as_a_parse_error() {
    let mut command = Command::cargo_bin("cortex").unwrap();
    command
        .args(["lsp"])
        .write_stdin("Content-Length: 5\r\n\r\n{bad}")
        .assert()
        .success()
        .stdout(predicate::str::contains("-32700"))
        .stdout(predicate::str::contains("Parse error"));
}

#[test]
fn dap_reports_malformed_json_as_a_parse_error() {
    let mut command = Command::cargo_bin("cortex").unwrap();
    command
        .args(["dap"])
        .write_stdin("Content-Length: 5\r\n\r\n{bad}")
        .assert()
        .success()
        .stdout(predicate::str::contains("Parse error"));
}

#[test]
fn package_search_and_info_work_outside_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut search = Command::cargo_bin("cortex").unwrap();
    search
        .current_dir(dir.path())
        .args(["pkg", "search", "text", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"query\":\"text\""));
    let mut info = Command::cargo_bin("cortex").unwrap();
    info.current_dir(dir.path())
        .args(["pkg", "info", "text_basic", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\":\"text_basic\""));
}

#[test]
fn package_install_does_not_overwrite_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "app"]);
    new.assert().success();
    let project = dir.path().join("app");
    let mut install = Command::cargo_bin("cortex").unwrap();
    install
        .current_dir(&project)
        .args(["pkg", "install", "text_basic"]);
    install.assert().success();
    let package = project.join("packages/text_basic.cortex");
    let original = std::fs::read_to_string(&package).unwrap();
    std::fs::write(&package, format!("{original}\n# local edit\n")).unwrap();
    let mut again = Command::cargo_bin("cortex").unwrap();
    again
        .current_dir(&project)
        .args(["pkg", "install", "text_basic"])
        .assert()
        .success()
        .stdout(predicate::str::contains("already installed"));
    assert!(
        std::fs::read_to_string(&package)
            .unwrap()
            .contains("# local edit")
    );
}

#[test]
fn package_remove_deletes_the_signature() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "app"]);
    new.assert().success();
    let project = dir.path().join("app");
    let mut install = Command::cargo_bin("cortex").unwrap();
    install
        .current_dir(&project)
        .args(["pkg", "install", "text_basic"]);
    install.assert().success();
    let signature = project.join("packages/text_basic.cortex.sig");
    std::fs::write(&signature, "signature").unwrap();
    let mut remove = Command::cargo_bin("cortex").unwrap();
    remove
        .current_dir(&project)
        .args(["pkg", "remove", "text_basic"])
        .assert()
        .success();
    assert!(!signature.exists());
}

#[test]
fn package_install_verify_and_remove_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "app"]);
    new.assert().success();
    let project = dir.path().join("app");

    let mut install = Command::cargo_bin("cortex").unwrap();
    install
        .current_dir(&project)
        .args(["pkg", "install", "text_basic"]);
    install
        .assert()
        .success()
        .stdout(predicate::str::contains("installed text_basic"));

    let mut verify = Command::cargo_bin("cortex").unwrap();
    verify.current_dir(&project).args(["pkg", "verify"]);
    verify
        .assert()
        .success()
        .stdout(predicate::str::contains("verified 1 packages"));

    std::fs::write(
        project.join("main.cortex"),
        "use text_basic\nshow text_basic_upper(\"abc\")\n",
    )
    .unwrap();
    let mut run = Command::cargo_bin("cortex").unwrap();
    run.current_dir(&project).arg("run");
    run.assert()
        .success()
        .stdout(predicate::str::contains("ABC"));

    std::fs::write(
        project.join("packages/text_basic.cortex"),
        "show \"tampered\"\n",
    )
    .unwrap();
    let mut tampered = Command::cargo_bin("cortex").unwrap();
    tampered.current_dir(&project).args(["pkg", "verify"]);
    tampered
        .assert()
        .code(1)
        .stderr(predicate::str::contains("checksum mismatch"));

    let mut remove = Command::cargo_bin("cortex").unwrap();
    remove
        .current_dir(&project)
        .args(["pkg", "remove", "text_basic"]);
    remove
        .assert()
        .success()
        .stdout(predicate::str::contains("removed text_basic"));
}

#[test]
fn plugin_add_run_and_remove_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut new = Command::cargo_bin("cortex").unwrap();
    new.current_dir(dir.path()).args(["new", "app"]);
    new.assert().success();
    let project = dir.path().join("app");

    let mut add = Command::cargo_bin("cortex").unwrap();
    add.current_dir(&project).args(["plugin", "add", "trace"]);
    add.assert().success();
    assert!(project.join("plugins/trace.cortex").is_file());

    let mut run = Command::cargo_bin("cortex").unwrap();
    run.current_dir(&project)
        .args(["plugin", "run", "on_start"]);
    run.assert()
        .success()
        .stdout(predicate::str::contains("[trace] tracing enabled"));

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["plugin", "run", "nonsense"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown hook 'nonsense'"))
        .stderr(predicate::str::contains("on_start, on_run or on_build"));

    let mut remove = Command::cargo_bin("cortex").unwrap();
    remove
        .current_dir(&project)
        .args(["plugin", "remove", "trace"]);
    remove
        .assert()
        .success()
        .stdout(predicate::str::contains("removed plugin trace"));
}

#[test]
fn keygen_sign_and_verify_release_archive() {
    let dir = tempfile::tempdir().unwrap();
    let keys = dir.path().join("keys");
    let mut keygen = Command::cargo_bin("cortex").unwrap();
    keygen
        .args(["keygen", "--out", keys.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("public key hex"));
    assert!(keys.join("cortex-signing.key").is_file());
    assert!(keys.join("cortex-signing.pub").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(keys.join("cortex-signing.key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let archive = dir.path().join("artifact.tar.gz");
    std::fs::write(&archive, b"release bytes").unwrap();
    let mut sign = Command::cargo_bin("cortex").unwrap();
    sign.args([
        "sign",
        archive.to_str().unwrap(),
        "--key",
        keys.join("cortex-signing.key").to_str().unwrap(),
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("signed"));
    assert!(dir.path().join("artifact.tar.gz.sig").is_file());

    let mut verify = Command::cargo_bin("cortex").unwrap();
    verify
        .args([
            "verify",
            archive.to_str().unwrap(),
            "--public-key",
            keys.join("cortex-signing.pub").to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("verified"));

    std::fs::write(&archive, b"tampered bytes").unwrap();
    let mut tampered = Command::cargo_bin("cortex").unwrap();
    tampered
        .args(["verify", archive.to_str().unwrap()])
        .assert()
        .failure();
}

#[test]
fn keygen_refuses_to_overwrite_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = Command::cargo_bin("cortex").unwrap();
    first
        .args(["keygen", "--out", dir.path().to_str().unwrap()])
        .assert()
        .success();
    let mut second = Command::cargo_bin("cortex").unwrap();
    second
        .args(["keygen", "--out", dir.path().to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--force"));
    let mut forced = Command::cargo_bin("cortex").unwrap();
    forced
        .args(["keygen", "--out", dir.path().to_str().unwrap(), "--force"])
        .assert()
        .success();
}

#[test]
fn test_command_supports_json_and_filters() {
    let dir = tempfile::tempdir().unwrap();
    let tests = dir.path().join("tests");
    std::fs::create_dir(&tests).unwrap();
    std::fs::write(tests.join("alpha.cortex"), "show 1\n").unwrap();
    std::fs::write(tests.join("beta.cortex"), "show 2\n").unwrap();

    let mut all = Command::cargo_bin("cortex").unwrap();
    let output = all
        .current_dir(dir.path())
        .args(["test", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let summary: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("test summary is JSON");
    assert_eq!(summary["passed"], 2);
    assert_eq!(summary["failed"], 0);
    assert_eq!(summary["tests"].as_array().unwrap().len(), 2);

    let mut filtered = Command::cargo_bin("cortex").unwrap();
    let output = filtered
        .current_dir(dir.path())
        .args(["test", "--json", "--filter", "alpha"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(summary["passed"], 1);
    assert_eq!(summary["tests"][0]["name"], "tests/alpha.cortex");
}

#[test]
fn doctor_reports_project_health_as_json() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"demo\"\nversion = \"0.1.0\"\nentry = \"main.cortex\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("main.cortex"), "show 1\n").unwrap();

    let mut cmd = Command::cargo_bin("cortex").unwrap();
    let output = cmd
        .current_dir(dir.path())
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["ok"], true);
    let checks = report["checks"].as_array().unwrap();
    assert!(
        checks
            .iter()
            .any(|check| check["name"] == "entry" && check["status"] == "ok")
    );
    assert!(
        checks
            .iter()
            .any(|check| check["name"] == "lockfile" && check["status"] == "warn")
    );
    assert!(report["warnings"].as_u64().unwrap() > 0);

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["doctor"])
        .assert()
        .success()
        .stdout(predicate::str::contains("all checks passed ("))
        .stdout(predicate::str::contains("warnings)"));

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["doctor", "--strict"])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("warnings treated as errors"));

    let empty = tempfile::tempdir().unwrap();
    let mut broken = Command::cargo_bin("cortex").unwrap();
    let output = broken
        .current_dir(empty.path())
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["ok"], false);
}

#[test]
fn package_inspection_supports_json() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"demo\"\nversion = \"0.1.0\"\nentry = \"main.cortex\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("main.cortex"), "show 1\n").unwrap();

    let mut info = Command::cargo_bin("cortex").unwrap();
    let output = info
        .current_dir(dir.path())
        .args(["pkg", "info", "text_basic", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let record: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["name"], "text_basic");
    assert_eq!(record["installed"], false);

    let mut list = Command::cargo_bin("cortex").unwrap();
    let output = list
        .current_dir(dir.path())
        .args(["pkg", "list", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let catalog: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(catalog["packages"].as_array().unwrap().len() >= 30);

    let mut search = Command::cargo_bin("cortex").unwrap();
    let output = search
        .current_dir(dir.path())
        .args(["pkg", "search", "text", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let results: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(results["query"], "text");
    assert!(!results["packages"].as_array().unwrap().is_empty());
}

#[test]
fn package_signatures_are_verified_against_trusted_keys() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"demo\"\nversion = \"0.1.0\"\nentry = \"main.cortex\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("main.cortex"), "show 1\n").unwrap();
    let keys = dir.path().join("keys-a");
    let other_keys = dir.path().join("keys-b");

    let mut install = Command::cargo_bin("cortex").unwrap();
    install
        .current_dir(dir.path())
        .args(["pkg", "install", "text_basic"])
        .assert()
        .success();
    for out in [&keys, &other_keys] {
        let mut keygen = Command::cargo_bin("cortex").unwrap();
        keygen
            .args(["keygen", "--out", out.to_str().unwrap()])
            .assert()
            .success();
    }

    let mut trust = Command::cargo_bin("cortex").unwrap();
    trust
        .current_dir(dir.path())
        .args([
            "pkg",
            "trust",
            keys.join("cortex-signing.pub").to_str().unwrap(),
        ])
        .assert()
        .success();

    let mut unsigned = Command::cargo_bin("cortex").unwrap();
    unsigned
        .current_dir(dir.path())
        .args(["pkg", "verify"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("has no signature"));
    let mut unsigned_json = Command::cargo_bin("cortex").unwrap();
    let output = unsigned_json
        .current_dir(dir.path())
        .args(["pkg", "verify", "--json"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["ok"], false);
    assert!(
        report["error"]
            .as_str()
            .unwrap()
            .contains("has no signature")
    );

    let mut sign = Command::cargo_bin("cortex").unwrap();
    sign.current_dir(dir.path())
        .args([
            "pkg",
            "sign",
            "text_basic",
            "--key",
            keys.join("cortex-signing.key").to_str().unwrap(),
        ])
        .assert()
        .success();
    assert!(dir.path().join("packages/text_basic.cortex.sig").is_file());

    let mut verify = Command::cargo_bin("cortex").unwrap();
    verify
        .current_dir(dir.path())
        .args(["pkg", "verify"])
        .assert()
        .success()
        .stdout(predicate::str::contains("(1 signed)"));
    let mut verify_json = Command::cargo_bin("cortex").unwrap();
    let output = verify_json
        .current_dir(dir.path())
        .args(["pkg", "verify", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["ok"], true);
    assert_eq!(report["signed"], 1);

    let mut doctor = Command::cargo_bin("cortex").unwrap();
    let output = doctor
        .current_dir(dir.path())
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|check| { check["name"] == "signatures" && check["status"] == "ok" })
    );

    let mut untrust = Command::cargo_bin("cortex").unwrap();
    untrust
        .current_dir(dir.path())
        .args([
            "pkg",
            "untrust",
            keys.join("cortex-signing.pub").to_str().unwrap(),
        ])
        .assert()
        .success();
    let mut untrusted = Command::cargo_bin("cortex").unwrap();
    untrusted
        .current_dir(dir.path())
        .args(["pkg", "verify"])
        .assert()
        .success()
        .stdout(predicate::str::contains("(0 signed)"));

    let mut trust_other = Command::cargo_bin("cortex").unwrap();
    trust_other
        .current_dir(dir.path())
        .args([
            "pkg",
            "trust",
            other_keys.join("cortex-signing.pub").to_str().unwrap(),
        ])
        .assert()
        .success();
    let mut wrong_key = Command::cargo_bin("cortex").unwrap();
    wrong_key
        .current_dir(dir.path())
        .args(["pkg", "verify"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not trusted"));
}

#[test]
fn lint_fix_normalizes_whitespace_only() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show 1  \r\n").unwrap();

    let mut report = Command::cargo_bin("cortex").unwrap();
    report
        .args(["lint", file.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicate::str::contains("CTX900"));

    let mut fix = Command::cargo_bin("cortex").unwrap();
    fix.args(["lint", file.to_str().unwrap(), "--fix"])
        .assert()
        .success();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "show 1\n");
}

#[test]
fn test_command_can_list_and_fail_fast() {
    let dir = tempfile::tempdir().unwrap();
    let tests = dir.path().join("tests");
    std::fs::create_dir(&tests).unwrap();
    std::fs::write(tests.join("a_fail.cortex"), "assert(false)\n").unwrap();
    std::fs::write(tests.join("b_pass.cortex"), "show 2\n").unwrap();

    let mut list = Command::cargo_bin("cortex").unwrap();
    let output = list
        .current_dir(dir.path())
        .args(["test", "--list", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let listed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(listed["tests"].as_array().unwrap().len(), 2);

    let mut run = Command::cargo_bin("cortex").unwrap();
    let output = run
        .current_dir(dir.path())
        .args(["test", "--fail-fast", "--json"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(summary["failed"], 1);
    assert_eq!(summary["tests"].as_array().unwrap().len(), 1);
}

#[test]
fn test_command_rejects_empty_runs_and_reports_timing() {
    let dir = tempfile::tempdir().unwrap();

    let mut empty = Command::cargo_bin("cortex").unwrap();
    empty
        .current_dir(dir.path())
        .arg("test")
        .assert()
        .failure()
        .stdout(predicate::str::contains("no tests found"));

    let mut allowed = Command::cargo_bin("cortex").unwrap();
    allowed
        .current_dir(dir.path())
        .args(["test", "--allow-empty"])
        .assert()
        .success();

    let tests = dir.path().join("tests");
    std::fs::create_dir(&tests).unwrap();
    std::fs::write(tests.join("alpha.cortex"), "show 1\n").unwrap();

    let mut unmatched = Command::cargo_bin("cortex").unwrap();
    unmatched
        .current_dir(dir.path())
        .args(["test", "--filter", "nope"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("0 tests matched \"nope\""));

    let mut timed = Command::cargo_bin("cortex").unwrap();
    timed
        .current_dir(dir.path())
        .args(["test", "--timing"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 passed; 0 failed in"))
        .stdout(predicate::str::contains("ms  ok"));

    let mut json = Command::cargo_bin("cortex").unwrap();
    let output = json
        .current_dir(dir.path())
        .args(["test", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(summary["duration_ms"].as_f64().is_some());
    assert!(summary["tests"][0]["duration_ms"].as_f64().is_some());
}

fn dap_send(stdin: &mut ChildStdin, message: &Value) {
    let body = serde_json::to_vec(message).unwrap();
    write!(stdin, "Content-Length: {}\r\n\r\n", body.len()).unwrap();
    stdin.write_all(&body).unwrap();
    stdin.flush().unwrap();
}

fn dap_recv(stdout: &mut BufReader<ChildStdout>) -> Value {
    let mut length = None;
    loop {
        let mut line = String::new();
        assert!(stdout.read_line(&mut line).unwrap() > 0, "DAP closed");
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = Some(value.trim().parse::<usize>().unwrap());
        }
    }
    let mut body = vec![0; length.unwrap()];
    stdout.read_exact(&mut body).unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[test]
fn dap_stops_at_breakpoints_and_continues() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show 1\nshow 2\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "initialize");
    assert_eq!(dap_recv(&mut stdout)["event"], "initialized");
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": file, "stopOnEntry": false } }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "launch");
    dap_send(
        &mut stdin,
        &json!({
            "seq": 3,
            "type": "request",
            "command": "setBreakpoints",
            "arguments": {
                "source": { "path": file },
                "breakpoints": [{ "line": 2 }]
            }
        }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "setBreakpoints");
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "configurationDone", "arguments": {} }),
    );

    let stopped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert_eq!(stopped["body"]["reason"], "breakpoint");
    dap_send(
        &mut stdin,
        &json!({ "seq": 5, "type": "request", "command": "evaluate", "arguments": { "expression": "len", "frameId": 0 } }),
    );
    assert_eq!(dap_recv(&mut stdout)["body"]["result"], "len");
    dap_send(
        &mut stdin,
        &json!({ "seq": 6, "type": "request", "command": "stackTrace", "arguments": { "threadId": 1 } }),
    );
    let trace = dap_recv(&mut stdout);
    assert_eq!(trace["body"]["stackFrames"][0]["line"], 2);
    dap_send(
        &mut stdin,
        &json!({ "seq": 7, "type": "request", "command": "continue", "arguments": { "threadId": 1 } }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "continue");

    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "exited" {
            assert_eq!(message["body"]["exitCode"], 0);
            break;
        }
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn dap_breakpoints_work_in_imported_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("lib")).unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"dap-demo\"\nentry = \"main.cortex\"\n",
    )
    .unwrap();
    let util = dir.path().join("lib/util.cortex");
    std::fs::write(&util, "func util_value {\n  return 3\n}\n").unwrap();
    let main = dir.path().join("main.cortex");
    std::fs::write(&main, "use lib.util\nshow util_value()\n").unwrap();

    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .current_dir(dir.path())
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    dap_recv(&mut stdout);
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": main } }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({
            "seq": 3,
            "type": "request",
            "command": "setBreakpoints",
            "arguments": {
                "source": { "path": util },
                "breakpoints": [{ "line": 2 }]
            }
        }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "configurationDone", "arguments": {} }),
    );
    let stopped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert_eq!(stopped["body"]["reason"], "breakpoint");
    dap_send(
        &mut stdin,
        &json!({ "seq": 5, "type": "request", "command": "continue", "arguments": { "threadId": 1 } }),
    );
    dap_recv(&mut stdout);
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "exited" {
            assert_eq!(message["body"]["exitCode"], 0);
            break;
        }
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn pkg_install_version_requires_a_registry() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cortex.toml"), "name = \"demo\"\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["pkg", "install", "remote", "--version", "1.0.0"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--version requires --registry"));
}

#[test]
fn dap_conditional_breakpoint_and_set_variable() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "x = 0\nwhile x < 5:\n  x = x + 1\n  show x\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    dap_recv(&mut stdout);
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": file } }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({
            "seq": 3,
            "type": "request",
            "command": "setBreakpoints",
            "arguments": {
                "source": { "path": file },
                "breakpoints": [{ "line": 4, "condition": "x == 3" }]
            }
        }),
    );
    let response = dap_recv(&mut stdout);
    assert_eq!(response["body"]["breakpoints"][0]["verified"], true);
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "configurationDone", "arguments": {} }),
    );

    let stopped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert_eq!(stopped["body"]["reason"], "breakpoint");
    dap_send(
        &mut stdin,
        &json!({ "seq": 5, "type": "request", "command": "evaluate", "arguments": { "expression": "x", "frameId": 0 } }),
    );
    assert_eq!(dap_recv(&mut stdout)["body"]["result"], "3");
    dap_send(
        &mut stdin,
        &json!({
            "seq": 6,
            "type": "request",
            "command": "setVariable",
            "arguments": { "variablesReference": 2, "name": "x", "value": "9" }
        }),
    );
    assert_eq!(dap_recv(&mut stdout)["body"]["value"], "9");
    dap_send(
        &mut stdin,
        &json!({ "seq": 7, "type": "request", "command": "evaluate", "arguments": { "expression": "x + 1", "frameId": 0 } }),
    );
    assert_eq!(dap_recv(&mut stdout)["body"]["result"], "10");
    dap_send(
        &mut stdin,
        &json!({ "seq": 8, "type": "request", "command": "continue", "arguments": { "threadId": 1 } }),
    );
    dap_recv(&mut stdout);
    let mut output = String::new();
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "output" {
            output.push_str(message["body"]["output"].as_str().unwrap_or_default());
        }
        if message["event"] == "exited" {
            assert_eq!(message["body"]["exitCode"], 0);
            break;
        }
    }
    assert!(output.contains("9\n"), "{output:?}");
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn dap_logpoints_emit_output_without_stopping() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "x = 0\nwhile x < 3:\n  x = x + 1\n  show x\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    dap_recv(&mut stdout);
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": file } }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({
            "seq": 3,
            "type": "request",
            "command": "setBreakpoints",
            "arguments": {
                "source": { "path": file },
                "breakpoints": [{ "line": 4, "logMessage": "seen {x}" }]
            }
        }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "configurationDone", "arguments": {} }),
    );

    let mut logs = Vec::new();
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            panic!("logpoint must not stop");
        }
        if message["event"] == "output" && message["body"]["category"] == "console" {
            logs.push(
                message["body"]["output"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        if message["event"] == "exited" {
            assert_eq!(message["body"]["exitCode"], 0);
            break;
        }
    }
    assert_eq!(logs, vec!["seen 1\n", "seen 2\n", "seen 3\n"]);
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn dap_step_in_and_step_out_cross_function_frames() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "func f x:\n  show x\n  return x\ny = f 1\nshow y\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    dap_recv(&mut stdout);
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": file } }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({
            "seq": 3,
            "type": "request",
            "command": "setBreakpoints",
            "arguments": {
                "source": { "path": file },
                "breakpoints": [{ "line": 4 }]
            }
        }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "configurationDone", "arguments": {} }),
    );
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break;
        }
    }
    dap_send(
        &mut stdin,
        &json!({ "seq": 5, "type": "request", "command": "stepIn", "arguments": { "threadId": 1 } }),
    );
    dap_recv(&mut stdout);
    let stepped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert_eq!(stepped["body"]["reason"], "step");
    dap_send(
        &mut stdin,
        &json!({ "seq": 6, "type": "request", "command": "stackTrace", "arguments": { "threadId": 1 } }),
    );
    let trace = dap_recv(&mut stdout);
    assert!(
        trace["body"]["stackFrames"][0]["name"]
            .as_str()
            .unwrap()
            .contains('f')
    );
    dap_send(
        &mut stdin,
        &json!({ "seq": 7, "type": "request", "command": "stepOut", "arguments": { "threadId": 1 } }),
    );
    dap_recv(&mut stdout);
    let stepped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert!(matches!(
        stepped["body"]["reason"].as_str(),
        Some("step" | "breakpoint")
    ));
    dap_send(
        &mut stdin,
        &json!({ "seq": 8, "type": "request", "command": "stackTrace", "arguments": { "threadId": 1 } }),
    );
    let trace = dap_recv(&mut stdout);
    assert!(
        trace["body"]["stackFrames"][0]["name"]
            .as_str()
            .unwrap()
            .contains("main")
    );
    dap_send(
        &mut stdin,
        &json!({ "seq": 9, "type": "request", "command": "continue", "arguments": { "threadId": 1 } }),
    );
    dap_recv(&mut stdout);
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "exited" {
            assert_eq!(message["body"]["exitCode"], 0);
            break;
        }
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn dap_pause_stops_a_running_program() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "x = 0\nwhile true:\n  x = x + 1\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    dap_recv(&mut stdout);
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": file } }),
    );
    dap_recv(&mut stdout);
    dap_send(
        &mut stdin,
        &json!({ "seq": 3, "type": "request", "command": "configurationDone", "arguments": {} }),
    );
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "pause", "arguments": { "threadId": 1 } }),
    );
    let stopped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert_eq!(stopped["body"]["reason"], "pause");
    dap_send(
        &mut stdin,
        &json!({ "seq": 5, "type": "request", "command": "disconnect", "arguments": {} }),
    );
    dap_recv(&mut stdout);
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "exited" {
            break;
        }
    }
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn ai_packages_install_and_compute_expected_values() {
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
        .args([
            "pkg",
            "install",
            "ai_vector",
            "ai_linear",
            "ai_knn",
            "ai_metrics",
            "ai_nlp",
        ])
        .assert()
        .success();

    let program = r#"use ai_vector
use ai_linear
use ai_knn
use ai_metrics
use ai_nlp

assert_eq(ai_vector_dot([1, 2, 3], [4, 5, 6]), 32)
assert(abs(ai_vector_cosine([1, 2, 3], [1, 2, 3]) - 1) < 0.0001)
assert_eq(ai_vector_add([1, 2], [3, 4]), [4, 6])
assert_eq(ai_vector_argmax([1, 9, 3]), 1)
assert(abs(ai_vector_norm([3, 4]) - 5) < 0.0001)
assert(abs(sum_list(ai_vector_softmax([1.0, 2.0, 3.0])) - 1) < 0.0001)

model = ai_linear_fit([1, 2, 3], [2, 4, 6])
assert(abs(model[0] - 2) < 0.0001)
assert(abs(model[1]) < 0.0001)
assert(abs(ai_linear_predict(model, 4) - 8) < 0.0001)
assert(abs(ai_linear_r2(model, [1, 2, 3], [2, 4, 6]) - 1) < 0.0001)
trained = ai_linear_train([1, 2, 3], [2, 4, 6], 0.01, 2000)
assert(abs(trained[0] - 2) < 0.1)

train_x = [[0], [1], [10], [11]]
train_y = ["a", "a", "b", "b"]
assert_eq(ai_knn_classify(train_x, train_y, [0.2], 1), "a")
assert_eq(ai_knn_classify(train_x, train_y, [10.4], 3), "b")
assert(abs(ai_knn_accuracy(train_x, train_y, train_x, train_y, 1) - 1) < 0.0001)

predicted = [1, 0, 1, 1]
actual = [1, 0, 0, 1]
assert(abs(ai_metrics_accuracy(predicted, actual) - 0.75) < 0.0001)
assert(abs(ai_metrics_precision(predicted, actual, 1) - 2.0 / 3.0) < 0.0001)
assert(abs(ai_metrics_recall(predicted, actual, 1) - 1) < 0.0001)
matrix = ai_metrics_confusion(predicted, actual, 1)
assert_eq(matrix["tp"], 2)
assert_eq(matrix["fp"], 1)

assert_eq(ai_nlp_tokenize("The Cat the"), ["the", "cat", "the"])
assert_eq(ai_nlp_most_common("the cat the dog the"), "the")
assert(abs(ai_nlp_cosine_texts("a b c", "a b c") - 1) < 0.0001)
assert(abs(ai_nlp_jaccard("a b", "a b c") - 2.0 / 3.0) < 0.0001)

show "ALL AI PACKAGES OK"
"#;
    std::fs::write(project.join("main.cortex"), program).unwrap();

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .arg("run")
        .assert()
        .success()
        .stdout(predicate::str::contains("ALL AI PACKAGES OK"));
}

#[test]
fn project_run_reads_stdin_and_build_expands_imports() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::write(
        project.join("helpers.cortex"),
        "func greet name {\n  return \"hi \" + name\n}\n",
    )
    .unwrap();
    std::fs::write(
        project.join("main.cortex"),
        "use helpers\ninput first\nsecond = read_line()\nshow greet(first)\nshow greet(second)\n",
    )
    .unwrap();

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .write_stdin("Ali\nSara\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("hi Ali"))
        .stdout(predicate::str::contains("hi Sara"));

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["build", "main.cortex", "--bytecode"])
        .assert()
        .success();
    assert!(project.join("main.cortexc").is_file());

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortexc"])
        .write_stdin("Omar\nLina\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("hi Omar"))
        .stdout(predicate::str::contains("hi Lina"));
}

#[test]
fn stdlib_string_repeat_clamp_and_at_member_work() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::write(
        project.join("main.cortex"),
        "assert_eq(type(clamp_num(5, 0, 3)), \"int\")\nassert_eq(clamp_num(5, 0, 3), 3)\nassert_eq(clamp_num(5.5, 0, 3), 3.0)\nassert_eq(\"ab\" * 3, \"ababab\")\nassert_eq(3 * \"x\", \"xxx\")\nclass P {\n  func at {\n    return 7\n  }\n}\np = P()\nassert_eq(p.at(), 7)\nassert_eq(snake(\"helloWorld\"), \"hello_world\")\nassert_eq(snake(\"HTTPServer\"), \"http_server\")\nassert_eq(kebab(\"helloWorld\"), \"hello-world\")\nassert_eq(pad_left(\"x\", 3), \"  x\")\nassert_eq(pad_right(\"x\", 3, \"-\"), \"x--\")\nshow \"stdlib ok\"\n",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("stdlib ok"));
}

#[test]
fn input_is_usable_as_a_parameter_and_expression() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::write(
        project.join("main.cortex"),
        "func f input {\n  return slice(input, 0, len(input))\n}\nshow f([1, 2, 3])\n",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[1, 2, 3]"));
}

#[test]
fn pkg_list_works_outside_a_project() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["pkg", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ai_linear"));
}

#[test]
fn pkg_global_trust_works_outside_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("trusted-keys.txt");
    let public = dir.path().join("trusted.pub");
    let key = "a".repeat(64);
    std::fs::write(&public, &key).unwrap();

    let mut trust = Command::cargo_bin("cortex").unwrap();
    trust
        .current_dir(dir.path())
        .env("CORTEX_TRUSTED_KEYS_FILE", &store)
        .args(["pkg", "trust", public.to_str().unwrap(), "--global"]);
    trust
        .assert()
        .success()
        .stdout(predicate::str::contains("trusted"));

    let mut keys = Command::cargo_bin("cortex").unwrap();
    keys.current_dir(dir.path())
        .env("CORTEX_TRUSTED_KEYS_FILE", &store)
        .args(["pkg", "keys", "--global"]);
    keys.assert().success().stdout(format!("{key}\n"));

    let mut untrust = Command::cargo_bin("cortex").unwrap();
    untrust
        .current_dir(dir.path())
        .env("CORTEX_TRUSTED_KEYS_FILE", &store)
        .args(["pkg", "untrust", public.to_str().unwrap(), "--global"]);
    untrust
        .assert()
        .success()
        .stdout(predicate::str::contains("untrusted"));

    let mut empty = Command::cargo_bin("cortex").unwrap();
    empty
        .current_dir(dir.path())
        .env("CORTEX_TRUSTED_KEYS_FILE", &store)
        .args(["pkg", "keys", "--global"]);
    empty
        .assert()
        .success()
        .stdout(predicate::str::contains("no trusted keys"));
}

#[test]
fn canvas_draws_expected_pixels() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::write(
        project.join("main.cortex"),
        "canvas_new(4, 4)\ncanvas_clear(0, 0, 0, 255)\nassert_eq(canvas_width(), 4)\nassert_eq(canvas_height(), 4)\nassert_eq(canvas_get(0, 0), [0, 0, 0, 255])\ncanvas_pixel(1, 1, 255, 0, 0, 255)\nassert_eq(canvas_get(1, 1), [255, 0, 0, 255])\ncanvas_fill_rect(0, 0, 2, 2, 0, 255, 0, 255)\nassert_eq(canvas_get(0, 0), [0, 255, 0, 255])\nassert_eq(canvas_get(2, 2), [0, 0, 0, 255])\ncanvas_line(0, 3, 3, 3, 0, 0, 255, 255)\nassert(canvas_get(2, 3)[2] > 100)\ncanvas_circle(2, 2, 1, 255, 255, 0, 255)\nassert(canvas_get(1, 2)[0] > 100)\nshow \"canvas ok\"\n",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("canvas ok"));
}

#[test]
fn json_package_and_replace_literal_work() {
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
        .args(["pkg", "install", "json"])
        .assert()
        .success();
    std::fs::write(
        project.join("main.cortex"),
        r#"use json
assert_eq(json_string("a\"b"), "\"a\\\"b\"")
assert_eq(replace_literal("a\\b", "\\", "\\\\"), "a\\\\b")
show "json ok"
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("json ok"));
}

#[test]
fn int_rejects_nan() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("nan.cortex"),
        "show int(sqrt(0 - 1))
",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "nan.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("int cannot convert"));
}

#[test]
fn run_respects_heap_limit() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("big.cortex"),
        r#"set s to "x" * 100000
show len(s)
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "--heap", "4096", "big.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("heap memory limit exceeded"))
        .stderr(predicate::str::contains("4096 bytes"))
        .stderr(predicate::str::contains("--heap"));
}

#[test]
fn run_accepts_suffixed_heap_limits() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("small.cortex"), "show 1\n").unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "--heap", "512mb", "small.cortex"])
        .assert()
        .success()
        .stdout("1\n");
}

#[test]
fn run_for_range_and_for_each() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("loops.cortex"),
        r#"set total to 0
for i from 1 to 3 {
  set total to total + i
}
show total
set values to [10, 20, 30]
set sum to 0
for each value in values {
  set sum to sum + value
}
show sum
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "loops.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("6\n60"));
}

#[test]
fn for_loops_cover_strings_dicts_break_continue_and_nested() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("loops_all.cortex"),
        r#"set text to "ab"
set chars to ""
for each ch in text {
  set chars to chars + ch
}
show chars
set data to {"a": 1, "b": 2}
set sum to 0
for each key in data {
  set sum to sum + data[key]
}
show sum
set seen to 0
for i from 1 to 10 {
  if i == 3 { continue }
  if i == 8 { break }
  set seen to seen + 1
}
show seen
set nested to 0
for i from 1 to 3 {
  for j from 1 to 3 {
    set nested to nested + 1
  }
}
show nested
set million to 0
for i from 1 to 1000000 {
  set million to million + 1
}
show million
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "loops_all.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ab\n3\n6\n9\n1000000"));
}

#[test]
fn web_builtins_fail_on_the_native_host() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("web.cortex");
    std::fs::write(&file, "web_render(\"<p>x</p>\")\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("CTX302"))
        .stderr(predicate::str::contains("requires the web target"))
        .stderr(predicate::str::contains("هدف الويب"));
}

#[test]
fn web_fetch_rejects_non_string_handlers() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("handlers.cortex"),
        r#"func got text { show text }
func fail text { show text }
web_fetch("data.json", got, fail)
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "handlers.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX302"))
        .stderr(predicate::str::contains("web_fetch expects strings"));
}

#[test]
fn web_post_and_web_request_validate_handlers_and_methods() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("post_handlers.cortex"),
        r#"func got text { show text }
func fail text { show text }
web_post("data.json", "body", got, fail)
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "post_handlers.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX302"))
        .stderr(predicate::str::contains("web_post expects strings"));

    std::fs::write(
        dir.path().join("bad_method.cortex"),
        r#"func got text { show text }
func fail text { show text }
web_request("TRACE", "data.json", "{}", "", 0, got, fail)
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "bad_method.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX302"))
        .stderr(predicate::str::contains("web_request method must be"));
}

#[test]
fn html_escape_blocks_script_and_attribute_injection() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("escape.cortex"),
        r#"show html_escape("<script>alert('x')</script>")
show html_escape("\" onerror=\"x")
show html_escape("🐄 <b>")
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "escape.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;\n&quot; onerror=&quot;x\n🐄 &lt;b&gt;",
        ));
}

#[test]
fn repeat_native_and_statement_work() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("repeat.cortex"),
        "show repeat(\"ab\", 3)\nrepeat 3 times { show \"x\" }\n",
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "repeat.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ababab"))
        .stdout(predicate::str::contains("x"));
}

#[test]
fn all_catalog_packages_compile() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = std::fs::read_to_string(root.join("packages/catalog.tsv")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    for line in catalog.lines().skip(1) {
        let name = line.split('\t').next().unwrap();
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["pkg", "install", name])
            .assert()
            .success();
        std::fs::write(
            project.join("main.cortex"),
            format!("use {name}\nshow \"ok\"\n"),
        )
        .unwrap();
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["check", "main.cortex"])
            .assert()
            .success();
    }
}

#[test]
fn text_basic_package_behaves() {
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
        .args(["pkg", "install", "text_basic"])
        .assert()
        .success();
    std::fs::write(
        project.join("main.cortex"),
        r#"use text_basic
assert_eq(text_basic_upper("ab"), "AB")
assert_eq(text_basic_repeat("ab", 2), "abab")
show "text ok"
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("text ok"));
}

#[test]
fn host_io_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("io.cortex"),
        r#"write_file("out.txt", "hello")
append_file("out.txt", " world")
assert_eq(read_file("out.txt"), "hello world")
assert_eq(file_exists("out.txt"), true)
assert_eq(file_exists("missing.txt"), false)
assert_eq(env("CORTEX_TEST_ENV"), "value")
assert_eq(args(), ["a", "b"])
sleep(0.01)
show "io ok"
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .env("CORTEX_TEST_ENV", "value")
        .args(["run", "io.cortex", "a", "b"])
        .assert()
        .success()
        .stdout(predicate::str::contains("io ok"));
}

#[test]
fn templates_scaffold_update_and_run() {
    for name in ["blank", "cli", "web", "ai", "robotics", "game"] {
        let dir = tempfile::tempdir().unwrap();
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(dir.path())
            .args(["new", "app", "--template", name])
            .assert()
            .success();
        let project = dir.path().join("app");
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["pkg", "update"])
            .assert()
            .success();
        if name == "web" {
            Command::cargo_bin("cortex")
                .unwrap()
                .current_dir(&project)
                .args(["build", "main.cortex", "--emit", "web"])
                .assert()
                .success();
            continue;
        }
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["run", "main.cortex"])
            .assert()
            .success();
    }
}

#[test]
fn catalog_packages_have_behavior_cases() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cases = std::fs::read_to_string(root.join("packages/behavior.tsv")).unwrap();
    let catalog = std::fs::read_to_string(root.join("packages/catalog.tsv")).unwrap();
    let packages: Vec<&str> = catalog
        .lines()
        .skip(1)
        .filter_map(|line| line.split('\t').next())
        .collect();
    let mut covered = std::collections::HashSet::new();
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    for line in cases.lines().skip(1) {
        let mut parts = line.splitn(3, '\t');
        let (Some(package), Some(expression), Some(expected)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        assert!(
            packages.contains(&package),
            "behavior case for unknown package '{package}'"
        );
        covered.insert(package);
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["pkg", "install", package])
            .assert()
            .success();
        std::fs::write(
            project.join("main.cortex"),
            format!("use {package}\nshow {expression}\n"),
        )
        .unwrap();
        let output = Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["run", "main.cortex"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{package}: run failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if let (Ok(actual_number), Ok(expected_number)) =
            (actual.parse::<f64>(), expected.parse::<f64>())
        {
            assert!(
                (actual_number - expected_number).abs() < 1e-6,
                "{package}: {expression} expected {expected}, got {actual}"
            );
        } else {
            assert_eq!(actual, expected, "{package}: {expression}");
        }
    }
    for package in packages {
        assert!(
            covered.contains(package),
            "package '{package}' has no behavior case"
        );
    }
}

#[test]
fn catalog_packages_reject_invalid_input() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cases = std::fs::read_to_string(root.join("packages/behavior_errors.tsv")).unwrap();
    let catalog = std::fs::read_to_string(root.join("packages/catalog.tsv")).unwrap();
    let packages: Vec<&str> = catalog
        .lines()
        .skip(1)
        .filter_map(|line| line.split('\t').next())
        .collect();
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    let mut installed = std::collections::HashSet::new();
    for line in cases.lines().skip(1) {
        let mut parts = line.splitn(3, '\t');
        let (Some(package), Some(expression), Some(expected)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        assert!(
            packages.contains(&package),
            "invalid-input case for unknown package '{package}'"
        );
        if installed.insert(package.to_string()) {
            Command::cargo_bin("cortex")
                .unwrap()
                .current_dir(&project)
                .args(["pkg", "install", package])
                .assert()
                .success();
        }
        std::fs::write(
            project.join("main.cortex"),
            format!("use {package}\nshow {expression}\n"),
        )
        .unwrap();
        let output = Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["run", "main.cortex"])
            .output()
            .unwrap();
        assert!(
            !output.status.success(),
            "{package}: {expression} should have failed"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(expected),
            "{package}: {expression} expected error containing '{expected}', got: {stderr}"
        );
    }
}

#[test]
fn canvas_text_rejects_unbounded_font_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("text.cortex");
    std::fs::write(&file, "canvas_text(\"x\", 0, 0, 30000, 0, 0, 0, 255)\n").unwrap();
    let mut command = Command::cargo_bin("cortex").unwrap();
    command
        .args(["run", file.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("font size must be between"));
}

#[test]
fn graphics_api_renders_text_paths_and_images() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");
    std::fs::write(
        project.join("main.cortex"),
        r#"canvas_new(200, 100)
canvas_clear(255, 255, 255, 255)
assert(canvas_text_width("Hello", 20) > 10)
assert(canvas_text_height("Hello", 20) > 10)
canvas_text("Hello مرحبا", 4, 30, 20, 0, 0, 0, 255)
canvas_path_begin()
canvas_move_to(10, 60)
canvas_line_to(60, 90)
canvas_line_to(10, 90)
canvas_path_close()
canvas_fill(255, 0, 0, 255)
assert(canvas_get(20, 85)[0] > 200)
canvas_push()
canvas_translate(100, 0)
canvas_fill_rect(0, 0, 10, 10, 0, 0, 255, 255)
canvas_pop()
assert(canvas_get(105, 5)[2] > 200)
set id to canvas_image_from_base64("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==")
assert_eq(canvas_image_width(id), 1)
assert_eq(canvas_image_height(id), 1)
assert_eq(canvas_image_get(id, 0, 0), [255, 0, 0, 255])
canvas_image_draw_scaled(id, 150, 10, 20, 20)
assert(canvas_get(155, 15)[0] > 200)
show "graphics ok"
"#,
    )
    .unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("graphics ok"));
}

#[test]
fn ml_examples_run() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for example in ["ml_linear.cortex", "ml_knn.cortex", "gui_mandelbrot.cortex"] {
        Command::cargo_bin("cortex")
            .unwrap()
            .arg("run")
            .arg(root.join("examples").join(example))
            .assert()
            .success();
    }
}

#[test]
fn matrix_stats_probability_packages_compute_expected_values() {
    let dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["new", "app"])
        .assert()
        .success();
    let project = dir.path().join("app");

    for package in [
        "stats_correlation",
        "stats_moving",
        "stats_outlier",
        "matrix_stats",
        "matrix_transform",
        "probability_basic",
        "probability_dist",
        "probability_odds",
        "probability_sampling",
    ] {
        Command::cargo_bin("cortex")
            .unwrap()
            .current_dir(&project)
            .args(["pkg", "install", package])
            .assert()
            .success();
    }

    let program = r#"use stats_correlation
use stats_moving
use stats_outlier
use matrix_stats
use matrix_transform
use probability_basic
use probability_dist
use probability_odds
use probability_sampling

assert(abs(stats_correlation_covariance([1, 2, 3], [2, 4, 6]) - 4.0 / 3.0) < 0.0001)
assert(abs(stats_correlation_pearson([1, 2, 3], [2, 4, 6]) - 1) < 0.0001)
assert(abs(stats_correlation_spearman([1, 2, 3], [10, 20, 30]) - 1) < 0.0001)

sma = stats_moving_sma([1, 2, 3, 4, 5], 3)
assert_eq(len(sma), 3)
assert(abs(sma[0] - 2) < 0.0001)
assert(abs(sma[1] - 3) < 0.0001)
assert(abs(sma[2] - 4) < 0.0001)
ema = stats_moving_ema([1, 2, 3], 0.5)
assert(abs(ema[0] - 1) < 0.0001)
assert(abs(ema[1] - 1.5) < 0.0001)
assert(abs(ema[2] - 2.25) < 0.0001)

assert_eq(stats_outlier_outliers([1, 2, 3, 4, 100]), [100])
assert_eq(stats_outlier_zscore_outliers([1, 2, 3, 4, 100], 1.5), [100])

m = [[1, 2], [3, 4]]
assert_eq(matrix_stats_sum(m), 10)
assert(abs(matrix_stats_mean(m) - 2.5) < 0.0001)
assert_eq(matrix_stats_row_sums(m), [3, 7])
assert_eq(matrix_stats_col_sums(m), [4, 6])
assert_eq(matrix_stats_trace(m), 5)

rot = matrix_transform_rotation(90)
assert(abs(rot[0][0]) < 0.0001)
assert(abs(rot[0][1] + 1) < 0.0001)
assert(abs(rot[1][0] - 1) < 0.0001)
assert(abs(rot[1][1]) < 0.0001)
assert_eq(matrix_transform_scaling(2, 3), [[2, 0], [0, 3]])
assert_eq(matrix_transform_translation(5, 6), [[1, 0, 5], [0, 1, 6], [0, 0, 1]])
assert_eq(matrix_transform_apply([[2, 0], [0, 3]], [1, 2]), [[2], [6]])

assert(abs(probability_basic_expected([1, 2], [0.5, 0.5]) - 1.5) < 0.0001)
assert(abs(probability_dist_normal_cdf(0, 0, 1) - 0.5) < 0.0001)
assert(abs(probability_dist_normal_cdf(1.96, 0, 1) - 0.975) < 0.001)
assert(abs(probability_dist_binomial_pmf(4, 2, 0.5) - 0.375) < 0.0001)
assert(abs(probability_dist_binomial_cdf(4, 2, 0.5) - 0.6875) < 0.0001)

assert(abs(probability_odds_from_odds(1) - 0.5) < 0.0001)
assert(abs(probability_odds_from_odds(3) - 0.75) < 0.0001)
assert(abs(probability_odds_log_odds(0.5)) < 0.0001)
assert_eq(probability_odds_log_odds(1), null)

assert_eq(probability_sampling_sample([1, 2, 3], 5), [1, 2, 3])
s = probability_sampling_shuffle([1, 2, 3])
assert_eq(len(s), 3)
assert(contains(s, 1))
assert(contains(s, 2))
assert(contains(s, 3))
assert_eq(probability_sampling_weighted_choice([10, 20], [1, 0]), 10)

show "MATRIX/STATS/PROBABILITY OK"
"#;
    std::fs::write(project.join("main.cortex"), program).unwrap();

    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(&project)
        .args(["run", "main.cortex"])
        .assert()
        .success()
        .stdout(predicate::str::contains("MATRIX/STATS/PROBABILITY OK"));
}

#[cfg(unix)]
#[test]
fn pkg_list_piped_to_head_does_not_panic() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("cortex.toml"), "name = \"piped\"\n").unwrap();
    let bin = env!("CARGO_BIN_EXE_cortex");
    let output = std::process::Command::new("sh")
        .current_dir(dir.path())
        .arg("-c")
        .arg(format!("\"{bin}\" pkg list | head -3"))
        .output()
        .unwrap();
    assert!(output.status.success(), "status: {:?}", output.status);
    assert!(
        output.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn read_dir_lists_sorted_entries_including_hidden_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("files")).unwrap();
    std::fs::write(dir.path().join("files/b.txt"), "b").unwrap();
    std::fs::write(dir.path().join("files/a.txt"), "a").unwrap();
    std::fs::write(dir.path().join("files/.hidden"), "h").unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show join(read_dir(\"files\"), \",\")\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert().success().stdout(".hidden,a.txt,b.txt\n");
}

#[test]
fn stat_reports_kind_and_size() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.txt"), "hello").unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "info = stat(\"data.txt\")\nshow info[\"kind\"]\nshow str(info[\"size\"])\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert().success().stdout("file\n5\n");
}

#[test]
fn read_dir_and_stat_respect_the_sandbox() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.txt");
    std::fs::write(&secret, "secret").unwrap();
    let secret_path = secret.display().to_string().replace('\\', "/");

    std::fs::write(dir.path().join("main.cortex"), "show read_dir(\"../\")\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("sandbox"));

    std::fs::write(
        dir.path().join("main.cortex"),
        format!("show stat(\"{secret_path}\")[\"kind\"]\n"),
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("sandbox"));
}

#[cfg(unix)]
#[test]
fn stat_reports_symlinks_and_rejects_escapes() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("secret.txt");
    std::fs::write(&target, "secret").unwrap();
    symlink(&target, dir.path().join("escape.txt")).unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show stat(\"escape.txt\")[\"kind\"]\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("sandbox"));

    let inside = dir.path().join("inside.txt");
    std::fs::write(&inside, "x").unwrap();
    symlink(&inside, dir.path().join("link.txt")).unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show stat(\"link.txt\")[\"kind\"]\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .env("CORTEX_SANDBOX_ROOT", dir.path())
        .args(["run", "main.cortex"]);
    cmd.assert().success().stdout("symlink\n");
}

#[test]
fn unicode_display_width_and_graphemes_match_the_cowsay_bubble() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "text = \"مرحبا Cortex 🐄 漢字\"\nshow str(display_width(text))\nshow str(grapheme_count(text))\nw = display_width(text)\ntop = \"+\" + repeat(\"-\", w + 2) + \"+\"\nmid = \"| \" + text + \" |\"\nif display_width(top) == display_width(mid) { show \"match\" } else { show \"mismatch\" }\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("20\n17\nmatch\n");
}

#[test]
fn push_scales_linearly() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "set items to []\nset i to 0\nwhile i < 16000 {\n  set items to push(items, i)\n  set i to i + 1\n}\nshow str(len(items))\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("16000\n");
}

#[test]
fn push_and_pop_mutate_the_shared_list() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "set a to [1]\nset b to a\nset a to push(a, 2)\nshow str(len(b))\nset c to pop(a)\nshow str(len(c))\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("2\n1\n");
}

#[test]
fn plain_repl_handles_help_and_bare_expressions() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain"])
        .write_stdin(":help\n1 + 2\n\"hi\"\n[1, 2]\nif 1 < 2 {\nshow \"block\"\n}\nexit\n");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("commands:"))
        .stdout(predicate::str::contains("3\n"))
        .stdout(predicate::str::contains("hi\n"))
        .stdout(predicate::str::contains("[1, 2]\n"))
        .stdout(predicate::str::contains("block\n"));
}

#[test]
fn plain_repl_loads_files_and_reports_unknown_commands() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("script.cortex"), "show \"loaded\"\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["repl", "--plain"])
        .write_stdin(":load script.cortex\n:bogus\nexit\n");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("loaded\n"))
        .stderr(predicate::str::contains("unknown command :bogus"));
}

#[test]
fn plain_repl_preserves_globals_functions_and_classes() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain"]).write_stdin(
        "set x to 41\nshow x + 1\nfunc sq n { return n * n }\nshow sq(7)\nclass Person { func init name { me.name = name } func greet { return \"Hi \" + me.name } }\np = Person(\"Ali\")\nshow p.greet()\nexit\n",
    );
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("42\n"))
        .stdout(predicate::str::contains("49\n"))
        .stdout(predicate::str::contains("Hi Ali\n"));
}

#[test]
fn plain_repl_load_adds_to_session_and_clear_resets_it() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("lib.cortex"),
        "func twice n { return n * 2 }\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["repl", "--plain"])
        .write_stdin(":load lib.cortex\nshow twice(21)\n:clear\nshow twice(21)\nexit\n");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("42\n"))
        .stderr(predicate::str::contains("CTX003"));
}

#[test]
fn plain_repl_does_not_replay_previous_side_effects() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    let output = cmd
        .args(["repl", "--plain"])
        .write_stdin("show \"once\"\nset x to 1\nshow x\nexit\n")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.matches("once").count(), 1, "stdout: {stdout:?}");
}

#[test]
fn plain_repl_handles_500_lines_in_one_session() {
    let mut input = String::new();
    for index in 0..500 {
        input.push_str(&format!("set v{index} to {index}\n"));
    }
    input.push_str("show v499\nexit\n");
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    let started = std::time::Instant::now();
    let output = cmd
        .args(["repl", "--plain"])
        .write_stdin(input)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("499\n"), "stdout: {stdout:?}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "500-line REPL took {:?}",
        started.elapsed()
    );
}

#[test]
fn pkg_sign_trust_and_verify_reject_unsigned_packages() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"proj\"\nversion = \"0.1.0\"\nentry = \"main.cortex\"\n",
    )
    .unwrap();

    let mut install = Command::cargo_bin("cortex").unwrap();
    install
        .current_dir(dir.path())
        .args(["pkg", "install", "game_grid"]);
    install.assert().success();

    let mut keygen = Command::cargo_bin("cortex").unwrap();
    keygen
        .current_dir(dir.path())
        .args(["keygen", "--out", "keys"]);
    keygen.assert().success();

    let mut trust = Command::cargo_bin("cortex").unwrap();
    trust
        .current_dir(dir.path())
        .args(["pkg", "trust", "keys/cortex-signing.pub"]);
    trust.assert().success();

    let mut verify = Command::cargo_bin("cortex").unwrap();
    verify.current_dir(dir.path()).args(["pkg", "verify"]);
    verify
        .assert()
        .failure()
        .stderr(predicate::str::contains("has no signature"));

    let mut sign = Command::cargo_bin("cortex").unwrap();
    sign.current_dir(dir.path()).args([
        "pkg",
        "sign",
        "game_grid",
        "--key",
        "keys/cortex-signing.key",
    ]);
    sign.assert().success();

    let mut verify = Command::cargo_bin("cortex").unwrap();
    verify.current_dir(dir.path()).args(["pkg", "verify"]);
    verify
        .assert()
        .success()
        .stdout(predicate::str::contains("1 signed"));

    let mut package = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.path().join("packages/game_grid.cortex"))
        .unwrap();
    package.write_all(b"\n# tamper\n").unwrap();
    let mut verify = Command::cargo_bin("cortex").unwrap();
    verify.current_dir(dir.path()).args(["pkg", "verify"]);
    verify
        .assert()
        .failure()
        .stderr(predicate::str::contains("checksum mismatch"));
}

#[test]
fn process_name_is_the_binary_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.cortex"), "show process_name()\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("cortex\n");
}

#[cfg(unix)]
#[test]
fn process_name_follows_the_invoked_symlink() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let binary = std::fs::canonicalize(env!("CARGO_BIN_EXE_cortex")).unwrap();
    let alias = dir.path().join("cowthink");
    symlink(&binary, &alias).unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show process_name()\nshow argv0()\n",
    )
    .unwrap();
    let output = std::process::Command::new(&alias)
        .current_dir(dir.path())
        .args(["run", "main.cortex"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.lines().next(), Some("cowthink"), "{stdout}");
    assert!(stdout.contains("cowthink"), "{stdout}");
}

#[test]
fn source_with_bom_and_unicode_separators_runs() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "\u{FEFF}set x to 1\u{2028}show str(x)\u{2029}",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("1\n");
}

#[test]
fn lines_and_read_file_normalize_unicode_separators() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("data.txt"), "\u{FEFF}a\u{2028}b\u{2029}c").unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "show join(lines(read_file(\"data.txt\")), \",\")\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("a,b,c\n");
}

#[test]
fn read_line_strips_bom() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.cortex"), "show read_line()\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["run", "main.cortex"])
        .write_stdin("\u{FEFF}hello\n");
    cmd.assert().success().stdout("hello\n");
}

#[test]
fn debug_runs_stdlib_calls_like_run() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(
        &file,
        "show sqrt(4)\nshow upper(\"abc\")\nshow split(\"a,b\", \",\")\n",
    )
    .unwrap();
    let mut run = Command::cargo_bin("cortex").unwrap();
    let expected = run.args(["run", file.to_str().unwrap()]).output().unwrap();
    assert!(expected.status.success());
    let expected = String::from_utf8(expected.stdout).unwrap();

    let mut debug = Command::cargo_bin("cortex").unwrap();
    debug
        .args(["debug", file.to_str().unwrap()])
        .write_stdin("c\nc\nc\nc\n");
    debug
        .assert()
        .success()
        .stdout(predicate::str::contains(expected.trim_end()))
        .stdout(predicate::str::contains("2"))
        .stdout(predicate::str::contains("ABC"));
}

#[test]
fn debug_runs_for_from_loop_with_body_breakpoint() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("loop.cortex");
    std::fs::write(&file, "for i from 1 to 3 {\n  show i\n}\n").unwrap();
    let mut debug = Command::cargo_bin("cortex").unwrap();
    debug
        .args(["debug", "--break", "2", file.to_str().unwrap()])
        .write_stdin("c\nc\nc\nc\nq\n");
    debug
        .assert()
        .success()
        .stdout(predicate::str::contains(":2 --"))
        .stdout(predicate::str::contains("(cortex-debug) 1"))
        .stdout(predicate::str::contains("(cortex-debug) 2"))
        .stdout(predicate::str::contains("(cortex-debug) 3"));
}

#[test]
fn dap_runs_stdlib_and_for_from_loop() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show sqrt(4)\nfor i from 1 to 3 {\n  show i\n}\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .arg("dap")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    dap_send(
        &mut stdin,
        &json!({ "seq": 1, "type": "request", "command": "initialize", "arguments": { "adapterID": "cortex" } }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "initialize");
    assert_eq!(dap_recv(&mut stdout)["event"], "initialized");
    dap_send(
        &mut stdin,
        &json!({ "seq": 2, "type": "request", "command": "launch", "arguments": { "program": file, "stopOnEntry": false } }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "launch");
    dap_send(
        &mut stdin,
        &json!({
            "seq": 3,
            "type": "request",
            "command": "setBreakpoints",
            "arguments": {
                "source": { "path": file },
                "breakpoints": [{ "line": 3 }]
            }
        }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "setBreakpoints");
    dap_send(
        &mut stdin,
        &json!({ "seq": 4, "type": "request", "command": "configurationDone", "arguments": {} }),
    );
    let stopped = loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "stopped" {
            break message;
        }
    };
    assert_eq!(stopped["body"]["reason"], "breakpoint");
    dap_send(
        &mut stdin,
        &json!({ "seq": 5, "type": "request", "command": "continue", "arguments": { "threadId": 1 } }),
    );
    assert_eq!(dap_recv(&mut stdout)["command"], "continue");

    let mut output = String::new();
    let mut seq = 6;
    loop {
        let message = dap_recv(&mut stdout);
        if message["event"] == "output" {
            output.push_str(message["body"]["output"].as_str().unwrap_or_default());
        }
        if message["event"] == "stopped" {
            dap_send(
                &mut stdin,
                &json!({ "seq": seq, "type": "request", "command": "continue", "arguments": { "threadId": 1 } }),
            );
            seq += 1;
            assert_eq!(dap_recv(&mut stdout)["command"], "continue");
        }
        if message["event"] == "exited" {
            assert_eq!(message["body"]["exitCode"], 0);
            break;
        }
    }
    assert!(output.contains('2'), "output: {output:?}");
    assert!(output.contains("1\n2\n3\n"), "output: {output:?}");
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn run_timeout_stops_an_infinite_loop() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("loop.cortex");
    std::fs::write(&file, "set i to 0\nwhile true {\n  set i to i + 1\n}\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "--timeout", "1", file.to_str().unwrap()]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("timed out"))
        .stderr(predicate::str::contains("CTX313"));
}

#[test]
fn zero_to_a_negative_power_is_a_division_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pow.cortex");
    std::fs::write(&file, "show 0 ** -1\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("CTX301"))
        .stderr(predicate::str::contains("division by zero"));
}

#[test]
fn clamp_num_rejects_reversed_bounds_instead_of_panicking() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("clamp.cortex");
    std::fs::write(&file, "show clamp_num(5, 3, 1)\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("CTX302"))
        .stderr(predicate::str::contains("low <= high"));
}

#[test]
fn file_io_creates_directories_and_moves_files_inside_the_sandbox() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("files.cortex");
    std::fs::write(
        &file,
        r#"make_dir_all("runs/2026-12-16")
write_file("runs/2026-12-16/model.json", "{}")
show read_file("runs/2026-12-16/model.json")
copy_file("runs/2026-12-16/model.json", "runs/2026-12-16/copy.json")
rename("runs/2026-12-16/copy.json", "runs/2026-12-16/moved.json")
show file_exists("runs/2026-12-16/moved.json")
remove_file("runs/2026-12-16/moved.json")
show file_exists("runs/2026-12-16/moved.json")
show path_basename("runs/2026-12-16/model.json")
show path_ext("runs/2026-12-16/model.json")
show path_dirname("runs/2026-12-16/model.json")
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "run",
        "--sandbox-root",
        dir.path().to_str().unwrap(),
        file.to_str().unwrap(),
    ]);
    cmd.assert()
        .success()
        .stdout("{}\ntrue\nfalse\nmodel.json\njson\nruns/2026-12-16\n");
}

#[test]
fn file_io_rejects_escapes_and_existing_make_dir() {
    let dir = tempfile::tempdir().unwrap();
    let escape = dir.path().join("escape.cortex");
    std::fs::write(&escape, "make_dir_all(\"../escape\")\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "run",
        "--sandbox-root",
        dir.path().to_str().unwrap(),
        escape.to_str().unwrap(),
    ]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("CTX311"))
        .stderr(predicate::str::contains("sandbox"));

    let existing = dir.path().join("existing.cortex");
    std::fs::write(&existing, "make_dir(\"runs\")\n").unwrap();
    std::fs::create_dir(dir.path().join("runs")).unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "run",
        "--sandbox-root",
        dir.path().to_str().unwrap(),
        existing.to_str().unwrap(),
    ]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("CTX311"));
}

#[test]
fn run_uses_the_default_timeout_from_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("loop.cortex");
    std::fs::write(&file, "set i to 0\nwhile true {\n  set i to i + 1\n}\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.env("CORTEX_TIMEOUT_SECS", "1")
        .args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("timed out"))
        .stderr(predicate::str::contains("CTX313"));
}

#[test]
fn run_timeout_zero_disables_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("slow.cortex");
    std::fs::write(&file, "sleep(1.2)\nshow \"done\"\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "--timeout", "0", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("done"));
}

#[test]
fn run_rejects_timeout_with_no_timeout() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "--timeout", "1", "--no-timeout"]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn run_reports_stack_overflow_for_deep_recursion() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("recursion.cortex");
    std::fs::write(&file, "func f n:\n  return f(n + 1)\nshow f 0\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .failure()
        .stderr(predicate::str::contains("stack overflow"))
        .stderr(predicate::str::contains("CTX312"));
}

#[test]
fn push_100k_finishes_with_linear_growth() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("main.cortex"),
        "set items to []\nset i to 0\nwhile i < 100000 {\n  set items to push(items, i)\n  set i to i + 1\n}\nshow str(len(items))\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    let started = std::time::Instant::now();
    cmd.current_dir(dir.path()).args(["run", "main.cortex"]);
    cmd.assert().success().stdout("100000\n");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "100k push took {:?}",
        started.elapsed()
    );
}

#[test]
fn ai_embedding_and_rag_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("pairs.tsv"),
        "query\tpositive\ncapital of Egypt\tCairo is the capital of Egypt.\nNile river\tThe Nile flows through Egypt.\nartificial intelligence\tAI is a branch of computer science.\nParis\tParis is the capital of France.\n",
    )
    .unwrap();
    let mut train = Command::cargo_bin("cortex").unwrap();
    train.current_dir(dir.path()).args([
        "ai",
        "train-embedding",
        "pairs.tsv",
        "--out",
        "embedding",
        "--vocab",
        "300",
        "--hidden",
        "16",
        "--layers",
        "1",
        "--heads",
        "2",
        "--max-seq",
        "16",
        "--ffn",
        "32",
        "--steps",
        "1",
        "--batch",
        "2",
        "--validation-fraction",
        "0.0",
    ]);
    train.assert().success();

    std::fs::write(
        dir.path().join("facts.md"),
        "Cairo is the capital of Egypt and lies on the Nile. The Nile flows through Egypt and Sudan.\n",
    )
    .unwrap();
    let mut index = Command::cargo_bin("cortex").unwrap();
    index.current_dir(dir.path()).args([
        "ai",
        "rag",
        "index",
        "facts.md",
        "--embedding-model",
        "embedding",
        "--out",
        "corpus.rag",
    ]);
    index.assert().success();

    let mut search = Command::cargo_bin("cortex").unwrap();
    search.current_dir(dir.path()).args([
        "ai",
        "rag",
        "search",
        "capital of Egypt",
        "--index",
        "corpus.rag",
        "--embedding-model",
        "embedding",
        "--top-k",
        "1",
    ]);
    search
        .assert()
        .success()
        .stdout(predicate::str::contains("Cairo"));

    let mut embed = Command::cargo_bin("cortex").unwrap();
    embed
        .current_dir(dir.path())
        .args(["ai", "embed", "--model", "embedding", "Cairo", "--json"]);
    embed
        .assert()
        .success()
        .stdout(predicate::str::contains("\"vector\""));
}

#[test]
fn plain_repl_accepts_multiline_functions_classes_and_loops() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain"]).write_stdin(
        "func twice n {\n  return n * 2\n}\nshow twice(21)\nclass Person {\n  func init name {\n    me.name = name\n  }\n  func greet {\n    return \"Hi \" + me.name\n  }\n}\np = Person(\"Ali\")\nshow p.greet()\nfor i from 1 to 3 {\n  show str(i)\n}\nexit\n",
    );
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("42\n"))
        .stdout(predicate::str::contains("Hi Ali\n"))
        .stdout(predicate::str::contains("1\n2\n3\n"));
}

#[test]
fn plain_repl_survives_a_runtime_error() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain"])
        .write_stdin("set x to 41\n1/0\nshow x\nexit\n");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("41\n"))
        .stderr(predicate::str::contains("CTX"));
}

#[test]
fn plain_repl_supports_recursive_functions() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain"]).write_stdin(
        "func fact n {\n  if n <= 1 { return 1 }\n  return n * fact(n - 1)\n}\nshow fact(5)\nexit\n",
    );
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("120\n"));
}

#[test]
fn plain_repl_respects_heap_and_timeout_limits() {
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain", "--heap", "4096"])
        .write_stdin("set s to \"x\" * 100000\nexit\n");
    cmd.assert()
        .success()
        .stderr(predicate::str::contains("heap memory limit exceeded"));

    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["repl", "--plain", "--timeout", "1"])
        .write_stdin("while true {\n  set x to 1\n}\nexit\n");
    cmd.assert()
        .success()
        .stderr(predicate::str::contains("CTX313"));
}

#[test]
fn assert_eq_reports_both_values_symmetrically() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("eq.cortex"), "assert_eq(1, 2)\n").unwrap();
    Command::cargo_bin("cortex")
        .unwrap()
        .current_dir(dir.path())
        .args(["run", "eq.cortex"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("assert_eq failed: 1 != 2"))
        .stderr(predicate::str::contains("فشل assert_eq: 1 != 2"));
}

#[test]
fn stack_flag_and_recursion_limit_raise_call_depth() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("deep.cortex");
    std::fs::write(
        &file,
        "func countdown n {\n  if n == 0 {\n    return 0\n  }\n  return countdown(n - 1)\n}\nshow countdown(1500)\n",
    )
    .unwrap();
    let mut default = Command::cargo_bin("cortex").unwrap();
    default.args(["run", file.to_str().unwrap()]);
    default
        .assert()
        .code(1)
        .stderr(predicate::str::contains("CTX312"));
    let mut raised = Command::cargo_bin("cortex").unwrap();
    raised.args(["run", "--stack", "3000", file.to_str().unwrap()]);
    raised.assert().success().stdout("0\n");
    let script = dir.path().join("limit.cortex");
    std::fs::write(
        &script,
        "func countdown n {\n  if n == 0 {\n    return 0\n  }\n  return countdown(n - 1)\n}\nshow recursion_limit(3000)\nshow countdown(1500)\nshow recursion_limit(1000)\n",
    )
    .unwrap();
    let mut limit = Command::cargo_bin("cortex").unwrap();
    limit.args(["run", script.to_str().unwrap()]);
    limit.assert().success().stdout("1000\n0\n3000\n");
}

#[test]
fn canvas_colours_accept_text_and_hex_forms() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("colours.cortex");
    std::fs::write(
        &file,
        "canvas_new(2, 2)\ncanvas_pixel(0, 0, \"#f00\")\nshow canvas_get(0, 0)\ncanvas_pixel(1, 1, \"#00ff0080\")\nshow canvas_get(1, 1)\nshow color_hex(\"#123456\")\nshow color_hex(\"red\")\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout("[255, 0, 0, 255]\n[0, 255, 0, 128]\n[18, 52, 86, 255]\n[255, 0, 0, 255]\n");
    std::fs::write(&file, "canvas_new(1, 1)\ncanvas_pixel(0, 0, \"#ggg\")\n").unwrap();
    let mut bad = Command::cargo_bin("cortex").unwrap();
    bad.args(["run", file.to_str().unwrap()]);
    bad.assert()
        .code(1)
        .stderr(predicate::str::contains("argument 3"))
        .stderr(predicate::str::contains("#rrggbb"));
}

#[test]
fn csv_roundtrip_keeps_quoted_fields_and_numbers_as_text() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("csv.cortex");
    std::fs::write(
        &file,
        "set rows to csv_parse(\"a,b\\n1,2\\n\\\"x,y\\\",\\\"he said \\\"\\\"hi\\\"\\\"\\\"\\n\")\nshow rows\nset text to csv_stringify(rows)\nshow csv_parse(text) == rows\nset dicts to csv_parse(\"name,age\\n\\\"Smith, John\\\",007\\n\", true)\nshow dicts\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout(
        "[[\"a\", \"b\"], [\"1\", \"2\"], [\"x,y\", \"he said \\\"hi\\\"\"]]\ntrue\n[{\"name\": \"Smith, John\", \"age\": \"007\"}]\n",
    );
}

#[test]
fn caught_errors_expose_codes_and_clear_messages() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("errors.cortex");
    std::fs::write(
        &file,
        "try {\n  char_at(\"abc\", 99)\n} catch e {\n  show error_code(e)\n  show error_message(e)\n}\nset d to {}\ntry {\n  show d[\"missing\"]\n} catch e {\n  show error_code(e)\n  show error_message(e)\n}\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("CTX304"))
        .stdout(predicate::str::contains(
            "char_at index out of range: 99 (length 3)",
        ))
        .stdout(predicate::str::contains("key not found: missing"));
}

#[test]
fn fmt_indent_reindents_by_brace_depth_and_ignores_literals() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("messy.cortex");
    std::fs::write(
        &file,
        "func f {\n\tif true {\n  show \"{\"\n\t\t}\n}\n# } comment\n",
    )
    .unwrap();
    let mut check = Command::cargo_bin("cortex").unwrap();
    check.args(["fmt", "--indent", "--check", file.to_str().unwrap()]);
    check.assert().code(1);
    let mut format = Command::cargo_bin("cortex").unwrap();
    format.args(["fmt", "--indent", file.to_str().unwrap()]);
    format.assert().success();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        text,
        "func f {\n  if true {\n    show \"{\"\n  }\n}\n# } comment\n"
    );
    let mut again = Command::cargo_bin("cortex").unwrap();
    again.args(["fmt", "--indent", "--check", file.to_str().unwrap()]);
    again.assert().success();
}

#[test]
fn set_operations_scale_linearly_and_keep_numeric_key_equality() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sets.cortex");
    std::fs::write(
        &file,
        r#"set a to range(0, 50000)
set b to range(25000, 75000)
set start to now_ms()
set union to set_union(a, b)
set intersection to set_intersect(a, b)
set difference to set_diff(a, b)
show len(union)
show len(intersection)
show len(difference)
show now_ms() - start
set data to {1: "one", 2: "two"}
show data[1.0]
show len(unique(a))
"#,
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    let output = cmd.args(["run", file.to_str().unwrap()]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(&lines[..3], ["75000", "25000", "25000"]);
    assert_eq!(&lines[4..], ["one", "50000"]);
    let elapsed: u128 = lines[3].parse().unwrap();
    assert!(elapsed < 5_000, "set operations took {elapsed} ms");
}

#[test]
fn every_native_survives_hostile_arguments_without_panicking() {
    let blocked = [
        "print",
        "read_line",
        "read_file",
        "write_file",
        "append_file",
        "file_exists",
        "make_dir",
        "make_dir_all",
        "remove_file",
        "rename",
        "copy_file",
        "read_dir",
        "stat",
        "env",
        "args",
        "argv0",
        "process_name",
        "sleep",
        "exit",
        "recursion_limit",
    ];
    let hostile = [
        "0",
        "-1",
        "-9223372036854775807 - 1",
        "9223372036854775807",
        "-1.5",
        "0.0",
        "\"\"",
        "\"مرحبا\"",
        "\"#zz\"",
        "[]",
        "[1]",
        "{}",
        "null",
    ];
    let mut source = String::new();
    let mut calls = 0usize;
    for (name, min, _max) in cortex_std::Stdlib::native_signatures() {
        if blocked.contains(&name)
            || name.starts_with("canvas_")
            || name.starts_with("web_")
            || name.starts_with("http_")
            || name.starts_with("ai_")
        {
            continue;
        }
        let arity = min as usize;
        let args: Vec<&str> = if arity == 0 { vec![] } else { hostile.to_vec() };
        for value in args {
            let list = if arity == 0 {
                String::new()
            } else {
                vec![value; arity].join(", ")
            };
            source.push_str(&format!(
                "try {{ set r to {name}({list}) }} catch e {{ }}\n"
            ));
            calls += 1;
            if arity == 2 {
                source.push_str(&format!(
                    "try {{ set r to {name}({value}, 0) }} catch e {{ }}\n"
                ));
                source.push_str(&format!(
                    "try {{ set r to {name}(0, {value}) }} catch e {{ }}\n"
                ));
                calls += 2;
            }
        }
    }
    assert!(calls > 500, "only generated {calls} native calls");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("hostile.cortex");
    std::fs::write(&file, source).unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "--timeout", "120", file.to_str().unwrap()]);
    let output = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "a native panicked:\n{stderr}");
    assert!(
        output.status.success(),
        "hostile native run failed: {stderr}"
    );
}

#[test]
fn foreign_syntax_errors_name_the_cortex_alternative() {
    let cases = [
        ("show (a > 0) ? 1 : 0\n", "if/else"),
        ("show null ?? 1\n", "'??' is not supported"),
        ("show 1 === 1\n", "use '=='"),
        ("set f to (x) -> x\n", "named function"),
        ("show 1 /* note */\n", "use '#'"),
        ("show 1 // note\n", "comments start with '#'"),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (index, (source, hint)) in cases.iter().enumerate() {
        let file = dir.path().join(format!("case{index}.cortex"));
        std::fs::write(&file, source).unwrap();
        let mut cmd = Command::cargo_bin("cortex").unwrap();
        cmd.args(["check", file.to_str().unwrap()]);
        let output = cmd.output().unwrap();
        assert!(!output.status.success(), "{source:?} unexpectedly passed");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(hint),
            "{source:?} did not mention {hint:?}:\n{stderr}"
        );
    }
}

#[test]
fn run_forwards_flags_after_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "show str(args())\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap(), "--verbose", "-n", "2"]);
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("[\"--verbose\", \"-n\", \"2\"]"));
}

#[test]
fn run_resolves_use_next_to_a_standalone_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("helper.cortex"),
        "func hi {\n  return \"hi\"\n}\n",
    )
    .unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "use helper\nshow hi()\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()]);
    cmd.assert().success().stdout("hi\n");
}

#[test]
fn check_reports_a_missing_use_as_a_module_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "use nonexistent_module\nshow 1\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["check", file.to_str().unwrap()]);
    cmd.assert()
        .code(1)
        .stderr(predicate::str::contains("not installed"))
        .stderr(predicate::str::contains("nonexistent_module"))
        .stderr(predicate::str::contains("CTX002").not());
}

#[test]
fn debug_pause_hides_builtin_globals_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "total = 0\nshow total\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["debug", "--break", "2", file.to_str().unwrap()])
        .write_stdin("c\nq\n");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("globals: total = 0"))
        .stdout(predicate::str::contains("builtins; `g` to list"))
        .stdout(predicate::str::contains("str = str").not());
}

#[test]
fn lint_resolves_use_before_checking() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("util.cortex"),
        "func helper x {\n  return x * 2\n}\n",
    )
    .unwrap();
    let file = dir.path().join("main.cortex");
    std::fs::write(&file, "use util\nshow helper(2)\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["lint", file.to_str().unwrap()]);
    cmd.assert().success().stdout("");
}

#[test]
fn run_resolves_use_from_the_project_root_for_nested_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"nested\"\nversion = \"0.1.0\"\nentry = \"gpt.cortex\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("nn.cortex"), "func base {\n  return 4\n}\n").unwrap();
    std::fs::write(
        dir.path().join("gpt.cortex"),
        "use nn\nfunc answer {\n  return base() + 1\n}\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("tests")).unwrap();
    let test = dir.path().join("tests/gpt_test.cortex");
    std::fs::write(&test, "use gpt\nshow answer()\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.current_dir(dir.path())
        .args(["run", "tests/gpt_test.cortex"]);
    cmd.assert().success().stdout("5\n");
}

#[test]
fn fmt_and_lint_fix_reject_invalid_source() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad.cortex");
    let invalid = "show \"unterminated\n";
    std::fs::write(&file, invalid).unwrap();

    let mut check = Command::cargo_bin("cortex").unwrap();
    check.args(["fmt", "--check", file.to_str().unwrap()]);
    check
        .assert()
        .code(1)
        .stderr(predicate::str::contains("CTX001"));

    let mut format = Command::cargo_bin("cortex").unwrap();
    format.args(["fmt", file.to_str().unwrap()]);
    format
        .assert()
        .code(1)
        .stderr(predicate::str::contains("CTX001"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), invalid);

    let mut lint = Command::cargo_bin("cortex").unwrap();
    lint.args(["lint", "--fix", file.to_str().unwrap()]);
    lint.assert().code(1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), invalid);
}

#[test]
fn invalid_utf8_source_is_a_structured_diagnostic() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("garbage.cortex");
    std::fs::write(&file, [0xff, 0xfe, 0x00, 0x80]).unwrap();
    let mut check = Command::cargo_bin("cortex").unwrap();
    check.args(["check", file.to_str().unwrap()]);
    check
        .assert()
        .code(1)
        .stderr(predicate::str::contains("CTX001"))
        .stderr(predicate::str::contains("UTF-8"));
}

#[test]
fn test_command_treats_exit_zero_as_a_pass() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("tests")).unwrap();
    std::fs::write(dir.path().join("tests/exit0.cortex"), "exit(0)\n").unwrap();
    let mut test = Command::cargo_bin("cortex").unwrap();
    test.current_dir(dir.path())
        .args(["test", "--filter", "exit0"])
        .assert()
        .success()
        .stdout(predicate::str::contains("test tests/exit0.cortex ... ok"));
}

#[test]
fn test_command_reports_nonzero_exit_clearly() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("tests")).unwrap();
    std::fs::write(dir.path().join("tests/exit2.cortex"), "exit(2)\n").unwrap();
    let mut test = Command::cargo_bin("cortex").unwrap();
    test.current_dir(dir.path())
        .args(["test", "--filter", "exit2"])
        .assert()
        .code(1)
        .stdout(predicate::str::contains("FAILED"))
        .stderr(predicate::str::contains("test called exit(2)"));
}

#[test]
fn at_exit_runs_after_normal_completion_and_thrown_errors() {
    let dir = tempfile::tempdir().unwrap();
    let ok = dir.path().join("ok.cortex");
    std::fs::write(
        &ok,
        "func cleanup { show \"cleanup\" }\nat_exit(cleanup)\nshow \"main\"\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", ok.to_str().unwrap()])
        .assert()
        .success()
        .stdout("main\ncleanup\n");

    let failed = dir.path().join("failed.cortex");
    std::fs::write(
        &failed,
        "func cleanup { show \"cleanup\" }\nat_exit(cleanup)\nshow \"before\"\nthrow \"boom\"\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", failed.to_str().unwrap()])
        .assert()
        .failure()
        .stdout("before\ncleanup\n")
        .stderr(predicate::str::contains("CTX307"));
}

#[cfg(unix)]
#[test]
fn sigint_runs_at_exit_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("interrupt.cortex");
    std::fs::write(
        &file,
        "func cleanup { show \"cleanup\" }\nat_exit(cleanup)\nshow \"ready\"\nwhile true { }\n",
    )
    .unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", file.to_str().unwrap()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut lines = BufReader::new(stdout).lines();
    assert_eq!(lines.next().unwrap().unwrap(), "ready");
    let status = std::process::Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
    let remaining: Vec<String> = lines.map(|line| line.unwrap()).collect();
    assert!(
        remaining.iter().any(|line| line == "cleanup"),
        "{remaining:?}"
    );
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(130));
}

#[test]
fn test_blocks_run_individually_and_filter_by_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("tests")).unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"math\"\nversion = \"0.1.0\"\nentry = \"main.cortex\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("main.cortex"), "").unwrap();
    std::fs::write(
        dir.path().join("tests/math_test.cortex"),
        r#"func helper x { return x + 1 }
test "adds one" {
  assert_eq(helper(1), 2)
}
test "fails on purpose" {
  assert_eq(helper(1), 3)
}
"#,
    )
    .unwrap();

    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["test", dir.path().to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicate::str::contains(
            "test tests/math_test.cortex::adds one ... ok",
        ))
        .stdout(predicate::str::contains(
            "test tests/math_test.cortex::fails on purpose ... FAILED",
        ))
        .stderr(predicate::str::contains("CTX306"));

    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["test", "--filter", "adds one", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 passed"))
        .stdout(predicate::str::contains("fails on purpose").not());

    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["test", "--list", dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("tests/math_test.cortex::adds one"))
        .stdout(predicate::str::contains(
            "tests/math_test.cortex::fails on purpose",
        ));
}

#[test]
fn self_import_runs_the_file_once() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("cortex.toml"),
        "name = \"self\"\nversion = \"0.1.0\"\nentry = \"self.cortex\"\n",
    )
    .unwrap();
    let file = dir.path().join("self.cortex");
    std::fs::write(&file, "use self\nshow 1\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", file.to_str().unwrap()])
        .assert()
        .success()
        .stdout("1\n");
}

#[test]
fn raw_mode_rejects_a_non_tty_stdin_and_read_key_polls() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("raw.cortex");
    std::fs::write(&raw, "show raw_mode(true)\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", raw.to_str().unwrap()])
        .write_stdin("")
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX302"));

    let poll = dir.path().join("poll.cortex");
    std::fs::write(&poll, "show read_key()\n").unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", poll.to_str().unwrap()])
        .write_stdin("")
        .assert()
        .success()
        .stdout("null\n");
}

#[test]
fn sandbox_disables_run_process() {
    let dir = tempfile::tempdir().unwrap();
    let sandbox = dir.path().join("sandbox");
    std::fs::create_dir_all(&sandbox).unwrap();
    let outside = dir.path().join("outside.txt");
    let script = sandbox.join("escape.cortex");
    std::fs::write(
        &script,
        format!(
            "show run_process(\"sh\", [\"-c\", \"echo pwn > {}\"])\n",
            outside.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "run",
        "--sandbox",
        "--sandbox-root",
        sandbox.to_str().unwrap(),
        script.to_str().unwrap(),
    ])
    .assert()
    .failure()
    .stderr(predicate::str::contains("CTX311"));
    assert!(
        !outside.exists(),
        "sandboxed run_process wrote outside the root"
    );
}

#[test]
fn sandbox_blocks_canvas_logs_and_network_escapes() {
    let dir = tempfile::tempdir().unwrap();
    let sandbox = dir.path().join("sandbox");
    std::fs::create_dir_all(&sandbox).unwrap();
    let image = dir.path().join("escape.png");
    let log = dir.path().join("escape.log");
    let script = sandbox.join("escape.cortex");
    std::fs::write(
        &script,
        format!(
            "canvas_new(2, 2)\ntry {{ canvas_save(\"{}\") }} catch e {{ show error_code(e) }}\ntry {{ log_to_file(\"{}\") }} catch e {{ show error_code(e) }}\ntry {{ http_get(\"http://127.0.0.1:1/\") }} catch e {{ show error_code(e) }}\ntry {{ tcp_connect(\"127.0.0.1\", 1) }} catch e {{ show error_code(e) }}\n",
            image.display().to_string().replace('\\', "\\\\"),
            log.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "run",
        "--sandbox",
        "--sandbox-root",
        sandbox.to_str().unwrap(),
        script.to_str().unwrap(),
    ])
    .assert()
    .success()
    .stdout("CTX311\nCTX311\nCTX311\nCTX311\n");
    assert!(
        !image.exists(),
        "sandboxed canvas_save wrote outside the root"
    );
    assert!(
        !log.exists(),
        "sandboxed log_to_file wrote outside the root"
    );
}

#[test]
fn ai_serve_requires_tls_off_loopback() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args([
        "ai",
        "serve",
        "--model",
        dir.path().to_str().unwrap(),
        "--bind",
        "0.0.0.0:0",
        "--api-key",
        "secret",
    ])
    .assert()
    .failure()
    .stderr(predicate::str::contains("without TLS"));
}

#[cfg(unix)]
#[test]
fn timeout_kills_a_background_process_that_holds_the_output_pipe() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("background.cortex");
    std::fs::write(
        &script,
        "show run_process(\"sh\", [\"-c\", \"sleep 5 & exit 0\"])\n",
    )
    .unwrap();
    let started = std::time::Instant::now();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "--timeout", "1", script.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX313"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "run_process waited for a background pipe: {:?}",
        started.elapsed()
    );
}

#[test]
fn read_line_stops_at_the_execution_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("read-line.cortex");
    std::fs::write(&script, "show read_line()\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_cortex"))
        .args(["run", "--timeout", "1", script.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Keep the write end open so read_line sees no line and no EOF.
    let _stdin = child.stdin.take().unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() > std::time::Duration::from_secs(5) {
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let output = child.wait_with_output().unwrap();
    let status = status.expect("read_line ignored --timeout");
    assert!(
        !status.success(),
        "read_line timed out but exited successfully"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("CTX313"), "{stderr}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "read_line took {:?}",
        started.elapsed()
    );
}

#[test]
fn at_exit_hook_failure_sets_a_nonzero_exit_status() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("at-exit.cortex");
    std::fs::write(
        &script,
        "func bad { throw \"hook failed\" }\nat_exit(bad)\nshow \"main\"\n",
    )
    .unwrap();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", script.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicate::str::contains("main"))
        .stderr(predicate::str::contains("CTX307"));
}

#[test]
fn timeout_kills_a_blocking_run_process() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("sleep.cortex");
    std::fs::write(&script, "show run_process(\"sleep\", [\"5\"])\n").unwrap();
    let started = std::time::Instant::now();
    let mut cmd = Command::cargo_bin("cortex").unwrap();
    cmd.args(["run", "--timeout", "1", script.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("CTX313"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "run_process ignored --timeout: {:?}",
        started.elapsed()
    );
}
