#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

rustup target add wasm32-unknown-unknown >/dev/null
cargo build -p cortex-wasm --target wasm32-unknown-unknown --release

cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/cortex_wasm.wasm" \
  crates/cortex-web/assets/cortex_wasm.wasm

echo "WASM runtime: crates/cortex-web/assets/cortex_wasm.wasm"
