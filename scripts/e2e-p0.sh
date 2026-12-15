#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

cargo test -p cortex-std display_width
cargo test -p cortex-std grapheme
cargo test -p cortex-vm host_tests
cargo test -p cortex-cli --test cli push_
cargo test -p cortex-cli --test cli run_for_range_and_for_each
cargo test -p cortex-cli --test cli web_fetch_rejects_non_string_handlers
cargo test -p cortex-cli --test cli plain_repl
cargo test -p cortex-cli --test cli pkg_sign
cargo test -p cortex-cli --test cli process_name

if command -v node >/dev/null 2>&1; then
  node scripts/e2e-web-fetch.mjs
else
  echo "skip web e2e: node not found"
fi

if [ -x target/release/cortex ]; then
  CORTEX=target/release/cortex bash scripts/bench-push.sh
  CORTEX=target/release/cortex bash scripts/bench-for.sh
else
  echo "skip release benches: run cargo build --release -p cortex-cli --bin cortex"
fi
