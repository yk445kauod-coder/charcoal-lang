#!/usr/bin/env bash
# Build a CharCoal-branded Code-OSS distribution.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="${1:-$here/build}"
mkdir -p "$work"
cd "$work"

if [ ! -d charcoal-ide ]; then
  git clone --depth 1 https://github.com/microsoft/vscode.git charcoal-ide
fi

bash "$here/apply-branding.sh" "$work/charcoal-ide"

cd charcoal-ide
corepack enable >/dev/null 2>&1 || true
if ! command -v pnpm >/dev/null 2>&1; then
  echo "pnpm is required; run: corepack enable (the version comes from packageManager)" >&2
  exit 1
fi
pnpm install
pnpm gulp compile
pnpm gulp vscode-linux-x64-min
echo "CharCoal OSS build written next to $work/charcoal-ide (VSCode-linux-x64)"
