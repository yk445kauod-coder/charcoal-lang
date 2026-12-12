#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local}"
REPO="${CHARCOAL_REPO:-yk445kauod-coder/charcoal-v3}"
VERSION=""
ARCHIVE=""

usage() {
  cat <<'USAGE'
Usage: scripts/install.sh [--prefix DIR] [--version VERSION] [--archive FILE]

Installs a prebuilt CharCoal toolchain archive. Without --archive, the script
downloads the release asset for this platform from GitHub.
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    --version) VERSION="${2#v}"; shift 2 ;;
    --archive) ARCHIVE="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

EXE=""
TARGET=""
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) TARGET="linux-x86_64" ;;
  Darwin-arm64) TARGET="macos-arm64" ;;
  Darwin-x86_64) TARGET="macos-x86_64" ;;
  MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64) TARGET="windows-x86_64"; EXE=".exe" ;;
  *) echo "unsupported platform: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

AUTH_TOKEN="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
api_curl() {
  if [[ -n "$AUTH_TOKEN" ]]; then
    curl -H "Authorization: Bearer $AUTH_TOKEN" "$@"
  else
    curl "$@"
  fi
}

if [[ -z "$ARCHIVE" ]]; then
  if [[ -z "$VERSION" ]]; then
    LATEST="$(api_curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
      | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -1)"
    if [[ -z "$LATEST" ]]; then
      echo "cannot determine the latest release; pass --version" >&2
      exit 1
    fi
    VERSION="$LATEST"
  fi
  ASSET="charcoal-$VERSION-$TARGET.tar.gz"
  LEGACY="charcoal-studio-$VERSION-$TARGET.tar.gz"
  BASE="https://github.com/$REPO/releases/download/v$VERSION"
  echo "Downloading $ASSET"
  if [[ -n "$AUTH_TOKEN" ]] && command -v gh >/dev/null 2>&1; then
    if ! GH_TOKEN="$AUTH_TOKEN" gh release download "v$VERSION" --repo "$REPO" \
      --pattern "$ASSET*" --dir "$TMP" --clobber 2>/dev/null; then
      ASSET="$LEGACY"
      GH_TOKEN="$AUTH_TOKEN" gh release download "v$VERSION" --repo "$REPO" \
        --pattern "$ASSET*" --dir "$TMP" --clobber
    fi
  else
    if ! curl -fL --retry 3 -o "$TMP/$ASSET" "$BASE/$ASSET"; then
      ASSET="$LEGACY"
      curl -fL --retry 3 -o "$TMP/$ASSET" "$BASE/$ASSET"
    fi
    curl -fL --retry 3 -o "$TMP/$ASSET.sha256" "$BASE/$ASSET.sha256"
  fi
  ARCHIVE="$TMP/$ASSET"
else
  ARCHIVE="$(cd "$(dirname "$ARCHIVE")" && pwd)/$(basename "$ARCHIVE")"
  if [[ -z "$VERSION" ]]; then
    VERSION="$(basename "$ARCHIVE" | sed -n -e 's/^charcoal-studio-\(.*\)\.tar\.gz$/\1/p' -e 's/^charcoal-\(.*\)\.tar\.gz$/\1/p')"
    VERSION="${VERSION%%-linux-*}"
    VERSION="${VERSION%%-macos-*}"
    VERSION="${VERSION%%-windows-*}"
  fi
  if [[ -f "$ARCHIVE.sha256" ]]; then
    cp "$ARCHIVE.sha256" "$TMP/$(basename "$ARCHIVE").sha256"
  fi
  cp "$ARCHIVE" "$TMP/$(basename "$ARCHIVE")"
  ARCHIVE="$TMP/$(basename "$ARCHIVE")"
fi

if [[ -f "$TMP/$(basename "$ARCHIVE").sha256" ]]; then
  if command -v sha256sum >/dev/null 2>&1; then
    (cd "$TMP" && sha256sum -c "$(basename "$ARCHIVE").sha256")
  elif command -v shasum >/dev/null 2>&1; then
    (cd "$TMP" && shasum -a 256 -c "$(basename "$ARCHIVE").sha256")
  else
    echo "warning: no sha256sum/shasum; skipping checksum verification" >&2
  fi
fi

if [[ -z "$VERSION" ]]; then
  echo "cannot determine version from archive name; pass --version" >&2
  exit 1
fi

tar -xzf "$ARCHIVE" -C "$TMP"
if [[ -d "$TMP/charcoal-$VERSION" ]]; then
  SRC="$TMP/charcoal-$VERSION"
elif [[ -d "$TMP/charcoal-studio-$VERSION" ]]; then
  SRC="$TMP/charcoal-studio-$VERSION"
else
  echo "archive does not contain charcoal-$VERSION" >&2
  exit 1
fi

DEST="$PREFIX/lib/charcoal-$VERSION"
rm -rf "$DEST"
mkdir -p "$DEST" "$PREFIX/bin"
cp -R "$SRC/." "$DEST/"

for bin in charcoal charcoal-ide charcoal-lsp; do
  if [[ -f "$DEST/bin/$bin$EXE" ]]; then
    ln -sfn "$DEST/bin/$bin$EXE" "$PREFIX/bin/$bin$EXE"
  fi
done

"$DEST/bin/charcoal$EXE" version --json
echo "Installed CharCoal $VERSION to $DEST"
echo "Add $PREFIX/bin to PATH if it is not already there."
