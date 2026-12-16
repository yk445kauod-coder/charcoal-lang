# RFC-0001: Cortex Platform Transformation

- **Status:** Phase 1a implemented; Phase 1b pending review
- **Baseline:** `main@9bde2cb`, Cortex `4.2.0`, Rust 2024, MSRV 1.85 (raised to 1.88 for patched salsa 0.28.5)
- **Policy:** strangler pattern, no big-bang rewrite, CPU-first, no implicit
  network access, no telemetry by default
- **Branch policy:** direct commits to `main` are the default. A specific
  instruction that contradicts this is followed only when the owner repeats it
  emphatically; otherwise publish to `main`.

## 1. Corrected baseline

The mission text says 4.0.0, 416 tests and a CPU-only AI runtime. The checkout
and CI show a later state. This RFC uses the measured state.

| Area | Measured on 2026-12-16 |
|---|---|
| Workspace | 19 crates; `cortex-syntax` -> `cortex-semantic` -> `cortex-bytecode` -> `cortex-vm` -> `cortex-runtime` |
| Parser | Hand-written lexer (611 LOC) and recursive-descent parser (1,247 LOC); AST with byte spans |
| Semantic | Name resolution only (492 LOC); no HIR and no type checker |
| LSP | Hand-written JSON-RPC/stdio server (1,865 LOC) |
| DAP | Implemented in `crates/cortex-cli/src/dap.rs`, not a separate crate |
| AI | Candle 0.11, tokenizers 0.23, Llama/Mistral HF inference, embeddings, RAG, HTTP API |
| GPU | `cortex-gpu` CubeCL kernels (vector add, matmul, softmax, layer norm, RMS norm); CUDA/Metal Candle model execution feature-gated; ROCm/WebGPU kernels only |
| Quantization | Local weight-only quantization and QLoRA; external bitsandbytes/GPTQ/AWQ checkpoints rejected |
| Tests | 873 passed, 0 failed, 145 suites (CI job `153667263529`) |
| Conformance | 53 cases |
| Examples/packages | 20 examples, 40 packages |
| Release | 5 platforms, Ed25519 signatures, SHA-256, GitHub release |
| Disk | `target/debug/build` reached 18 GB; after cleanup 21 GB free |

The platform is further along than the mission assumes. The RFC must not
re-solve GPU kernels or quantization as greenfield work; it must harden,
unify and expose them.

### Implementation status (2026-12-16)

Phase 1a is implemented in `crates/cortex-syntax-v2`:

- rowan 0.17 lossless tree with `SOURCE_FILE`, `STATEMENT`, `EXPRESSION` and
  `BLOCK` nodes;
- the legacy tokenizer and parser semantics are reused so the AST and
  diagnostics are byte-for-byte compatible;
- `Parse::lower_to_legacy()` feeds the existing bytecode compiler;
- a salsa 0.28.5 `SourceText -> Parse` tracked query is memoized and invalidated
  when the input text changes;
- `cortex-runtime` has an optional `syntax-v2` feature, with
  `CORTEX_SYNTAX_ENGINE=legacy` as an escape hatch;
- parity tests cover 113 corpus files (53 conformance cases, 20 examples and
  40 packages), lossless text round-trips and diagnostics equality;
- runtime and conformance tests pass with the feature enabled.

Phase 1b is partially implemented: salsa queries, logos tokenization, typed CST
wrappers, leaf token kinds, block-level `STATEMENT` nodes and an edit/reparse
benchmark are in place. Specific structural node kinds (`IF_STMT`, `FOR_STMT`,
`CALL_EXPR`), true subtree reuse after edits, and the formatter are still
pending.

## 2. Scope

### In scope

1. Lossless incremental front-end: `cortex-syntax-v2` with rowan, logos and
   salsa.
2. HIR/type-checking v2 with salsa and ena, behind a feature flag.
3. AI backend abstraction: native Candle, HF safetensors, llama.cpp,
   mistral.rs and Ollama.
4. Hardware detection and model-fit recommendations via `llmfit-core`.
5. Chat templates and stop tokens via `minijinja`.
6. Package-manager hardening: resolver, signatures, SBOM and supply-chain
   gates.
7. Observability: tracing, metrics, Prometheus, optional OTLP/Sentry.
8. Release engineering: signed artifacts, SBOM, reproducible builds and
   English/Arabic documentation.
9. Automatic disk hygiene for local development and CI.
10. Differential testing and benchmark gates.

### Out of scope

- Big-bang VM rewrite.
- LLVM/inkwell, MMTK, Kani, Kubernetes and formal verification in this phase.
- Custom GPU kernels for new inference backends.
- vLLM/TGI/SGLang inside the core.
- Auto-download or auto-run of models.
- Telemetry by default.
- RSCode/workbench, which is a separate IDE track.
- Breaking CLI/API/bytecode changes without versioning and migration.

## 3. Target architecture

```text
+---------------------------------------------------------------------+
| cortex-cli   cortex-lsp   cortex-dap   cortex-api   cortex-workbench|
+------------------------------+--------------------------------------+
                               |
                     +---------v---------+
                     |  cortex-engine    |  facade + feature flags
                     +---------+---------+
          +--------------------+---------------------+
          |                    |                     |
+---------v---------+  +-------v--------+  +---------v--------------+
| cortex-syntax-v2  |  |  cortex-hir-v2 |  |  cortex-ai facade      |
| rowan + logos     |  |  salsa + ena   |  |  Backend trait         |
| salsa queries     |  |  types/scopes  |  |  +------------------+  |
+---------+---------+  +-------+--------+  |  | native Candle    |  |
          | lower              |           |  | HF safetensors   |  |
+---------v---------+  +-------v--------+  |  | llama.cpp sidecar|  |
| legacy syntax/AST |  | legacy semantic|  |  | mistral.rs       |  |
| kept for rollback |  | kept for diff  |  |  | Ollama HTTP      |  |
+---------+---------+  +-------+--------+  |  +------------------+  |
          +--------------------+-----------+-----------+-+
                               |                       |
                     +---------v---------+   +---------v---------+
                     | cortex-bytecode   |   | cortex-hardware   |
                     | versioned         |   | llmfit-core wrap  |
                     +---------+---------+   +-------------------+
                               |
                     +---------v---------+
                     | cortex-vm         |
                     | legacy + v2 flag  |
                     +---------+---------+
                               |
                     +---------v---------+
                     | cortex-runtime    |
                     +-------------------+
```

Supporting crates:

```text
cortex-pkg          pubgrub + semver + signatures + SBOM
cortex-observability tracing + metrics + Prometheus + optional OTLP/Sentry
cortex-api          axum + tower + optional tonic + utoipa
cortex-codegen      cranelift/wasmtime, only after measured need
```

## 4. Dependency table

### 4.1 Front-end and tooling

| Crate | Version | License | Phase | Decision |
|---|---:|---|---|---|
| `rowan` | 0.17.0 | MIT OR Apache-2.0 | 1a | Lossless CST. Stable; do not use 0.18 alpha. |
| `salsa` | 0.28.5 | Apache-2.0 OR MIT | 1b | Incremental queries. 0.28.5 fixes RUSTSEC-2026-0308; it needs Rust 1.88. 0.28.6+ and 0.29 need Rust 1.95. Pin exact version. |
| `logos` | 0.16.2 | MIT OR Apache-2.0 | 1b | Raw tokenization. Indentation handled by a separate pass. |
| `chumsky` | 0.14.2 | MIT | 1 | Evaluated, not selected initially. 1.0 is alpha; rowan integration adds friction. |
| `ariadne` | 0.6.0 | MIT | 1 | Human-readable span labels in CLI diagnostics. |
| `miette` | 7.6.0 | Apache-2.0 | 1 | Diagnostic protocol/rendering; adapter only, preserve existing codes. |
| `ena` | 0.14.4 | MIT OR Apache-2.0 | 2 | Union-find for type inference. |
| `tower-lsp` | 0.20.0 | MIT OR Apache-2.0 | 2 | Replace hand-written LSP transport. |
| `lsp-types` | 0.97.0 | MIT | 2 | LSP types; UTF-16 positions. |
| `dap-types` | 0.0.1 | MIT OR Apache-2.0 | defer | Too immature at 0.0.1; keep hand-written DAP types until 0.1+. |
| `tree-sitter` | 0.27.3 | MIT | P1 | Editor/grammar integration only; not the compiler front-end. |
| `ropey` | 1.6.1 | MIT OR Apache-2.0 | 2 | LSP text rope; do not use 2.0 beta. |

### 4.2 AI and inference

| Crate | Version | License | Phase | Decision |
|---|---:|---|---|---|
| `llmfit-core` | 1.1.26 | MIT | 3 | `SystemSpecs::detect()`, `ModelDatabase::embedded()`, `build_model_fits`, `estimate_model_plan`. Never call its network/update/kube modules. |
| `llama-cpp-2` | 0.1.161 | MIT OR Apache-2.0 | 3 optional | FFI to C++ llama.cpp. Conflicts with strict Rust-first; prefer sidecar first. |
| `mistralrs` | 0.8.1 | MIT | 3 optional | Pure-Rust GPU alternative; heavy build, feature-gated. |
| `ollama-rs` | 0.3.7 | non-standard | reject | License metadata is non-standard; use a small `ureq` HTTP client instead. |
| `minijinja` | 3.1.0 | Apache-2.0 | 3 | Chat templates, stop tokens, role formatting. |
| `fastembed` | 7.8.2 | Apache-2.0 | 3 optional | Embeddings; pulls `ort` 2.0 RC. Must support local-only model paths. |
| `ort` | 2.0.0-rc.15 | MIT OR Apache-2.0 | 3 transitive | Pre-release; pin through fastembed; optional. |
| `candle-core` | 0.11.1 | MIT OR Apache-2.0 | current | Keep native/HF backend. |
| `tokenizers` | 0.23 | Apache-2.0 | current | Keep. |

### 4.3 Platform, security and release

| Crate/tool | Version | License | Phase | Decision |
|---|---:|---|---|---|
| `pubgrub` | 0.4.0 | MPL-2.0 | 4 | Resolver for registry dependencies; MPL already allowed in `deny.toml`. |
| `semver` | 1.0.28 | MIT OR Apache-2.0 | 4 | Version constraints. |
| `sigstore` | 0.15.1 | Apache-2.0 | 4 optional | Keyless CI signing only; existing Ed25519 stays default. |
| `cargo-deny` | 0.22.3 | MIT OR Apache-2.0 | 0 | CI supply-chain gate. |
| `cargo-audit` | 0.23.0 | Apache-2.0 OR MIT | 0 | CI advisory gate. |
| `cargo-vet` | 0.10.5 | Apache-2.0/MIT | 4 | Human-reviewed dependency audit. |
| `tracing` | 0.1.45 | MIT | 6 | Structured spans. |
| `opentelemetry` | 0.33.1 | Apache-2.0 | 6 optional | OTLP export, off by default. |
| `metrics` | 0.25.1 | MIT | 6 | Metric facade. |
| `prometheus` | 0.14.0 | Apache-2.0 | 6 | `/metrics` exporter. |
| `sentry` | 0.49.6 | MIT | 6 optional | Opt-in crash reporting; no prompts/PII. |
| `proptest` | 1.12.0 | MIT OR Apache-2.0 | 1 | Parser/AST property tests. |
| `insta` | 1.49.0 | Apache-2.0 | 1 | Diagnostic and formatter snapshots. |
| `criterion` | 0.8.2 | Apache-2.0 OR MIT | 1 | Rust microbenchmarks. |
| `cargo-nextest` | 0.9.154 | Apache-2.0 OR MIT | 0 | CI test runner. |
| `cargo-fuzz` | 0.13.2 | MIT OR Apache-2.0 | 0 | Parser/bytecode/GGUF/HTTP fuzzing. |
| `cargo-dist` | 0.34.0 | MIT OR Apache-2.0 | 6 | Evaluate against existing release workflow; do not replace until parity. |
| `cargo-release` | 1.1.7 | MIT OR Apache-2.0 | 6 | Version/tag workflow. |
| `cross` | 0.2.5 | MIT OR Apache-2.0 | 6 | Linux arm64 cross builds. |
| `sccache` | 0.21.0 | Apache-2.0 | 6 | CI compilation cache. |
| `mdBook` | 0.5.4 | MPL-2.0 | 6 | English/Arabic docs. |
| `cranelift` | 0.138.1 | Apache-2.0 WITH LLVM-exception | 5 | Only with measured evidence. Add license to deny allowlist then. |
| `wasmtime` | 51.0.1 | Apache-2.0 WITH LLVM-exception | 5 | Sandboxing/codegen; only with RFC. |
| `gimli` / `object` / `addr2line` | 0.34.1 / 0.41.1 / 0.27.1 | MIT OR Apache-2.0 | 5 | Debug info only if codegen proceeds. |
| `tantivy` | 0.27.0 | MIT | P1 | Full-text RAG scale. |
| `lancedb` / `qdrant-client` | 0.42.1 / 1.20.0 | Apache-2.0 | P1 | Vector scale; external service optional. |
| `axum` / `tower` / `tonic` / `utoipa` | 0.8.9 / 0.5.3 / 0.14.11 / 6.0.0 | MIT / MIT / MIT / MIT OR Apache-2.0 | 6 | API surface. |

MPL-2.0 is file-level copyleft. It is acceptable for unmodified dependencies
if notices are preserved. `cranelift` and `wasmtime` require adding
`Apache-2.0 WITH LLVM-exception` to `deny.toml` when they enter the build.

## 5. Compatibility contract

| Surface | Contract |
|---|---|
| Language semantics | Frozen for Phases 1-2. Any change requires an approved language RFC. |
| AST API | `cortex_syntax::parse` remains; v2 is additive. |
| Bytecode | No change in Phases 1-2. Any change bumps `BYTECODE_VERSION`, adds a dual reader and `cortex migrate`. |
| CLI | Additive flags only. No removal without two minor releases of deprecation warnings. Exit codes unchanged. |
| JSON output | Existing fields preserved; new fields additive. |
| LSP | Capabilities additive; positions UTF-16; no breaking `textDocument/*`. |
| DAP | Existing launch, breakpoint, stack and scope behavior preserved. |
| HTTP API | `/v1/*` stable; backend selection is an optional field/flag. Breaking changes only under `/v2`. |
| Diagnostics | Existing `CTX*` codes stable. English/Arabic messages may improve only with approved snapshots. |
| Config | `cortex.toml` keys additive; unknown keys ignored. `[ai]` and `[syntax]` are new sections. |
| Package lock | v1 remains readable; v2 opt-in with resolver metadata and checksums. |

The repository uses `CTX*` diagnostic codes, not `CHC*`. Renaming them would
break tests, docs and editor integrations. Keep `CTX*`.

## 6. Phased plan and go/no-go gates

Durations are estimates, not commitments; they assume one or two engineers.

| Phase | Scope | Estimated | Go/no-go gate |
|---|---|---:|---|
| 0 | Baseline, corpus, benchmarks, feature flags, cleanup automation, RFC | 1-2 weeks | 873 tests green; 53 conformance + 20 examples + 40 packages frozen; benchmarks recorded; cleanup script works; RFC approved |
| 1 | `cortex-syntax-v2`: rowan CST, legacy-parity AST, then logos/salsa/typed CST | 3-4 weeks | 1a: 100% AST parity and lossless text (done). 1b: logos/salsa, parse p95 <= 1.10x old, incremental <= 0.70x full on one-line edits, memory <= 1.25x, no unsafe, legacy still default |
| 2 | HIR/type checking v2 + LSP adapter | 3-4 weeks | HIR differential clean; LSP p95 <= 50 ms at 10k lines; no false positives on corpus; all tests green |
| 3 | AI backend trait + `cortex-hardware` + `doctor`/`recommend` + templates | 3-4 weeks | CPU native parity; backend `auto` works; Llama/Mistral/Qwen template goldens; no network by default; Ollama/llama.cpp optional |
| 4 | Package resolver + signing + SBOM + supply chain | 2-3 weeks | `pubgrub` resolver tests; unsigned install rejected; SBOM generated; deny/audit/vet green |
| 5 | Codegen/VM v2 only if evidence | 2-4 weeks | Only if >= 20% VM throughput or >= 30% startup/memory improvement; otherwise stop |
| 6 | Release engineering + observability + docs | 2-3 weeks | Signed five-platform release; reproducible build; install roundtrip; English/Arabic docs; telemetry opt-in |
| 7 | Cutover + rollback | 1 week | v2 default after two minor releases; rollback tested |

No phase may start before the previous gate is recorded in
`docs/PHASE_GATES.md`.

## 7. Phase 1 file-level plan

### New crate: `crates/cortex-syntax-v2`

| File | Purpose |
|---|---|
| `Cargo.toml` | deps: `rowan 0.17`, `logos 0.16.2`, `salsa 0.29`, `miette 7.6`, `serde`, `cortex-syntax` for lowering; dev: `insta`, `proptest`, `criterion` |
| `src/lib.rs` | Public API: `parse`, `parse_with_db`, `lower_to_legacy`, `format_source`, `SyntaxKind`, `CortexLanguage`, `Parse` |
| `src/syntax_kind.rs` | `SyntaxKind` for tokens and nodes; trivia predicates; `rowan::Language` impl |
| `src/lexer.rs` | `logos` token definitions plus the indentation stack (`INDENT`/`DEDENT`), blank/comment lines and tabs-vs-spaces diagnostic |
| `src/parser.rs` | Recursive-descent + Pratt parser; `GreenNodeBuilder`; error recovery; max depth 64; progress guard |
| `src/ast.rs` | Typed AST wrappers over `SyntaxNode`; `AstNode` casts |
| `src/lower.rs` | Exhaustive CST to `cortex_syntax::ast::Program`; maps `TextRange` to legacy `Span` |
| `src/diagnostics.rs` | `SyntaxError` to `cortex_syntax::Diagnostic`; codes, severity, English/Arabic, line/column |
| `src/db.rs` | salsa `SourceText` input, tracked parse query, incremental invalidation (Phase 1b) |
| `src/format.rs` | CST pretty-printer; trivia/comment preservation; idempotence |
| `tests/parity.rs` | Legacy vs v2 AST/diagnostic comparison over corpus |
| `tests/diagnostics.rs` | Snapshot tests for codes, spans, English/Arabic |
| `tests/incremental.rs` | Edit, reparse, full vs incremental equality |
| `tests/format.rs` | `parse(format(x)) == parse(x)`; `format(format(x)) == format(x)` |
| `benches/parse.rs` | criterion lex/parse/lower/format benchmarks |
| `README.md` | Design notes, invariants, known differences |

### Modified files

| File | Change |
|---|---|
| root `Cargo.toml` | Add workspace member; add pinned workspace deps |
| `crates/cortex-runtime/Cargo.toml` | Optional `cortex-syntax-v2`; feature `syntax-v2` |
| `crates/cortex-runtime/src/lib.rs` | Add `parse_program(source, name)` helper; legacy path unchanged; v2 path behind feature |
| `crates/cortex-engine/Cargo.toml` | Passthrough `syntax-v2` feature |
| `crates/cortex-cli/Cargo.toml` | Passthrough `syntax-v2` feature |
| `crates/cortex-cli/src/lib.rs` | Test-only selector via `CORTEX_SYNTAX_ENGINE`; no public CLI break |
| `crates/cortex-conformance/Cargo.toml` | Dev-dependency on v2; `tests/syntax_parity.rs` |
| `.github/workflows/ci.yml` | New `syntax-v2` job: legacy tests, v2 tests, parity, criterion smoke |
| `scripts/clean-dev.sh` | Disk-hygiene script, Phase 0 |
| `docs/DEVELOPMENT.md` | Disk budget, cleanup instructions, benchmark commands |
| `benchmarks/baseline-syntax.json` | Phase 0 baseline; v2 comparison |

### Explicitly not changed in Phase 1

- `cortex-bytecode`
- `cortex-vm`
- `cortex-pkg`
- `cortex-ai`
- LSP/DAP protocol behavior
- Public CLI syntax
- Diagnostic code names

### Parser invariants

1. The precedence table is copied from `crates/cortex-syntax/src/parser.rs`
   and frozen in a table-driven test.
2. Every legacy AST variant has an exhaustive lower arm; adding a variant to
   the legacy AST must fail compilation in `lower.rs`.
3. Indentation is a token-stream concern, not a `logos` concern.
4. The rowan CST preserves all trivia, including comments and blank lines.
5. The salsa input is source text, path and revision; the parse query returns
   a green node and diagnostics.
6. Error recovery synchronizes at newline/dedent and never loops without
   consuming a token.
7. Maximum expression depth remains 64, with a diagnostic rather than a stack
   overflow.
8. LSP UTF-16 conversion is separate from compiler byte offsets; test Arabic,
   emoji and CRLF.

## 8. Differential testing plan

### Corpus

- 53 conformance cases (`tests/conformance/cases`).
- 20 examples (`examples/`).
- 40 packages (`packages/`).
- Existing syntax tests and fuzz seeds.
- Generated valid programs via `proptest`.
- Malformed inputs from the `cargo-fuzz` corpus.
- Documentation code blocks, after extraction and validation.

### Old vs new parser

For every input:

```text
legacy_ast, legacy_diags = cortex_syntax::parse(lex(text), 0)
v2_ast,   v2_diags     = cortex_syntax_v2::parse(text).lower_to_legacy()
assert canonical(legacy_ast) == canonical(v2_ast)
```

Canonicalization strips spans and source IDs but preserves statement and
expression order, literal types, operator precedence and names.

### Diagnostics parity

Compare code, severity, start/end byte offsets, one-based line/column,
English message, Arabic message, hint and diagnostic order. Exact message
equality is required initially. Any wording improvement requires an approved
`insta` snapshot and a changelog note.

### Formatter parity

- `parse(format_v2(x)) == parse(x)`.
- `format_v2(format_v2(x)) == format_v2(x)`.
- `cortex fmt --check` passes on the repository.
- Diff old and new formatter output; whitespace-only changes are allowed only
  after review.

### VM/runtime differential

- Compile legacy AST and lowered v2 AST to bytecode.
- Run both through the same VM.
- Compare stdout, stderr, exit code, diagnostics and fuel where deterministic.
- Run all 53 conformance cases on both paths.

### Fuzz differential

New target `parser_diff`:

- If legacy succeeds and v2 fails, it is a regression.
- If legacy fails and v2 succeeds, review it; it may be an improvement, but it
  must not change accepted semantics.
- Neither path may panic, hang or allocate unbounded memory.
- Run 60 seconds in CI, longer nightly.

### Incremental parity

Apply deterministic edits: one character, one line, ten lines, insert/delete a
block, rename an identifier. Assert incremental AST/diagnostics equal a full
reparse. Measure latency; gate incremental <= 0.70x full parse for one-line
edits at 10k lines.

### Acceptance

- 100% AST parity on the frozen corpus.
- 0 unexplained diagnostic differences.
- 0 panics or hangs.
- Parse p95 <= 1.10x legacy.
- Memory <= 1.25x legacy.
- All existing 873 tests pass with the legacy default and with the
  `syntax-v2` feature.

## 9. Benchmark plan

### Tooling

- `criterion 0.8.2` for Rust-level lex/parse/lower/format.
- Existing `scripts/bench.py` for process-level VM/startup benchmarks.
- `cargo-nextest` for CI test execution.
- JSON baselines in `benchmarks/`.

### Recorded baseline (2026-12-16)

`cargo bench -p cortex-syntax-v2 --bench parse -- --quick`, with
`examples/hello.cortex` repeated 400 times:

| Engine | Time |
|---|---:|
| legacy parse | 104.46 µs |
| syntax-v2 parse (logos) | 167.85 µs |
| tracked edit + reparse, 20 copies | 11.36 µs |

The ~1.6x overhead is the cost of building a rowan tree and running the logos
tokenizer. The tracked-edit case is still a full reparse, not structural reuse,
so it is slower per line than the bulk parse. Phase 1b must add subtree reuse
and bring the parse gate back under 1.10x.

### Syntax

| Case | Sizes | Metrics |
|---|---|---|
| lex | 1 KB, 10 KB, 100 KB, 1 MB | p50/p95, allocations if available |
| parse | same | p50/p95, peak RSS |
| lower | same | p50/p95 |
| format | same | p50/p95, idempotence |
| incremental | one-character, one-line, ten-line edits at 10k/100k lines | incremental/full ratio |

### VM and startup

Keep existing cases: arithmetic, recursion, strings, collections,
dictionaries, classes and modules. Add function-call throughput, `push`
scaling (known O(n^2)), async task fan-out, fuel overhead, and
`cortex --version`, `cortex check`, `cortex run hello`.

Process benchmarks subtract `cortex --version` startup and ignore sub-10 ms
noise, as already implemented.

### LSP

Measure initialize, `didOpen`, completion, hover, definition, references,
formatting and rename at 1k, 10k and 100k lines; p50/p95/p99. Target p95 <=
50 ms at 10k lines for completion and hover.

### AI

Measure on CPU and, when compiled, CUDA/Metal: model load time, first-token
latency, tokens/sec, peak RSS/VRAM, embedding throughput, RAG query latency,
GGUF Q4_K_M/Q5_K_M/Q8_0, and contexts 512/2k/8k. Use fixed prompts, fixed
seeds and no network. Report measured values only.

### CI gates

| Metric | Gate |
|---|---|
| parse p95 | <= 1.10x baseline |
| VM throughput | >= 0.95x baseline |
| startup | <= 1.10x baseline |
| LSP p95 | <= 1.15x baseline and <= 50 ms at 10k lines |
| AI tokens/sec | >= 0.85x baseline for the same backend/quantization |
| memory | <= 1.25x baseline |

Failures require an RFC exception, not a silent baseline update.

## 10. Security plan

| Threat | Surface | Control |
|---|---|---|
| Malicious project code | `cortex run` | `--sandbox`/`CHARCOAL_SANDBOX_ROOT` remains explicit; document that plain `run` is not jailed. Add `--sandbox=strict` in Phase 4. |
| Malicious package | registry install | Signed index, Ed25519/sigstore, checksums, lockfile, `cargo-deny`/`audit`/`vet` |
| Malicious model file | safetensors/GGUF | Safetensors only by default; reject pickle `.bin`; hash; size limits; fuzz GGUF header/parser |
| Prompt injection in RAG | retrieved documents | Treat retrieved text as untrusted; delimiters; no tool execution by default; citation-required mode; red-team tests |
| API exposure | `cortex ai serve` | Bind `127.0.0.1` by default; CORS off; auth token required off-loopback; body limits; timeouts |
| Secret leakage | logs/traces | No prompts/PII in telemetry; environment-only tokens; redaction; no telemetry by default |
| Supply chain | dependencies | Pinned versions, `--locked`, deny/audit/vet, SBOM, reproducible builds |
| Auto-download | model fetch | Explicit `cortex ai pull --yes`; HTTPS; hash; license display; no auto-run |
| Update channel | auto-update | Signed manifest; signature verification; opt-in; no silent update |

Package signing keeps the existing Ed25519 key ring as the default. `sigstore`
is optional keyless CI signing. Registry installs require signature and
checksum. Every release gets an SPDX or CycloneDX SBOM.

AI-specific controls:

- `cortex ai doctor` prints hardware profile, compiled backends and detected
  providers, but no secrets.
- `cortex ai recommend` uses the `llmfit-core` embedded database; no network.
- `cortex ai serve --backend auto|cortex|hf|llama.cpp|mistral.rs|ollama`.
- `auto` only probes localhost for Ollama; never external network without an
  explicit `--allow-network`.
- Chat templates are data, not code: restrict minijinja loaders and filters,
  size-limit templates and validate before rendering.
- Stop tokens come from template metadata plus explicit `--stop`.

## 11. Migration plan

| Change | Migration |
|---|---|
| Parser v2 | Feature flag; legacy default until parity gate; then v2 default for two minor releases; legacy removable after |
| HIR/type checker | Additive diagnostics; no new errors on existing corpus; feature flag |
| Bytecode change | Bump `BYTECODE_VERSION`; dual reader; `cortex migrate`; `--legacy-bytecode` |
| CLI flags | Additive; deprecation warnings for two minors; no removal in patch releases |
| HTTP API | `/v1` stable; `/v2` for breaking; backend field optional |
| Package lock | v1 read-only compatibility; v2 opt-in; `cortex pkg lock --upgrade` |
| LSP | Capability negotiation; additive methods; UTF-16 positions |
| AI config | `[ai] backend`, `[ai] model`, `[ai] device`; defaults preserve current behavior |
| Diagnostics | Codes stable; wording changes via snapshots and changelog |

## 12. Release plan

Keep the existing `.github/workflows/release.yml` five-target build and Ed25519
signing. Add `cargo-release` for version/tag consistency, `cross` for Linux
arm64, `sccache` in CI, SBOM per release, a reproducible-build check
(`SOURCE_DATE_EPOCH`, `--locked`, strip, deterministic archive, rebuild twice
and compare SHA-256), optional sigstore keyless signing, opt-in signed
auto-update, and English/Arabic docs via mdBook.

`cargo-dist` is evaluated in Phase 6. It may replace parts of the custom
workflow only after it reproduces Studio packaging, signing, checksums and
installers.

Release gates:

- 873+ tests green.
- `cargo fmt --check`.
- `cargo clippy --workspace --all-targets -- -D warnings`.
- `cargo nextest`.
- `cargo deny`, `cargo audit`, `cargo semver-checks`.
- Fuzz smoke.
- Benchmarks within gates.
- SBOM attached.
- Signatures verified.
- Install/uninstall roundtrip on Linux, Windows and macOS.

## 13. Disk hygiene automation

`scripts/clean-dev.sh` provides safe and aggressive cleanup:

Default safe mode removes `target/debug/build`, `target/debug/incremental`,
`target/tmp`, `fuzz/target`, `ide/node_modules/.vite`, `dist/*.tar.gz` older
than seven days, and temporary Cortex build directories older than one day.

Aggressive mode (`--aggressive`) runs `cargo clean` and removes `target`
entirely. It never touches `.git`, source, `Cargo.lock` or the release binary
unless aggressive mode is explicit.

Safety features: `--dry-run`, repository-root check, path quoting, and a
printed total of freed space.

Automation:

- `scripts/m1a-acceptance.sh` calls `scripts/clean-dev.sh --safe` only after
  success; on failure it keeps artifacts for debugging.
- `.github/workflows/cleanup.yml` runs weekly, deleting GitHub Actions caches
  older than 14 days and artifacts older than 30 days, never releases or
  source.
- CI test jobs set `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`.
- `docs/DEVELOPMENT.md` documents a 70% disk budget and an 80% warning
  threshold.
- An optional systemd user timer template is provided for workstations.

Deleting `target/debug/build` forces a rebuild of Candle/wgpu/CubeCL, which is
expensive. Default cleanup runs after successful acceptance, not before every
command. Aggressive cleanup is manual or weekly.

## 14. Risk register

| ID | Risk | Likelihood | Impact | Mitigation | Trigger |
|---|---|---|---|---|---|
| R1 | Rowan CST changes formatting/trivia behavior | High | High | Preserve trivia; formatter idempotence; snapshot diff; legacy default | Any formatter diff |
| R2 | Salsa 0.29 experimental API churn | Medium | Medium | Pin exact version; adapter layer; no salsa types in public API | Upgrade requires RFC |
| R3 | Dual parser drift | High | High | Differential tests in CI; legacy frozen; deletion deadline | Any parity failure |
| R4 | Parse performance regression from tree allocation | Medium | Medium | p95 <= 1.10x gate; fallback to legacy | Benchmark gate |
| R5 | LSP UTF-16/byte offset bugs with Arabic/emoji | High | High | Rope-based conversion; property tests; RTL/emoji corpus | Any position mismatch |
| R6 | AI backend feature explosion | High | High | Feature-gated crates; CPU default; compile-time matrix; no default C++ | Build time/binary size gate |
| R7 | llama.cpp C++ violates Rust-first | Medium | High | Sidecar HTTP first; FFI only with approval | Architecture decision |
| R8 | `llmfit-core` network modules called accidentally | Medium | High | Wrapper exposes only hardware/fit/plan; no update/bench/kube; audit | Code review |
| R9 | `fastembed`/`ort` auto-downloads models | High | High | Local-only model path; offline test; explicit pull | Network test |
| R10 | Prompt injection/RAG exfiltration | High | High | Untrusted delimiters; no tools; citations; red-team | Security review |
| R11 | Package registry supply-chain compromise | Medium | Critical | Signatures, checksums, lockfile, deny/audit/vet, SBOM | Install path |
| R12 | Bytecode/API break | Medium | High | Versioning, dual reader, migration, semver-checks | Any format change |
| R13 | macOS cross-build/disk exhaustion | High | Medium | Cleanup automation; sccache; split jobs; 70% budget | Disk > 80% |
| R14 | Small model quality expectations | High | Medium | `recommend` shows fit/quality; docs state limits; no marketing | User report |
| R15 | License incompatibility | Medium | High | deny allowlist review; MPL/LLVM-exception notes; cargo-vet | New dependency |
| R16 | Observability leaks prompts/secrets | Medium | High | Off by default; redaction; metadata-only spans | Security review |

## 15. Rollback plan

Keep `cortex-syntax`, `cortex-semantic` and `cortex-vm` intact until two minor
releases after cutover. Feature flags: `syntax-v2`, `hir-v2`,
`ai-backend-llama-cpp`, `ai-backend-mistralrs`, `ai-backend-ollama` and
`pkg-resolver-v2`. Runtime selectors: `CORTEX_SYNTAX_ENGINE`,
`CORTEX_AI_BACKEND` and `CORTEX_PKG_RESOLVER`. Every phase produces a rollback
test: build with the flag off, run the full corpus and verify identical
output. No deletion of legacy code in the same change that enables v2 by
default.

## 16. Open questions

1. Confirm the measured 4.2.0 / 873-test / 53-case baseline.
2. `cortex-gpu` already has CubeCL kernels, which conflicts with "no custom
   GPU kernels". Freeze as experimental, deprecate, or keep as a separate
   non-production track?
3. llama.cpp: sidecar `llama-server` over localhost HTTP (no C++ linked) or
   `llama-cpp-2` FFI? Sidecar is recommended for Rust-first.
4. Signing: keep offline Ed25519 as default and add sigstore only as optional
   keyless CI signing, or require sigstore for all releases?
5. `dap-types` is at 0.0.1. Keep the current hand-written DAP types until
   0.1+, or take the 0.0.1 dependency?
6. `llmfit-core` unconditionally includes network/update/kube modules. Approve
   a wrapper that exposes only hardware/fit/plan and never calls network, or
   vendor a slim subset?
7. Qwen: native Candle support, or through llama.cpp/Ollama only?
8. Automatic cleanup: safe default plus weekly aggressive mode is proposed.
   Confirm the workstation OS for a systemd timer or Windows Task Scheduler
   template.
9. Approve Phase 1b (logos/salsa/typed CST) after reviewing Phase 1a.
