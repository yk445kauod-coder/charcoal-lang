# CharCoal 1.0 Roadmap

This roadmap turns the audit into an ordered engineering plan. Do not skip P0
to add visible features. Every item needs a test and a command result recorded
in the final report.

## P0 — Language and runtime correctness

Exit criterion: the verifier rejects malformed bytecode, the VM cannot panic on
any accepted program, and the specification matches observed behavior.

- [x] Add exception payload to the GC root set.
- [x] Reject unverified `.coalc` modules before VM execution.
- [x] Fix CRLF lexing.
- [x] Fix `hex_decode` multibyte panic.
- [x] Reject functions/classes silently dropped inside top-level blocks.
- [x] Guard `json_stringify` recursion.
- [x] Verify `arity <= locals`, `main.arity == 0`, global/property indices and
      final `Return`.
- [x] Replace the linear verifier with a control-flow worklist over basic
      blocks; verify every reachable path has the same stack depth.
- [x] Verify `TryBegin`/`TryEnd` pairing and frame ownership; guard `TryEnd` in
      the VM by frame index.
- [x] Make `compile()` run the resolver or reject duplicate prototypes itself.
- [x] Add allocation and native-work budgets to the VM; make fuel exhaustion
      catchable or explicitly document that it is fatal. (Heap/string budgets
      are enforced; fuel remains fatal.)
- [x] Implement a real stdin `Host` for the CLI and test interactive input.
- [x] Fix parser gaps: missing `}`, invalid `set` targets, multi-line
      `()`/`[]`/`{}`, `not`/comparison precedence, comparison chaining and
      `is at` fall-through.
- [x] Define and test equality/comparison for lists and dicts (structural,
      cycle-safe); mixed-type `sort` is rejected. Classes/instances remain
      identity values and are not orderable.
- [x] Add GC stress tests for dict/class/instance/Future cycles.

## P1 — Testing, fuzzing and package integrity

Exit criterion: a regression test exists for every fixed bug; fuzzing covers
every untrusted input boundary; package installation is deterministic.

- [x] Add fuzz targets for `deserialize`, `verify`, and VM execution.
- [x] Arithmetic property tests, formatter AST-preservation tests and a
      token-level round-trip test: formatting only changes whitespace, so the
      significant token stream is unchanged.
- [x] Add corrupted-bytecode smoke corpus and checksum-tamper tests.
- [x] CLI end-to-end tests cover projects, packages, plugins, all six
      frameworks and module lookup through base, `packages/`, `plugins/` and
      dotted paths.
- [x] Add Windows and macOS CI jobs.
- [x] Add benchmark suite and regression tracking for arithmetic, loops, calls,
      recursion, strings, collections, object creation and module loading
      (`scripts/bench.py`).
- [x] Package integrity: lockfile checksums use BLAKE3; package and release
      files can be signed with Ed25519; `pkg verify` enforces signatures when
      `trusted_keys` is configured.
- [x] Add dependency conflict detection and deterministic resolution rules
      (exact catalog versions; unsafe names rejected; atomic lock updates).
- [x] Manifest entry traversal and symlinked package installation are tested.

## P2 — Developer experience

Exit criterion: a new user can install, run, debug and document CharCoal
without reading the Rust source.

- [x] Ship `INSTALLATION.md`, `GETTING_STARTED.md`, `LANGUAGE_REFERENCE.md`,
      `STANDARD_LIBRARY.md`, `CLI_REFERENCE.md`, `MODULES_AND_PACKAGES.md`,
      `RUNTIME_ARCHITECTURE.md`, `BYTECODE_FORMAT.md`, `SECURITY.md`,
      `CONTRIBUTING.md` and `CHANGELOG.md`.
- [x] Add a debugger (DAP or a simple breakpoint/inspection protocol).
      `charcoal debug` provides an interactive breakpoint REPL; `charcoal dap`
      provides a standard Debug Adapter Protocol server with launch,
      breakpoints, line stepping, stack traces, scopes and variables.
- [x] Add an LSP server with diagnostics, completion, go-to-definition,
      hover, references, rename, document formatting, semantic tokens and a
      `source.fixAll` formatting, `source.organizeImports`, style-diagnostic
      quick-fix and missing-`}` insertion code actions. `charcoal lsp` resolves
      imports and skips strings/comments for references; other semantic quick
      fixes remain future work.
- [x] Add syntax highlighting files for VS Code, Neovim and Sublime
      (`editors/`).
- [x] Add formatter and linter contracts and tests (`charcoal fmt`,
      `charcoal lint`; AST-aware layout remains).
- [x] Make IDE packaging reproducible and documented
      (`scripts/package-ide.sh`, `docs/IDE_PACKAGING.md`).
- [x] Add a stable version command and upgrade instructions
      (`charcoal version [--json]`).
- [x] Add `charcoal doctor [--json]` to check the manifest, entry, lockfile,
      tests and packages before filing an installation problem.

## P3 — Distribution and ecosystem

Exit criterion: a user without Rust or Node can install a signed, reproducible
release on Windows, Linux and macOS, and can publish/consume packages.

- [x] Build and publish CLI binaries for Windows x86_64, Linux x86_64, macOS
      Apple Silicon and macOS Intel. The `v1.0.0` tag workflow builds all four.
- [x] Build and publish IDE artifacts per platform. The same workflow
      uploads one IDE archive per target.
- [x] Add release checksums and a signing policy. SHA-256 checksums are
      published; `charcoal keygen/sign/verify` implements Ed25519 with optional
      key pinning, the release workflow signs when `CHARCOAL_SIGNING_KEY` is
      configured, and packages use a manifest trusted-key ring. Rotation is an
      operational runbook rather than a missing feature.
- [x] Add installer/uninstaller scripts and smoke tests
      (`scripts/install.sh`, `scripts/uninstall.sh`; local archive install,
      version check and removal verified).
- [x] Define Semantic Versioning: `0.x` development, `1.0.0` compatibility
      contract, `1.x` compatible changes, `2.0.0` breaking changes. Manifest
      versions are validated as SemVer (`docs/VERSIONING.md`).
- [x] Define a package registry protocol, publishing flow and namespace rules.
      `docs/PACKAGE_REGISTRY.md` documents the index, checksums, namespaces and
      signing policy. `pkg install --registry URL` downloads and verifies remote
      packages, install rejects top-level export collisions, the catalog is
      tested for duplicates, and `pkg verify` enforces a manifest key ring.
- [x] Add release automation that produces artifacts from a tag
      (`.github/workflows/release.yml`; `v1.0.0`).

## 1.0 acceptance gate

CharCoal 1.0 may be tagged only when all of these are true:

1. `docs/LANGUAGE_SPECIFICATION.md` matches the implementation, including
   edge cases and error behavior.
2. The verifier is control-flow-sensitive and rejects malformed modules.
3. No accepted program can panic the VM; GC and stress tests pass.
4. Every documented standard-library function has a contract and a test.
5. Package installation is deterministic and integrity-checked.
6. CLI, REPL and IDE pass end-to-end tests on supported platforms.
7. Windows, Linux and macOS artifacts install and run without Rust/Node.
8. `cargo fmt`, clippy `-D warnings`, all tests and the acceptance script pass.
9. No known critical or high-severity defect remains open.
10. The final engineering report lists verified, partial and missing features
    separately; a green test run alone is not sufficient.
