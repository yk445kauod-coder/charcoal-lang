#!/usr/bin/env bash
# Remove reproducible local build artifacts without touching source or history.
set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRY_RUN=0
AGGRESSIVE=0
OLDER_THAN=7
TOTAL_KB=0

usage() {
    cat <<'EOF'
Usage: scripts/clean-dev.sh [--dry-run] [--aggressive] [--older-than DAYS]

Safe mode removes large debug build caches and stale local archives.
Aggressive mode also removes the whole target directory and old
/tmp/cortex-* build directories.

  --dry-run          Print what would be removed; delete nothing.
  --aggressive       Run a full target cleanup. Slow to rebuild.
  --older-than DAYS  Age for dist archives (default: 7).
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --dry-run)
            DRY_RUN=1
            ;;
        --aggressive)
            AGGRESSIVE=1
            ;;
        --older-than)
            shift
            if [ "$#" -eq 0 ] || ! [[ "$1" =~ ^[0-9]+$ ]]; then
                echo "clean-dev: --older-than needs a non-negative integer" >&2
                exit 2
            fi
            OLDER_THAN="$1"
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "clean-dev: unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

if [ ! -f "$ROOT/Cargo.toml" ] || [ ! -d "$ROOT/.git" ]; then
    echo "clean-dev: refusing to run outside the Cortex repository" >&2
    exit 1
fi

size_kb() {
    if [ -e "$1" ]; then
        du -sk "$1" 2>/dev/null | awk '{ print $1 }'
    else
        echo 0
    fi
}

remove_path() {
    local path="$1"
    [ -e "$path" ] || return 0
    local kb
    kb="$(size_kb "$path")"
    case "$kb" in
        ''|*[!0-9]*) kb=0 ;;
    esac
    TOTAL_KB=$((TOTAL_KB + kb))
    if [ "$DRY_RUN" -eq 1 ]; then
        printf 'would remove %s (%s MB)\n' "$path" "$((kb / 1024))"
    else
        printf 'removing %s (%s MB)\n' "$path" "$((kb / 1024))"
        rm -rf -- "$path"
    fi
}

remove_old_files() {
    local dir="$1"
    local days="$2"
    [ -d "$dir" ] || return 0
    while IFS= read -r -d '' file; do
        remove_path "$file"
    done < <(find "$dir" -type f \( -name '*.tar.gz' -o -name '*.zip' \) \
        -mtime "+$days" -print0 2>/dev/null)
}

printf 'Cortex disk cleanup in %s\n' "$ROOT"

remove_path "$ROOT/target/debug/build"
remove_path "$ROOT/target/debug/incremental"
remove_path "$ROOT/target/tmp"
remove_path "$ROOT/fuzz/target"
remove_path "$ROOT/ide/node_modules/.vite"
remove_old_files "$ROOT/dist" "$OLDER_THAN"

if [ "$AGGRESSIVE" -eq 1 ]; then
    remove_path "$ROOT/target"
    while IFS= read -r -d '' dir; do
        remove_path "$dir"
    done < <(find /tmp -maxdepth 1 -type d -name 'cortex-*' \
        -mtime +1 -print0 2>/dev/null)
fi

if [ "$DRY_RUN" -eq 1 ]; then
    printf 'dry run: about %s MB would be freed\n' "$((TOTAL_KB / 1024))"
else
    printf 'freed about %s MB\n' "$((TOTAL_KB / 1024))"
fi
