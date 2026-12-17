#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

cargo fmt --all --check
bash scripts/check-disk.sh
bash scripts/check-vm-construction.sh
bash scripts/check-panics.sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p cortex-conformance --test runner
cargo check --manifest-path fuzz/Cargo.toml
cargo run --quiet -p cortex-cli --bin cortex -- run examples/hello.cortex

if [ "${CORTEX_SKIP_CLEAN:-0}" != "1" ]; then
    bash scripts/clean-dev.sh
fi
