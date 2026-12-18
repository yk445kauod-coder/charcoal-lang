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
    pub changes: Vec<String>,
}

impl Report {
    pub fn to_json(&self) -> Value {
        json!({
            "files_scanned": self.files_scanned,
            "files_changed": self.files_changed,
            "renames": self.renames,
            "manual_actions": self.manual_actions,
            "warnings": self.warnings,
            "changes": self.changes,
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
    let prepared = if path
        .file_name()
        .is_some_and(|name| matches!(name.to_str(), Some("charcoal.toml" | "cortex.toml")))
    {
        migrate_manifest_paths(text)
    } else {
        text.to_string()
    };
    let (migrated, manual) = migrate_source(&prepared);
    for (line, literal) in manual {
        report.manual_actions.push(format!(
            "{}:{}: string literal still contains a legacy token: {}",
            path.display(),
            line,
            literal
        ));
    }
    if migrated != text {
        report.files_changed += 1;
        if dry_run {
            for (number, (before, after)) in text.lines().zip(migrated.lines()).enumerate() {
                if before != after {
                    report.changes.push(format!(
                        "{}:{}: - {}\n{}:{}: + {}",
                        path.display(),
                        number + 1,
                        before,
                        path.display(),
                        number + 1,
                        after
                    ));
                }
            }
        } else {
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

fn contains_legacy_literal(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("coal") || text.contains("CHC")
}

/// Rewrite code positions only. String literals and comments are copied
/// byte-for-byte; legacy words inside them are returned as manual actions.
pub fn migrate_source(text: &str) -> (String, Vec<(u32, String)>) {
    let mut out = String::with_capacity(text.len());
    let mut manual = Vec::new();
    let mut line = 1u32;
    let mut index = 0usize;
    while index < text.len() {
        let rest = &text[index..];
        let ch = rest.chars().next().unwrap();
        if ch == '#' {
            let end = rest.find('\n').map_or(text.len(), |offset| index + offset);
            out.push_str(&text[index..end]);
            index = end;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start = index;
            let start_line = line;
            index += quote.len_utf8();
            let mut escaped = false;
            while index < text.len() {
                let current = text[index..].chars().next().unwrap();
                index += current.len_utf8();
                if current == '\n' {
                    line += 1;
                }
                if escaped {
                    escaped = false;
                } else if current == '\\' {
                    escaped = true;
                } else if current == quote {
                    break;
                }
            }
            let literal = &text[start..index];
            out.push_str(literal);
            if contains_legacy_literal(literal) {
                manual.push((start_line, literal.to_string()));
            }
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' {
            let start = index;
            while index < text.len() {
                let current = text[index..].chars().next().unwrap();
                if current.is_alphanumeric() || current == '_' {
                    index += current.len_utf8();
                } else {
                    break;
                }
            }
            out.push_str(&migrate_identifier(&text[start..index]));
            continue;
        }
        if rest.starts_with(".coalc") {
            out.push_str(".cortexc");
            index += ".coalc".len();
            continue;
        }
        if rest.starts_with(".coal") {
            out.push_str(".cortex");
            index += ".coal".len();
            continue;
        }
        out.push(ch);
        if ch == '\n' {
            line += 1;
        }
        index += ch.len_utf8();
    }
    (out, manual)
}

const MANIFEST_PATH_KEYS: &[&str] = &[
    "entry", "tests", "packages", "plugins", "assets", "include", "exclude", "source", "output",
    "template", "icon",
];

/// Manifest values that name files are data, not code: rewrite their legacy
/// extensions so a migrated project still points at its renamed entry.
fn migrate_manifest_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let key = trimmed
            .split_once('=')
            .map(|(key, _)| key.trim())
            .filter(|key| !key.starts_with('#'));
        if key.is_some_and(|key| MANIFEST_PATH_KEYS.contains(&key)) {
            out.push_str(
                &line
                    .replace(".coalc\"", ".cortexc\"")
                    .replace(".coal\"", ".cortex\"")
                    .replace(".coalc'", ".cortexc'")
                    .replace(".coal'", ".cortex'"),
            );
        } else {
            out.push_str(line);
        }
    }
    out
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

fn migrate_identifier(identifier: &str) -> String {
    let text = identifier
        .replace("charcoalc", "cortexc")
        .replace("coalc", "cortexc")
        .replace("charcoal", "cortex")
        .replace("CharCoal", "Cortex")
        .replace("Charcoal", "Cortex")
        .replace("CHARCOAL", "CORTEX");
    let text = replace_word_prefix(&text, "Coal", "Cortex");
    let text = replace_word_prefix(&text, "coal", "cortex");
    text.replace("CHC", "CTX")
}

pub fn migrate_text(text: &str) -> String {
    migrate_source(text).0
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
            for change in &report.changes {
                println!("{change}");
            }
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
    fn rewrites_manifest_path_values() {
        let text = "name = \"demo\"\nentry = \"main.coal\"\nassets = [\"a.coal\", \"b.txt\"]\ndescription = \"data.coal\"\n";
        assert_eq!(
            migrate_manifest_paths(text),
            "name = \"demo\"\nentry = \"main.cortex\"\nassets = [\"a.cortex\", \"b.txt\"]\ndescription = \"data.coal\"\n"
        );
    }

    #[test]
    fn leaves_coalesce_alone() {
        assert_eq!(migrate_text("coalesce(a, b)"), "coalesce(a, b)");
    }

    #[test]
    fn leaves_strings_and_comments_byte_identical() {
        let source = "# a dataset about charcoal burning\nset charcoal_count to 3\nset label to \"charcoal\"\nset path to \"data/coal.csv\"\nset msg to \"CharCoal was renamed; CHC123 is an id\"\n";
        let (migrated, manual) = migrate_source(source);
        assert_eq!(
            migrated,
            "# a dataset about charcoal burning\nset cortex_count to 3\nset label to \"charcoal\"\nset path to \"data/coal.csv\"\nset msg to \"CharCoal was renamed; CHC123 is an id\"\n"
        );
        assert_eq!(manual.len(), 3);
    }
}
