use std::fs;

use charcoal_pkg::{Manifest, PackageManager, catalog, framework, plugins, scaffold, source};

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
