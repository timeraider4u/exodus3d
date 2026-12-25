#!/usr/bin/env bash
# Lists tracked text files with more than 400 lines, counting every line:
# code, comments, blank lines and tests. GitHub's pull-request view folds
# longer files, and reviewers should not need extra clicks to see a whole
# file. Split a file that grows past the limit into smaller modules where
# that keeps related code together.
#
# Not checked: Cargo.lock files (generated) and docs/spec/ (session 1's hand-off
# documents, kept as delivered).
#
# 400 is a should-have convention, not a hard limit: the script warns but
# does not fail.
#   scripts/check-file-size.sh [limit]
set -euo pipefail

cd "$(dirname "$0")/.."
LIMIT="${1:-400}"

found=0
while IFS= read -r -d '' file; do
    [[ -f "$file" ]] || continue
    # Text files only: grep -I treats binary files as not matching.
    grep -Iq . "$file" || continue
    lines=$(wc -l <"$file")
    if (( lines > LIMIT )); then
        printf 'warning: %s has %d lines (convention: at most %d)\n' "$file" "$lines" "$LIMIT"
        found=$((found + 1))
    fi
done < <(git ls-files -z -- . ':(exclude,glob)**/Cargo.lock' ':(exclude)docs/spec/')

if (( found == 0 )); then
    echo "every file has at most $LIMIT lines"
fi
