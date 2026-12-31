# Contributing

How to build and run the checks is in [BUILDING.md](BUILDING.md).

## Workspace

| Part | What it does |
|---|---|
| `crates/legacy-formats` | Reads old game files into plain Rust data |
| `crates/migrate` | Command-line converter from old files to the new formats |
| `crates/assets` | The one asynchronous interface for loading assets, from disk, the web or memory |
| `crates/scene` | Scene data from `.glb` files: meshes, materials, lights, skins, animations, and level entities |
| `crates/render` | The renderer on wgpu, within WebGL2 limits |
| `crates/physics` | Collision on rapier3d, and a walking character that climbs steps and rides lifts |
| `crates/audio` | Sound on kira, placed where it comes from |
| `crates/runtime` | Window, game loop and input on winit, the same on Linux and in browsers |
| `crates/brush` | Brush geometry and the level editor's files (Valve 220 `.map` with a JSON side file), and the level build: brushes to a playable scene, with a leak check |
| `crates/edit` | The level editor's command layer, with no window: a document changed only by undoable commands, which tests and scripts send as JSON |
| `crates/editor` | The level editor's window on egui and wgpu: four views of a level, turning mouse and keys into `edit` commands |
| `examples/walk` | Walks through a converted level with collision, doors, lifts and an actor |
| `examples/arena` | The example game |

## Rules

- Engine crates never open files: they load everything through `assets`.
- Only `migrate` may depend on `legacy-formats`. The engine never reads old formats.
- The engine crates (`assets`, `scene`, `render`, `physics`, `audio`, `runtime` and `brush`) also
  build for browsers (`wasm32-unknown-unknown`); `scripts/ci.sh` checks this.
- `unsafe` code is not allowed.
- Old game files are untrusted input. Parsers check every length and offset and never panic.
- Original game files are never committed. Tests use small files the project generates itself.
- Code is written only from the documents in [`spec/`](spec) and from observing sample files,
  never from Genesis3D source code. Each format fact in the code cites a spec section or an entry
  in [FORMAT_NOTES.md](FORMAT_NOTES.md). See [PROVENANCE.md](PROVENANCE.md).
- A file has at most 400 lines in all, comments, blank lines and tests included, so that GitHub
  shows it whole in a pull request. `scripts/check-file-size.sh` (part of `scripts/ci.sh`) fails
  on longer files. Cargo.lock files and the hand-off documents in `docs/spec/` are not checked. A
  file the limit does not apply to goes into `scripts/file-size-allowlist.txt` with its reason.
- A function has at most 80 lines and 7 arguments (clippy's `too_many_lines` and
  `too_many_arguments`, set in `clippy.toml`). Group related arguments into a struct.
- No magic numbers: a number gets a named `const` with a doc comment when it is used in more than
  one place, or when its meaning is not obvious where it stands (a file-format version, a record
  size, a tuning value, a limit). Values that explain themselves may stay literal: `0`, `1`, `2`
  and `0.5` in arithmetic, array lengths such as `[f32; 3]`, three corners per triangle, four
  bytes per RGBA pixel, a field of a `Default` impl whose name says what it is, and data in tests
  and in the test writers (`legacy-formats/src/writers`). Clippy cannot check this, so reviews do.
- Code that needs a window is tested in a real one. The runtime's window test opens a window and
  drives it with `xdotool`; without an X display or `xdotool` it is skipped. To run it without a
  desktop, install `xvfb` and `xdotool`, then
  `xvfb-run -a -s "-screen 0 640x480x24" cargo test -p runtime --test window`. Both CI jobs run
  their tests that way and set `RUNTIME_TESTS_REQUIRE_WINDOW`, so that it cannot be skipped there.

## Claude Code

Claude Code sessions in this repository run `scripts/claude-post-edit.sh` after each file edit
(`.claude/settings.json`): it formats Rust files and reports files over 400 lines straight away.
[`AGENTS.md`](../AGENTS.md) holds the notes for coding agents; [`CLAUDE.md`](../CLAUDE.md) imports it.
