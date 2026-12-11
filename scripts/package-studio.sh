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
print(match.group(1) if match else '0.1.0')
PY
)"

if [[ "$PROFILE" == "release" ]]; then
  TARGET_DIR="target/release"
  CARGO_FLAGS=(--release)
else
  TARGET_DIR="target/debug"
  CARGO_FLAGS=()
fi

npm --prefix ide run build
cargo build "${CARGO_FLAGS[@]}" -p charcoal-cli --bin charcoal -p charcoal-ide

OUT="dist/charcoal-studio-$VERSION"
rm -rf "$OUT"
mkdir -p "$OUT/bin"
cp "$TARGET_DIR/charcoal" "$TARGET_DIR/charcoal-ide" "$OUT/bin/"
cat > "$OUT/bin/charcoal-studio" <<'LAUNCHER'
#!/usr/bin/env sh
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "$DIR/charcoal" studio "$@"
LAUNCHER
chmod +x "$OUT/bin/charcoal-studio"
cp README.md "$OUT/README.md"
mkdir -p "$OUT/examples"
cp -R examples/ide-project "$OUT/examples/" 2>/dev/null || true
tar -C dist -czf "dist/charcoal-studio-$VERSION.tar.gz" "charcoal-studio-$VERSION"
echo "Packaged $OUT"
echo "Archive: dist/charcoal-studio-$VERSION.tar.gz"
