# Changelog

All notable changes to CharCoal are recorded here. The project is pre-1.0 and
does not yet guarantee bytecode or language compatibility between minor
versions.

## Unreleased

### Fixed

- Exception payloads are now GC roots, preventing use-after-free/type confusion
  when a collection runs between `throw` and `catch`.
- CRLF source files lex correctly.
- Deserialized `.coalc` modules are verified before VM execution.
- `hex_decode` no longer panics on multibyte input with an odd character count.
- Functions and classes inside top-level control-flow blocks are rejected with
  `CHC204` instead of being silently dropped.
- `json_stringify` has a nesting guard instead of unbounded recursion.
- The verifier checks `arity <= locals`, `main.arity == 0`, global and property
  constants, and a final `Return`.
- `parse([])` no longer panics.

### Added

- `docs/CHARCOAL_1_0_AUDIT.md`, `docs/CHARCOAL_1_0_ROADMAP.md` and
  `docs/LANGUAGE_SPECIFICATION.md`.
- Regression tests for the fixes above; workspace total is 107 passing tests.

## 0.1.0 — M1b development snapshot

- Native lexer, parser, resolver, bytecode compiler, verifier and stack VM.
- Classes, inheritance, `me`, `init`, exceptions and eager async/await basics.
- Core standard library, 106 packages, CLI, REPL/TUI and Studio.
