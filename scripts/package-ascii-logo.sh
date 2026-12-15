#!/usr/bin/env bash
# Package ASCII-LOGO as a Linux x86_64 archive (source + optional cortex
# runtime) and a source-only archive, each with a SHA-256 checksum.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
src="$root/examples/ascii_logo"
out="${OUT_DIR:-$root/dist}"
version="1.2.0"
name="ascii-logo-$version"
mkdir -p "$out"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

copy_source() {
  local dest="$1"
  mkdir -p "$dest"
  cp "$src/main.cortex" "$src/ascii-logo" "$src/README.md" "$src/logo.png" "$src/logo.jpg" "$dest/"
}

package_dir() {
  local dir="$1" archive="$2"
  ( cd "$(dirname "$dir")" && tar --sort=name --mtime='@0' --owner=0 --group=0 \
      --numeric-owner -czf "$archive" "$(basename "$dir")" )
}

pkg="$stage/$name"
copy_source "$pkg"
bin="${CORTEX_BIN:-}"
if [ -z "$bin" ] && [ -x "$root/target/release/cortex" ]; then bin="$root/target/release/cortex"; fi
if [ -z "$bin" ] && [ -x "$root/target/debug/cortex" ]; then bin="$root/target/debug/cortex"; fi
if [ -n "$bin" ] && [ -x "$bin" ]; then
  mkdir -p "$pkg/bin"
  cp "$bin" "$pkg/bin/cortex"
  cat > "$pkg/run.sh" <<'RUN'
#!/usr/bin/env bash
set -euo pipefail
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "${CORTEX_BIN:-$dir/bin/cortex}" run "$dir/main.cortex" -- "$@"
RUN
  chmod +x "$pkg/run.sh"
  note="with bundled cortex runtime"
else
  note="source only (install cortex on PATH or set CORTEX_BIN)"
fi
package_dir "$pkg" "$out/$name-linux-x86_64.tar.gz"
( cd "$out" && sha256sum "$name-linux-x86_64.tar.gz" > "$name-linux-x86_64.tar.gz.sha256" )

sourcepkg="$stage/$name-source"
copy_source "$sourcepkg"
package_dir "$sourcepkg" "$out/$name-source.tar.gz"
( cd "$out" && sha256sum "$name-source.tar.gz" > "$name-source.tar.gz.sha256" )

echo "ASCII-LOGO $version ($note)"
echo "  $out/$name-linux-x86_64.tar.gz"
echo "  $out/$name-source.tar.gz"
cat "$out/$name-linux-x86_64.tar.gz.sha256" "$out/$name-source.tar.gz.sha256"
