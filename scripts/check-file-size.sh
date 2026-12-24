#!/usr/bin/env bash
# Lists Rust files with more than 400 lines of code (blank lines and
# comment lines not counted). 400 is a should-have convention, not a hard
# limit: the script warns but does not fail. Split a file that grows past
# it into smaller modules where that keeps related code together.
#   scripts/check-file-size.sh [limit]
set -euo pipefail

cd "$(dirname "$0")/.."
LIMIT="${1:-400}"

found=0
while IFS= read -r -d '' file; do
    lines=$(awk '
        /^[[:space:]]*$/ { next }
        /^[[:space:]]*\/\// { next }
        { n++ }
        END { print n + 0 }
    ' "$file")
    if (( lines > LIMIT )); then
        printf 'warning: %s has %d lines of code (convention: at most %d)\n' "$file" "$lines" "$LIMIT"
        found=$((found + 1))
    fi
done < <(git ls-files -z -- '*.rs')

if (( found == 0 )); then
    echo "every Rust file has at most $LIMIT lines of code"
fi
