# Production readiness

This is the release gate. A version is production-ready only when every
criterion below has a current, reproducible command result.

## 4.2.1 baseline (2026-12-17)

Reference: `main` at `3737bd7`, tag `v4.2.1`.

| Criterion | Measured result | Gate |
| --- | --- | --- |
| Full test suite | `cargo test --workspace`: 474 passed, 0 failed | required |
| Full CI | run `49916563347` green on every job | required |
| Signed release | run `49921236021`, 41 assets, `.sig` + `.sha256` on five targets | required |
| Installer | `install.sh --version 4.2.1` installs and reports `cortex 4.2.1` | required |
| Open P0/P1 defects | none known; see `docs/DEFECTS.md` | zero for two consecutive releases |
| Line coverage, VM | 80.32% | >= 80% |
| Line coverage, bytecode | 83.94% | >= 80% |
| Line coverage, syntax | 87.90% | >= 80% |
| Line coverage, runtime | 90.00% | >= 80% |
| Line coverage, workspace | 71.78% | >= 70% |
| Coverage gate | `bash scripts/coverage.sh` fails below the floors | required in CI |
| Panic gate | `bash scripts/check-panics.sh` rejects `unwrap`/`todo` in production VM/bytecode | required in CI |
| Conformance | 67 cases, including Unicode, stdlib, JSON, dict indexing and error paths | all pass |
| Fuzzing | parser, VM and tokenizer targets; nightly workflow runs 3,600 s per target | 24 h per target per release |
| Benchmark | `scripts/bench-for.sh` budgets (100k range/each, 1M range) | pass |

The coverage floor is a ratchet: it may be raised, never lowered. The 4.2.1
numbers are the first enforced baseline. A change that drops a core crate below
80% or the workspace below 70% fails CI.

## Exit criteria for a production release

1. Two consecutive releases with zero open P0/P1 defects.
2. Coverage at or above the floors above, with the gate green on the release
   commit.
3. Conformance suite green and every new language/runtime behaviour covered by
   a case.
4. Nightly fuzzing clean for 24 hours per target on the release commit.
5. Performance budgets in `scripts/bench-for.sh` pass.
6. Signed artifacts verified by SHA-256 and Ed25519, and the installer round
   trip verified on Linux, macOS and Windows.
7. `cargo audit` has no vulnerability advisory; unmaintained/unsound warnings
   are listed in `docs/DEFECTS.md`.
8. `SECURITY.md`, `CHANGELOG.md`, `docs/RELEASE.md` and this page match the
   shipped version.

## Open gaps (not P0/P1 defects)

- Trusted package-registry key ring.
- Native macOS arm64 execution in CI.
- Browser E2E for the Vite IDE.
- GPU/ONNX/GGUF/quantization and hosted multi-tenant AI serving.
- External security audit before any 10/10 claim.

## Historical report (v3.2.4)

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
   ≈269 ms and 16-key dict lookup ≈380 ms for 1M operations, plus 100k lookups
   in a 1,000-key dictionary at ≈37 ms. The lazy hash index landed in
   Unreleased; re-measure before the next release.
5. **IDE UI end-to-end** — the `ide-e2e` CI job builds the Vite UI and drives it
   in headless Chromium: welcome/title bar, file tree, editor, Run and output.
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
