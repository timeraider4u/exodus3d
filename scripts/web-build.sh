#!/usr/bin/env bash
# Builds the arena game for browsers into target/web/arena:
#   scripts/web-build.sh
# Then serve that folder over HTTP and open it, for example:
#   python3 -m http.server --directory target/web/arena 8000
#   (http://localhost:8000, or http://localhost:8000/?backend=webgl2)
# Needs the wasm32-unknown-unknown target and wasm-bindgen-cli at the
# version in Cargo.lock (`cargo install --locked wasm-bindgen-cli --version X`).
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.."

OUT=target/web/arena
WASM=target/wasm32-unknown-unknown/release/arena.wasm

# wasm-bindgen's tool must match the library exactly.
want=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
have=$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)
if [[ "$have" != "$want" ]]; then
    echo "wasm-bindgen-cli $want is needed (found: ${have:-none}):" >&2
    echo "  cargo install --locked wasm-bindgen-cli --version $want" >&2
    exit 1
fi

cargo build -p arena --bin arena --target wasm32-unknown-unknown --release --locked

rm -rf "$OUT"
mkdir -p "$OUT/assets"
wasm-bindgen --target web --no-typescript --out-dir "$OUT" "$WASM"
cp examples/arena/web/index.html "$OUT/"
# The folder name is arena::names::WEB_ASSET_URL.
cp examples/arena/assets/*.glb examples/arena/assets/*.wav "$OUT/assets/"

echo "built $OUT:"
du -b "$OUT"/arena_bg.wasm "$OUT"/arena.js
du -sb "$OUT"
