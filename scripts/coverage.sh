#!/usr/bin/env bash
# Run the workspace suite under llvm-cov and enforce the coverage floor.
set -euo pipefail

cd "$(dirname "$0")/.."
output="${1:-target/coverage.json}"
mkdir -p "$(dirname "$output")"
cargo llvm-cov --workspace --json --summary-only --output-path "$output"
python3 scripts/check-coverage.py "$output"
