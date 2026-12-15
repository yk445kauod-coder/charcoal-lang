//! CharCoal → Cortex migration.
//!
//! This is the only Cortex component that intentionally knows the old brand.
//! It rewrites text files, renames legacy paths, and reports anything that
//! cannot be migrated automatically.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", "dist", ".openhands"];
const MAX_TEXT_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
pub enum MigrateError {
    InvalidPath(PathBuf),
    Write(String),
}

#[derive(Debug, Default)]
pub struct Report {
    pub files_scanned: usize,
    pub files_changed: usize,
    pub renames: usize,
    pub manual_actions: Vec<String>,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn to_json(&self) -> Value {
        json!({
            "files_scanned": self.files_scanned,
            "files_changed": self.files_changed,
            "renames": self.renames,
            "manual_actions": self.manual_actions,
            "warnings": self.warnings,
        })
    }

    fn has_work(&self) -> bool {
        self.files_changed > 0 || self.renames > 0
    }
}

pub fn migrate(path: &Path, dry_run: bool) -> Result<Report, MigrateError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|_| MigrateError::InvalidPath(path.into()))?;
    if !metadata.is_dir() && !metadata.is_file() {
        return Err(MigrateError::InvalidPath(path.into()));
    }

    let mut report = Report::default();
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect(path, &mut files, &mut dirs, &mut report)?;

    for file in &files {
        report.files_scanned += 1;
        migrate_file(file, dry_run, &mut report)?;
    }

    let mut renames: Vec<(PathBuf, PathBuf)> = files
        .iter()
        .chain(dirs.iter())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            let new_name = migrate_name(name);
            (new_name != name).then(|| (path.clone(), path.with_file_name(new_name)))
        })
        .collect();
    renames.sort_by_key(|(from, _)| std::cmp::Reverse(from.components().count()));

    for (from, to) in renames {
        if to.exists() {
            report.warnings.push(format!(
                "cannot rename {} to {}: target exists",
                from.display(),
                to.display()
            ));
            continue;
        }
        report.renames += 1;
        if dry_run {
            continue;
        }
        fs::rename(&from, &to)
            .map_err(|error| MigrateError::Write(format!("rename {}: {error}", from.display())))?;
    }

    if dry_run && report.has_work() {
        report
            .warnings
            .push("dry run: no files were written".into());
    }

    Ok(report)
}

fn collect(
    path: &Path,
    files: &mut Vec<PathBuf>,
    dirs: &mut Vec<PathBuf>,
    report: &mut Report,
) -> Result<(), MigrateError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| MigrateError::Write(format!("read {}: {error}", path.display())))?;
    if metadata.file_type().is_symlink() {
        report
            .warnings
            .push(format!("skipped symlink {}", path.display()));
        return Ok(());
    }
    if metadata.is_file() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    if !metadata.is_dir() {
        return Ok(());
    }
    dirs.push(path.to_path_buf());
    let entries = fs::read_dir(path)
        .map_err(|error| MigrateError::Write(format!("read {}: {error}", path.display())))?;
    for entry in entries {
        let entry = entry
            .map_err(|error| MigrateError::Write(format!("read {}: {error}", path.display())))?;
        let child = entry.path();
        let name = entry.file_name();
        if name.to_str().is_some_and(|name| SKIP_DIRS.contains(&name)) {
            continue;
        }
        collect(&child, files, dirs, report)?;
    }
    Ok(())
}

fn migrate_file(path: &Path, dry_run: bool, report: &mut Report) -> Result<(), MigrateError> {
    let metadata = fs::metadata(path)
        .map_err(|error| MigrateError::Write(format!("stat {}: {error}", path.display())))?;
    if metadata.len() > MAX_TEXT_BYTES {
        report.warnings.push(format!(
            "skipped large file {} ({} bytes)",
            path.display(),
            metadata.len()
        ));
        return Ok(());
    }
    let bytes = fs::read(path)
        .map_err(|error| MigrateError::Write(format!("read {}: {error}", path.display())))?;
    if bytes.contains(&0) {
        if contains_legacy_brand(&bytes) {
            report.warnings.push(format!(
                "binary file {} still contains the legacy brand; rebuild it",
                path.display()
            ));
            report.manual_actions.push(format!(
                "Rebuild {} from its source; it contains legacy brand bytes.",
                path.display()
            ));
        }
        return Ok(());
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        report
            .warnings
            .push(format!("skipped non-UTF-8 file {}", path.display()));
        return Ok(());
    };
    let migrated = migrate_text(text);
    if migrated != text {
        report.files_changed += 1;
        if !dry_run {
            fs::write(path, migrated.as_bytes()).map_err(|error| {
                MigrateError::Write(format!("write {}: {error}", path.display()))
            })?;
        }
    }
    Ok(())
}

fn contains_legacy_brand(bytes: &[u8]) -> bool {
    let lower: Vec<u8> = bytes.iter().map(u8::to_ascii_lowercase).collect();
    lower.windows(8).any(|window| window == b"charcoal")
}

pub fn migrate_text(text: &str) -> String {
    let text = text
        .replace(".coalc", ".cortexc")
        .replace(".coal", ".cortex");
    let text = text
        .replace("charcoalc", "cortexc")
        .replace("coalc", "cortexc");
    let text = text.replace("charcoal", "cortex");
    let text = text
        .replace("CharCoal", "Cortex")
        .replace("Charcoal", "Cortex")
        .replace("CHARCOAL", "CORTEX");
    let text = replace_word_prefix(&text, "Coal", "Cortex");
    let text = replace_word_prefix(&text, "coal", "cortex");
    text.replace("CHC", "CTX")
}

fn replace_word_prefix(text: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find(old) {
        let before = &rest[..index];
        let after = &rest[index + old.len()..];
        let boundary = before
            .chars()
            .next_back()
            .is_none_or(|ch| !ch.is_ascii_alphanumeric() && ch != '_');
        let continues_word = after
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase());
        out.push_str(before);
        if boundary && !continues_word {
            out.push_str(new);
        } else {
            out.push_str(old);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

pub fn migrate_name(name: &str) -> String {
    migrate_text(name)
}

pub fn run(path: &Path, dry_run: bool, json_path: Option<&Path>) -> i32 {
    match migrate(path, dry_run) {
        Ok(report) => {
            println!(
                "cortex migrate: scanned {}, changed {}, renames {}, manual actions {}, warnings {}",
                report.files_scanned,
                report.files_changed,
                report.renames,
                report.manual_actions.len(),
                report.warnings.len()
            );
            for action in &report.manual_actions {
                println!("manual: {action}");
            }
            for warning in &report.warnings {
                println!("warning: {warning}");
            }
            if let Some(path) = json_path {
                let body =
                    serde_json::to_string_pretty(&report.to_json()).unwrap_or_else(|_| "{}".into());
                if let Err(error) = fs::write(path, body + "\n") {
                    eprintln!("cortex migrate: write {}: {error}", path.display());
                    return 3;
                }
            }
            if report.manual_actions.is_empty() {
                0
            } else {
                1
            }
        }
        Err(MigrateError::InvalidPath(path)) => {
            eprintln!("cortex migrate: invalid path {}", path.display());
            2
        }
        Err(MigrateError::Write(message)) => {
            eprintln!("cortex migrate: {message}");
            3
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_text_and_names() {
        let text = "charcoal run main.coal\nCHC001\nCHARCOAL_SIGNING_KEY\n";
        assert_eq!(
            migrate_text(text),
            "cortex run main.cortex\nCTX001\nCORTEX_SIGNING_KEY\n"
        );
        assert_eq!(migrate_text("coalc"), "cortexc");
        assert_eq!(migrate_name("charcoal.toml"), "cortex.toml");
        assert_eq!(migrate_name("main.coalc"), "main.cortexc");
        assert_eq!(
            migrate_name("CharCoal.sublime-syntax"),
            "Cortex.sublime-syntax"
        );
    }

    #[test]
    fn leaves_coalesce_alone() {
        assert_eq!(migrate_text("coalesce(a, b)"), "coalesce(a, b)");
    }
}
