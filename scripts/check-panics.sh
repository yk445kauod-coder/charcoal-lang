#!/usr/bin/env bash
# Fail when production VM/bytecode code can panic through unwrap()/todo!().
# Test modules are excluded; expect() with an invariant message is allowed.
set -euo pipefail

cd "$(dirname "$0")/.."

python3 - "$@" <<'PY'
import pathlib
import sys

roots = sys.argv[1:] or ["crates/cortex-vm/src", "crates/cortex-bytecode/src"]
forbidden = (".unwrap(", "todo!(", "unimplemented!(")
violations = []

for root in roots:
    for path in sorted(pathlib.Path(root).rglob("*.rs")):
        lines = path.read_text().splitlines()
        limit = len(lines)
        for i, line in enumerate(lines):
            if "#[cfg(test)]" in line:
                limit = i
                break
        for number, line in enumerate(lines[:limit], 1):
            code = line.split("//", 1)[0]
            for token in forbidden:
                if token in code:
                    violations.append(f"{path}:{number}: {line.strip()}")
                    break

if violations:
    print("panic gate: forbidden panicking calls in production code:", file=sys.stderr)
    print("\n".join(violations), file=sys.stderr)
    sys.exit(1)
print("panic gate: clean")
PY
