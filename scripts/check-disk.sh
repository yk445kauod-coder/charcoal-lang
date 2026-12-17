#!/usr/bin/env bash
# Fail before a build fills the workspace. Set CORTEX_DISK_LIMIT to override.
set -euo pipefail

cd "$(dirname "$0")/.."
limit="${CORTEX_DISK_LIMIT:-90}"
usage="$(df -Pk . | awk 'NR == 2 { gsub(/%/, "", $5); print $5 }')"
avail="$(df -Pk . | awk 'NR == 2 { print $4 }')"

if [ -z "$usage" ]; then
    echo "disk guard: could not read filesystem usage" >&2
    exit 1
fi

echo "disk guard: ${usage}% used, $((avail / 1024)) MiB free (limit ${limit}%)"

if [ "$usage" -ge "$limit" ]; then
    echo "disk guard: workspace is above ${limit}%." >&2
    echo "Run 'bash scripts/clean-dev.sh' or free /tmp/cortex-* before building." >&2
    du -sh target fuzz/target /tmp/cortex-* 2>/dev/null >&2 || true
    exit 1
fi
