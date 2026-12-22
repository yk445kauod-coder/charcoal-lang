#!/usr/bin/env bash
set -euo pipefail
BIN=${1:-target/release/cortex}
expected=$(tail -n +2 packages/catalog.tsv | wc -l | tr -d ' ')
actual=$("$BIN" pkg list --json | grep -o '"name":' | wc -l | tr -d ' ')
if [[ "$actual" != "$expected" ]]; then
  echo "release catalog mismatch: binary has $actual packages, source has $expected" >&2
  exit 1
fi
for file in packages/*.cortex; do
  "$BIN" check "$file" >/dev/null
done
echo "release smoke passed: $actual packages compile"
