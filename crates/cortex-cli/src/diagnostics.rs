use std::fs;
use std::path::Path;

use cortex_engine::LocatedDiagnostic;
use cortex_syntax::{Diagnostic, Severity, SourceMap};

pub fn print(diagnostics: &[Diagnostic], source: Option<&str>, name: &str) {
    let mut map = SourceMap::new();
    if let Some(text) = source {
        map.add(name, text);
    }
    for diagnostic in diagnostics {
        print_one(diagnostic, source, name, &map);
    }
}

fn print_one(diagnostic: &Diagnostic, source: Option<&str>, name: &str, map: &SourceMap) {
    let (line, column) = match (diagnostic.line, source) {
        (Some(line), _) if diagnostic.span.start == 0 && diagnostic.span.end == 0 => (line, 1),
        (_, Some(_)) => map.line_col(diagnostic.span),
        (Some(line), None) => (line, 1),
        (None, None) => (0, 0),
    };
    print_at(diagnostic, source, name, line, column);
}

pub fn print_located(diagnostics: &[LocatedDiagnostic], root: &Path) {
    for diagnostic in diagnostics {
        let source = fs::read_to_string(root.join(&diagnostic.file)).ok();
        print_at(
            &diagnostic.diagnostic,
            source.as_deref(),
            &diagnostic.file,
            diagnostic.line,
            diagnostic.column,
        );
    }
}

fn print_at(diagnostic: &Diagnostic, source: Option<&str>, name: &str, line: u32, column: u32) {
    let label = match diagnostic.severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    let message = diagnostic
        .message_en
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("{label}[{}]: {message}", diagnostic.code);

    if line > 0 {
        eprintln!("  --> {name}:{line}:{column}");
        if let Some(text) = source {
            print_frame(text, diagnostic, line, column);
        }
    }
    eprintln!("  = Arabic: {}", diagnostic.message_ar);
    let hint = diagnostic
        .hint
        .clone()
        .or_else(|| comment_division_hint(diagnostic, source));
    if let Some(hint) = hint {
        if hint.starts_with("stack: ") {
            eprintln!("  = {hint}");
        } else {
            eprintln!("  = help: {hint}");
        }
    }
}

/// `//` is floor division, so `x // note` parses as a division by an unknown
/// name. Point that out instead of leaving the user to guess.
fn comment_division_hint(diagnostic: &Diagnostic, source: Option<&str>) -> Option<String> {
    if diagnostic.code != "CTX003" {
        return None;
    }
    let source = source?;
    let start = diagnostic.span.start as usize;
    let end = (diagnostic.span.end as usize).max(start).min(source.len());
    let before = source.get(..start)?;
    let span_text = source.get(start..end)?;
    if before.trim_end_matches([' ', '\t']).ends_with("//") || span_text.contains("//") {
        Some("'//' is floor division; comments start with '#'".to_string())
    } else {
        None
    }
}

fn print_frame(source: &str, diagnostic: &Diagnostic, line: u32, column: u32) {
    let Some(text) = source.lines().nth(line.saturating_sub(1) as usize) else {
        return;
    };
    let width = (diagnostic.span.end.saturating_sub(diagnostic.span.start) as usize).clamp(1, 40);
    let caret = format!(
        "{}{}",
        " ".repeat(column.saturating_sub(1) as usize),
        "^".repeat(width)
    );
    eprintln!("   |");
    eprintln!("{line:>3} | {text}");
    eprintln!("   | {caret}");
}
