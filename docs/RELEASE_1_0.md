# CharCoal 1.0 engineering report

Tag: `v1.0.0` (2026-12-11)

## Verified

- Native lexer, parser, resolver, bytecode verifier and stack VM.
- Control-flow-sensitive verifier checks for reachable edges, stack/handler
  states, arity, constants and function prototypes.
- Mark-sweep GC with stress tests and exception payloads as roots.
- Documented standard-library functions have contracts and tests.
- Deterministic package installs from the bundled catalog and remote JSON
  registries, with BLAKE3 checksums, namespace checks, path containment and
  lockfile verification.
- Ed25519 release and package signing, trusted key rings, SHA-256 release
  checksums and signed release assets when the signing secret is configured.
- CLI, REPL, IDE, LSP (diagnostics, completion, navigation, rename,
  formatting, semantic tokens, style quick fixes, import organization) and DAP
  (launch, per-file breakpoints, stepping, stack traces, scopes, variables,
  global evaluation).
- Windows x86_64, Linux x86_64, macOS arm64 and macOS x86_64 release workflow
  with a per-platform smoke test.
- `cargo fmt --check`, clippy `-D warnings`, the full workspace test suite
  (253 tests), the M1A acceptance script and the benchmark check pass.

## Partial

- DAP supports conditional breakpoints, hit conditions, logpoints, expression
  evaluation, variable editing, real `stepIn`/`stepOut` and `pause` while
  running. Watchpoints, `setExpression`, data breakpoints, collection-element
  editing and `input()` forwarding remain future work.
- The remote registry client is implemented, but the project does not host a
  public registry or a publishing server. `docs/PACKAGE_REGISTRY.md` defines
  the protocol for operators.
- Key rotation is an operational procedure; there is no automated rotation
  command.
- The bundled VS Code extension registers the `charcoal` debug type and starts
  `charcoal dap`; the language-server client is still supplied by generic LSP
  extensions.

## Missing

No known critical or high-severity defect is open. The remaining work is
operational (hosted registry, key rotation runbook) or editor integration, not
a 1.0 language/runtime blocker.
