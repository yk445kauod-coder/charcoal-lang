#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

RUNS="${RUNS:-1000000}"
cargo +nightly fuzz run tokenizer -- -runs="$RUNS"
