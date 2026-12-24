#!/usr/bin/env bash
# Converts the original sample files with the release build of `migrate`,
# for the migration results in docs/METRICS.md. The samples are never
# changed and never enter the repository.
#   scripts/sample-run.sh [samples folder] [output folder]
# Defaults: ~/engine-handoff/samples and a new temporary folder.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

samples=${1:-$HOME/engine-handoff/samples}
out=${2:-$(mktemp -d -t migrate-samples-XXXXXX)}
if [[ ! -d $samples ]]; then
    echo "no samples folder at $samples" >&2
    exit 1
fi

cargo build --release --locked --quiet -p migrate
mkdir -p "$out"
echo "== textures: $samples -> $out/textures"
status=0
target/release/migrate textures "$samples" -o "$out/textures" >"$out/textures-report.txt" || status=$?
sed -n '/^| Format/,$p' "$out/textures-report.txt"
echo
echo "== levels: $samples -> $out/levels"
target/release/migrate levels "$samples" -o "$out/levels" >"$out/levels-report.txt" || status=$?
sed -n '/^| Format/,/^$/p' "$out/levels-report.txt"
echo "Full reports: $out/textures-report.txt, $out/levels-report.txt"
exit "$status"
