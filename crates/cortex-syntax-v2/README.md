# cortex-syntax-v2

Lossless front-end scaffolding for Cortex.

## Phase 1a

- Builds a `rowan` token tree that preserves every byte, including comments and
  whitespace. It has `SOURCE_FILE`, `STATEMENT`, `EXPRESSION` and `BLOCK`
  nodes.
- Reuses the legacy lexer and parser semantics, so `Parse::ast` and
  `Parse::diagnostics` match `cortex-syntax` exactly on the frozen corpus.
- `Parse::lower_to_legacy()` returns the legacy AST for the existing bytecode
  compiler.
- A salsa 0.28 tracked `SourceText -> Parse` query memoizes parses and
  invalidates them when the input text changes.
- No unsafe code.

## Usage

```rust
let parsed = cortex_syntax_v2::parse(source, 0);
assert_eq!(parsed.lower_to_legacy(), legacy_program);
let node = cortex_syntax_v2::SyntaxNode::new_root(parsed.green);
assert_eq!(node.to_string(), source);
```

Enable the runtime path with:

```bash
cargo test -p cortex-runtime --features syntax-v2
cargo test -p cortex-conformance --features syntax-v2 --test runner
```

Set `CORTEX_SYNTAX_ENGINE=legacy` to force the legacy path while the feature is
compiled in.

## Phase 1b

Implemented:

- salsa 0.28.5 tracked queries (`SourceText`, `SyntaxDb`, `parse_tracked`);
- memoization and invalidation tests;
- a `logos` tokenizer that reproduces the legacy token stream, including
  indentation, `INDENT`/`DEDENT`, comments, strings, numbers and diagnostics;
- typed CST wrappers (`SourceFile`, `Statement`, `Expression`, `Block`) and
  leaf token kinds (`Ident`, `Int`, `Float`, `Str`, `Keyword`, `Punct`,
  `Whitespace`, `Comment`);
- `STATEMENT` nodes inside indented and brace blocks, not just at top level;
- a criterion benchmark for an edit followed by a tracked reparse.

Not implemented yet:

- specific structural node kinds such as `IF_STMT`, `FOR_STMT` and `CALL_EXPR`;
- true structural reuse of unchanged subtrees; the current tracked query
  re-parses the whole file after an edit;
- a CST formatter.
