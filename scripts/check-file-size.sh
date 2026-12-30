#!/usr/bin/env bash
# Fails if a tracked text file has more than 400 lines, counting every
# line: code, comments, blank lines and tests. GitHub's pull-request view
# folds longer files, and reviewers should not need extra clicks to see a
# whole file. Split a file that grows past the limit into smaller modules
# where that keeps related code together.
#
# Not checked: Cargo.lock files (generated), docs/spec/ (session 1's
# hand-off documents, kept as delivered), and the project records that only
# grow and are read as one file: docs/PROVENANCE.md (the clean-room record),
# docs/FORMAT_NOTES.md, docs/METRICS.md and docs/CONTRIBUTING.md.
#
# A file that must stay longer goes into scripts/file-size-allowlist.txt,
# one path per line followed by "# " and the reason. Entries for files that
# are back within the limit are reported, so that they get removed.
#   scripts/check-file-size.sh [limit]
set -euo pipefail

cd "$(dirname "$0")/.."
LIMIT="${1:-400}"
ALLOWLIST=scripts/file-size-allowlist.txt

declare -A allowed=()
if [[ -f "$ALLOWLIST" ]]; then
    while IFS= read -r line; do
        path="${line%%#*}"
        path="${path%"${path##*[![:space:]]}"}"
        [[ -n "$path" ]] || continue
        if [[ "$line" != *"# "?* ]]; then
            echo "error: $ALLOWLIST: \"$path\" needs a reason after \"# \"" >&2
            exit 1
        fi
        allowed["$path"]=1
    done <"$ALLOWLIST"
fi

over=0
while IFS= read -r -d '' file; do
    [[ -f "$file" ]] || continue
    # Text files only: grep -I treats binary files as not matching.
    grep -Iq . "$file" || continue
    lines=$(wc -l <"$file")
    if (( lines > LIMIT )); then
        if [[ -n "${allowed[$file]:-}" ]]; then
            echo "allowed: $file has $lines lines (see $ALLOWLIST)"
        else
            echo "error: $file has $lines lines (at most $LIMIT); split it or list it in $ALLOWLIST" >&2
            over=$((over + 1))
        fi
    elif [[ -n "${allowed[$file]:-}" ]]; then
        echo "note: $file has $lines lines now; remove it from $ALLOWLIST"
    fi
done < <(git ls-files -z -- . ':(exclude,glob)**/Cargo.lock' ':(exclude)docs/spec/' \
    ':(exclude)docs/PROVENANCE.md' ':(exclude)docs/FORMAT_NOTES.md' \
    ':(exclude)docs/METRICS.md' ':(exclude)docs/CONTRIBUTING.md')

for path in "${!allowed[@]}"; do
    [[ -f "$path" ]] || echo "note: $path in $ALLOWLIST does not exist; remove it"
done

if (( over > 0 )); then
    exit 1
fi
echo "every file has at most $LIMIT lines, or is allowed to have more"
