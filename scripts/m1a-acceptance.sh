#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p charcoal-conformance --test runner
cargo check --manifest-path fuzz/Cargo.toml
cargo run --quiet -p charcoal-cli --bin charcoal -- run examples/hello.coal
