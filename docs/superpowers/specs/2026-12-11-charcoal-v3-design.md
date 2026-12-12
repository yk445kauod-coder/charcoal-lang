# CharCoal — Design Document

**Status:** Draft for approval
**Date:** 2026-12-11
**Owner:** Youssef Khamis
**Decision:** Rust core, one bytecode VM, three runtime profiles, packages, engine.

---

## الملخص التنفيذي

CharCoal إعادة بناء كاملة للغة، وليس تحسينًا للمفسّر الحالي المكتوب بـ Python.
الهدف: لغة برمجة حقيقية بمواصفة مكتوبة، tokenizer/lexer/parser/compiler خاص،
bytecode وVM خاصين، stdlib، مدير حزم، engine، وثلاث بيئات تشغيل من نفس النواة:

1. **Native runtime** — أداة `charcoal` كاملة، و`charcoalc` ينتج ملفًا تنفيذيًا مستقلًا.
2. **Web runtime** — نفس الـVM مترجم إلى WASM، وحزمة npm قابلة للتضمين في أي مشروع.
3. **Robotics/AI runtime** — `libcharcoal` + C ABI + جسر أجهزة وONNX.

الـPython الحالي يبقى **مرجع سلوك (oracle)** واختبارات توافق فقط، ولا يدخل في
الـruntime النهائي. Rust هو لغة التنفيذ الأساسية لأن الأمان والـWASM
والـcross-compilation أهم من سرعة كتابة أول نسخة.

---

## 1. Intent and why

CharCoal began as a beginner-friendly language with sentence-like syntax, built-in
machine learning, and bilingual diagnostics. The current implementation proves
the language surface and the teaching model, but it is a Python tree-walking
interpreter plus a numeric LLVM backend. It does not have its own runtime, it
cannot ship as a standalone toolchain, and its libraries are Python modules.

CharCoal must be credible as a language in its own right:

- a normative language specification;
- an independent lexer, parser, compiler, bytecode format, verifier, and VM;
- a standard library owned by the project;
- a package ecosystem with a manifest, lockfile, registry protocol, and signing;
- an engine that hosts the runtime in native, web, and robotics applications;
- one implementation that powers all three runtime profiles.

Success means a user can install CharCoal on a clean machine, compile and run a real
program, embed the same language in a browser or a robot, and trust that the
behaviour is defined by a spec and a conformance suite rather than by whichever
implementation happened to run.

---

## 2. Goals

### 2.1 Product goals

1. **One language, three runtime profiles.** Native, web, and robotics/AI share
   the same lexer, parser, bytecode, VM, stdlib, and diagnostics.
2. **Standalone native toolchain.** `charcoal` runs source, `charcoalc` compiles to
   bytecode or a native executable, and the result does not need Python.
3. **Embeddable web runtime.** A WASM build plus an npm package that any web
   project can import, with no DOM requirement.
4. **Robotics/AI runtime.** A native library with a stable C ABI, device
   capabilities, ONNX integration, and deterministic scheduling.
5. **Packages.** `charcoal.toml`, `charcoal.lock`, semver, content-addressed packages,
   signed registry index, local/path/git dependencies, and a reproducible cache.
6. **Engine.** A reusable host layer for module loading, scheduling, sandboxing,
   capabilities, tracing, and hot reload.
7. **Global-standard engineering.** Normative spec, conformance suite, stable
   error codes, semver for the ABI, security policy, benchmarks, reproducible
   builds, and cross-platform CI.

### 2.2 Language goals

- Preserve the approachable CharCoal 2.0 surface: indentation blocks, `show`,
  `repeat`, `func`, `class`, `teach`/`guess`, bilingual errors.
- Make semantics precise: numeric model, string indexing, truthiness, scoping,
  closures, classes, modules, exceptions, async, and garbage collection.
- Keep the beginner path short: `charcoal hello.coal` works after installation.
- Make the advanced path real: native compilation, packages, embedding, and
  hardware access.

### 2.3 Non-goals for CharCoal

- A Python superset or a transpiler to Python/JavaScript.
- A GUI toolkit or a game engine.
- Microcontroller (`no_std`) support in the first release; that is a separate
  `charcoal-embedded` profile after the Linux robotics profile is stable.
- A hosted public registry in the first milestone; a local/static registry is
  enough until the package format and signing are proven.
- Self-hosting the compiler in CharCoal in CharCoal; it is a later credibility milestone.
- Formal verification of the whole VM; targeted invariants and fuzzing instead.

### 2.4 Anti-goals

- Shipping a Python-bundled executable and calling it an own runtime.
- A web-only playground that cannot run on a clean machine.
- Three divergent implementations of the same language.
- Silent behaviour changes without a spec change and conformance test.
- Unsafe Rust spread across the codebase to move fast.

---

## 3. Constraints

- **Implementation language:** Rust stable, edition 2024. MSRV is set in
  `rust-toolchain.toml` and enforced in CI.
- **Unsafe policy:** `#![forbid(unsafe_code)]` in every crate except
  `charcoal-ffi`. The VM heap, GC, interpreter loop, and all language semantics are
  safe Rust. `charcoal-ffi` is the only audited `unsafe` boundary; its contract is
  documented and covered by Miri and ABI tests.
- **Dependencies:** permissive licences only (MIT/Apache-2.0/BSD/ISC/Zlib).
  `cargo deny` and `cargo audit` run in CI. No GPL-only runtime dependency.
- **Platforms for CharCoal native:** Linux x86_64/aarch64, macOS x86_64/aarch64,
  Windows x86_64. Android/iOS are reachable through the C ABI but are not
  release blockers.
- **Web:** `wasm32-unknown-unknown` via `wasm-bindgen`; no WASI requirement for
  the browser package. A WASI build is allowed for server-side embedding.
- **Robotics first target:** Linux (Raspberry Pi, Jetson, generic SBC). MCU
  support is explicitly out of scope for the first release.
- **No Python at runtime.** Python is only an oracle in `oracle/` during the
  migration and is removed from the release artifact.
- **Reproducibility:** release builds are reproducible; every artifact has an
  SBOM and checksums.

---

## 4. Approaches considered

### A. C11 core (Lua/QuickJS model)

A single C runtime, bytecode VM, mark-sweep GC, C ABI, WASM through
clang/WASI, and an AOT C backend.

- **Strengths:** smallest binaries, fastest startup, trivial embedding, broad
  platform reach, closest path to microcontrollers.
- **Costs:** manual memory safety, hand-written GC and Unicode, slower feature
  development, higher security-review burden.

### B. Rust core (chosen)

A Rust workspace containing the compiler, bytecode, VM, stdlib, engine, package
manager, CLI, WASM binding, and robotics layer.

- **Strengths:** memory safety, excellent `wasm32` support, strong
  cross-compilation, Cargo tooling, fearless concurrency, a healthy crate
  ecosystem for signing, hashing, CLI, and testing.
- **Costs:** larger toolchain and CI, larger binaries than C, a tracing GC still
  has to be designed carefully, and build times are longer.

### C. Hybrid: Rust compiler + C runtime

Rust owns the compiler and package tooling; a small C runtime owns execution and
embedding.

- **Strengths:** safety where complexity is highest, small runtime.
- **Costs:** two languages, two build systems, an ABI boundary through the
  hottest code, and a debugging surface that is harder for a small team.

### D. Python core plus a bundler (PyOxidizer/Nuitka)

- **Strengths:** fastest route to an installer and reuse of the current 329
  functions.
- **Costs:** it is not an own runtime; web and robotics are weak; the resulting
  artifact is a bundled interpreter, not a language toolchain. Rejected because
  it fails the core requirement.

### Decision

The owner chose **B, Rust core**, after reviewing the trade-offs. Rust gives the
project the safety and WASM story it needs, while the C ABI keeps native and
robotics embedding possible. The C11 option remains the fallback if a future
microcontroller profile becomes a hard requirement; it is not the CharCoal core.

---

## 5. Architecture

### 5.1 One pipeline

```text
CharCoal source
  -> source map + lexer
  -> parser -> AST
  -> resolver + gradual type checker + module graph
  -> bytecode compiler
  -> verifier
  -> .coalc bytecode
  -> VM
       -> native CLI / AOT
       -> WASM + JS host
       -> libcharcoal + C ABI + robotics host
```

There is exactly one front end and one bytecode definition. Runtime profiles
differ in **host services**, not in language semantics.

### 5.2 Workspace layout

```text
crates/
  charcoal-syntax/        source map, lexer, tokens, parser, AST, diagnostics
  charcoal-semantic/      name resolution, modules, gradual type checking
  charcoal-bytecode/      instruction set, compiler, verifier, serializer
  charcoal-vm/            values, heap, GC, frames, interpreter loop, errors
  charcoal-std/           core library implemented in Rust and CharCoal
  charcoal-runtime/       embedding API, engine-facing runtime facade
  charcoal-engine/        module loader, scheduler, sandbox, capabilities, tracing
  charcoal-pkg/           manifest, lockfile, resolver, registry client, cache
  charcoal-cli/           charcoal, charcoalc, charcoalkg, charcoalfmt, charcoal-lsp binaries
  charcoal-wasm/          wasm-bindgen bindings and JS host ABI
  charcoal-robotics/      device traits, ONNX bridge, deterministic scheduler
  charcoal-ffi/           C ABI, header generation, audited unsafe boundary
  charcoal-conformance/   conformance runner and fixtures
spec/
  grammar.ebnf
  semantics.md
  bytecode.md
  abi.md
  packages.md
  diagnostics.md
tests/
  conformance/
  fixtures/
  benchmarks/
oracle/              current Python implementation, migration only
```

### 5.3 Value model and memory

- `Value` is a small enum: `Null`, `Bool`, `Int(i64)`, `Float(f64)`, `Obj(ObjId)`.
- Heap objects live in a VM-owned arena: `String`, `Bytes`, `List`, `Map`,
  `Function`, `Closure`, `Class`, `Instance`, `Module`, `Future`, `Iterator`,
  `Error`.
- `ObjId` is a stable index into the arena. The VM owns the heap; hosts never
  hold raw pointers.
- GC is a precise, stop-the-world mark-sweep collector at instruction
  boundaries. Roots are the VM stack, frames, globals, module table, open
  handlers, and host handles. A generational/incremental collector is a later
  optimization behind the same interface.
- There is no shared mutable heap across threads. `async` uses a cooperative
  scheduler inside one VM. `parallel` uses worker VMs with explicit
  serialization/channels; the engine owns the pool. This keeps Rust's aliasing
  rules and GC roots sound.
- Strings are immutable UTF-8. `len` and indexing operate on Unicode scalar
  values; grapheme-cluster helpers live in `text`. This is specified and tested
  with Arabic text.

### 5.4 Bytecode

- Stack-based instruction set for a simple, verifiable compiler and a direct
  AOT lowering.
- Instructions are `u8` opcodes with fixed operands; constants live in a
  per-module pool.
- Core opcodes: constants, locals/globals, arithmetic, comparison, truthiness,
  jumps, calls, returns, closures, property access, indexing, iteration,
  exceptions, module load, async spawn/await, and debug traps.
- The `.coalc` container has a magic header, format version, flags, constant
  pool, code, module metadata, optional debug info, and a BLAKE3 checksum.
- A verifier checks stack depth, jump targets, local indices, constant types,
  handler nesting, and module references before execution. The VM never runs
  unverified bytecode.
- `.coalc` is a **portable artifact**: deterministic encoding, fixed
  little-endian layout, no host pointers, no profile-specific assumptions. The
  same verified module must run on native, WASM, and robotics hosts when the
  format version matches. Profiles may add host metadata beside the module, but
  not change its code or semantics.
- Debug builds keep line tables and local names; release builds can strip them.

### 5.5 Errors and diagnostics

- Stable diagnostic codes (`CHC0xx` lexical, `CHC1xx` parse, `CHC2xx` semantic,
  `CHC3xx` runtime, `CHC4xx` package, `CHC5xx` host/capability).
- Every diagnostic has a span, a bilingual message, an optional hint, and a
  machine-readable JSON form.
- The CLI, LSP, web runtime, and test runner consume the same diagnostic type.
- Runtime errors carry a stack trace with source spans; `try/catch` catches
  language errors, not host panics.
- **Fuzzy keyword repair is retained but never silent.** The lexer may repair a
  misspelled keyword at the start of a statement (for example `shwo` -> `show`)
  only when the repair is unambiguous. It emits a warning diagnostic with the
  original and repaired text. `--no-fuzzy` disables repair, and the spec defines
  exactly which token positions are eligible. Expression identifiers are never
  rewritten.

### 5.6 Concurrency and async

- `async func` returns a `Future` scheduled by the VM's cooperative scheduler.
- `await` suspends the current task and yields to the scheduler; it does not
  block the host thread.
- A host call that cannot finish synchronously returns a pending `Future` and
  registers a completion callback with the host adapter. The scheduler polls a
  ready queue; when the callback fires, the task is resumed. In the browser the
  callback is driven by a JS Promise; in native/robotics code it is driven by a
  worker thread and a channel. No host callback ever re-enters the VM stack
  directly.
- `parallel` APIs run on worker VMs owned by the engine. Inputs and results cross
  the boundary by value; shared mutable state requires explicit channels or a
  host service.
- Robotics code can opt into a deterministic scheduler and a monotonic clock for
  reproducible tests.

### 5.7 Modules, packages, and engine

- A module is a compiled unit with its own globals, imports, and metadata.
- `use name` resolves a module through the engine's module loader.
- The engine owns the package graph, module cache, VM pool, scheduler,
  capability policy, tracing, and hot-reload hooks.
- `charcoal.toml` is the manifest; `charcoal.lock` pins exact versions and checksums.
- Packages are content-addressed archives. The registry index is signed with
  Ed25519; packages carry BLAKE3 checksums. Local path and git dependencies are
  supported from day one.
- Native extensions are optional, versioned, and loaded through the C ABI. They
  are trusted code unless the host runs them in a separate process; this is
  stated in the security model.

### 5.8 Runtime profiles

**Native**

- `charcoal run file.coal`: compile in memory and execute on the VM.
- `charcoalc build file.coal -o app`: from M5, verify bytecode, lower it with
  Cranelift, link `libcharcoal` static, and produce a standalone executable. Before
  M5, the default `build` path is the portable bytecode launcher below.
  Programs that use dynamic host services link the runtime helpers they need.
- `charcoalc build --bytecode`: produce a portable `.coalc` plus a launcher when a
  system linker is unavailable. This is the M1 standalone artifact.
- Installers: signed tarballs, Homebrew, winget, apt/rpm repositories, Docker.
  No Python and no Rust toolchain are required on the user machine.

**Web**

- `charcoal-wasm` compiles the VM and stdlib to `wasm32-unknown-unknown`.
- `@charcoal/runtime` is an ESM/CJS npm package with TypeScript types:
  `createRuntime({ host })`, `run(source)`, `call(name, args)`,
  `registerHost(name, fn)`.
- Host imports cover fetch, timers, console, canvas/WebGPU, WebAudio, storage,
  and workers. The core runtime does not require a DOM.
- A browser playground and an embeddable `<charcoal-run>` example ship with the
  package, but the package is the product.

**Robotics/AI**

- `libcharcoal` exposes a stable C ABI; `charcoal-robotics` provides device traits for
  GPIO, I2C, SPI, UART/CAN, cameras, and actuators.
- ONNX Runtime integration is feature-gated. A pure-Rust fallback covers small
  models and tests.
- A capability manifest grants device, filesystem, network, and process access.
- The first demo target is Raspberry Pi/Jetson Linux with a simulator-backed test
  suite.

### 5.9 C ABI and embedding

The C header is generated from a single definition and versioned:

```c
charcoal_engine_t* charcoal_engine_new(const charcoal_config_t*);
charcoal_module_t* charcoal_load_source(charcoal_engine_t*, const char* name,
                              const char* source, charcoal_error_t**);
charcoal_value_t   charcoal_call(charcoal_engine_t*, charcoal_module_t*, const char* name,
                       const charcoal_value_t* args, size_t argc, charcoal_error_t**);
void          charcoal_value_release(charcoal_value_t);
const char*   charcoal_error_message(charcoal_error_t*);
```

- Values crossing the ABI are opaque handles owned by the engine.
- The ABI has a major/minor version and a capability table; breaking changes
  require a major bump.
- Rust hosts use the safe `charcoal-engine` API; C/C++/Python/Node hosts use the ABI.

### 5.10 AOT

- Cranelift is the default AOT backend because it is pure Rust and has no LLVM
  installation requirement.
- Verified bytecode lowers to Cranelift IR; dynamic operations call runtime
  helpers; unsupported constructs fall back to an interpreter stub with a
  precise diagnostic rather than silent miscompilation.
- An optional LLVM backend can be added later for optimization, behind a
  feature flag and the same bytecode contract.
- The AOT output is an object file linked with `libcharcoal`; `charcoalc` discovers the
  platform linker through the `cc` crate.

---

## 6. Language specification plan

The normative spec lives in `spec/` and is versioned with the language edition.

1. **Lexical grammar:** tokens, indentation, comments, string escapes, numeric
   literals, identifiers, Unicode rules, source maps.
2. **Grammar:** EBNF for statements, expressions, classes, modules, async, and
   error recovery.
3. **Semantics:** values, truthiness, numeric overflow, string indexing,
   equality, scoping, closures, `me`, inheritance, exceptions, iteration,
   modules, and evaluation order.
4. **Bytecode:** instruction encoding, verification rules, container format.
5. **ABI:** C types, ownership, error handling, versioning.
6. **Packages:** manifest schema, lockfile schema, registry protocol, signing.
7. **Diagnostics:** code ranges, message structure, bilingual requirements.

Compatibility rule: CharCoal preserves the 2.0 beginner surface. Where 2.0 is
ambiguous, the spec and conformance suite define the behaviour. Removed 2.0
keywords (`build`, `train`, `talk`, `unlock`, `save`, `share`) are not part of
CharCoal; `charcoal migrate` rewrites them to library calls or reports a precise error.

**Compatibility target for CharCoal:** every one of the 8 existing examples and every
one of the 81 Python tests must have an equivalent conformance test that passes.
The 62 libraries are ported tier by tier; 2.0 functions that are placeholders or
cannot meet the spec are not copied blindly. They are either implemented
properly or removed with a migration diagnostic. The Python oracle is frozen
once its behaviour is encoded in conformance tests; oracle bugs are not
preserved.

**Semantic authority:** Youssef is the spec editor and final arbiter. The
implementation agent proposes decisions in `spec/decisions.md`; unresolved
conflicts go to Youssef in one batch. If the Python oracle contradicts the
intended spec, the spec wins and the oracle is recorded as a known deviation.
This prevents conformance churn and keeps one authority.

`teach` and `guess` remain first-class language constructs, implemented as
sugar over the `ml` core. This keeps the reference example and the beginner
story intact without putting the whole ML stack in the parser.

---

## 7. Standard library plan

All modules below are **CharCoal targets**; they are delivered in tiers, not all in
M1. Tier 1 is the M1 core; Tier 2 lands across M2–M3; Tier 3 lands in M4–M5.

**Tier 1 (M1):** `core`, `math`, `text`, `list`, `dict`, `json`, `time`,
`file`, `path`.

**Tier 2 (M2–M3):** `set`, `csv`, `http`, `web`, `html`, `ui`, `chart`, `image`,
`sound`, `video`, `parallel`, `async`, `gc`, `debug`, `test`, `pkg`.

**Tier 3 (M4–M5):** `stats`, `matrix`, `geometry`, `algebra`, `calculus`,
`probability`, `ml`, `vision`, `ocr`, `speech`, `camera`, `robot`.

Pure CharCoal modules are preferred where performance is adequate; Rust native
modules are used for OS, codecs, ONNX, and device access. Every public function
has English and Arabic documentation generated into the docs site and LSP hover.

**Bilingual policy:** every public diagnostic and every public stdlib doc string
has both English and Arabic in CharCoal. Machine translation may produce a first
draft, but Arabic text is reviewed before release; a missing Arabic string is a
release blocker for public APIs. Internal crate docs may be English-only.

---

## 8. Package manager and engine

### 8.1 Manifest

```toml
[package]
name = "acme/robot-arm"
version = "0.1.0"
edition = "2026"
description = "A small robot arm controller"
license = "MIT"

[lib]
entry = "src/main.coal"

[dependencies]
acme/mathx = "^1.2"
charcoal/robot = "~0.4"

[capabilities]
device = ["gpio", "i2c"]
net = false
fs = ["read:assets/**"]

[targets.web]
features = ["canvas"]
```

### 8.2 Commands

`charcoalkg init`, `add`, `remove`, `update`, `install`, `audit`, `tree`, `vendor`.
`publish` and `login` are deferred until after M2: M2 ships a local/static
registry, not a hosted service. The resolver uses a lockfile-first strategy and
refuses ambiguous or yanked versions. The cache is content-addressed and safe
for concurrent builds.

### 8.3 Engine API

The engine is the only component that knows about packages, capabilities, and
hosts. It exposes:

- `Engine::new(config)`, `load_source`, `load_module`, `call`, `spawn`,
  `shutdown`;
- module loader, VM pool, scheduler, GC coordination, capability checks;
- host registry for native functions and device drivers;
- tracing/metrics hooks and deterministic mode for tests;
- hot-reload hooks for development.

The CLI, web host, and robotics host are thin adapters over the engine.

**M1 boundary:** M1 ships `charcoal-runtime` as a minimal host facade and runs
directly on the VM with built-in hosts. The full `charcoal-engine` (packages,
capability policy, VM pool, hot reload) lands in M2. This keeps M1 shippable
without pretending the engine already exists.

### 5.11 Static checking policy

- Name resolution and arity errors are hard errors.
- Type mismatches are **advisory warnings** in CharCoal, surfaced by `charcoal check` and
  the LSP; they do not reject a program. `--strict` can turn them into failures
  for CI, but that is opt-in.
- There is no user-facing type-annotation syntax in CharCoal. The checker infers what
  it can and treats the rest as `unknown`. A real gradual type system is a later
  edition, not a hidden M1 workstream.
- This preserves the beginner experience and keeps the 2.0 examples runnable
  while still giving editors useful diagnostics.

---

## 9. Quality, security, and operations

### 9.1 Testing

- Unit tests per crate.
- A conformance suite with golden outputs, diagnostics, and bytecode dumps.
- Differential tests against the Python oracle during migration.
- Property tests for lexer/parser and fuzzing for parser, verifier, and VM.
- Miri for unsafe code; ASan/UBSan where applicable.
- WASM tests in Node and a headless browser.
- Robotics tests against a simulator before hardware.
- Benchmarks with regression budgets.

### 9.2 Security

- Capability-based permissions, default deny for packages.
- Signed registry index, checksums, lockfile integrity, yanked versions.
- No arbitrary build scripts by default; native extensions are explicit.
- `cargo deny`, `cargo audit`, SBOM, reproducible builds.
- A security policy and private disclosure process.

### 9.3 Release engineering

- Semantic versioning for the language edition, bytecode format, ABI, and
  packages.
- Release channels: nightly, beta, stable.
- Prebuilt binaries for the supported platforms, checksums, signatures.
- Docker images for CI and server embedding.
- Documentation site generated from the spec and stdlib metadata.

---

## 10. Milestones and acceptance criteria

**CharCoal definition:** all five milestones are release-blocking. The sequence is
strict because M2–M5 depend on M1. The plan is sized for a small team (one to
two engineers) and sequential delivery; no calendar date is promised until M0
and M1 produce measured estimates. If more engineers join, M3 and M4 can run in
parallel only after M1 freezes the bytecode and runtime API.

### M0 — Specification and skeleton

- `spec/` v0.1, workspace crates, CI, conformance harness, 50 golden tests.
- Acceptance: `cargo test` and `cargo deny` pass; spec reviewed.

### M1 — Native core

- Lexer, parser, resolver, bytecode compiler, verifier, VM, core stdlib.
- `charcoal run`, `charcoalc build`, REPL, file/JSON/time/math/text/list/dict.
- Classes, closures, exceptions, modules, async basics.
- Acceptance: 300+ conformance tests; hello/fib/classes/error examples run;
  `charcoalc build --bytecode` produces a standalone `.coalc` + launcher bundle;
  fuzz targets run in CI. Cranelift machine-code AOT is **not** required in M1;
  it is the M5 deliverable.

### M2 — Packages and engine

- Manifest, lockfile, resolver, local/static registry, cache, `charcoalkg`.
- Engine module loader, VM pool, capability sandbox, tracing.
- Acceptance: a multi-package sample builds reproducibly; capability denial is
  tested; `charcoalkg audit` reports integrity.

### M3 — Web runtime

- WASM build, `@charcoal/runtime` npm package, TypeScript types, host imports.
- Browser playground and embeddable example.
- Acceptance: npm package runs in Node and a headless browser; no DOM required
  for core; WASM size budget met.

### M4 — Robotics/AI runtime

- C ABI, `libcharcoal`, device traits, ONNX bridge, deterministic scheduler.
- Raspberry Pi/Jetson demo and simulator tests.
- Acceptance: a real sensor/actuator demo runs; C and Rust hosts call the same
  module; capability checks cover device access.

### M5 — AOT and tooling

- Cranelift AOT, formatter, debugger (DAP), LSP, profiler, docs generator.
- `charcoal migrate` for 2.0 sources, plus the full 2.0 compatibility suite.
- Self-hosting exploration.
- Acceptance: AOT passes the same conformance suite as the VM; debugger steps
  through source; LSP diagnostics match the CLI; every 2.0 example and test has
  an equivalent passing conformance test.

---

## 11. Risks and mitigations

| Risk | Mitigation |
|---|---|
| GC/VM correctness bugs | Precise roots, verifier, Miri, fuzzing, conformance, debug assertions |
| Scope explosion | Milestones with shippable acceptance criteria; no profile before M1 |
| Rust/WASM async mismatch | Cooperative scheduler in VM; JS host adapter; no shared heap |
| AOT complexity | Cranelift first; bytecode fallback; unsupported ops call helpers |
| Package supply chain | Signing, checksums, lockfile, capabilities, audit |
| Robotics hardware variance | Simulator-first tests; Linux SBC target; C ABI |
| Performance regressions | Benchmarks in CI with budgets; optimize after correctness |
| Two-implementation drift | Python is oracle only; conformance suite is the source of truth |

---

## 12. What is left to the builder

- Exact opcode encoding and constant-pool layout.
- GC algorithm details and growth policy.
- Cranelift lowering strategy and helper ABI.
- Registry hosting technology and index format details.
- CI provider, release signing infrastructure, and documentation theme.
- Benchmark corpus and performance budgets.
- The exact CharCoal grammar after the spec review; this document fixes the
  architecture, not every production.

---

## 13. Approval

This document is the design gate. No product code, scaffolding, dependency
installation, or repository creation starts until Youssef approves it. After
approval, the next step is the implementation plan, not direct coding.
