//! Optional project-root jail for the host file functions.
//!
//! Set `CORTEX_SANDBOX_ROOT`, or call [`set_root`] from the CLI `--sandbox`
//! flag, to confine `read_file`, `write_file` and `file_exists` to that tree.
//! The IDE and the `--sandbox` runner use it; a plain `cortex run` keeps full
//! host access.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

static OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Pin the sandbox root for this process. The first call wins, so an explicit
/// CLI choice overrides the environment.
pub fn set_root(path: PathBuf) {
    let _ = OVERRIDE.set(path);
}

pub fn root() -> Option<PathBuf> {
    OVERRIDE
        .get()
        .cloned()
        .or_else(|| std::env::var_os("CORTEX_SANDBOX_ROOT").map(PathBuf::from))
}

fn jail(root: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(root).map_err(|error| format!("sandbox root: {error}"))
}

fn candidate(root: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn reject_parent(path: &Path, original: &str) -> Result<(), String> {
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(format!("path escapes the project sandbox: {original}"));
    }
    Ok(())
}

pub fn resolve_read(root: &Path, path: &str) -> Result<PathBuf, String> {
    let root = jail(root)?;
    let target = candidate(&root, path);
    let canonical = std::fs::canonicalize(&target)
        .map_err(|error| format!("cannot resolve {path}: {error}"))?;
    if !canonical.starts_with(&root) {
        return Err(format!("path escapes the project sandbox: {path}"));
    }
    Ok(canonical)
}

pub fn resolve_write(root: &Path, path: &str) -> Result<PathBuf, String> {
    let root = jail(root)?;
    let target = candidate(&root, path);
    reject_parent(&target, path)?;
    let mut ancestor = target.as_path();
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| format!("path escapes the project sandbox: {path}"))?;
    }
    let canonical = std::fs::canonicalize(ancestor)
        .map_err(|error| format!("cannot resolve {path}: {error}"))?;
    if !canonical.starts_with(&root) {
        return Err(format!("path escapes the project sandbox: {path}"));
    }
    if let Ok(metadata) = std::fs::symlink_metadata(&target) {
        if metadata.file_type().is_symlink() {
            let canonical = std::fs::canonicalize(&target)
                .map_err(|error| format!("cannot resolve {path}: {error}"))?;
            if !canonical.starts_with(&root) {
                return Err(format!("path escapes the project sandbox: {path}"));
            }
        }
    }
    Ok(target)
}

pub fn exists(root: &Path, path: &str) -> bool {
    resolve_read(root, path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn read_rejects_paths_outside_the_root() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let secret = outside.path().join("secret.txt");
        fs::write(&secret, "secret").unwrap();
        assert!(resolve_read(dir.path(), secret.to_str().unwrap()).is_err());
        assert!(resolve_read(dir.path(), "../escape.txt").is_err());
    }

    #[test]
    fn read_allows_paths_inside_the_root() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("ok.cortex"), "ok").unwrap();
        let resolved = resolve_read(dir.path(), "ok.cortex").unwrap();
        assert_eq!(fs::read_to_string(resolved).unwrap(), "ok");
    }

    #[test]
    fn write_allows_new_files_inside_the_root() {
        let dir = TempDir::new().unwrap();
        let resolved = resolve_write(dir.path(), "sub/new.cortex").unwrap();
        assert!(resolved.starts_with(dir.path().canonicalize().unwrap()));
    }

    #[cfg(unix)]
    #[test]
    fn write_rejects_symlinks_outside_the_root() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let target = outside.path().join("target.txt");
        symlink(&target, dir.path().join("link.txt")).unwrap();
        assert!(resolve_write(dir.path(), "link.txt").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn read_rejects_symlinks_outside_the_root() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let target = outside.path().join("secret.txt");
        fs::write(&target, "secret").unwrap();
        symlink(&target, dir.path().join("link.txt")).unwrap();
        assert!(resolve_read(dir.path(), "link.txt").is_err());
    }

    #[test]
    fn write_rejects_parent_traversal() {
        let dir = TempDir::new().unwrap();
        assert!(resolve_write(dir.path(), "../escape.cortex").is_err());
    }
}
