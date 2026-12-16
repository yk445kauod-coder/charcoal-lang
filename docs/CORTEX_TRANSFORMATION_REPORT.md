# Cortex Lang transformation report

Status: **Phase 1 complete in 4.0.0.** Phase 2A (CPU AI runtime,
embeddings, RAG and local HTTP serving) is implemented in `cortex-ai`.
Phase 2B has started: CUDA/Metal model execution and portable
CUDA/Metal/ROCm/WebGPU kernels are implemented. ONNX/GGUF import, Parquet/Arrow
data loading, hosted serving and external-LLM LoRA remain open. The Phase 0 measurements and risk notes below are kept as
historical context.

## Baseline

| Item | Value |
| --- | --- |
| Last CharCoal release | `v3.2.4` |
| Release commit | `f5a9d56` |
| Tree at inventory | `4e16199` |
| CI | green, 14/14 jobs, run `49633137204` |
| Tests | 378 workspace tests |
| Rust | 17 crates, 106 files, 31,265 lines |
| Release assets | 41 uploaded + 2 GitHub source archives |

## Work completed in this attempt

- Measured the rename surface: 191 files contain `charcoal`, 124 contain
  `CharCoal`, 41 contain `CHARCOAL`; 120 `.coal` files; 490 `CHC###`
  occurrences across 27 distinct codes.
- Mapped existing crates, binaries, extensions, configuration files,
  environment variables, diagnostics, editor IDs, release assets and URLs.
- Defined the `cortex migrate` contract, report format, exit codes, compatibility
  window and user steps.
- Defined phase gates and rollback.
- Created `docs/CORTEX_TRANSFORMATION.md` and
  `docs/MIGRATION_CHARCOAL_TO_CORTEX.md`.

That was the state before Phase 1. The current tree has `cortex-*` crates, the
`cortex` binary, `.cortex`/`.cortexc` fixtures, `CTX###` diagnostics and the
`cortex migrate` tool. The only intentional old-brand references are migration
fixtures, migration code, historical changelog entries and the migration guide.

## Old → new mapping

The full table is in `docs/CORTEX_TRANSFORMATION.md`. Summary:

- repository `charcoal-lang` → `cortex-lang`;
- crates `charcoal-*` → `cortex-*`;
- binary `charcoal` → `cortex`;
- `.coal` → `.cortex`, `.coalc` → `.cortexc`;
- `charcoal.toml` → `cortex.toml`, `charcoal.lock` → `cortex.lock`;
- `CHC###` → `CTX###`;
- `CHARCOAL_*` → `CORTEX_*`;
- language id/DAP type/grammar scope/MIME/extension id → `cortex`;
- `charcoal-signing.*` → `cortex-signing.*`.

## Test evidence

Baseline only:

```text
cargo fmt --all --check                         clean
cargo clippy --workspace --all-targets -D warnings  clean
cargo test --workspace                          378 passed
CI run 49633137204                              success, 14/14 jobs
```

There are no post-rename tests because the rename was not applied.

## Benchmarks

No new benchmarks. Baseline numbers from `docs/PRODUCTION_READINESS.md`:

- 100k `for` range: ~31 ms;
- 100k `for each`: ~30 ms;
- 1M range: ~308 ms;
- list index 1M operations: ~275 ms;
- dictionary lookup 1M operations: ~378 ms.

## Release assets

No Cortex release exists. The last CharCoal release remains:

<https://github.com/yk445kauod-coder/charcoal-lang/releases/tag/v3.2.4>

It has Linux x86_64/aarch64, macOS arm64/x86_64 and Windows x86_64 archives,
checksums, Ed25519 signatures and `charcoal-signing.pub`.

## Migration results

Not run. The tool does not exist yet.

## Screenshots

None. There is no Cortex UI to screenshot. The existing CharCoal playground is
still at <https://yk445kauod-coder.github.io/charcoal-lang/playground/>.

## Known limitations and open risks

1. The full AI/data/training/hosted-serving stack required by the Definition of Done
   is not complete. `cortex-ai` now trains and runs a CPU transformer, but
   ONNX/GGUF import, Parquet/Arrow, hosted serving and external LLM LoRA are
   still missing. CUDA/Metal execution and portable GPU kernels now exist, but
   GPU hardware was not available in this environment for native validation.
2. The rename itself is feasible but public namespace/trademark/domain checks
   are owner decisions.
3. A rename release without the AI stack would still fail most of the
   Definition of Done. Calling it production would be false.
4. macOS arm64 and Windows binaries are cross-built/arch-checked, not executed
   natively in this environment.
5. The repository is public; a rename changes install URLs, badges, package
   names, signing keys and editor extension IDs. Those are breaking changes and
   need a compatibility/sunset decision.

## Support matrix

Current CharCoal `v3.2.4` support, unchanged:

| Platform | Archive | Runtime test |
| --- | --- | --- |
| Linux x86_64 | tar.gz, zip | native CI |
| Linux aarch64 | tar.gz, zip | QEMU/arch check |
| macOS arm64 | tar.gz, zip | cross-build/arch check |
| macOS x86_64 | tar.gz, zip | native CI |
| Windows x86_64 | tar.gz, zip | native CI |
| WASM/web | playground/runtime build | Chromium e2e |

## Rollback

Nothing to roll back in source. The two planning documents can be removed in
one commit. `v3.2.4` remains the immutable last CharCoal release.

## Decision required

Choose one:

1. **Rename first** — approve the hard cut or the one-release compatibility
   alias, confirm names/domains, then execute Phase 1 and publish `cortex 1.0.0`.
2. **AI stack first under the CharCoal name** — build and gate `cortex-data` /
   `cortex-model` / `cortex-train` as new crates, then rename once they pass.
3. **Provide infrastructure** — GPU runner, model/dataset storage and legal
   clearance, then execute the full program in staged releases.

Without one of those decisions, the only honest status is blocked.
