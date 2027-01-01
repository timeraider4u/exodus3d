#!/usr/bin/env bash
# All checks that continuous integration runs. Run it locally before a commit:
#   scripts/ci.sh              every check
#   scripts/ci.sh GROUP...     only these groups, in this order
# The groups are the jobs of .github/workflows/ci.yml:
#   quick    formatting, file sizes, dependency rules, licences (no build)
#   native   lints, tests and documentation for Linux
#   browser  the crates and the example game for wasm32-unknown-unknown
# The checks run on Linux and need the wasm32-unknown-unknown target,
# cargo-deny (`cargo install --locked cargo-deny`) and wasm-bindgen-cli at
# the version in Cargo.lock (see scripts/web-build.sh).
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

# Crates that must also build for browsers (docs/CONTRIBUTING.md, Rules).
# Each is checked as soon as it exists.
WASM_CRATES=(assets scene render physics audio runtime brush)

GROUPS_ALL=(quick native browser)

step() { printf '\n== %s\n' "$*"; }

quick() {
    step "formatting"
    cargo fmt --all --check

    step "file sizes (at most 400 lines a file)"
    scripts/check-file-size.sh

    step "dependency rules"
    scripts/check-deps.sh

    step "licences, advisories and sources"
    if command -v cargo-deny >/dev/null; then
        cargo deny --locked check
    else
        echo "cargo-deny is not installed: run 'cargo install --locked cargo-deny'" >&2
        exit 1
    fi
}

native() {
    step "lints"
    cargo clippy --workspace --all-targets --locked -- -D warnings

    step "tests"
    cargo test --workspace --locked

    step "documentation"
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked --quiet
}

browser() {
    step "browser build (wasm32-unknown-unknown)"
    for crate in "${WASM_CRATES[@]}"; do
        if [[ -d "crates/$crate" ]]; then
            echo "-- $crate"
            cargo clippy -p "$crate" --target wasm32-unknown-unknown --locked -- -D warnings
        fi
    done

    step "the example game for browsers"
    cargo clippy -p arena --target wasm32-unknown-unknown --locked -- -D warnings
    scripts/web-build.sh
}

if [[ $# -eq 0 ]]; then
    set -- "${GROUPS_ALL[@]}"
fi
for group in "$@"; do
    case "$group" in
        quick | native | browser) ;;
        *)
            echo "unknown group '$group'; the groups are: ${GROUPS_ALL[*]}" >&2
            exit 2
            ;;
    esac
done
for group in "$@"; do
    "$group"
done

step "all checks passed"
