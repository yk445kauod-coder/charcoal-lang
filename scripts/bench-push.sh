#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
charcoal=${CHARCOAL:-$root/target/release/charcoal}
if [ ! -x "$charcoal" ]; then
  echo "build first: cargo build --release -p charcoal-cli --bin charcoal" >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for n in 2000 10000 50000 100000; do
  cat > "$work/main.coal" <<EOF
set items to []
set i to 0
while i < $n {
  set items to push(items, i)
  set i to i + 1
}
show str(len(items))
EOF
  start=$(date +%s%N)
  "$charcoal" run "$work/main.coal" >/dev/null
  end=$(date +%s%N)
  echo "push $n: $(( (end - start) / 1000000 )) ms"
done
