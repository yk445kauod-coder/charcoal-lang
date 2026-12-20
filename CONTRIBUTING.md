# Contributing to CharCoal

Thanks for helping. CharCoal is an Arabic-first programming language: a Rust bytecode VM,
tracing GC, IDE, LSP/DAP and a browser playground.

## Before you start

- For anything larger than a typo, open an issue first so we can agree on the approach.
- Issues labelled `good first issue` are scoped for a first contribution.
- Be kind: see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## Development setup

Requires a current stable Rust toolchain.

```bash
cargo build --workspace
cargo test --workspace
```

## Checks before you push

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI runs the same commands, plus the nightly fuzz job.

## Pull requests

- One topic per pull request.
- Describe the problem, the change and how you verified it.
- Add tests for behaviour changes; the VM and parser both have test suites.
- Update `docs/` and `CHANGELOG.md` when user-visible behaviour changes.

## Commit messages

Short imperative subject line, then a body explaining why.
