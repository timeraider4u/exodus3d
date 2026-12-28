#!/usr/bin/env bash
# Prints the figures for docs/METRICS.md that can be counted automatically,
# as Markdown. Run it from a clean checkout of the commit being measured:
#   scripts/metrics.sh > /tmp/metrics.md
# Needs cloc (session 1 used 1.98), cargo and python3.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

# Groups as in docs/BRIEF.md, Metrics. A crate that does not exist yet is skipped.
ENGINE=(assets scene render physics audio runtime brush)
MIGRATION=(legacy-formats migrate)
EDITOR=(editor)
OTHER_TOOLS=()
GAME_DIRS=(examples/arena)

# Never counted: build output, Git data and generated files.
EXCLUDE_DIRS="target,.git"
EXCLUDE_FILES="Cargo.lock"

commit=$(git rev-parse --short HEAD)
dirty=$(git status --porcelain --untracked-files=no | grep -q . && echo " (with uncommitted changes)" || true)

echo "Measured on $(date -u +%Y-%m-%d) at commit \`$commit\`$dirty with $(cloc --version | sed 's/^/cloc /'), $(cargo --version | cut -d' ' -f1-2)."
echo

# cloc CSV rows: files,language,blank,comment,code
rust_row() { # paths... -> "files code comment blank" for Rust only
    local out
    out=$(cloc --quiet --csv --include-lang=Rust --exclude-dir="$EXCLUDE_DIRS" "$@" 2>/dev/null | awk -F, '$2=="Rust"{print $1, $5, $4, $3}')
    echo "${out:-0 0 0 0}"
}
row() { # label paths...
    local label=$1; shift
    local paths=()
    for p in "$@"; do [[ -e $p ]] && paths+=("$p"); done
    if ((${#paths[@]} == 0)); then
        echo "| $label | — | — | — | — |"
    else
        read -r f c m b < <(rust_row "${paths[@]}")
        echo "| $label | $f | $c | $m | $b |"
    fi
}
crate_dirs() { for c in "$@"; do echo "crates/$c"; done; }

echo "## Rust code"
echo
echo "| Part | \`.rs\` files | Code | Comment | Blank |"
echo "|---|---|---|---|---|"
for dir in crates/*/; do
    row "\`$(basename "$dir")\`" "$dir"
done
for dir in "${GAME_DIRS[@]}"; do [[ -d $dir ]] && row "\`$dir\`" "$dir"; done
row "**All Rust**" crates examples
echo
echo "| Group | \`.rs\` files | Code | Comment | Blank |"
echo "|---|---|---|---|---|"
mapfile -t engine < <(crate_dirs "${ENGINE[@]}")
mapfile -t migration < <(crate_dirs "${MIGRATION[@]}")
mapfile -t editor < <(crate_dirs "${EDITOR[@]}")
row "Engine" "${engine[@]}"
row "Migration tools" "${migration[@]}"
row "Editor" "${editor[@]}"
if ((${#OTHER_TOOLS[@]})); then
    mapfile -t other < <(crate_dirs "${OTHER_TOOLS[@]}")
    row "Other tools" "${other[@]}"
else
    row "Other tools"
fi
row "Example game" "${GAME_DIRS[@]}"
echo

# Source roots that exist at this commit.
roots=()
for r in crates examples; do [[ -d $r ]] && roots+=("$r"); done

echo "## Tests"
echo
test_dirs=$(find "${roots[@]}" -type d -name tests -not -path '*/target/*' | sort)
if [[ -n $test_dirs ]]; then
    read -r f c m b < <(rust_row $test_dirs)
else
    f=0 c=0 m=0 b=0
fi
tests=$(grep -rE --include='*.rs' '^\s*#\[(test|tokio::test|wasm_bindgen_test)\]' "${roots[@]}" | wc -l)
inline=$(grep -rlE --include='*.rs' '^\s*#\[cfg\(test\)\]' "${roots[@]}" | wc -l)
echo "- Test functions: $tests"
echo "- Separate test files (\`tests/\` folders): $f files, $c code / $m comment / $b blank lines"
echo "- Source files that also hold inline test modules (\`#[cfg(test)]\`): $inline. Their test lines are counted with the code above, because cloc cannot separate them."
echo

echo "## All files except build output and Cargo.lock"
echo
echo "| Language | Files | Code | Comment | Blank |"
echo "|---|---|---|---|---|"
cloc --quiet --csv --exclude-dir="$EXCLUDE_DIRS" --not-match-f="^($EXCLUDE_FILES)\$" . 2>/dev/null \
    | awk -F, 'NR>1 && $2!="" && $2!="SUM" {printf "| %s | %s | %s | %s | %s |\n", $2, $1, $5, $4, $3} $2=="SUM" {sum=sprintf("| **All** | %s | %s | %s | %s |", $1, $5, $4, $3)} END {print sum}'
echo

echo "## Dependencies"
echo
meta_file=$(mktemp)
trap 'rm -f "$meta_file"' EXIT
cargo metadata --format-version 1 --locked >"$meta_file"
python3 - "$meta_file" <<'PY'
import json, sys
meta = json.load(open(sys.argv[1]))
members = set(meta["workspace_members"])
pkgs = {p["id"]: p for p in meta["packages"]}
member_names = {pkgs[m]["name"] for m in members}
direct = {k: set() for k in ("normal", "build", "dev")}
for m in members:
    for d in pkgs[m]["dependencies"]:
        if d["name"] in member_names:
            continue
        direct[d["kind"] or "normal"].add(d["name"])
all_direct = set().union(*direct.values())
total = {n["id"] for n in meta["resolve"]["nodes"]} - members
print(f"- Direct external dependencies: {len(all_direct)} "
      f"({len(direct['normal'])} normal, {len(direct['build'])} build, {len(direct['dev'])} dev-only): "
      + ", ".join(f"`{n}`" for n in sorted(all_direct)))
print(f"- Total external packages in Cargo.lock's resolve, all platforms and kinds: {len(total)}")
PY
for target in x86_64-unknown-linux-gnu wasm32-unknown-unknown; do
    n=$(cargo tree --workspace --locked --target "$target" --edges normal,build --prefix none --format '{p}' 2>/dev/null \
        | awk '{print $1}' | sort -u | grep -vxF -f <(cargo metadata --format-version 1 --no-deps --locked | python3 -c 'import json,sys;[print(p["name"]) for p in json.load(sys.stdin)["packages"]]') | wc -l)
    echo "- Packages built for \`$target\` (normal and build dependencies): $n"
done
echo

echo "## Unsafe code"
echo
unsafe=$({ grep -rnE --include='*.rs' '\bunsafe\b' "${roots[@]}" || true; } | { grep -vE '^\S+:[0-9]+:\s*//' || true; } | { grep -v 'unsafe_code' || true; } | wc -l)
echo "- Lines using \`unsafe\` in workspace code: $unsafe (the workspace sets \`unsafe_code = \"forbid\"\`)"
echo

echo "## Release programs"
echo
cargo build --workspace --release --locked --quiet
bins=$(cargo metadata --format-version 1 --no-deps --locked | python3 -c 'import json,sys
for p in json.load(sys.stdin)["packages"]:
    for t in p["targets"]:
        if "bin" in t["kind"]: print(t["name"])')
echo "| Program | Size (bytes) |"
echo "|---|---|"
for b in $bins; do
    echo "| \`$b\` | $(stat -c %s "target/release/$b") |"
done
echo

# The browser download is everything scripts/web-build.sh puts in the page's
# folder. Servers usually compress it, so the gzip size is given too.
WEB_OUT=target/web/arena
echo "## Browser download"
echo
scripts/web-build.sh >/dev/null
echo "Folder \`$WEB_OUT\`, as built by \`scripts/web-build.sh\` (no \`wasm-opt\`):"
echo
echo "| File | Size (bytes) | With \`gzip -9\` (bytes) |"
echo "|---|---|---|"
raw_sum=0 gz_sum=0
while IFS= read -r f; do
    raw=$(stat -c %s "$f")
    gz=$(gzip -9 -c "$f" | wc -c)
    raw_sum=$((raw_sum + raw)) gz_sum=$((gz_sum + gz))
    echo "| \`${f#"$WEB_OUT"/}\` | $raw | $gz |"
done < <(find "$WEB_OUT" -type f | sort)
echo "| **All** | **$raw_sum** | **$gz_sum** |"
