# Development

## Branch policy

`main` is the default integration branch. Commit and push directly to `main`
unless the owner gives a specific, emphatic instruction to use a branch or pull
request.

## Validation

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
bash scripts/m1a-acceptance.sh
```

`scripts/m1a-acceptance.sh` runs the safe cleanup at the end. Set
`CORTEX_SKIP_CLEAN=1` to keep debug artifacts for investigation.

## Quality gates

```bash
bash scripts/check-disk.sh
bash scripts/check-panics.sh
bash scripts/coverage.sh
cargo check --manifest-path fuzz/Cargo.toml
```

`check-disk.sh` fails at 90% filesystem use so a build cannot fill the
workspace. `check-panics.sh` rejects `unwrap`, `todo!` and `unimplemented!` in production
VM and bytecode code. `coverage.sh` enforces 80% line coverage for the VM,
bytecode, syntax and runtime crates, and 70% for the workspace; see
`docs/PRODUCTION_READINESS.md` for the current baseline. Nightly fuzzing runs
the parser, VM and tokenizer targets from `fuzz/seeds/`.

## Disk budget

Cortex builds Candle, wgpu and CubeCL. A debug build can exceed 20 GB because
`target/debug/build` stores generated GPU and C++ build artifacts.

- Keep the workspace below 70% used.
- At 80%, run the safe cleanup.
- At 90%, stop builds and run the aggressive cleanup.

Check usage:

```bash
df -h .
du -sh target target/debug/build target/debug/incremental 2>/dev/null
```

Safe cleanup:

```bash
bash scripts/clean-dev.sh
```

This removes `target/debug/build`, `target/debug/incremental`, `target/tmp`,
`fuzz/target`, the Vite cache and old `dist/*.tar.gz`/`*.zip` archives. Source,
`.git`, `Cargo.lock` and release binaries are untouched.

Dry run:

```bash
bash scripts/clean-dev.sh --dry-run
```

Aggressive cleanup, only when you accept a full rebuild:

```bash
bash scripts/clean-dev.sh --aggressive
```

The aggressive mode removes `target` entirely and old `/tmp/cortex-*` build
directories.

## CI cleanup

`.github/workflows/cleanup.yml` runs weekly and deletes GitHub Actions caches
older than 14 days and workflow artifacts older than 30 days. It never deletes
releases, tags or source.

## Benchmarks

```bash
cargo bench -p cortex-syntax-v2
python3 scripts/bench.py --check
```

Update `benchmarks/baseline.json` only for an intentional, measured change.
