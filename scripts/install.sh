#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local}"
REPO="${CHARCOAL_REPO:-yk445kauod-coder/charcoal-lang}"
VERSION=""
ARCHIVE=""
ADD_TO_PATH=0
NO_ADD_TO_PATH=0

usage() {
  cat <<'USAGE'
Usage: install.sh [options]

Installs a prebuilt CharCoal toolchain. Run it from an extracted release
archive, or let it download the latest release for this platform.

Options:
  --prefix DIR        Install under DIR (default: ~/.local).
  --version VERSION   Release version to download (default: latest).
  --archive FILE      Install from a local .tar.gz archive.
  --add-to-path       Add the install's bin directory to your shell PATH.
  --no-add-to-path    Do not modify shell startup files.
  -h, --help          Show this help.

Environment:
  GH_TOKEN / GITHUB_TOKEN   Token for a private release repository.
  CHARCOAL_REPO             owner/repo (default: yk445kauod-coder/charcoal-lang).
USAGE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    --version) VERSION="${2#v}"; shift 2 ;;
    --archive) ARCHIVE="$2"; shift 2 ;;
    --add-to-path) ADD_TO_PATH=1; shift ;;
    --no-add-to-path) NO_ADD_TO_PATH=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

if [[ "$ADD_TO_PATH" -eq 1 && "$NO_ADD_TO_PATH" -eq 1 ]]; then
  echo "--add-to-path and --no-add-to-path cannot be used together" >&2
  exit 2
fi

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64|Linux-amd64) TARGET="linux-x86_64" ;;
  Linux-aarch64|Linux-arm64) TARGET="linux-aarch64" ;;
  Darwin-arm64) TARGET="macos-arm64" ;;
  Darwin-x86_64) TARGET="macos-x86_64" ;;
  MINGW*-x86_64|MSYS*-x86_64|CYGWIN*-x86_64) TARGET="windows-x86_64"; EXE=".exe" ;;
  *) echo "unsupported platform: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac
EXE="${EXE:-}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)"
PINNED_PUB="$SCRIPT_DIR/charcoal-signing.pub"
TMP=""
cleanup() {
  if [[ -n "$TMP" && -d "$TMP" ]]; then
    rm -rf "$TMP"
  fi
}
trap cleanup EXIT

if [[ -z "$ARCHIVE" && -x "$SCRIPT_DIR/bin/charcoal$EXE" ]]; then
  SRC="$SCRIPT_DIR"
else
  TMP="$(mktemp -d)"
  AUTH_TOKEN="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
  api_curl() {
    if [[ -n "$AUTH_TOKEN" ]]; then
      curl -fsSL -H "Authorization: Bearer $AUTH_TOKEN" "$@"
    else
      curl -fsSL "$@"
    fi
  }
  # Release assets redirect to a storage host that rejects an Authorization
  # header. The repository is public, so download assets without the token.
  download_curl() {
    curl -fsSL "$@"
  }

  if [[ -z "$ARCHIVE" ]]; then
    if [[ -z "$VERSION" ]]; then
      LATEST="$(api_curl "https://api.github.com/repos/$REPO/releases/latest" \
        | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -1)"
      if [[ -z "$LATEST" ]]; then
        echo "cannot determine the latest release; pass --version" >&2
        exit 1
      fi
      VERSION="$LATEST"
    fi
    ASSET="charcoal-$VERSION-$TARGET.tar.gz"
    BASE="https://github.com/$REPO/releases/download/v$VERSION"
    echo "Downloading $ASSET"
    if [[ -n "$AUTH_TOKEN" ]] && command -v gh >/dev/null 2>&1; then
      if ! GH_TOKEN="$AUTH_TOKEN" gh release download "v$VERSION" --repo "$REPO" \
        --pattern "$ASSET*" --dir "$TMP" --clobber; then
        download_curl -L -o "$TMP/$ASSET" "$BASE/$ASSET"
        download_curl -L -o "$TMP/$ASSET.sha256" "$BASE/$ASSET.sha256"
        download_curl -L -o "$TMP/$ASSET.sig" "$BASE/$ASSET.sig" || true
      fi
    else
      download_curl -L -o "$TMP/$ASSET" "$BASE/$ASSET"
      download_curl -L -o "$TMP/$ASSET.sha256" "$BASE/$ASSET.sha256"
      download_curl -L -o "$TMP/$ASSET.sig" "$BASE/$ASSET.sig" || true
    fi
    ARCHIVE="$TMP/$ASSET"
  else
    ARCHIVE="$(cd "$(dirname "$ARCHIVE")" && pwd)/$(basename "$ARCHIVE")"
    cp "$ARCHIVE" "$TMP/$(basename "$ARCHIVE")"
    if [[ -f "$ARCHIVE.sha256" ]]; then
      cp "$ARCHIVE.sha256" "$TMP/$(basename "$ARCHIVE").sha256"
    fi
    if [[ -f "$ARCHIVE.sig" ]]; then
      cp "$ARCHIVE.sig" "$TMP/$(basename "$ARCHIVE").sig"
    fi
    ARCHIVE="$TMP/$(basename "$ARCHIVE")"
  fi

  if [[ -f "$ARCHIVE.sha256" ]]; then
    if command -v sha256sum >/dev/null 2>&1; then
      (cd "$TMP" && sha256sum -c "$(basename "$ARCHIVE").sha256")
    elif command -v shasum >/dev/null 2>&1; then
      (cd "$TMP" && shasum -a 256 -c "$(basename "$ARCHIVE").sha256")
    else
      echo "warning: no sha256sum/shasum; skipping checksum verification" >&2
    fi
  fi

  tar -xzf "$ARCHIVE" -C "$TMP"
  SRC="$(find "$TMP" -mindepth 1 -maxdepth 1 -type d -name 'charcoal-*' | head -1)"
  if [[ -z "$SRC" ]]; then
    echo "archive does not contain a charcoal-* directory" >&2
    exit 1
  fi

  if [[ -f "$ARCHIVE.sig" ]]; then
    PUB="${CHARCOAL_SIGNING_PUB:-$PINNED_PUB}"
    if [[ ! -f "$PUB" ]]; then
      # A curl-piped install has no script directory to read the pinned key
      # from, so fetch the key published on main before verifying.
      PUB="$TMP/charcoal-signing.pub"
      if ! download_curl -L -o "$PUB" "https://raw.githubusercontent.com/$REPO/main/scripts/charcoal-signing.pub"; then
        echo "signature verification requires a public key; set CHARCOAL_SIGNING_PUB" >&2
        exit 1
      fi
    fi
    "$SRC/bin/charcoal$EXE" verify "$ARCHIVE" --signature "$ARCHIVE.sig" --public-key "$PUB"
  else
    echo "warning: archive signature not found; skipping signature verification" >&2
  fi
fi

if [[ -z "$VERSION" ]]; then
  if [[ -x "$SRC/bin/charcoal$EXE" ]]; then
    VERSION="$("$SRC/bin/charcoal$EXE" version --json \
      | sed -n 's/.*"version":"\([^"]*\)".*/\1/p')"
  fi
  if [[ -z "$VERSION" ]]; then
    VERSION="$(basename "$SRC" | sed -n 's/^charcoal-\([0-9][0-9.]*\)$/\1/p')"
  fi
fi
if [[ -z "$VERSION" ]]; then
  echo "cannot determine the package version" >&2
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

add_path_block() {
  local file="$1"
  local marker="# >>> CharCoal >>>"
  touch "$file"
  if ! grep -Fq "$marker" "$file"; then
    {
      printf '\n%s\n' "$marker"
      printf 'export PATH="%s/bin:$PATH"\n' "$PREFIX"
      printf '%s\n' "# <<< CharCoal <<<"
    } >> "$file"
    echo "Added $PREFIX/bin to PATH in $file"
  else
    echo "$PREFIX/bin is already configured in $file"
  fi
}

if [[ "$ADD_TO_PATH" -eq 1 ]]; then
  case "$PREFIX" in
    /usr|/usr/local) echo "$PREFIX/bin is normally already on PATH; no file changed." ;;
    *)
      case "${SHELL:-}" in
        */zsh) add_path_block "$HOME/.zshrc" ;;
        */bash)
          add_path_block "$HOME/.bashrc"
          if [[ -f "$HOME/.bash_profile" ]]; then
            add_path_block "$HOME/.bash_profile"
          fi
          ;;
        *) add_path_block "$HOME/.profile" ;;
      esac
      echo "Open a new terminal (or source the updated shell file) to use 'charcoal'."
      ;;
  esac
fi

echo "Installed CharCoal $VERSION to $DEST"
if [[ "$ADD_TO_PATH" -eq 0 ]]; then
  echo "Add $PREFIX/bin to PATH, or re-run with --add-to-path."
fi
