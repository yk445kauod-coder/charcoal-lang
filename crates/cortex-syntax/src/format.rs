//! Whitespace-only source normalization shared by the CLI and language server.

pub fn format_source(source: &str) -> String {
    let normalized = source.replace("\r\n", "\n");
    let mut output = String::with_capacity(normalized.len() + 1);
    for (index, line) in normalized.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(line.trim_end());
    }
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

/// Re-indents by brace depth, leaving strings and comments untouched.
pub fn reindent_source(source: &str, width: usize) -> String {
    let normalized = source.replace("\r\n", "\n");
    let mut output = String::with_capacity(normalized.len() + 16);
    let mut depth: usize = 0;
    let mut in_string = false;
    for (index, line) in normalized.split('\n').enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if index > 0 {
                output.push('\n');
            }
            continue;
        }
        let leading_closes = trimmed.chars().take_while(|ch| *ch == '}').count();
        let indent = depth.saturating_sub(leading_closes);
        if index > 0 {
            output.push('\n');
        }
        for _ in 0..indent * width {
            output.push(' ');
        }
        output.push_str(trimmed);
        let mut chars = trimmed.chars().peekable();
        while let Some(ch) = chars.next() {
            if in_string {
                if ch == '\\' {
                    chars.next();
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '#' => break,
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

#[cfg(test)]
mod reindent_tests {
    use super::reindent_source;

    #[test]
    fn reindents_by_brace_depth() {
        let source = "func f {\nshow 1\nif true {\nshow 2\n}\n}\n";
        assert_eq!(
            reindent_source(source, 2),
            "func f {\n  show 1\n  if true {\n    show 2\n  }\n}\n"
        );
    }

    #[test]
    fn ignores_braces_in_strings_and_comments() {
        let source = "show \"{\"\n# }\nshow \"}\"\n";
        assert_eq!(reindent_source(source, 2), "show \"{\"\n# }\nshow \"}\"\n");
    }
}
