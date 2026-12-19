//! Whitespace-only source normalization shared by the CLI and language server.

pub fn format_source(source: &str) -> String {
    let normalized = source.replace("\r\n", "\n");
    let mut output = String::with_capacity(normalized.len() + 1);
    for (index, line) in normalized.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        output.push_str(&collapse_spacing(line.trim_end()));
    }
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

/// Collapses runs of spaces and tabs outside strings and comments. Indentation
/// is copied verbatim; only spacing between tokens changes.
fn collapse_spacing(line: &str) -> String {
    let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
    let mut output = String::with_capacity(line.len());
    output.push_str(&line[..leading]);
    let mut in_string = None;
    let mut escaped = false;
    let mut pending_space = false;
    let mut comment = false;
    for ch in line[leading..].chars() {
        if comment {
            output.push(ch);
            continue;
        }
        if let Some(quote) = in_string {
            output.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == quote {
                in_string = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                if pending_space && !output.is_empty() {
                    output.push(' ');
                }
                pending_space = false;
                in_string = Some(ch);
                output.push(ch);
            }
            '#' => {
                if pending_space && !output.is_empty() {
                    output.push(' ');
                }
                pending_space = false;
                comment = true;
                output.push(ch);
            }
            ' ' | '\t' => pending_space = true,
            _ => {
                if pending_space && !output.is_empty() {
                    output.push(' ');
                }
                pending_space = false;
                output.push(ch);
            }
        }
    }
    output
}

/// Re-indents by brace depth, leaving strings and comments untouched.
///
/// Indentation blocks (`if ...:` / `else:`) have no braces to count, so a file
/// that uses them is returned unchanged rather than flattened to column zero.
pub fn reindent_source(source: &str, width: usize) -> String {
    let normalized = source.replace("\r\n", "\n");
    if has_indentation_block(&normalized) {
        let mut unchanged = normalized;
        if !unchanged.is_empty() && !unchanged.ends_with('\n') {
            unchanged.push('\n');
        }
        return unchanged;
    }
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

fn has_indentation_block(source: &str) -> bool {
    source.lines().any(|line| {
        let mut in_string = false;
        let mut escaped = false;
        let mut last_code = None;
        for ch in line.chars() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '#' => break,
                _ if !ch.is_whitespace() => last_code = Some(ch),
                _ => {}
            }
        }
        last_code == Some(':')
    })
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

    #[test]
    fn preserves_indentation_blocks() {
        let source = "func f n:\n  if n is greater than 0:\n    show \"pos\"\n  else:\n    show \"neg\"\nf(1)\n";
        assert_eq!(reindent_source(source, 2), source);
    }

    #[test]
    fn preserves_files_that_mix_braces_and_indentation_blocks() {
        let source = "func f {\nshow 1\n}\nif true:\n  show 2\n";
        assert_eq!(reindent_source(source, 4), source);
    }
}
