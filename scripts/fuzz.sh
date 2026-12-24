#!/usr/bin/env bash
# Runs every fuzz target for a while (default 60 seconds each):
#   scripts/fuzz.sh [seconds]
# Needs nightly Rust and cargo-fuzz:
#   rustup toolchain install nightly && cargo install --locked cargo-fuzz
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."
seconds=${1:-60}

for target in $(cargo +nightly fuzz list); do
    echo "== $target ($seconds s)"
    cargo +nightly fuzz run "$target" -- \
        -max_total_time="$seconds" -dict=fuzz/signatures.dict -max_len=65536 -rss_limit_mb=1024
done
