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

EXE=""
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) EXE=".exe" ;;
esac

if [[ "$PROFILE" == "release" ]]; then
  CARGO_FLAGS=(--release)
else
  CARGO_FLAGS=()
fi
TARGET="${CHARCOAL_TARGET:-${CARGO_BUILD_TARGET:-}}"
TARGET_FLAGS=()
if [[ -n "$TARGET" ]]; then
  TARGET_FLAGS=(--target "$TARGET")
  TARGET_DIR="target/$TARGET/$PROFILE"
else
  TARGET_DIR="target/$PROFILE"
fi

if [[ "${SKIP_NPM_INSTALL:-0}" != "1" ]]; then
  npm --prefix ide ci --no-audit --no-fund
fi
npm --prefix ide run build
cargo build "${CARGO_FLAGS[@]}" "${TARGET_FLAGS[@]}" -p charcoal-cli --bin charcoal
cargo build "${CARGO_FLAGS[@]}" "${TARGET_FLAGS[@]}" -p charcoal-ide -p charcoal-lsp

OUT="dist/charcoal-studio-$VERSION"
rm -rf "$OUT"
mkdir -p "$OUT/bin"
cp "$TARGET_DIR/charcoal$EXE" "$OUT/bin/charcoal$EXE"
cp "$TARGET_DIR/charcoal-ide$EXE" "$OUT/bin/charcoal-ide$EXE"
cp "$TARGET_DIR/charcoal-lsp$EXE" "$OUT/bin/charcoal-lsp$EXE"
cat > "$OUT/bin/charcoal-studio" <<'LAUNCHER'
#!/usr/bin/env sh
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -x "$DIR/charcoal.exe" ]; then
  exec "$DIR/charcoal.exe" studio "$@"
fi
exec "$DIR/charcoal" studio "$@"
LAUNCHER
chmod +x "$OUT/bin/charcoal-studio"
cat > "$OUT/bin/charcoal-studio.cmd" <<'LAUNCHER'
@echo off
"%~dp0charcoal.exe" studio %*
LAUNCHER
cp README.md "$OUT/README.md"
mkdir -p "$OUT/docs" "$OUT/examples"
cp docs/*.md "$OUT/docs/"
cp -R examples/ide-project "$OUT/examples/" 2>/dev/null || true

ARCHIVE="dist/charcoal-studio-$VERSION.tar.gz"
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
  tar --sort=name --mtime='UTC 1970-01-01' --owner=0 --group=0 --numeric-owner \
    -C dist -cf - "charcoal-studio-$VERSION" | gzip -n > "$ARCHIVE"
else
  tar -C dist -cf - "charcoal-studio-$VERSION" | gzip -n > "$ARCHIVE"
fi

if command -v sha256sum >/dev/null 2>&1; then
  (cd dist && sha256sum "charcoal-studio-$VERSION.tar.gz" > "charcoal-studio-$VERSION.tar.gz.sha256")
elif command -v shasum >/dev/null 2>&1; then
  (cd dist && shasum -a 256 "charcoal-studio-$VERSION.tar.gz" > "charcoal-studio-$VERSION.tar.gz.sha256")
fi

echo "Packaged $OUT"
echo "Archive: $ARCHIVE"
if [[ -f "$ARCHIVE.sha256" ]]; then
  echo "Checksum: $ARCHIVE.sha256"
fi
