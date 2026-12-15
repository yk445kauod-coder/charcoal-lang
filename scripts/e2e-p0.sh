#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

cargo test -p charcoal-std display_width
cargo test -p charcoal-std grapheme
cargo test -p charcoal-vm host_tests
cargo test -p charcoal-cli --test cli push_
cargo test -p charcoal-cli --test cli plain_repl
cargo test -p charcoal-cli --test cli pkg_sign
cargo test -p charcoal-cli --test cli process_name

if command -v node >/dev/null 2>&1; then
  node scripts/e2e-web-fetch.mjs
else
  echo "skip web e2e: node not found"
fi

if [ -x target/release/charcoal ]; then
  CHARCOAL=target/release/charcoal bash scripts/bench-push.sh
else
  echo "skip push bench: run cargo build --release -p charcoal-cli --bin charcoal"
fi
