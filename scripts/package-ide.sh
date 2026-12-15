#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
PROFILE="${PROFILE:-release}"
VERSION="$(python3 - <<'PY'
import re
from pathlib import Path
text = Path('Cargo.toml').read_text()
match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.M)
print(match.group(1) if match else '1.0.0')
PY
)"

if [[ "$PROFILE" == "release" ]]; then
  CARGO_FLAGS=(--release)
else
  CARGO_FLAGS=()
fi
TARGET="${CHARCOAL_TARGET:-${CARGO_BUILD_TARGET:-}}"
TARGET_ARGS=""
if [[ -n "$TARGET" ]]; then
  TARGET_ARGS="--target $TARGET"
  TARGET_DIR="target/$TARGET/$PROFILE"
else
  TARGET_DIR="target/$PROFILE"
fi
BIN_DIR="${CHARCOAL_BIN_DIR:-$TARGET_DIR}"

EXE=""
case "$TARGET" in
  *windows*) EXE=".exe" ;;
  *) case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) EXE=".exe" ;; esac ;;
esac

if [[ "${SKIP_NPM_INSTALL:-0}" != "1" ]]; then
  npm --prefix ide ci --no-audit --no-fund
fi
if [[ "${SKIP_NPM_BUILD:-0}" != "1" ]]; then
  npm --prefix ide run build
fi
if [[ "${SKIP_CARGO_BUILD:-0}" != "1" ]]; then
  cargo build "${CARGO_FLAGS[@]}" $TARGET_ARGS -p charcoal-cli --bin charcoal
  cargo build "${CARGO_FLAGS[@]}" $TARGET_ARGS -p charcoal-ide -p charcoal-lsp
fi

OUT="dist/charcoal-$VERSION"
rm -rf "$OUT"
mkdir -p "$OUT/bin"
cp "$BIN_DIR/charcoal$EXE" "$OUT/bin/charcoal$EXE"
cp "$BIN_DIR/charcoal-ide$EXE" "$OUT/bin/charcoal-ide$EXE"
cp "$BIN_DIR/charcoal-lsp$EXE" "$OUT/bin/charcoal-lsp$EXE"
cp README.md "$OUT/README.md"
printf '%s\n' "$VERSION" > "$OUT/VERSION"
mkdir -p "$OUT/docs" "$OUT/examples" "$OUT/ide/public"
cp docs/*.md "$OUT/docs/"
cp ide/public/logo*.svg "$OUT/ide/public/"
cp -R examples/ide-project "$OUT/examples/" 2>/dev/null || true
cp scripts/install.sh scripts/uninstall.sh "$OUT/"
cp scripts/install.ps1 scripts/uninstall.ps1 "$OUT/"
cp scripts/charcoal-signing.pub "$OUT/charcoal-signing.pub"
chmod +x "$OUT/install.sh" "$OUT/uninstall.sh"

ASSET_SUFFIX="${CHARCOAL_ASSET_SUFFIX:-}"
ARCHIVE="dist/charcoal-$VERSION$ASSET_SUFFIX.tar.gz"
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
  tar --sort=name --mtime='UTC 1970-01-01' --owner=0 --group=0 --numeric-owner \
    -C dist -cf - "charcoal-$VERSION" | gzip -n > "$ARCHIVE"
else
  tar -C dist -cf - "charcoal-$VERSION" | gzip -n > "$ARCHIVE"
fi

checksum() {
  local file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    (cd dist && sha256sum "$file" > "$file.sha256")
  elif command -v shasum >/dev/null 2>&1; then
    (cd dist && shasum -a 256 "$file" > "$file.sha256")
  fi
}
checksum "charcoal-$VERSION$ASSET_SUFFIX.tar.gz"

ZIP="dist/charcoal-$VERSION$ASSET_SUFFIX.zip"
rm -f "$ZIP"
if command -v zip >/dev/null 2>&1; then
  (cd dist && zip -qr "charcoal-$VERSION$ASSET_SUFFIX.zip" "charcoal-$VERSION")
elif command -v powershell.exe >/dev/null 2>&1; then
  powershell.exe -NoProfile -Command "Compress-Archive -Path 'dist\charcoal-$VERSION' -DestinationPath 'dist\charcoal-$VERSION$ASSET_SUFFIX.zip' -Force"
elif command -v python3 >/dev/null 2>&1; then
  python3 - "$VERSION" "$ASSET_SUFFIX" <<'PY'
import pathlib
import sys
import zipfile

version = sys.argv[1]
root = pathlib.Path("dist") / f"charcoal-{version}"
with zipfile.ZipFile(f"dist/charcoal-{version}{sys.argv[2]}.zip", "w", zipfile.ZIP_DEFLATED) as archive:
    for path in sorted(root.rglob("*")):
        archive.write(path, path.relative_to(root.parent).as_posix())
PY
fi
if [[ -f "$ZIP" ]]; then
  checksum "charcoal-$VERSION$ASSET_SUFFIX.zip"
fi

echo "Packaged $OUT"
echo "Archive: $ARCHIVE"
if [[ -f "$ARCHIVE.sha256" ]]; then
  echo "Checksum: $ARCHIVE.sha256"
fi
if [[ -f "$ZIP" ]]; then
  echo "Zip: $ZIP"
fi
