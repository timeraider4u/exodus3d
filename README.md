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

![The example game in examples/arena: a brick hall with pillars, a metal dais, a glowing crystal and a striped sliding door](docs/images/arena.png)

*The example game (`examples/arena`), stage 1. Every texture, model and sound in it is made by its
own code.* **[Play it in your browser](https://timeraider4u.github.io/exodus3d/)** (Firefox or
Chrome; click into the page for mouse look and sound), or on Linux with
`cargo run --release -p arena`.

## Status

Work in progress. Milestones 1 to 6 of 8 are done: old textures, levels and actors convert to the
new formats, the engine runs converted levels, and the example game's first stage plays on Linux
and in browsers. The level editor and the other tools are still to come; the
[milestones](docs/BRIEF.md#milestones) list what is planned, and [metrics](docs/METRICS.md) show
how large the new code is next to the old.

## Documentation

- [Building](docs/BUILDING.md): on Linux, for browsers, and the checks of continuous integration.
- [Tools](docs/TOOLS.md): `migrate` and its commands, the example programs and the scripts.
- [Contributing](docs/CONTRIBUTING.md): the parts of the workspace and the rules every change follows.
- [Metrics](docs/METRICS.md): the size of the new code next to the old.

## Clean-room rewrite

The file formats were described by a separate earlier work session that studied the old code and
sample files, and wrote the documents in [`docs/spec/`](docs/spec). This repository is written only
from those documents and from observing sample files, never from Genesis3D source code. The
process is recorded in [`docs/spec/PROVENANCE.md`](docs/spec/PROVENANCE.md) and
[`docs/PROVENANCE.md`](docs/PROVENANCE.md). It gives a documented independent rewrite, not a legal
guarantee: the AI model used for the work may have seen the public Genesis3D source during
training.

## Licence

[MIT](LICENSE).
