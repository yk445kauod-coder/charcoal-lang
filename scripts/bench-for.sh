#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
CHARCOAL="${CHARCOAL:-target/release/charcoal}"

if [[ ! -x "$CHARCOAL" ]]; then
  echo "bench-for: build the release CLI first: cargo build --release -p charcoal-cli --bin charcoal" >&2
  exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/range100k.coal" <<'COAL'
set total to 0
for i from 1 to 100000 {
  set total to total + i
}
show total
COAL

cat > "$tmp/range1m.coal" <<'COAL'
set total to 0
for i from 1 to 1000000 {
  set total to total + i
}
show total
COAL

cat > "$tmp/each100k.coal" <<'COAL'
set values to []
set i to 1
while i <= 100000 {
  push(values, i)
  set i to i + 1
}
set total to 0
for each value in values {
  set total to total + value
}
show total
COAL

python3 - "$CHARCOAL" "$tmp" <<'PY'
import os
import subprocess
import sys
import time

charcoal, tmp = sys.argv[1], sys.argv[2]
limits = {
    "for range 100k": (float(os.environ.get("FOR_RANGE_100K_MS", "200")), "range100k.coal"),
    "for each 100k": (float(os.environ.get("FOR_EACH_100K_MS", "200")), "each100k.coal"),
    "for range 1M": (float(os.environ.get("FOR_RANGE_1M_MS", "2000")), "range1m.coal"),
}

failed = False
for name, (limit, filename) in limits.items():
    start = time.perf_counter()
    subprocess.run(
        [charcoal, "run", os.path.join(tmp, filename)],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    elapsed = (time.perf_counter() - start) * 1000
    status = "ok" if elapsed <= limit else "SLOW"
    print(f"{name}: {elapsed:.1f} ms (limit {limit:.0f} ms) {status}")
    failed = failed or elapsed > limit

if failed:
    print("for-loop benchmark regression", file=sys.stderr)
    sys.exit(1)
PY
