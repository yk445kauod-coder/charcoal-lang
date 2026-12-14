#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

rustup target add wasm32-unknown-unknown >/dev/null
cargo build -p charcoal-wasm --target wasm32-unknown-unknown --release

cp target/wasm32-unknown-unknown/release/charcoal_wasm.wasm \
  crates/charcoal-web/assets/charcoal_wasm.wasm

echo "WASM runtime: crates/charcoal-web/assets/charcoal_wasm.wasm"
