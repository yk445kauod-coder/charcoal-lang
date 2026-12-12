# Formatter and linter

`charcoal fmt` and `charcoal lint` provide a conservative source contract. The
formatter never re-indents, rewrites tokens or changes comments. It only
normalizes whitespace that cannot change program meaning.

## Format

```bash
charcoal fmt main.coal
charcoal fmt .
charcoal fmt --check .
```

- A file argument formats that file.
- A directory argument formats every `.coal` file under it.
- `packages/`, `plugins/`, `target/`, `.git/` and `node_modules/` are skipped,
  and symlinked entries are ignored.
- `--check` writes nothing and exits `1` when a file would change.

### Rules

1. CRLF becomes LF.
2. Trailing spaces and tabs are removed from every line.
3. The file ends with exactly one newline, unless it is empty.

The formatter is idempotent: formatting an already formatted file returns the
same bytes. Empty files stay empty.

## Lint

```bash
charcoal lint main.coal
charcoal lint --json .
```

The linter runs the compiler front end first and reports `CHC...` diagnostics,
then these style codes:

| Code | Meaning |
| --- | --- |
| `CHC900` | CRLF line endings; run `charcoal fmt` |
| `CHC901` | File does not end with a newline |
| `CHC902` | Trailing whitespace |
| `CHC903` | Line is longer than 120 characters |

Text output is `file:line:column: code message`. `--json` emits an array of
objects with `file`, `line`, `column`, `code` and `message`. The command exits
`1` when any issue is reported.

## Contract tests

- `format_source` normalizes line endings, trailing whitespace and the final
  newline.
- Formatting is idempotent.
- Formatting preserves the AST (compared without source spans).
- `lint_source` accepts formatted source and reports the style codes above.
- CLI tests run `fmt --check`, `fmt`, and `lint` against real files.

AST-aware layout (alignment, line breaking, brace style) is not implemented;
the formatter is intentionally safe for any valid source.
