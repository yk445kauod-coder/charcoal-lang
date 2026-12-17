#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
CORTEX="${CORTEX:-target/release/cortex}"

if [[ ! -x "$CORTEX" ]]; then
  echo "bench-index: build the release CLI first: cargo build --release -p cortex-cli --bin cortex" >&2
  exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/list_index1m.cortex" <<'COAL'
set values to range(0, 1000000)
set i to 0
set total to 0
set start to now_ms()
while i < 1000000 {
  set total to total + values[i]
  set i to i + 1
}
set elapsed to now_ms() - start
show elapsed
COAL

cat > "$tmp/dict_lookup1m.cortex" <<'COAL'
set data to {"a": 1, "b": 2, "c": 3, "d": 4, "e": 5, "f": 6, "g": 7, "h": 8, "i": 9, "j": 10, "k": 11, "l": 12, "m": 13, "n": 14, "o": 15, "p": 16}
set i to 0
set total to 0
set start to now_ms()
while i < 1000000 {
  set total to total + data["a"]
  set i to i + 1
}
set elapsed to now_ms() - start
show elapsed
COAL

cat > "$tmp/dict_lookup_large.cortex" <<'COAL'
set data to {}
set i to 0
while i < 1000 {
  set data[i] to i
  set i to i + 1
}
set total to 0
set i to 0
set start to now_ms()
while i < 100000 {
  set total to total + data[i % 1000]
  set i to i + 1
}
set elapsed to now_ms() - start
show elapsed
COAL

python3 - "$CORTEX" "$tmp" <<'PY'
import os
import subprocess
import sys

cortex, tmp = sys.argv[1], sys.argv[2]
limits = {
    "list index 1M": (float(os.environ.get("LIST_INDEX_1M_MS", "400")), "list_index1m.cortex"),
    "dict lookup 1M (16 keys)": (float(os.environ.get("DICT_LOOKUP_1M_MS", "500")), "dict_lookup1m.cortex"),
    "dict lookup 100k (1k keys)": (float(os.environ.get("DICT_LOOKUP_LARGE_MS", "500")), "dict_lookup_large.cortex"),
}

failed = False
for name, (limit, filename) in limits.items():
    result = subprocess.run(
        [cortex, "run", os.path.join(tmp, filename)],
        check=True,
        capture_output=True,
        text=True,
    )
    lines = [line for line in result.stdout.splitlines() if line.strip()]
    elapsed = float(lines[-1]) if lines else float("nan")
    status = "ok" if elapsed <= limit else "SLOW"
    print(f"{name}: {elapsed:.1f} ms (limit {limit:.0f} ms) {status}")
    failed = failed or elapsed > limit

if failed:
    print("index/dict benchmark regression", file=sys.stderr)
    sys.exit(1)
PY
