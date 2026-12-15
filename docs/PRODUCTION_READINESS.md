# Production readiness report

Date: 2026-12-15. Baseline: `v3.2.3` plus the hardening changes in
`CHANGELOG.md` under `Unreleased`.

## Verified locally

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check` | clean |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `cargo test --workspace` | 378 passed, 0 failed |
| CI on `main` (`5261bbc`) | 14/14 jobs success, including fuzz, audit, Windows installer round-trip and Chromium e2e |
| `scripts/m1a-acceptance.sh` | passes |
| `scripts/bench-for.sh` | 100k range 31 ms, 100k each 30 ms, 1M range 308 ms (limits 200/200/2000 ms) |
| `scripts/e2e-web-fetch.mjs` | 26 checks pass, including POST, PUT, DELETE, PATCH, timeout, 500, CORS and proxy POST |
| parser fuzz | 1,000,000 runs, no crash after the 64-level expression-depth fix |
| VM fuzz | 1,000,000 runs, no crash |
| signed release install | `install.sh --version 3.2.3` verifies SHA-256 and `.sig`, then uninstalls cleanly |
| `cargo audit` | no known vulnerabilities; 7 unmaintained/unsound warnings |

Coverage (`cargo llvm-cov --workspace --summary-only`) is **67.23% line**,
64.47% function and 63.56% region. This is below the 80% line / 90% core
target.

## Still open

1. **Async scheduler** — futures are lazy and `await` propagates rejection, but
   there is no scheduler, suspension, cancellation or timeout-driven rejection.
2. **Package registry trust** — package signatures use the manifest key ring;
   there is no independently trusted registry key ring yet.
3. **Coverage gate** — 67.23% line coverage; no CI threshold.
4. **Native macOS arm64 runtime smoke** — CI cross-builds and checks the
   Mach-O architecture, but does not execute the arm64 binary.
5. **Index/dictionary budgets** — `scripts/bench-index.sh` reports list index
   ≈275 ms and dict lookup ≈378 ms for 1M operations; dictionary indexing is
   still linear.
6. **IDE UI end-to-end** — Rust API, LSP and DAP tests pass, but the Vite UI
   has no browser E2E in CI.
7. **Audit warnings** — `lru` 0.12.5 (via `ratatui`) has two unsoundness
   advisories; `instant`, `paste`, `rustybuzz` and `ttf-parser` are
   unmaintained. No fixed `lru` release is compatible with the current
   `ratatui` pin.

## Release recommendation

Ship a patch release (`v3.2.4`) containing the parser depth fix, installer
signature verification, web HTTP additions and the for-loop performance fix.
Do not call the current tree 10/10 production-ready until the async scheduler,
trusted registry key ring, coverage gate and native arm64 smoke are closed.
