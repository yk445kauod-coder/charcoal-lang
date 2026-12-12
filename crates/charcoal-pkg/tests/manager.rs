use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;

use charcoal_pkg::{Manifest, PackageManager, catalog, framework, plugins, scaffold, source};
use serde_json::{Value, json};

#[test]
fn catalog_has_one_hundred_packages_and_one_thousand_functions() {
    let records = catalog();
    assert!(
        records.len() >= 100,
        "catalog has {} packages",
        records.len()
    );
    let functions: usize = records
        .iter()
        .map(|record| {
            source(record.name)
                .unwrap_or_default()
                .matches("func ")
                .count()
        })
        .sum();
    assert!(functions >= 1000, "catalog has {} functions", functions);
    assert!(framework("web").is_some());
    assert!(plugins().iter().any(|plugin| plugin.name == "format"));
}

#[test]
fn installs_and_removes_a_package_with_a_lockfile() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    let result = manager.install("text_basic").unwrap();
    assert!(result.path.is_file());
    assert!(manager.manifest().dependencies.contains_key("text_basic"));
    let lockfile = manager.lockfile().unwrap();
    assert!(lockfile.packages.contains_key("text_basic"));
    assert!(manager.remove("text_basic").unwrap());
    assert!(!manager.manifest().dependencies.contains_key("text_basic"));
}

#[test]
fn scaffolds_a_framework_with_dependencies_and_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("app");
    scaffold(&root, "app", "web").unwrap();
    let manifest = Manifest::load(&root).unwrap();
    assert_eq!(manifest.framework.unwrap().name, "web");
    assert!(root.join("packages/web_url.coal").is_file());
    assert!(root.join("plugins/format.coal").is_file());
    assert_eq!(manifest.plugins.len(), 2);
}

#[test]
fn adds_and_removes_plugins() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let spec = charcoal_pkg::plugins::add_to_project(dir.path(), "trace").unwrap();
    assert_eq!(spec.name, "trace");
    assert!(dir.path().join("plugins/trace.coal").is_file());
    assert!(charcoal_pkg::plugins::remove_from_project(dir.path(), "trace").unwrap());
    assert!(
        !Manifest::load(dir.path())
            .unwrap()
            .plugins
            .iter()
            .any(|plugin| plugin.name == "trace")
    );
}

#[test]
fn package_checksums_use_blake3() {
    assert_eq!(
        charcoal_pkg::manager::checksum(""),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    assert_eq!(charcoal_pkg::manager::checksum("abc").len(), 64);
}

#[test]
fn manifest_rejects_escaping_entries() {
    assert!(Manifest::parse("name = \"demo\"\nentry = \"../escape.coal\"\n").is_err());
    assert!(Manifest::parse("name = \"demo\"\nentry = \"/etc/passwd\"\n").is_err());
    assert!(Manifest::parse("name = \"demo\"\nentry = \"main.coal\"\n").is_ok());
}

#[test]
fn verifies_installed_packages_against_the_lockfile() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    manager.install("text_basic").unwrap();
    assert_eq!(
        manager.verify_lock().unwrap(),
        vec!["text_basic".to_string()]
    );
}

#[test]
fn verify_lock_detects_tampered_package_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    manager.install("text_basic").unwrap();
    let path = dir.path().join("packages/text_basic.coal");
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str("\nshow \"tampered\"\n");
    fs::write(&path, text).unwrap();
    let error = manager.verify_lock().unwrap_err();
    assert!(error.to_string().contains("checksum mismatch"));
}

#[test]
fn update_lock_rejects_dependencies_without_bundled_sources() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("charcoal.toml"),
        "name = \"demo\"\n[dependencies]\nmissing = \"0.1.0\"\n",
    )
    .unwrap();
    let manager = PackageManager::open(dir.path()).unwrap();
    let error = manager.update_lock().unwrap_err();
    assert!(error.to_string().contains("no bundled source"));
}

#[test]
fn verify_lock_detects_manifest_version_drift() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    manager.install("text_basic").unwrap();
    let mut manifest = Manifest::load(dir.path()).unwrap();
    manifest
        .dependencies
        .insert("text_basic".into(), "9.9.9".into());
    manifest.save(dir.path()).unwrap();
    let manager = PackageManager::open(dir.path()).unwrap();
    let error = manager.verify_lock().unwrap_err();
    assert!(error.to_string().contains("lockfile version mismatch"));
}

#[test]
fn update_lock_rejects_a_manifest_version_not_in_the_catalog() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("charcoal.toml"),
        "name = \"demo\"\n[dependencies]\ntext_basic = \"9.9.9\"\n",
    )
    .unwrap();
    let manager = PackageManager::open(dir.path()).unwrap();
    let error = manager.update_lock().unwrap_err();
    assert!(error.to_string().contains("catalog has 0.1.0"));
}

#[test]
fn verify_lock_rejects_a_forged_catalog_version() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    manager.install("text_basic").unwrap();
    let mut manifest = Manifest::load(dir.path()).unwrap();
    manifest
        .dependencies
        .insert("text_basic".into(), "9.9.9".into());
    manifest.save(dir.path()).unwrap();
    let mut lock = manager.lockfile().unwrap();
    lock.packages.get_mut("text_basic").unwrap().version = "9.9.9".into();
    fs::write(
        dir.path().join("charcoal.lock"),
        toml::to_string(&lock).unwrap(),
    )
    .unwrap();
    let manager = PackageManager::open(dir.path()).unwrap();
    let error = manager.verify_lock().unwrap_err();
    assert!(error.to_string().contains("catalog has 0.1.0"));
}

#[test]
fn update_lock_validates_all_dependencies_before_writing_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("charcoal.toml"),
        "name = \"demo\"\n[dependencies]\ntext_basic = \"0.1.0\"\nai_knn = \"9.9.9\"\n",
    )
    .unwrap();
    let manager = PackageManager::open(dir.path()).unwrap();
    assert!(manager.update_lock().is_err());
    assert!(!dir.path().join("packages/text_basic.coal").exists());
}

#[test]
fn manifest_rejects_unsafe_dependency_and_plugin_names() {
    assert!(
        Manifest::parse("name = \"demo\"\n[dependencies]\n\"../../escape\" = \"0.1.0\"\n").is_err()
    );
    assert!(Manifest::parse("name = \"demo\"\n[[plugins]]\nname = \"../escape\"\n").is_err());
    assert!(
        Manifest::parse(
            "name = \"demo\"\n[[plugins]]\nname = \"trace\"\npath = \"../escape.coal\"\n"
        )
        .is_err()
    );
}

#[test]
fn scaffold_escapes_the_project_name_in_the_greeting() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("app");
    charcoal_pkg::scaffold(&root, "bad\"\nshow 2", "blank").unwrap();
    let source = fs::read_to_string(root.join("main.coal")).unwrap();
    assert!(source.contains("bad\\\"\\nshow 2"));
    assert_eq!(source.matches('\n').count(), 1);
}

#[cfg(unix)]
#[test]
fn install_rejects_a_symlinked_packages_directory() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let outside = dir.path().parent().unwrap().join("outside-packages");
    fs::create_dir_all(&outside).unwrap();
    symlink(&outside, dir.path().join("packages")).unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    let error = manager.install("text_basic").unwrap_err();
    assert!(error.to_string().contains("escapes the project"));
    assert!(!outside.join("text_basic.coal").exists());
    let _ = fs::remove_dir_all(outside);
}

#[cfg(unix)]
#[test]
fn verify_lock_rejects_a_package_file_symlinked_outside() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    manager.install("text_basic").unwrap();
    let path = dir.path().join("packages/text_basic.coal");
    let outside = dir.path().parent().unwrap().join("outside-text-basic.coal");
    fs::rename(&path, &outside).unwrap();
    symlink(&outside, &path).unwrap();
    let error = manager.verify_lock().unwrap_err();
    assert!(error.to_string().contains("escapes the project"));
    let _ = fs::remove_file(outside);
}

#[test]
fn install_does_not_write_when_another_dependency_is_invalid() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("charcoal.toml"),
        "name = \"demo\"\n[dependencies]\nai_knn = \"9.9.9\"\n",
    )
    .unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    assert!(manager.install("text_basic").is_err());
    assert!(!dir.path().join("packages/text_basic.coal").exists());
    assert!(!manager.manifest().dependencies.contains_key("text_basic"));
}

#[test]
fn remove_does_not_mutate_when_a_remaining_dependency_is_invalid() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    manager.install("text_basic").unwrap();
    let mut manifest = Manifest::load(dir.path()).unwrap();
    manifest
        .dependencies
        .insert("ai_knn".into(), "9.9.9".into());
    manifest.save(dir.path()).unwrap();
    let mut manager = PackageManager::open(dir.path()).unwrap();
    assert!(manager.remove("text_basic").is_err());
    assert!(manager.manifest().dependencies.contains_key("text_basic"));
    assert!(dir.path().join("packages/text_basic.coal").is_file());
}

#[test]
fn manifest_versions_must_be_semver() {
    assert!(charcoal_pkg::is_semver("0.1.0"));
    assert!(charcoal_pkg::is_semver("1.2.3-alpha.1+build.5"));
    assert!(!charcoal_pkg::is_semver("1.2"));
    assert!(!charcoal_pkg::is_semver("01.2.3"));
    assert!(!charcoal_pkg::is_semver("1.2.3-"));
    assert!(!charcoal_pkg::is_semver("1.2.3+"));
    assert!(Manifest::parse("name = \"demo\"\nversion = \"1.2.3\"\n").is_ok());
    assert!(Manifest::parse("name = \"demo\"\nversion = \"1.2\"\n").is_err());
}

#[test]
fn exports_only_top_level_functions_and_classes() {
    let source = "func alpha x {\n  return x\n}\nclass Beta {\n  property value\n}\nif true {\n  func nested {\n    return 1\n  }\n}\n";
    let names = charcoal_pkg::exports(source);
    assert!(names.contains("alpha"));
    assert!(names.contains("Beta"));
    assert!(!names.contains("nested"));
}

#[test]
fn bundled_packages_have_disjoint_top_level_exports() {
    let mut seen = std::collections::BTreeMap::new();
    for record in charcoal_pkg::catalog() {
        let source = charcoal_pkg::source(record.name).unwrap();
        for name in charcoal_pkg::exports(source) {
            if let Some(previous) = seen.insert(name.clone(), record.name) {
                panic!(
                    "'{name}' is exported by both {previous} and {}",
                    record.name
                );
            }
        }
    }
}

fn serve_registry(index: Value, package: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let index_body = serde_json::to_vec(&index).unwrap();
    std::thread::spawn(move || {
        for body in [index_body, package] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    format!("http://{address}/index.json")
}

#[test]
fn installs_a_package_from_a_remote_registry() {
    let package = "func remote_value {\n  return 7\n}\n";
    let checksum = charcoal_pkg::manager::checksum(package);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let index = json!({
        "format": 1,
        "packages": [{
            "name": "remote",
            "version": "0.2.0",
            "description": "Remote package",
            "checksum": format!("blake3:{checksum}"),
            "url": "remote.coal",
            "yanked": false
        }]
    });
    let registry = serve_registry(index, package.as_bytes().to_vec());
    let mut manager = PackageManager::open(dir.path()).unwrap();
    let installed = manager
        .install_from_registry("remote", None, &registry)
        .unwrap();
    assert_eq!(installed.version, "0.2.0");
    assert_eq!(
        fs::read_to_string(dir.path().join("packages/remote.coal")).unwrap(),
        package
    );
    assert_eq!(manager.manifest().dependencies["remote"], "0.2.0");
    assert_eq!(manager.verify_lock().unwrap(), vec!["remote"]);
}

#[test]
fn rejects_a_registry_package_with_a_bad_checksum() {
    let package = "func remote_value {\n  return 7\n}\n";
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("charcoal.toml"), "name = \"demo\"\n").unwrap();
    let index = json!({
        "format": 1,
        "packages": [{
            "name": "remote",
            "version": "0.2.0",
            "description": "Remote package",
            "checksum": "blake3:0000",
            "url": "remote.coal",
            "yanked": false
        }]
    });
    let registry = serve_registry(index, package.as_bytes().to_vec());
    let mut manager = PackageManager::open(dir.path()).unwrap();
    let error = manager
        .install_from_registry("remote", None, &registry)
        .unwrap_err();
    assert!(matches!(
        error,
        charcoal_pkg::PackageError::RegistryChecksumMismatch { .. }
    ));
    assert!(!dir.path().join("packages/remote.coal").exists());
    assert!(manager.manifest().dependencies.is_empty());
}
