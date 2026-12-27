#!/usr/bin/env bash
# All checks that continuous integration runs. Run it locally before a commit:
#   scripts/ci.sh
# The checks run on Linux and need the wasm32-unknown-unknown target,
# cargo-deny (`cargo install --locked cargo-deny`) and wasm-bindgen-cli at
# the version in Cargo.lock (see scripts/web-build.sh).
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

# Crates that must also build for browsers (docs/BRIEF.md, Web browser support).
# Each is checked as soon as it exists.
WASM_CRATES=(assets scene render physics audio runtime brush)

step() { printf '\n== %s\n' "$*"; }

step "formatting"
cargo fmt --all --check

step "lints"
cargo clippy --workspace --all-targets --locked -- -D warnings

step "tests"
cargo test --workspace --locked

step "documentation"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked --quiet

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

step "all checks passed"
