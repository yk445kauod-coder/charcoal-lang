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

# Negative-check hook: `CHECK_AI_COVERAGE_REQUIRE=name` adds a name to the
# required list, so CI or a reviewer can prove the gate fails for an untested
# native without editing the script.
if [ -n "${CHECK_AI_COVERAGE_REQUIRE:-}" ]; then
  natives="$(printf '%s\n%s\n' "$natives" "$CHECK_AI_COVERAGE_REQUIRE" | sort -u)"
fi

if [ -z "$natives" ]; then
  echo "check-ai-coverage: no AI natives found; the registration pattern changed" >&2
  exit 1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Comments must not count as coverage: a native named only in a comment is not
# exercised. Rust block and line comments are stripped, plus `#` comments in
# .cortex sources and behavior tables.
strip_comments() {
  case "$1" in
    *.rs) perl -0777 -pe 's{/\*.*?\*/}{}gs; s{//[^\n]*}{}g' "$1" ;;
    *) perl -pe 's/#.*$//' "$1" ;;
  esac
}

: > "$tmp/corpus.txt"
while IFS= read -r -d '' file; do
  strip_comments "$file"
done < <(find crates -type f -path '*/tests/*' \( -name '*.rs' -o -name '*.cortex' \) -print0) >> "$tmp/corpus.txt"
while IFS= read -r -d '' file; do
  strip_comments "$file"
done < <(find tests -type f \( -name '*.rs' -o -name '*.cortex' \) -print0 2>/dev/null) >> "$tmp/corpus.txt"
for table in packages/behavior*.tsv; do
  [ -f "$table" ] && strip_comments "$table" >> "$tmp/corpus.txt"
done

# Only the test module of each source file counts, not the implementation.
while IFS= read -r file; do
  awk 'FNR == 1 { keep = 0 } /#\[cfg\(test\)\]/ { keep = 1 } keep' "$file" |
    strip_comments /dev/stdin
done < <(find crates -path '*/src/*' -name '*.rs') >> "$tmp/corpus.txt"

corpus_has() {
  grep -qwF -- "$1" "$tmp/corpus.txt"
}

# Self-test: a name that only appears in a comment must not count as covered,
# while the same name in code must.
printf '// tensor_matmul\n/* nn_linear */\n' > "$tmp/comment.rs"
printf 'tensor_matmul(a, b);\n' > "$tmp/code.rs"
if strip_comments "$tmp/comment.rs" | grep -qwF -- tensor_matmul; then
  echo "check-ai-coverage: self-test failed; comment-only mentions still count" >&2
  exit 1
fi
if ! strip_comments "$tmp/code.rs" | grep -qwF -- tensor_matmul; then
  echo "check-ai-coverage: self-test failed; code mentions were stripped" >&2
  exit 1
fi

missing=0
while IFS= read -r name; do
  if ! corpus_has "$name"; then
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
