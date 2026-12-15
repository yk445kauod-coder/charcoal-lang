# CharCoal 1.0 Engineering Audit


> **Status update (2026-12-11):** several findings below are now closed:
> control-flow verification, duplicate prototypes, stdin `input`, dictionary
> `for`, structural collection equality, multi-line collection/call expressions,
> chained comparisons, async `await` validation, integer `repeat` counts and GC
> cycle stress tests. See `CHANGELOG.md` and `docs/CHARCOAL_1_0_ROADMAP.md`.

> **Status update (2026-12-13, 2.1.0):** async is now a cooperative scheduler
> with suspend/resume, `pending()`/`cancel()`, rejection and deadlock
> diagnostics; the VM enforces a 64 MiB heap cap with byte accounting and
> charges native work to fuel; registry indexes and packages can be verified
> with Ed25519 signatures. Rows below that describe 1.0 behavior are kept for
> history.

Date: 2026-12-12
Repository: `yk445kauod-coder/charcoal-v3`
Baseline commit: `430dd57` (audit fixes are in the working tree described below)

## 1. Method and evidence standard

This audit was produced by reading the source, tests, specs, CI and release
scripts, then running the repository's own verification commands. A feature is
not marked **VERIFIED** because the README mentions it. It is verified only when
source, a test, and a successful command in this workspace agree.

Commands used:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
bash scripts/m1a-acceptance.sh
```

Result after the audit fixes:

- `cargo test --workspace`: **165 passed, 0 failed** (current)
- `scripts/m1a-acceptance.sh`: **exit 0**
- clippy: clean under `-D warnings`
- conformance cases: **31**
- package catalog: **36 packages**, **353 exported functions**

## 2. Executive summary

CharCoal is a real, working native language implementation, not a mock. The
lexer, parser, resolver, bytecode compiler, verifier, VM, GC, CLI, package
manager, IDE and conformance harness all exist and run. The repository is
well above a toy interpreter.

It is **not** CharCoal 1.0 yet. The core has correctness and hardening gaps, and
the distribution/ecosystem pieces required for a 1.0 release are missing. This
audit found and fixed five concrete defects that could produce panics, silent
miscompilation, or wrong behavior. Remaining work is tracked in
`docs/CHARCOAL_1_0_ROADMAP.md`.

### Fixed during this audit

| # | Defect | Severity | Fix | Regression test |
|---|---|---|---|---|
| 1 | Exception payload was not a GC root; a collection between `handle_exception` and `CatchValue` could free it, causing a panic or object-id reuse | Critical | Added `self.exception` to `collect_gc` roots | `exception_payload_survives_garbage_collection` |
| 2 | CRLF source files produced `CHC001` on every line | High | Lexer trims `\r` from line content and advances past the real newline | `crlf_sources_lex_and_run` |
| 3 | Deserialized `.coalc` modules were executed without `verify` | High | `run_module_with_source` verifies every module before VM execution | `malformed_module_is_rejected_before_vm_execution` |
| 4 | `hex_decode` indexed `pair[1]` after checking bytes, not chars; `hex_decode("é")` panicked | High | Check `chars.len() % 2` and build from chars | `hex_decode_multibyte_input_returns_an_error_instead_of_panicking` |
| 5 | Functions/classes inside top-level control-flow blocks were accepted by the resolver but silently produced no function/class methods | High | Compiler now emits `CHC204` instead of dropping them | `functions_inside_top_level_blocks_are_rejected`, `classes_inside_top_level_blocks_are_rejected` |

Also fixed: `parse([])` no longer panics, `json_stringify` has a nesting guard
instead of unbounded recursion, and the verifier now checks `arity <= locals`,
`main.arity == 0`, global indices, property-name constants, and a final `Return`.

## 3. Status by area

Legend: **VERIFIED** = implemented and exercised; **PARTIAL** = implemented with
known limits; **MISSING** = not present; **BROKEN** = present but failing;
**UNVERIFIED** = insufficient evidence.

| Area | Status | Evidence / limits |
|---|---|---|
| Lexer | PARTIAL | UTF-8 identifiers/strings, indentation, braces, comments; CRLF fixed; decimal exponents (`1e3`, `1.5e-2`) and `_` separators. No multi-line `()`/`[]` expressions; integer literal overflow becomes `0` plus a diagnostic. |
| Parser / AST | PARTIAL | Core statements, classes, async, natural-language aliases. Missing `}` is silently accepted; invalid `set` targets are discarded; `not` binds tighter than comparison; comparisons do not chain. |
| Resolver | PARTIAL | Duplicate functions/methods, `break`/`continue`/`return` placement, nested functions. No undefined-variable pass, no async-context validation, no duplicate class/parameter coverage. |
| Bytecode compiler | PARTIAL | Functions, classes, inheritance, try/catch, loops, async/await. Duplicate-name proto indices can shift if `compile` is called without `resolve`; this is a library/fuzz path, not the normal CLI path. |
| Bytecode verifier | PARTIAL | Control-flow worklist with consistent stack/handler states, handler stack depths, constant/local/jump/global/property/arity/final-Return checks, and `TryBegin`/`TryEnd` pairing. |
| VM | DONE | Correct calls/returns, frames, exception handlers, cooperative async scheduler, fuel, native-work charging, 1,000-frame and 64 MiB heap limits. |
| GC | PARTIAL | Iterative mark-sweep, cycles handled, exception root fixed. No allocation ceiling; no class/instance/Future cycle stress tests yet. |
| Classes / inheritance | VERIFIED | `me`, `init`, single inheritance, method override; conformance cases pass. |
| Async/await | PARTIAL | `async func` and `await` work. Futures are eager: the body runs at call time and `await` unwraps one level. No scheduler, rejection state, or async validation. |
| Exceptions | VERIFIED | `try`/`catch`/`throw`, nested handlers, return/break/continue through `try`; conformance covers these. Fuel exhaustion is not catchable. |
| Standard library | PARTIAL | 149 native registrations plus 36 package modules / 353 functions. Not every function has a documented contract or edge-case test. Mixed-type `sort` is now rejected. |
| Modules | PARTIAL | `use` is a project-loader textual expansion (`charcoal-engine`), not an AST/module system. Depth 16, duplicate imports skipped, caller line numbers preserved. |
| Package manager | PARTIAL | 36 packages install, manifest/lockfile written, BLAKE3 checksum. A checksum is integrity-against-accident, not authenticity; no registry, signatures, or conflict solver. |
| CLI | VERIFIED | `new`, `run`, `check`, `build`, `test`, `repl`, `pkg` (including `verify`), `framework`, `plugin`, `ide`; exit codes 0/1/2; acceptance script passes. |
| REPL/TUI | VERIFIED | Full-screen ratatui UI, four tabs, plain fallback, pty tests; preview page in `preview/`. |
| IDE | PARTIAL | React/Monaco UI and Axum API; build requires `npm --prefix ide run build` before embedding. Not release-packaged for all platforms. |
| Fuzzing | PARTIAL | Lexer, parser, compiler, deserialize, verifier and VM targets exist; no continuous corpus or scheduled fuzzing. |
| CI | PARTIAL | Linux, Windows and macOS jobs run fmt, clippy, tests, acceptance and cargo-deny. No release artifacts. |
| Distribution | MISSING | No signed installers, no prebuilt Windows/macOS/Linux binaries, no version manager, no package registry. |
| Debugger / LSP | MISSING | No breakpoint debugger, DAP or LSP. IDE has editor diagnostics only. |
| Language spec | PARTIAL | `spec/` exists and is useful; this audit adds a consolidated `docs/LANGUAGE_SPECIFICATION.md`. Async and equality rules needed correction. |

## 4. Remaining high-priority findings

### P0 — correctness and safety

1. **Closed:** the verifier uses a control-flow worklist over reachable states
   and rejects inconsistent stack/handler states.
2. **Closed:** `TryBegin` must target `CatchValue`; `TryEnd` pops a handler and
   the VM guards it by frame index.
3. **Partially closed:** heap, string, collection and text budgets are enforced;
   fuel exhaustion is fatal and documented. Native regex and long scans still
   have no wall-clock cap.
4. **Closed:** `input` reads real stdin in CLI file runs and standalone builds;
   REPL/TUI evaluation stays capture-based because the UI owns the terminal.
5. **Closed:** `compile()` rejects duplicate function and method prototypes.

### P1 — reliability and ecosystem

- Add fuzz targets for `deserialize`, `verify`, and VM execution with a
  bounded fuel/instruction budget.
- Add GC stress tests for dict/class/instance/Future cycles.
- **Closed:** lists and dictionaries compare structurally with a cycle guard;
  classes and instances remain identity values.
- **Closed:** package lockfiles now use BLAKE3 instead of FNV-1a. Signatures and
  a registry remain future work; a checksum is not a signature.
- Add Windows/macOS CI and reproducible release artifacts.
- Add a real debugger/LSP or explicitly defer them from 1.0.

## 5. Release readiness

Current verdict: **not 1.0-ready**. The core is usable for examples,
conformance tests and small programs, but the P0 correctness/safety items and
the distribution/tooling gates in the roadmap must be closed first.

A 1.0 release must not be declared from a green unit-test run alone. It requires
the acceptance criteria in `docs/CHARCOAL_1_0_ROADMAP.md`, including cross-
platform artifacts and an independently verified language specification.