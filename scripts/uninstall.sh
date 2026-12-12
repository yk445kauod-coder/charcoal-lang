#!/usr/bin/env bash
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local}"
DRY_RUN=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help)
      echo "Usage: scripts/uninstall.sh [--prefix DIR] [--dry-run]"
      exit 0
      ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

shopt -s nullglob
DIRS=("$PREFIX"/lib/charcoal-* "$PREFIX"/lib/charcoal-studio-*)
if [[ ${#DIRS[@]} -eq 0 ]]; then
  echo "No CharCoal installation found under $PREFIX/lib"
  exit 0
fi

for dir in "${DIRS[@]}"; do
  for bin in charcoal charcoal-ide charcoal-lsp charcoal-studio; do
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
