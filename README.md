# exodus3d

[![CI](https://github.com/timeraider4u/exodus3d/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/timeraider4u/exodus3d/actions/workflows/ci.yml?query=branch%3Amain)
[![Coverage](https://codecov.io/gh/timeraider4u/exodus3d/branch/main/graph/badge.svg)](https://codecov.io/gh/timeraider4u/exodus3d)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)
[![Rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange)](https://www.rust-lang.org)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success)](https://github.com/rust-secure-code/safety-dance)

A game engine in Rust that carries on the Genesis3D 1.x way of working: brush-based levels, a
level editor with the familiar workflows, and actors with skeletal motions. It uses modern crates
and standard file formats (PNG, glTF 2.0 and Valve 220 `.map`), and runs on Linux and in web
browsers.

exodus3d is an independent project. It is not affiliated with Genesis3D, with the current
[Genesis3D 3.x](https://genesis3d.com/licensing.html) engine, or with their authors. It contains no
Genesis3D code: see [Clean-room rewrite](#clean-room-rewrite).

## Status

Early work. Milestone 1 of 8 is in place: the workspace, its checks and the metrics. Nothing can be
converted or played yet. The plan is in [`docs/BRIEF.md`](docs/BRIEF.md).

| Part | What it does | State |
|---|---|---|
| `crates/legacy-formats` | Reads old game files into plain Rust data | Bounds-checked byte reader |
| `crates/migrate` | Command-line converter from old files to the new formats | Command line only |
| `crates/assets` | The one asynchronous interface for loading assets, from disk, the web or memory | Usable |

The engine crates (`scene`, `render`, `physics`, `audio`, `runtime`, `brush`), the editor and the
example game in `examples/arena` follow in later milestones.

## Building

You need Rust 1.100 or newer (from [rustup](https://rustup.rs)) on Linux.

```sh
cargo build --workspace
cargo test --workspace
cargo run -p migrate -- --help
```

To run every check that continuous integration runs:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked cargo-deny
scripts/ci.sh
```

## Rules for contributors

- Engine crates never open files: they load everything through `assets`.
- Only `migrate` may depend on `legacy-formats`. The engine never reads old formats.
- `unsafe` code is not allowed.
- Old game files are untrusted input. Parsers check every length and offset and never panic.
- Original game files are never committed. Tests use small files the project generates itself.

## Clean-room rewrite

The file formats were described by a separate earlier work session that studied the old code and
sample files, and wrote the documents in [`docs/spec/`](docs/spec). This repository is written only
from those documents and from observing sample files, never from Genesis3D source code. Each format
fact in the code cites a spec section or an entry in [`docs/FORMAT_NOTES.md`](docs/FORMAT_NOTES.md).

The process is recorded in [`docs/spec/PROVENANCE.md`](docs/spec/PROVENANCE.md) and
[`docs/PROVENANCE.md`](docs/PROVENANCE.md). It gives a documented independent rewrite, not a legal
guarantee: the AI model used for the work may have seen the public Genesis3D source during
training.

## Licence

[MIT](LICENSE).
