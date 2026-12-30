# Session 2: Rust engine rewrite

22\. Dez. 2026

## Goal

Build a new game engine in Rust that carries on the Genesis3D 1.x way of working, using modern crates and file formats. The same repository holds one-time migration tools for old levels, actors and textures, plus new versions of the level editor and the other tools.

## Fixed requirements

- MIT licence for all code
- Must build and run on Linux Mint
- Modern standard file formats, with no DirectX or Windows-only dependencies
- Old formats are read only by the migration tools, never by the engine
- The editor keeps the existing workflows, and a small original example game shows the engine in use
- An own project name: the official [Genesis3D 3.x](https://genesis3d.com/licensing.html) is a different, unrelated MIT engine

## Clean-room rules

This session works only from the hand-off folder made by session 1.

- Never open, search for, clone or download Genesis3D 1.x source code, including forks, mirrors and the old tools (all RealityFactory repositories on GitHub).
- Don’t use [GBSPConverter](https://github.com/frankvollebregt/GBSPConverter). Its author consulted the old source, and no licence is stated.
- Don’t read session 1’s private files, or work around their permissions.
- Don’t read GTest’s source code either. What it needs from the engine is in ENGINE\_REQUIREMENTS.md. Don’t fill gaps in the spec from memory of the old code. Work them out from sample files, or ask.
- Write unanswered format questions to `SPEC_QUESTIONS.md`. The owner takes them to session 1.
- Note the origin of each format fact in the code: a spec section or a sample-file observation.
- If source code turns up in the hand-off folder, stop, don’t read it, and tell the owner.

This gives a documented independent rewrite, not a legal guarantee: the model may have seen the public source during training. Say so in `PROVENANCE.md`.

## Start check

- [ ] List the file names in the hand-off folder before opening any. Stop if there are source files
- [ ] `FORMAT_SPEC.md`, `EDITOR_WORKFLOWS.md`, `PROVENANCE.md` and `samples/`, plus ENGINE\_REQUIREMENTS.md and METRICS.md, are there
- [ ] The leak check in session 1 was completed
- [ ] `cargo` works and can download crates
- [ ] A GPU with Vulkan or OpenGL is available, or tests will use software rendering
- [ ] A desktop is available for trying the runtime and editor, since a remote shell alone can’t show them

## Specs in the repository

After the start check, copy the session 1 documents unchanged into `docs/spec/` and make them the first commit, before any code. The Git history then shows that the spec came first.

- **Check in:** `FORMAT_SPEC.md`, `EDITOR_WORKFLOWS.md`, `ENGINE_REQUIREMENTS.md`, `PROVENANCE.md`, and this session’s `SPEC_QUESTIONS.md` and `docs/BRIEF.md`. The working plan is kept outside the repository.
- **Never check in:** `samples/`, anything from `gtest-handoff/`, or any other original game file. Add these to `.gitignore`.
- Don’t edit the session 1 documents here. Corrections come from session 1 as a new version, in a commit of their own.
- Record this session’s own findings from sample files in `docs/FORMAT_NOTES.md`, not in the spec.
- Record this session’s own provenance details in `docs/PROVENANCE.md`, separate from the session 1 file.
- Before the first public push, the owner reads `docs/spec/` once more for copied code or private details.

## Architecture

One Cargo workspace of small crates with narrow interfaces. Neutral names are used until the project has its own.

| Crate | Job | Main dependencies |
| --- | --- | --- |
| `legacy-formats` | Parse old files into plain Rust data | none |
| `migrate` | Command-line converter | `clap`, `png`, `gltf-json` |
| `scene` | Engine-side scene, material and entity data | `glam`, `serde`, `gltf` |
| `render` | Renderer | `wgpu` |
| `physics` | Collision and character movement | `rapier3d` |
| `audio` | Sound | `kira` |
| `runtime` | Window, input, game loop | `winit` |
| `brush` | Brush geometry and level building | `glam` |
| `editor` | Level editor | `egui` |

Check current versions and licences before adding a crate. Only `migrate` may depend on `legacy-formats`.

**Target formats**

| Old content | New format |
| --- | --- |
| Textures | PNG |
| Compiled levels | glTF 2.0 (`.glb`), with entities in `extras` |
| Actors and motions | glTF 2.0 with skins and animations |
| Editable levels | Valve 220 `.map`, which TrenchBroom can also open |

## Deliverables

Migration tools come first: they are useful alone, and they supply test content for the engine and editor. The working plan, kept outside the repository, sets the order of the work.

- **Workspace.** Cargo workspace, MIT licence, `PROVENANCE.md`, and continuous integration on Linux.
   - Done when formatting, lints and tests pass on a clean checkout.
- **Textures.** Convert textures to PNG, including transparency.
   - Done when every sample converts or gives a clear error, and the images look right.
- **Compiled levels.** Convert to `.glb` with geometry, materials, lights and entities.
   - Done when the files pass the Khronos glTF validator and a GTest level looks right in Blender.
- **Actors.** Convert to `.glb` with skeleton, skin and motions.
   - Done when a GTest actor plays its motions correctly in Blender.
- **Editable levels.** Convert to `.map` with brushes, texture alignment and entities.
   - Done when a converted level opens in TrenchBroom with correct geometry.
- **Runtime.** Load a converted level, walk around with collision, and show an animated actor.
   - Done when a converted GTest level is playable on Linux Mint.
- **Level editor.** Provide the views, brush tools, texturing, entity editing, and build and preview steps from `EDITOR_WORKFLOWS.md`.
   - Done when a small level can be made from scratch and played without leaving the editor.
- **Actor and texture tools.** Provide preview, import and material editing for the new formats.
   - Done when each old tool’s workflow has a replacement, or a written reason why it doesn’t need one.

## Example game

The repository includes a small, original first-person arena game in `examples/arena`. It tests the engine in real use and serves as a starting point for new games. It fills the same role as GTest but is not a port of it.

It grows with the engine and tools:

| Once this is ready | The game can |
| --- | --- |
| Runtime | Walk through a simple test level, with doors, pickups and sound |
| Level editor | Run a full level built in the new editor, with one weapon, simple computer opponents, scoring and a menu |
| Actor and texture tools | Use characters and materials prepared with the new tools |

**Rules**

- Use only the engine’s public interface. If the game needs a workaround, improve the engine instead.
- Use `ENGINE_REQUIREMENTS.md` as a checklist, so the game covers what a GTest-like game needs.
- Copy nothing from GTest: no levels, characters, sounds, names or gameplay values.
- Use only self-made or CC0 assets, and list the origin of each in `examples/arena/ASSETS.md`.
- Keep it small and readable. Multiplayer is out of scope for the first version.

**Done when** a new user on Linux Mint can clone the repository, start the game with one `cargo run` command and finish a round, then change the level in the editor and play it again.

## Web browser support

The runtime and the example game must also be able to run in a web browser through WebAssembly. Linux Mint stays the main platform. A browser version of the editor is optional and comes last.

**Rules from the start**

- Continuous integration also compiles `scene`, `render`, `physics`, `audio`, `runtime` and `brush` for `wasm32-unknown-unknown`, as soon as each crate exists.
- Load all assets through one asynchronous interface, with a disk version and a web version. Engine crates never open files directly.
- Don’t block the main thread or require threads.
- Keep the renderer within WebGL2 limits, or give each feature beyond them a simpler fallback. [wgpu targets WebGPU and falls back to WebGL2](https://wgpu.rs/doc/wgpu/documentation/platforms/web/index.html), which has fewer features.
- Load sounds into memory in the browser: [kira can’t stream sounds or load them from files there](https://docs.rs/crate/kira/0.12.4). Start audio only after a click or key press.
- Keep web levels small, and compress textures and models for download.

**In the browser**

- With the runtime: the test level runs in a browser, with mouse look, sound and a loading screen.
- With the level editor: the example game can be played from a static web page.
- Optional, with the actor and texture tools: the editor runs in a browser, with files opened and saved by upload and download.

**Done when** the example game is playable in current Firefox and Chrome on Linux Mint, with WebGL2 as well as with WebGPU where the browser offers it.

The migration tools stay command-line programs.

## Metrics

Keep `docs/METRICS.md` up to date as each deliverable is finished, and finish it at the end of the project. The old code’s figures are in session 1’s `METRICS.md`, which is checked in under `docs/spec/`.

Count with `cloc` as session 1 did, ideally in the same version, and record the commands and the commit. Leave out `target/`, generated files and dependencies.

- Number of `.rs` files, with code, comment and blank lines, in total and per crate
- The same figures split by engine, migration tools, editor and other tools, and example game
- Test code separately, where it can be told apart, and the number of tests
- Other files such as shaders and scripts
- Number of direct and total dependencies
- Number of `unsafe` blocks
- Size of the release programs and of the browser download
- Migration results: samples converted, converted with warnings, and failed, per format

Put the old and new figures side by side in one table: files, code lines, comment lines, languages and dependencies. Compare like with like, such as engine with engine, and name what only one side has. State that line counts show size, not quality, and that the new engine relies on external crates for much of its work.

A small script, `scripts/metrics.sh`, produces the figures that can be automated, so anyone can repeat them.

## Working rules

- Treat old files as untrusted input: check every length and offset, never panic, and fuzz the parsers.
- Never modify the originals. Report anything a conversion drops or approximates.
- Keep original game files out of the repository. Tests use small files generated by the project, and an optional local test run uses the samples in the hand-off folder.
- Commit in small steps. Ask before publishing or pushing anything.
- After each work session, update the working plan (kept outside the repository) with what is done, what was learned and what comes next, so a fresh session can continue from it.

## Open decisions

The owner decides these. Until then, use the default.

| Decision | Default | Needed by |
| --- | --- | --- |
| Project name | Neutral crate names | First public release |
| Own engine on wgpu, or a layer on Bevy | Own engine on wgpu | Runtime |
| Format for editable levels | Valve 220 `.map` | Editable levels |
| Old baked lightmaps: keep or rebuild | Convert the light sources, rebuild the lighting | Runtime |
| Game scripting | None; games are written in Rust | After the level editor |
| Windows and macOS support | Not tested, but not blocked | After the runtime |
