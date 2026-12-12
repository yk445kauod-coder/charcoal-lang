//! Conservative style checks shared by the CLI and language server.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintIssue {
    pub line: u32,
    pub column: u32,
    pub code: &'static str,
    pub message: String,
}

pub fn line_column(source: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(source.len());
    let line = source[..offset].matches('\n').count() as u32 + 1;
    let line_start = source[..offset]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let column = source[line_start..offset].chars().count() as u32 + 1;
    (line, column)
}

pub fn lint_source(source: &str) -> Vec<LintIssue> {
    let mut issues = Vec::new();
    if source.contains("\r\n") {
        issues.push(LintIssue {
            line: 1,
            column: 1,
            code: "CHC900",
            message: "CRLF line endings; run `charcoal fmt`".into(),
        });
    }
    if !source.is_empty() && !source.ends_with('\n') {
        let line = source.lines().count().max(1) as u32;
        let column = source
            .lines()
            .last()
            .map(|line| line.chars().count() + 1)
            .unwrap_or(1) as u32;
        issues.push(LintIssue {
            line,
            column,
            code: "CHC901",
            message: "file does not end with a newline".into(),
        });
    }
    for (index, line) in source.split('\n').enumerate() {
        let line_number = index as u32 + 1;
        if line.len() != line.trim_end().len() {
            let column = line.trim_end().chars().count() + 1;
            issues.push(LintIssue {
                line: line_number,
                column: column as u32,
                code: "CHC902",
                message: "trailing whitespace".into(),
            });
        }
        let width = line.chars().count();
        if width > 120 {
            issues.push(LintIssue {
                line: line_number,
                column: 121,
                code: "CHC903",
                message: format!("line is {width} characters; limit is 120"),
            });
        }
    }
    issues
}
