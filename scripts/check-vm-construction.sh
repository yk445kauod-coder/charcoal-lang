#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if matches=$(grep -rn 'Vm::new(' crates/cortex-cli/src crates/cortex-ide/src --include='*.rs' | grep -v '/tests/'); then
    printf '%s\n' "$matches" >&2
    echo "error: production entry points must use cortex_runtime::new_vm() so the standard library is installed" >&2
    exit 1
fi
