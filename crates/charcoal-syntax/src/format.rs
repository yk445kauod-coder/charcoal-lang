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
