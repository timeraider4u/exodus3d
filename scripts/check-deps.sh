#!/usr/bin/env bash
# Only `migrate` may depend on `legacy-formats` (docs/BRIEF.md, Architecture).
# Fails if any other workspace crate depends on it, directly or not.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

allowed="migrate"
dependents=$(cargo tree --workspace --locked --invert legacy-formats --edges normal,build,dev \
    --prefix none --format '{p}' 2>/dev/null | awk '{print $1}' | sort -u | grep -vx 'legacy-formats' || true)

bad=$(grep -vx "$allowed" <<<"$dependents" || true)
if [[ -n "$bad" ]]; then
    echo "only '$allowed' may depend on legacy-formats, but these do too:" >&2
    echo "$bad" >&2
    exit 1
fi
echo "legacy-formats is used only by: ${dependents:-nothing}"
