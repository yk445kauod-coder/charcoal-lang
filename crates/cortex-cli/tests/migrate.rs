use std::fs;

use assert_cmd::Command;
use cortex_cli::migrate;
use tempfile::tempdir;

fn write(root: &std::path::Path, path: &str, body: &[u8]) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

#[test]
fn dry_run_reports_without_writing() {
    let dir = tempdir().unwrap();
    write(dir.path(), "main.coal", b"charcoal run\nCHC001\n");
    write(dir.path(), "charcoal.toml", b"name = \"demo\"\n");
    write(
        dir.path(),
        ".github/workflows/ci.yml",
        b"run: charcoal test\n",
    );

    let report = migrate::migrate(dir.path(), true).unwrap();

    assert_eq!(report.files_scanned, 3);
    assert_eq!(report.files_changed, 2);
    assert_eq!(report.renames, 2);
    assert!(report.manual_actions.is_empty());
    assert!(
        report
            .changes
            .iter()
            .any(|change| change.contains("- charcoal run"))
    );
    assert!(
        report
            .changes
            .iter()
            .any(|change| change.contains("+ cortex run"))
    );
    assert!(dir.path().join("main.coal").exists());
    assert!(dir.path().join("charcoal.toml").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("main.coal")).unwrap(),
        "charcoal run\nCHC001\n"
    );
}

#[test]
fn rewrites_contents_and_paths() {
    let dir = tempdir().unwrap();
    write(dir.path(), "main.coal", b"charcoal run\nCHC001\n");
    write(dir.path(), "charcoal.toml", b"name = \"demo\"\n");
    write(dir.path(), "charcoal.lock", b"version = 1\n");
    write(dir.path(), "src/lib.coal", b"import \"main.coal\"\n");
    write(
        dir.path(),
        ".vscode/launch.json",
        br#"{"type":"charcoal","program":"main.coal"}"#,
    );
    write(
        dir.path(),
        ".github/workflows/ci.yml",
        b"env:\n  CHARCOAL_SIGNING_KEY: x\nrun: charcoal test\n",
    );

    let report = migrate::migrate(dir.path(), false).unwrap();

    assert_eq!(report.files_scanned, 6);
    assert_eq!(report.files_changed, 2);
    assert_eq!(report.renames, 4);
    assert_eq!(report.manual_actions.len(), 3);
    assert!(dir.path().join("main.cortex").exists());
    assert!(dir.path().join("cortex.toml").exists());
    assert!(dir.path().join("cortex.lock").exists());
    assert!(dir.path().join("src/lib.cortex").exists());
    assert!(!dir.path().join("main.coal").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("main.cortex")).unwrap(),
        "cortex run\nCTX001\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("src/lib.cortex")).unwrap(),
        "import \"main.coal\"\n"
    );
    let launch = fs::read_to_string(dir.path().join(".vscode/launch.json")).unwrap();
    assert!(launch.contains("\"type\":\"charcoal\""));
    assert!(launch.contains("\"program\":\"main.coal\""));
    let ci = fs::read_to_string(dir.path().join(".github/workflows/ci.yml")).unwrap();
    assert!(ci.contains("CORTEX_SIGNING_KEY"));
    assert!(ci.contains("cortex test"));
}

#[test]
fn already_migrated_files_are_unchanged() {
    let dir = tempdir().unwrap();
    write(dir.path(), "main.cortex", b"cortex run\nCTX001\n");

    let report = migrate::migrate(dir.path(), false).unwrap();

    assert_eq!(report.files_changed, 0);
    assert_eq!(report.renames, 0);
    assert!(report.manual_actions.is_empty());
    assert_eq!(
        fs::read_to_string(dir.path().join("main.cortex")).unwrap(),
        "cortex run\nCTX001\n"
    );
}

#[test]
fn binary_legacy_bytes_require_manual_action() {
    let dir = tempdir().unwrap();
    write(dir.path(), "blob.bin", b"\0\0charcoal\0\0");

    let report = migrate::migrate(dir.path(), false).unwrap();

    assert_eq!(report.files_changed, 0);
    assert_eq!(report.manual_actions.len(), 1);
    assert!(report.warnings[0].contains("binary file"));
}

#[test]
fn invalid_path_is_an_error() {
    let dir = tempdir().unwrap();
    let error = migrate::migrate(&dir.path().join("missing"), false).unwrap_err();
    assert!(matches!(error, migrate::MigrateError::InvalidPath(_)));
}

#[test]
fn cli_exit_codes_and_json_report() {
    let dir = tempdir().unwrap();
    write(dir.path(), "main.coal", b"charcoal run\n");
    let report_path = dir.path().join("report.json");

    Command::cargo_bin("cortex")
        .unwrap()
        .args([
            "migrate",
            dir.path().to_str().unwrap(),
            "--json",
            report_path.to_str().unwrap(),
        ])
        .assert()
        .success();

    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_path).unwrap()).unwrap();
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["files_changed"], 1);
    assert_eq!(report["renames"], 1);

    Command::cargo_bin("cortex")
        .unwrap()
        .args(["migrate", dir.path().to_str().unwrap()])
        .assert()
        .success();

    Command::cargo_bin("cortex")
        .unwrap()
        .args(["migrate", dir.path().join("missing").to_str().unwrap()])
        .assert()
        .code(2);
}

#[test]
fn manifest_entry_points_at_the_renamed_file() {
    for entry in ["main.coal", "src/app.coal"] {
        let dir = tempdir().unwrap();
        write(
            dir.path(),
            "charcoal.toml",
            format!("name = \"demo\"\nentry = \"{entry}\"\n").as_bytes(),
        );
        write(dir.path(), entry, b"show 1\n");

        let report = migrate::migrate(dir.path(), false).unwrap();

        assert!(
            report.manual_actions.is_empty(),
            "{:?}",
            report.manual_actions
        );
        let manifest = fs::read_to_string(dir.path().join("cortex.toml")).unwrap();
        assert!(
            manifest.contains(&entry.replace(".coal", ".cortex")),
            "{manifest}"
        );
        assert!(dir.path().join(entry.replace(".coal", ".cortex")).exists());
    }
}
