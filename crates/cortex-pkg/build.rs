use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let root = manifest_dir.join("../..");
    let packages = root.join("packages");
    println!("cargo:rerun-if-changed={}", packages.display());
    println!(
        "cargo:rerun-if-changed={}",
        packages.join("catalog.tsv").display()
    );
    let mut entries = Vec::new();
    if let Ok(read_dir) = fs::read_dir(&packages) {
        let mut paths: Vec<PathBuf> = read_dir
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("cortex"))
            .collect();
        paths.sort();
        for path in paths {
            let name = path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or_default()
                .to_string();
            let canonical = fs::canonicalize(&path).unwrap_or(path);
            let literal = format!("{:?}", canonical.to_string_lossy());
            entries.push(format!(
                "    BundledPackage {{ name: {name:?}, source: include_str!({literal}) }},"
            ));
        }
    }
    let generated = format!(
        "pub const BUNDLED: &[BundledPackage] = &[\n{}\n];\n",
        entries.join("\n")
    );
    let out = Path::new(&env::var("OUT_DIR").expect("out dir")).join("bundled.rs");
    fs::write(out, generated).expect("write bundled catalog");
}
