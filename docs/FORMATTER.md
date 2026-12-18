# Formatter and linter

`cortex fmt` and `cortex lint` provide a conservative source contract.
Plain `cortex fmt` only normalises whitespace. `cortex fmt --indent [N]`
additionally re-indents by brace depth (N spaces per level, default 2) and
leaves braces inside strings and comments alone. Neither mode rewrites tokens
or changes comments; they only touch whitespace that cannot change program
meaning.

## Format

```bash
cortex fmt main.cortex
cortex fmt .
cortex fmt --check .
cortex fmt --indent .
cortex fmt --indent=4 --check .
```

- A file argument formats that file.
- A directory argument formats every `.cortex` file under it.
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
cortex lint main.cortex
cortex lint --json .
```

The linter runs the compiler front end first and reports `CTX...` diagnostics,
then these style codes:

| Code | Meaning |
| --- | --- |
| `CTX900` | CRLF line endings; run `cortex fmt` |
| `CTX901` | File does not end with a newline |
| `CTX902` | Trailing whitespace |
| `CTX903` | Line is longer than 120 characters |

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
