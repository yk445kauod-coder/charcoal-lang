# Defect policy and register

This page defines how a defect is classified, fixed and closed. A release is
blocked by an open P0 or P1 defect, regardless of CI colour.

## Severity

| Level | Definition | Fix SLA | Release rule |
| --- | --- | --- | --- |
| P0 | Security boundary bypass, data loss, remote code execution, broken release artifact, or a crash on a supported platform. | 48 hours | Blocks every release. |
| P1 | Wrong language/runtime result, silent data corruption, a core CLI/IDE/LSP/DAP path that cannot be used, or a regression with no workaround. | 7 days | Blocks the next release. |
| P2 | Degraded performance, a missing non-core capability, a platform smoke gap, or a documented limitation with a workaround. | Next minor | Allowed with a documented workaround. |
| P3 | Cosmetic, documentation, or low-impact quality issue. | Backlog | Allowed. |

A defect is closed only when:

1. The root cause is recorded in the issue or commit message.
2. A regression test fails before the fix and passes after it.
3. The fix is on `main` and the full CI run is green.
4. `CHANGELOG.md` names the user-visible change and the regression test.

## Exit criterion

Production-ready means **zero open P0/P1 defects for two consecutive
releases**. The release notes must link the defect register state used for the
decision.

## Register at 4.2.2

No open P0/P1 defect is known at `v4.2.2` (`cd0c30b`). The following gaps are
tracked as P2/P3 work, not as correctness defects:

| ID | Level | Area | Gap | Workaround / next step |
| --- | --- | --- | --- | --- |
| PR-02 | P2 | Release | macOS arm64 is cross-built and architecture-checked, not executed in CI. | Add a native arm64 runner or a hardware smoke job. |
| PR-05 | P2 | AI | No GPU kernels, ONNX/GGUF import, quantization or hosted multi-tenant serving. | Document the CPU-only scope; do not market it as a full DL platform. |
| PR-06 | P3 | Dependencies | `cargo audit` reports unmaintained/unsound warnings (for example `lru` via `ratatui`). | Track upstream releases; re-check every release. |
| PR-07 | P2 | Security | No external security audit has been published. | Required before a 10/10 claim. |
| PR-08 | P3 | Coverage | VM is 80.15% and workspace 71.74% at the 4.2.2 baseline. | The CI gate blocks a drop; raise the floor as coverage grows. |

PR-01 (no independent registry trust root) is fixed by the user-level
`TrustStore` and `cortex pkg trust --global`; a non-empty global store overrides
project `trusted_keys` for registry installs and `pkg verify`.

PR-03 (linear dictionary lookup) is fixed on `main` by the lazy hash index in
`DictValue`; `tests/conformance/cases/dict_many_keys` covers a 5,000-key
dictionary and `scripts/bench-index.sh` covers a 1,000-key lookup loop.

PR-04 (no IDE browser E2E) is fixed by `scripts/e2e-ide.mjs` and the `ide-e2e`
CI job, which opens the built Vite IDE in headless Chromium, opens
`main.cortex`, clicks Run and checks the output console.

## Triage workflow

1. Reproduce with the smallest Cortex program or CLI invocation.
2. Assign a severity using the table above; a security report starts at P0
   until proven otherwise.
3. Add the failing case to `tests/conformance/cases/` or the owning crate's
   tests.
4. Fix, run `cargo test --workspace`, `cargo clippy --workspace --all-targets
   -- -D warnings`, `bash scripts/check-panics.sh` and `bash
   scripts/coverage.sh`.
5. Update this register and `CHANGELOG.md` in the same commit.
