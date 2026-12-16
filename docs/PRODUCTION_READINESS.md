# Production readiness report

Date: 2026-12-14. Baseline for the historical table: `v3.2.4`.

## 4.0.0 rename gate (local)

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace` | 399 passed, 0 failed, 1 ignored |
| `cortex ai train` / `eval` / `serve` / `inspect` / `generate` | end-to-end CPU run passes |
| `scripts/m1a-acceptance.sh` | passes |
| `cargo check --manifest-path fuzz/Cargo.toml` | passes |
| `npm --prefix ide run build` | passes |
| `cargo build -p cortex-ide` | passes |
| `scripts/build-wasm-runtime.sh` | passes |
| VS Code extension `npm run build` + `vsce package` | passes |

CI, the signed 4.0.0 release and the remote repository rename are not part of
this local gate.

## Historical v3.2.4 table

## Verified locally

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace` | 378 passed, 0 failed |
| CI on `main` | green, including fuzz, audit, Windows installer round-trip and Chromium e2e |
| `scripts/m1a-acceptance.sh` | passes |
| `scripts/bench-for.sh` | 100k range 31 ms, 100k each 30 ms, 1M range 308 ms (limits 200/200/2000 ms) |
| `scripts/e2e-web-fetch.mjs` | 26 checks pass, including POST, PUT, DELETE, PATCH, timeout, 500, CORS and proxy POST |
| parser fuzz | 1,000,000 runs, no crash after the 64-level expression-depth fix |
| VM fuzz | 1,000,000 runs, no crash |
| signed release install | `install.sh --version 3.2.4` verifies SHA-256 and `.sig`, then uninstalls cleanly |
| browser playground | `docs/playground/` runs Hello World, FizzBuzz, collections, classes, Arabic, HTTP fetch and canvas examples in Chromium |
| `cargo audit` | no known vulnerabilities; 7 unmaintained/unsound warnings |

Coverage (`cargo llvm-cov --workspace --summary-only`) is **67.23% line**,
64.47% function and 63.56% region. This is below the 80% line / 90% core
target.

## Still open

1. **Package registry trust** — package signatures use the manifest key ring;
   there is no independently trusted registry key ring yet.
2. **Coverage gate** — 67.23% line coverage; no CI threshold.
3. **Native macOS arm64 runtime smoke** — CI cross-builds and checks the
   Mach-O architecture, but does not execute the arm64 binary.
4. **Index/dictionary budgets** — `scripts/bench-index.sh` reports list index
   ≈275 ms and dict lookup ≈378 ms for 1M operations; dictionary indexing is
   still linear.
5. **IDE UI end-to-end** — Rust API, LSP and DAP tests pass, but the Vite UI
   has no browser E2E in CI.
6. **AI runtime scope** — CPU tensors, autograd, a transformer, BPE,
   training, evaluation and a local HTTP inference server are implemented.
   GPU kernels, ONNX/GGUF import, quantization, external LLM fine-tuning and
   hosted/multi-tenant serving with TLS are not.
7. **Audit warnings** — `lru` 0.12.5 (via `ratatui`) has two unsoundness
   advisories; `instant`, `paste`, `rustybuzz` and `ttf-parser` are
   unmaintained. No fixed `lru` release is compatible with the current
   `ratatui` pin.

## Release recommendation

`4.0.0` ships the Cortex rename, `cortex migrate` and the CPU `cortex-ai`
runtime. Do not call the tree 10/10 production-ready until the trusted
registry key ring, coverage gate, native arm64 smoke and the remaining AI
scope (GPU, ONNX/GGUF, quantization, fine-tuning, hosted serving) are closed.
