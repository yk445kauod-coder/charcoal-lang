#!/usr/bin/env bash
# Fails when documentation drifts from facts the repository can check cheaply.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

fail=0

count=$(find packages -maxdepth 1 -name '*.cortex' | wc -l | tr -d ' ')
claimed=$(grep -o 'catalog contains [0-9]\+ packages' docs/STANDARD_LIBRARY.md | grep -o '[0-9]\+' | head -1 || true)
if [ "$claimed" != "$count" ]; then
  echo "docs/STANDARD_LIBRARY.md claims ${claimed:-no} packages; catalog has $count" >&2
  fail=1
fi

format=$(sed -n 's/^pub const VERSION: u16 = \([0-9]*\);/\1/p' crates/cortex-bytecode/src/module.rs)
doc_format=$(grep -oE 'bytecode format [0-9]+' docs/INSTALLATION.md | grep -oE '[0-9]+' | head -1 || true)
if [ "$doc_format" != "$format" ]; then
  echo "docs/INSTALLATION.md claims bytecode format $doc_format; module.rs says $format" >&2
  fail=1
fi

if grep -n 'no TLS termination\|server has no TLS' docs/AI.md >/dev/null; then
  echo "docs/AI.md still says the server has no TLS; --tls-cert/--tls-key exist" >&2
  fail=1
fi

if grep -n 'no unboxed tensor type' docs/GPU.md >/dev/null; then
  echo "docs/GPU.md still claims there is no tensor type" >&2
  fail=1
fi

if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "docs: package count, bytecode format, TLS and tensor claims match the code"
