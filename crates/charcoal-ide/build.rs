use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let dist = manifest_dir.join("../../ide/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut files = Vec::new();
    collect(&dist, &mut files);
    files.sort();
    let mut entries = Vec::new();
    for path in files {
        let relative = path
            .strip_prefix(&dist)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let canonical = fs::canonicalize(&path).unwrap_or(path);
        let content_type = match canonical.extension().and_then(|value| value.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("json") => "application/json",
            Some("svg") => "image/svg+xml",
            Some("png") => "image/png",
            Some("ico") => "image/x-icon",
            Some("woff") => "font/woff",
            Some("woff2") => "font/woff2",
            Some("ttf") => "font/ttf",
            Some("wasm") => "application/wasm",
            _ => "application/octet-stream",
        };
        entries.push(format!(
            "    Asset {{ path: {relative:?}, bytes: include_bytes!({:?}), content_type: {content_type:?} }},",
            canonical.to_string_lossy()
        ));
    }
    let generated = format!(
        "pub const ASSETS: &[Asset] = &[\n{}\n];\n",
        entries.join("\n")
    );
    let out = Path::new(&env::var("OUT_DIR").expect("out dir")).join("assets.rs");
    fs::write(out, generated).expect("write embedded assets");
}

fn collect(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(read_dir) = fs::read_dir(directory) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.is_file() {
            files.push(path);
        }
    }
}
