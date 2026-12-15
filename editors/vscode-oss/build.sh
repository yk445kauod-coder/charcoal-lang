#!/usr/bin/env bash
# Build a Cortex-branded Code-OSS distribution.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="${1:-$here/build}"
mkdir -p "$work"
cd "$work"

if [ ! -d cortex-ide ]; then
  git clone --depth 1 https://github.com/microsoft/vscode.git cortex-ide
fi

bash "$here/apply-branding.sh" "$work/cortex-ide"

cd cortex-ide
corepack enable >/dev/null 2>&1 || true
if ! command -v pnpm >/dev/null 2>&1; then
  echo "pnpm is required; run: corepack enable (the version comes from packageManager)" >&2
  exit 1
fi
pnpm install
pnpm gulp compile
pnpm gulp vscode-linux-x64-min
echo "Cortex OSS build written next to $work/cortex-ide (VSCode-linux-x64)"
