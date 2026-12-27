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
own code.*
**[Play it in your browser](https://timeraider4u.github.io/exodus3d/)** (Firefox or Chrome; click
into the page for mouse look and sound). It is published from `main` by
`.github/workflows/pages.yml`.

## Status

Early work. Milestones 1 to 5 of 8 are in place: the workspace, and the conversion of old
textures to PNG, of compiled levels and actors to glTF, and of editable levels to `.map`. Nothing can be played yet. The plan is in [`docs/BRIEF.md`](docs/BRIEF.md).

| Part | What it does | State |
|---|---|---|
| `crates/legacy-formats` | Reads old game files into plain Rust data | Textures, compiled and editable levels, actors, motions |
| `crates/migrate` | Command-line converter from old files to the new formats | `migrate textures`, `migrate levels`, `migrate actors`, `migrate maps` |
| `crates/assets` | The one asynchronous interface for loading assets, from disk, the web or memory | Usable |
| `crates/scene` | Engine-side scene data from `.glb` files: meshes, materials, lights, skins, animations, poses, and level models and entities with typed fields | Usable; `cargo run -p scene --example inspect -- <folder> <file.glb>` prints what it reads |
| `crates/render` | The renderer on wgpu, within WebGL2 limits: textured meshes, point lights, skinned actors, transparency, fog, a 2D overlay with bitmap-font text | Usable; `cargo run -p render --example snapshot -- <folder> <level.glb> [actor.glb] <out>` renders a level to PNG files |
| `crates/physics` | Collision on rapier3d: box sweeps and ray tests against a level, doors and lifts at their current place, actor boxes, and a walking character that slides along walls, climbs steps and rides lifts | Usable; `cargo run --release -p physics --example walkcheck -- <folder> <level.glb>` walks a character through a level and reports |
| `crates/audio` | Sound on kira: `.wav` files decoded into memory, played once or looping with volume, pan and rate, many at once under a master volume and mute, and a helper that sets volume, pan and rate from where a sound is | Usable; `cargo run --release -p audio --example soundcheck -- <folder> [file.wav]` decodes every sound in a folder and plays one |
| `crates/runtime` | Window, game loop and input on winit: a fixed update step, keyboard and mouse, mouse look with a captured pointer, loading while the game runs, and frame statistics; the same code runs in browsers | Usable; `cargo run --release -p runtime --example flythrough -- <folder> <level.glb>` flies through a level in a window |
| `examples/walk` | Walks through a converted level with collision; doors and lifts open as the player comes near; an actor plays its motions; an optional sound plays where a door starts to move | `cargo run --release -p walk -- <folder> <level.glb> [actor.glb] [sound.wav]` |
| `examples/arena` | The example game, stage 1: a test level with a sliding door, a lift that rides both ways and can be called, eight crystals to collect, sounds and a timer. It loads its files from `examples/arena/assets`, which its `make-assets` program makes by code; they are listed in `examples/arena/ASSETS.md`. It also runs in browsers | `cargo run --release -p arena`; in a browser, see [Building](#building); after changing the assets' code, `cargo run -p arena --bin make-assets` |

The other engine crate (`brush`), the editor and the
example game in `examples/arena` follow in later milestones.

## Building

You need Rust 1.100 or newer (from [rustup](https://rustup.rs)) on Linux, and the ALSA
headers for sound output (`sudo apt install libasound2-dev` on Linux Mint and Ubuntu).

```sh
cargo build --workspace
cargo test --workspace
cargo run -p migrate -- --help
```

To convert old textures and images to PNG, a single file or a whole folder:

```sh
cargo run --release -p migrate -- textures path/to/old/files -o converted
```

It reads texture libraries (`.txl`), native bitmaps, `.bmp` files, and the old editor's `EEGC`,
`WAD2`, `.gfx` and `.pal` files. An `A_NAME.bmp` beside `NAME.bmp` becomes that image's alpha
channel. The original files are never changed, and the report lists every image, with anything that
was dropped or approximated.

To convert compiled levels (`.bsp`) to glTF 2.0 binary files (`.glb`):

```sh
cargo run --release -p migrate -- levels path/to/levels -o converted
```

Each level becomes one `.glb` with its geometry and textures, its lights as `KHR_lights_punctual`
point lights, every entity as a node with its key/value pairs in `extras`, and the motions of doors
and lifts as animations. One old unit becomes one centimetre (`--scale` changes this). The baked
lightmaps are not carried over: the new engine rebuilds lighting from the lights.

To convert actors (`.act`, animated characters and items) to `.glb`:

```sh
cargo run --release -p migrate -- actors path/to/actors -o converted
```

Each actor becomes one `.glb` with a skeleton (one node per bone), the body as a skinned mesh with
its textures, and every motion as a named animation. Motion curves are sampled at 30 frames per
second, so Blender and other tools play them as spec 5.10 describes. Actors keep the
coordinates of their files, in which characters stand along +Z (see `docs/SPEC_QUESTIONS.md`
Q-002).

To convert editable levels (`.3dt`, the old editor's files) to Valve 220 `.map` files, which
TrenchBroom and other map editors open:

```sh
cargo run --release -p migrate -- maps path/to/levels -o converted
```

Subtract and hollow brushes are carried out, since a `.map` has neither, and every face keeps its
texture alignment. Levels are turned to stand along +Z as map editors expect, without mirroring.
Each `.map` gets a side file, `.extras.json`, with what a `.map` cannot hold: face and brush
properties (sky, light, transparency, detail and so on), model motions, groups and compiler
settings.

To open a converted level in TrenchBroom:

1. Copy `tools/trenchbroom/Exodus3D` into TrenchBroom's `games` folder (on Linux
   `~/.TrenchBroom/games`).
2. Convert the level's texture library into a `textures` folder:
   `migrate textures path/to/gedit.txl -o game/textures` gives `game/textures/gedit/*.png`.
3. In TrenchBroom's preferences, set the game path of Exodus3D to `game`, then open the `.map`.

To play the example game in a web browser (Firefox or Chrome, with WebGPU or WebGL2), build it
into `target/web/arena` and serve that folder over HTTP:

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

To run every check that continuous integration runs:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked cargo-deny
cargo install --locked wasm-bindgen-cli --version 0.2.130
scripts/ci.sh
```

## Rules for contributors

- Engine crates never open files: they load everything through `assets`.
- Only `migrate` may depend on `legacy-formats`. The engine never reads old formats.
- `unsafe` code is not allowed.
- Old game files are untrusted input. Parsers check every length and offset and never panic.
- Original game files are never committed. Tests use small files the project generates itself.
- A file has at most 400 lines in all, comments, blank lines and tests included, so that GitHub shows it whole in a pull request. `scripts/check-file-size.sh` (part of `scripts/ci.sh`) fails on longer files. Cargo.lock files and the hand-off documents in `docs/spec/` are not checked. A file that must stay longer goes into `scripts/file-size-allowlist.txt` with its reason.
- A function has at most 80 lines and 7 arguments (clippy's `too_many_lines` and `too_many_arguments`, set in `clippy.toml`). Group related arguments into a struct.
- No magic numbers: a number gets a named `const` with a doc comment when it is used in more than one place, or when its meaning is not obvious where it stands (a file-format version, a record size, a tuning value, a limit). Values that explain themselves may stay literal: `0`, `1`, `2` and `0.5` in arithmetic, array lengths such as `[f32; 3]`, three corners per triangle, four bytes per RGBA pixel, a field of a `Default` impl whose name says what it is, and data in tests and in the test writers (`legacy-formats/src/writers`). Clippy cannot check this, so reviews do.
- Claude Code sessions in this repository run `scripts/claude-post-edit.sh` after each file edit (`.claude/settings.json`): it formats Rust files and reports files over 400 lines straight away.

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
