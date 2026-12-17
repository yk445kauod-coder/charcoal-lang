#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
CORTEX="${CORTEX:-target/release/cortex}"

if [[ ! -x "$CORTEX" ]]; then
  echo "bench-dict-scaling: build the release CLI first: cargo build --release -p cortex-cli --bin cortex" >&2
  exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

for n in 5000 10000 20000 40000; do
  cat > "$tmp/build_$n.cortex" <<COAL
set n to $n
set d to {}
set i to 0
set start to now_ms()
while i < n {
  d[i] = i * 2
  i = i + 1
}
show now_ms() - start
COAL
done

cat > "$tmp/read_40000.cortex" <<'COAL'
set n to 40000
set d to {}
set i to 0
while i < n {
  d[i] = i * 2
  i = i + 1
}
set total to 0
set i to 0
set start to now_ms()
while i < 20000 {
  total = total + d[i % n]
  i = i + 1
}
show now_ms() - start
COAL

python3 - "$CORTEX" "$tmp" <<'PY'
import os
import subprocess
import sys

cortex, tmp = sys.argv[1], sys.argv[2]
insert_limits = {
    5000: float(os.environ.get("DICT_INSERT_5K_MS", "60")),
    10000: float(os.environ.get("DICT_INSERT_10K_MS", "90")),
    20000: float(os.environ.get("DICT_INSERT_20K_MS", "150")),
    40000: float(os.environ.get("DICT_INSERT_40K_MS", "300")),
}
read_limit = float(os.environ.get("DICT_READ_20K_MS", "100"))
failed = False


def elapsed(name):
    result = subprocess.run(
        [cortex, "run", os.path.join(tmp, name)],
        check=True,
        capture_output=True,
        text=True,
    )
    lines = [line for line in result.stdout.splitlines() if line.strip()]
    return float(lines[-1])


for n, limit in insert_limits.items():
    ms = elapsed(f"build_{n}.cortex")
    status = "ok" if ms <= limit else "SLOW"
    print(f"dict insert {n}: {ms:.1f} ms (limit {limit:.0f} ms) {status}")
    failed = failed or ms > limit

ms = elapsed("read_40000.cortex")
status = "ok" if ms <= read_limit else "SLOW"
print(f"dict read 20k on 40k: {ms:.1f} ms (limit {read_limit:.0f} ms) {status}")
failed = failed or ms > read_limit

if failed:
    print("dictionary scaling regression", file=sys.stderr)
    sys.exit(1)
PY
