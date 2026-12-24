#!/usr/bin/env bash
# Fails when an exported AI native (tensor_*, nn_*, training helpers) has no
# reference in a test source, conformance fixture or behavior table.
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# Any native implemented in the tensor, nn or training modules. `-0777` reads
# the whole file so rustfmt-wrapped multi-line entries are still found.
natives="$(
  perl -0777 -ne 'while (/\(\s*"([a-z0-9_]+)",\s*\d+,\s*\d+,\s*(?:tensor|nn|training)::/g) { print "$1\n" }' \
    crates/cortex-std/src/lib.rs | sort -u
)"

if [ -z "$natives" ]; then
  echo "check-ai-coverage: no AI natives found; the registration pattern changed" >&2
  exit 1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

find crates -type f -path '*/tests/*' \( -name '*.rs' -o -name '*.cortex' \) -print0 |
  xargs -0 -r cat > "$tmp/corpus.txt"
find tests -type f \( -name '*.rs' -o -name '*.cortex' \) -print0 2>/dev/null |
  xargs -0 -r cat >> "$tmp/corpus.txt"
cat packages/behavior*.tsv >> "$tmp/corpus.txt" 2>/dev/null || true

# Only the test module of each source file counts, not the implementation.
while IFS= read -r file; do
  awk 'FNR == 1 { keep = 0 } /#\[cfg\(test\)\]/ { keep = 1 } keep' "$file"
done < <(find crates -path '*/src/*' -name '*.rs') >> "$tmp/corpus.txt"

missing=0
while IFS= read -r name; do
  if ! grep -qwF -- "$name" "$tmp/corpus.txt"; then
    echo "  missing test: $name" >&2
    missing=$((missing + 1))
  fi
done <<< "$natives"

total="$(printf '%s\n' "$natives" | wc -l)"
if [ "$missing" -ne 0 ]; then
  echo "check-ai-coverage: $missing of $total AI natives have no test reference" >&2
  exit 1
fi
echo "check-ai-coverage: $total AI natives covered"
