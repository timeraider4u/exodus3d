# Building

## On Linux

You need Rust 1.100 or newer (from [rustup](https://rustup.rs)) and the ALSA headers for sound
output (`sudo apt install libasound2-dev` on Linux Mint and Ubuntu).

```sh
cargo build --workspace
cargo test --workspace
cargo run --release -p arena        # the example game
```

The command-line tools and example programs, with their arguments, are in [TOOLS.md](TOOLS.md).

## In a web browser

The example game runs in Firefox and Chrome, with WebGPU or WebGL2. Build it into
`target/web/arena` and serve that folder over HTTP:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130   # the version in Cargo.lock
scripts/web-build.sh
python3 -m http.server --directory target/web/arena 8000
```

Then open <http://localhost:8000>. Click into the page for mouse look and sound; Escape frees the
mouse. The game uses WebGPU where the browser has it and WebGL2 elsewhere;
<http://localhost:8000/?backend=webgl2> or `?backend=webgpu` keeps to one, and the overlay shows
which runs (`webgpu` or `gl`).

`.github/workflows/pages.yml` publishes the same build from `main` to
<https://timeraider4u.github.io/exodus3d/>.

## The checks of continuous integration

To run every check that continuous integration runs:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked cargo-deny
cargo install --locked wasm-bindgen-cli --version 0.2.130
scripts/ci.sh
```

Continuous integration runs the checks in three groups side by side; `scripts/ci.sh quick`,
`scripts/ci.sh native` or `scripts/ci.sh browser` runs one of them.

The parsers also have fuzz targets, which need nightly Rust and cargo-fuzz:

```sh
rustup toolchain install nightly && cargo install --locked cargo-fuzz
scripts/fuzz.sh [seconds per target]
```
