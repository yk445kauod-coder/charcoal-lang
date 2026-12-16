# Cortex Lang transformation

Status: **Phase 1 rename implemented in 4.0.0. Phase 2A CPU AI runtime and local HTTP serving implemented; GPU/ONNX/data and hosted serving work remains.**
Baseline: CharCoal `v3.2.4` at `f5a9d56` (tree `4e16199`), 378 tests, CI green.

> **Update 2026-12-14:** the rename is applied. `cortex-ai` now provides
> CPU tensors, autograd, byte-level BPE, a decoder-only transformer,
> safetensors checkpoints, AdamW training and sampling. It also includes
> embeddings, RAG and a local HTTP server. Phase 2B (GPU, ONNX, Parquet/Arrow,
> hosted serving, external LLM fine-tuning) is still open. The workspace uses `cortex-*`
> crates, the `cortex` binary, `.cortex`/`.cortexc` files, `cortex.toml`,
> `CTX` diagnostics and `CORTEX_*` environment variables. `cortex migrate`
> is implemented and tested. Sections 1–3 below are the Phase 0 inventory and
> are kept as historical context; they no longer describe the current tree.

## 1. Phase 0 findings (historical)

The requested Definition of Done is a production AI-native language and
platform: tensor/autograd training, ONNX, LLM inference and fine-tuning, Arabic
NLP, multimodal models, 10 GB out-of-core Parquet, RAG, serving, a signed
registry, five native platforms plus WASM, fuzzing, coverage gates and
benchmarks against Candle/Burn/Polars.

The current repository is a 31,265-line Rust language toolchain. It contains no
AI or dataframe stack:

- no `candle`, `burn`, `ort`, `polars`, `arrow`, `parquet`, `datafusion`,
  `tokenizers`, `hf-hub`, `wgpu` or `axum` dependency;
- only two files mention tensors/ONNX/autograd/tokenizers, both prose;
- no model files, tokenizer files, datasets, GPU runner or HF credentials.

This environment has no GPU, 15 GiB RAM and 2.7 GiB free disk. It cannot build
or validate a production training stack, download real models, run a 10 GB
Parquet pipeline, or produce the benchmark evidence the Definition of Done
requires. The name/domain/registry checks are legal and owner decisions, not
agent decisions.

Renaming the tree would produce a green but still non-AI project under a new
name. That would violate the instruction not to call a partial phase done. The
safe stopping point is therefore the inventory and migration contract below.

## 2. Inventory (measured on the baseline)

| Item | Count |
| --- | ---: |
| Files containing `charcoal` (case-insensitive, excluding build output) | 191 |
| Files containing `CharCoal` | 124 |
| Files containing `CHARCOAL` | 41 |
| `.coal` files | 120 |
| `.coal` references | 554 |
| `.coalc` references | 61 |
| `CHC###` occurrences | 490 |
| Distinct `CHC###` codes | 27 |
| Workspace crates | 17 |
| Rust source files | 106 |
| Rust lines | 31,265 |
| Docs files | 62 |
| CI/release workflows | 3 (`ci.yml`, `pages.yml`, `release.yml`) |

Existing crates:

`charcoal-syntax`, `charcoal-semantic`, `charcoal-bytecode`, `charcoal-vm`,
`charcoal-std`, `charcoal-runtime`, `charcoal-engine`, `charcoal-pkg`,
`charcoal-cli`, `charcoal-wasm`, `charcoal-robotics`, `charcoal-ffi`,
`charcoal-conformance`, `charcoal-lsp`, `charcoal-ide`,
`charcoal-graphics`, `charcoal-web`.

Current binaries and entry points: `charcoal`, `charcoal-ide`,
`charcoal-lsp`, and the `charcoal dap` subcommand. Editors: VS Code,
Code-OSS branding kit, Neovim and Sublime Text.

## 3. Rename map

### Repository, packages and binaries

| Old | New |
| --- | --- |
| `charcoal-lang` | `cortex-lang` |
| `charcoal-*` crate/package prefix | `cortex-*` |
| `charcoal-syntax` | `cortex-syntax` |
| `charcoal-semantic` | `cortex-semantic` |
| `charcoal-bytecode` | `cortex-bytecode` |
| `charcoal-vm` | `cortex-vm` |
| `charcoal-std` | `cortex-std` |
| `charcoal-runtime` | `cortex-runtime` |
| `charcoal-engine` | `cortex-engine` |
| `charcoal-pkg` | `cortex-pkg` |
| `charcoal-cli` | `cortex-cli` |
| `charcoal-wasm` | `cortex-wasm` |
| `charcoal-robotics` | `cortex-robotics` |
| `charcoal-ffi` | `cortex-ffi` |
| `charcoal-conformance` | `cortex-conformance` |
| `charcoal-lsp` | `cortex-lsp` |
| `charcoal-ide` | `cortex-ide` |
| `charcoal-graphics` | `cortex-graphics` |
| `charcoal-web` | `cortex-web` |
| `charcoal` CLI | `cortex` |
| `charcoal-ide` binary | `cortex-ide` |
| `charcoal-lsp` binary | `cortex-lsp` |
| `charcoal dap` | `cortex dap` (or `cortex-dap`) |

Planned crates that do not exist yet: `cortex-types`, `cortex-ir`,
`cortex-data`, `cortex-model`, `cortex-train`, `cortex-nlp`,
`cortex-multimodal`, `cortex-serve`, `cortex-registry`, `cortex-bench`,
`cortex-security`.

### Files, configuration and formats

| Old | New |
| --- | --- |
| `*.coal` | `*.cortex` |
| `*.coalc` | `*.cortexc` |
| `charcoal.toml` | `cortex.toml` |
| `charcoal.lock` | `cortex.lock` |
| `packages/*.coal` | `packages/*.cortex` |
| `examples/*.coal` | `examples/*.cortex` |
| `charcoal-signing.key` | `cortex-signing.key` |
| `charcoal-signing.pub` | `cortex-signing.pub` |
| `charcoal-<version>-<platform>.tar.gz` | `cortex-<version>-<platform>.tar.gz` |
| `charcoal-<version>-<platform>.zip` | `cortex-<version>-<platform>.zip` |
| `charcoal.toml` config keys | `cortex.toml` keys; no silent fallback |

### Diagnostics

All `CHC###` codes become `CTX###` with the same numeric suffix:

`CHC001` → `CTX001`, `CHC301` → `CTX301`, through `CHC999` → `CTX999`.

The current 27 distinct codes and 490 occurrences must move together in the
lexer/parser, VM, LSP quick fixes, tests, conformance snapshots, docs and
editor problem matchers. A code must never be reused for a different meaning.

### Environment variables

`CHARCOAL_*` → `CORTEX_*`, including at least:

`CHARCOAL_SIGNING_KEY`, `CHARCOAL_SIGNING_PUB`, `CHARCOAL_REPO`,
`CHARCOAL_REGISTRY`, `CHARCOAL_SANDBOX_ROOT`, `CHARCOAL_TARGET`,
`CHARCOAL_BIN_DIR`, `CHARCOAL_ASSET_SUFFIX`, `CHARCOAL_IDE_HOST`,
`CHARCOAL_IDE_PORT`, `CHARCOAL_IDE_ORIGINS`, `CHARCOAL_IDE_CORS`,
`CHARCOAL_IDE_PROJECT`, `CHARCOAL_AI_API_KEY`, `CHARCOAL_AI_MODEL`.

The migration tool may read legacy variables for one release and print a
deprecation warning; the runtime must not keep two names forever.

### IDE, LSP and DAP

| Old | New |
| --- | --- |
| language id `charcoal` | `cortex` |
| file association `*.coal` | `*.cortex` |
| grammar scope `source.charcoal` | `source.cortex` |
| extension id `charcoal-lang.charcoal-language` | `cortex-lang.cortex-language` |
| publisher `charcoal-lang` | `cortex-lang` |
| DAP type `charcoal` | `cortex` |
| MIME type `text/x-charcoal` | `text/x-cortex` |
| syntax file `charcoal.tmLanguage.json` | `cortex.tmLanguage.json` |
| snippets, tasks, launch configs, problem matchers | `cortex` equivalents |

The IDE must keep the C mark and replace only the wordmark. Do not redraw the
logo.

### Branding, URLs and release

| Old | New |
| --- | --- |
| ASCII banner `CHARCOAL` | `CORTEX` |
| `https://github.com/yk445kauod-coder/charcoal-lang` | `https://github.com/cortex-lang/cortex-lang` (owner decision) |
| `https://yk445kauod-coder.github.io/charcoal-lang/` | `https://cortex-lang.dev/` or `https://cortexlang.org/` |
| `raw.githubusercontent.com/.../charcoal-signing.pub` | `.../cortex-signing.pub` |
| Docker image `charcoal` | `cortex` |
| Homebrew formula `charcoal` | `cortex` |
| release notes/SBOM asset names | `cortex-*` |

## 4. Phase plan and gates

Each phase must leave `main` green: `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, docs updated, and no stale brand strings outside the
migration docs/historical changelog.

| Phase | Deliverable | Gate |
| --- | --- | --- |
| 0 | Inventory, mapping, migration contract | This document reviewed; counts reproducible |
| 1 | Deep rename + `cortex migrate` + compatibility alias for one release | All tests, install/uninstall, release dry run, migration fixtures |
| 2 | `cortex-types`, `cortex-ir`, contracts, effects | Shape/dtype/device tests; negative tests |
| 3 | `cortex-data` with CSV/JSON/Parquet/Arrow, streaming | 10 GB Parquet without OOM; schema/lineage tests |
| 4 | `cortex-model` with ONNX/SafeTensors/GGUF, CPU/GPU/WASM inference | Real model fixtures; batch/async/serve tests |
| 5 | `cortex-train` autograd, optimizers, LoRA, checkpoints | Real tiny-model training; resume test; no frontier claims |
| 6 | `cortex-nlp` tokenizers, embeddings, Arabic NLP, RAG, multimodal | Real tokenizer/model tests; retrieval quality baseline |
| 7 | `cortex-serve` auth, rate limits, metrics, tracing, rollback | Load test, graceful shutdown, security test |
| 8 | Hardening: fuzz, coverage, audit, SBOM, benchmarks, 5 platforms + WASM | Full CI matrix and signed release |

## 5. Hard blockers to the full Definition of Done

1. **The full AI/data stack is not complete.** `cortex-ai` implements CPU
   tensors, autograd, a transformer, tokenization, training, embeddings, RAG
   and local HTTP serving. ONNX/GGUF, GPU kernels, Parquet/Arrow, hosted
   serving and external LLM fine-tuning remain.
2. **No GPU and insufficient local resources.** 15 GiB RAM and 2.7 GiB free disk
   cannot support real model inference, fine-tuning, multi-GPU work, or a 10 GB
   out-of-core pipeline. A GPU runner and artifact storage are prerequisites.
3. **No model/dataset assets or credentials.** Real ONNX/LLM/tokenizer/Parquet
   tests need pinned artifacts, licenses and checksums. They are not present.
4. **Legal and namespace checks are owner decisions.** "Cortex" has heavy
   trademark collision risk. Domain, GitHub org, crates.io and npm availability
   must be verified by the owner before any public rename.
5. **No native macOS arm64/Windows hardware here.** Current CI cross-builds and
   checks architecture; it does not execute those binaries.
6. **The requested scope is multi-month.** A production AI platform plus a
   language rename cannot be completed in one session without stubs, which the
   instructions forbid.

## 6. Recommended first executable slice

Do not start with the AI stack. Start with a reversible Phase 1:

1. Freeze `v3.2.4` as the last CharCoal release.
2. Create `cortex-lang` repository/org and verify names.
3. Apply the rename map in one atomic commit, with `cortex migrate`.
4. Keep a one-release compatibility alias only if the owner accepts a sunset
   date; document it in `docs/MIGRATION_CHARCOAL_TO_CORTEX.md`.
5. Run the full gate and publish a signed `cortex 1.0.0` rename release.
6. Then build the data/inference stack as separately gated releases.

## 7. Rollback

- Keep tag `v3.2.4` and its signed assets immutable.
- The rename commit must be revertible in one commit; no history rewrite.
- `cortex migrate --dry-run` must print every change before writing.
- The compatibility alias, if shipped, must be removable without touching user
  source files.
