#!/usr/bin/env bash
# Apply Cortex branding to a Code-OSS checkout. Idempotent: safe to re-run.
set -euo pipefail

target="${1:-}"
if [ -z "$target" ]; then
  echo "usage: apply-branding.sh /path/to/vscode" >&2
  exit 2
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
target="$(cd "$target" && pwd)"
if [ ! -f "$target/product.json" ]; then
  echo "error: $target/product.json not found; pass a Code-OSS checkout" >&2
  exit 1
fi

node - "$target/product.json" <<'NODE'
const fs = require("fs");
const file = process.argv[2];
const product = JSON.parse(fs.readFileSync(file, "utf8"));
Object.assign(product, {
  nameShort: "Cortex",
  nameLong: "Cortex",
  applicationName: "cortex-oss",
  dataFolderName: ".cortex-oss",
  urlProtocol: "cortex",
  win32MutexName: "cortexoss",
  win32DirName: "Cortex",
  win32NameVersion: "Cortex",
  win32RegValueName: "Cortex",
  licenseName: "MIT",
  licenseUrl: "https://github.com/yk445kauod-coder/charcoal-lang/blob/main/LICENSE",
  reportIssueUrl: "https://github.com/yk445kauod-coder/charcoal-lang/issues",
  enableTelemetry: false,
});
if (Array.isArray(product.builtInExtensions)) {
  product.builtInExtensions = product.builtInExtensions.filter(
    (entry) => !/copilot/i.test(entry.name || ""),
  );
}
fs.writeFileSync(file, JSON.stringify(product, null, "\t") + "\n");
NODE

mkdir -p "$target/resources/linux" "$target/resources/win32" "$target/resources/darwin"
cp "$here/branding/cortex-256.png" "$target/resources/linux/code.png"
cp "$here/branding/cortex.ico" "$target/resources/win32/code.ico"
if [ -f "$here/branding/cortex.icns" ]; then
  cp "$here/branding/cortex.icns" "$target/resources/darwin/code.icns"
fi

# Drop Microsoft service extensions (Copilot) so the product ships without
# Microsoft sign-in or marketplace surfaces.
rm -rf "$target/extensions/copilot" "$target/extensions/copilot-chat"

ext="$target/extensions/cortex"
rm -rf "$ext"
mkdir -p "$ext"
cp -R "$here/../vscode/." "$ext/"
rm -rf "$ext/node_modules" "$ext/.gitignore"
find "$ext" -maxdepth 1 -name '*.vsix' -delete
cp "$here/branding/cortex-logo.txt" "$ext/cortex-logo.txt"
if [ ! -f "$ext/dist/extension.js" ] && command -v npm >/dev/null 2>&1; then
  (cd "$ext" && npm install --no-audit --no-fund >/dev/null 2>&1 && npm run build >/dev/null 2>&1) || \
    echo "warning: could not build the bundled extension; run npm install && npm run build in $ext"
fi

cp "$here/branding/cortex-logo.txt" "$target/cortex-logo.txt"
echo "Cortex branding applied to $target"
