use std::fs;
use std::path::Path;

use charcoal_engine::LocatedDiagnostic;
use charcoal_syntax::{Diagnostic, Severity, SourceMap};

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
    if let Some(hint) = &diagnostic.hint {
        if hint.starts_with("stack: ") {
            eprintln!("  = {hint}");
        } else {
            eprintln!("  = help: {hint}");
        }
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
