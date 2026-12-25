use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Every `"CTXnnn"` literal emitted by a crate must be re-throwable, otherwise
/// a caught error silently collapses to CTX307 when the program re-raises it.
#[test]
fn every_emitted_code_is_known() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates directory")
        .to_path_buf();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap().flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            rust_sources(&src, &mut files);
        }
    }
    assert!(!files.is_empty(), "no crate sources found under {root:?}");

    let mut found = BTreeSet::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        let mut index = 0;
        while let Some(offset) = text[index..].find("\"CTX") {
            let start = index + offset + 1;
            if let Some(code) = text.get(start..start + 6)
                && code[3..].bytes().all(|byte| byte.is_ascii_digit())
            {
                found.insert(code.to_string());
            }
            index = start + 1;
        }
    }
    assert!(!found.is_empty(), "no CTX literals found");

    let unknown: Vec<&String> = found
        .iter()
        .filter(|code| cortex_vm::error::known_code(code).is_none())
        .collect();
    assert!(
        unknown.is_empty(),
        "codes emitted but missing from KNOWN_CODES: {unknown:?}"
    );
}
