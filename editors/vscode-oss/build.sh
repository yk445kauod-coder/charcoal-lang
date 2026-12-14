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
if ! command -v yarn >/dev/null 2>&1; then
  echo "yarn is required; run: corepack enable && corepack prepare yarn@1 --activate" >&2
  exit 1
fi
yarn
yarn gulp compile
yarn gulp vscode-linux-x64-min
echo "CharCoal OSS build written next to $work/charcoal-ide (VSCode-linux-x64)"
