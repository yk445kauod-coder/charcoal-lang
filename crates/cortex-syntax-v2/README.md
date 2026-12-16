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

Not implemented yet:

- `logos` raw tokenization;
- salsa tracked queries and incremental invalidation;
- typed CST AST wrappers and structural expression nodes;
- incremental reparse benchmarks and formatter.
