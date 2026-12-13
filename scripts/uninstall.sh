#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local}"
DRY_RUN=0
REMOVE_FROM_PATH=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    --remove-from-path) REMOVE_FROM_PATH=1; shift ;;
    -h|--help)
      cat <<'USAGE'
Usage: uninstall.sh [--prefix DIR] [--dry-run] [--remove-from-path]
USAGE
      exit 0
      ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

shopt -s nullglob
DIRS=("$PREFIX"/lib/charcoal-*)
if [[ ${#DIRS[@]} -eq 0 ]]; then
  echo "No CharCoal installation found under $PREFIX/lib"
else
  for dir in "${DIRS[@]}"; do
    for bin in charcoal charcoal-ide charcoal-lsp; do
      for link in "$PREFIX/bin/$bin" "$PREFIX/bin/$bin.exe"; do
        if [[ -L "$link" ]]; then
          target="$(readlink "$link")"
          if [[ "$target" == "$dir"/* ]]; then
            if [[ "$DRY_RUN" -eq 1 ]]; then
              echo "would remove $link"
            else
              rm -f "$link"
            fi
          fi
        fi
      done
    done
    if [[ "$DRY_RUN" -eq 1 ]]; then
      echo "would remove $dir"
    else
      rm -rf "$dir"
      echo "Removed $dir"
    fi
  done
fi

remove_path_block() {
  local file="$1"
  local marker="# >>> CharCoal >>>"
  local end="# <<< CharCoal <<<"
  [[ -f "$file" ]] || return 0
  grep -Fq "$marker" "$file" || return 0
  if [[ "$DRY_RUN" -eq 1 ]]; then
    echo "would remove the CharCoal PATH block from $file"
    return 0
  fi
  local tmp
  tmp="$(mktemp)"
  awk -v start="$marker" -v end="$end" '
    $0 == start { skip = 1; next }
    $0 == end { skip = 0; next }
    !skip { print }
  ' "$file" > "$tmp"
  mv "$tmp" "$file"
  echo "Removed the CharCoal PATH block from $file"
}

if [[ "$REMOVE_FROM_PATH" -eq 1 ]]; then
  for file in "$HOME/.zshrc" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.profile"; do
    remove_path_block "$file"
  done
fi

if [[ "$DRY_RUN" -eq 0 ]]; then
  rmdir "$PREFIX/bin" 2>/dev/null || true
  rmdir "$PREFIX/lib" 2>/dev/null || true
  rmdir "$PREFIX" 2>/dev/null || true
fi
