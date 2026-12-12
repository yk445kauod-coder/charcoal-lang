use charcoal_pkg::{Manifest, find_root};
use std::fs;

#[test]
fn parses_defaults() {
    let manifest = Manifest::parse("name = \"hello\"\n").unwrap();
    assert_eq!(manifest.version, "0.1.0");
    assert_eq!(manifest.entry, "main.coal");
}

#[test]
fn rejects_entry_outside_project() {
    assert!(Manifest::parse("name = \"hello\"\nentry = \"../main.coal\"\n").is_err());
    assert!(Manifest::parse("name = \"hello\"\nentry = \"/main.coal\"\n").is_err());
}

#[test]
fn finds_root_from_nested_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("charcoal.toml"), "name = \"hello\"\n").unwrap();
    fs::create_dir_all(root.join("src/nested")).unwrap();
    assert_eq!(
        find_root(&root.join("src/nested")),
        Some(root.to_path_buf())
    );
}

#[test]
fn rejects_invalid_trusted_keys() {
    let text = "name = \"demo\"\ntrusted_keys = [\"abc\"]\n";
    assert!(charcoal_pkg::Manifest::parse(text).is_err());
}
