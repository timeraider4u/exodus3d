# Metrics

Status: after milestone 6 (runtime, example game stage 1 and web step 1). Measured 2026-12-28 at
commit `df0d632`.

The figures for the original Genesis3D 1.x code come from session 1's
[`spec/METRICS.md`](spec/METRICS.md). Line counts show size, not quality. The new engine relies on
external crates for much of its work (wgpu for graphics, rapier3d for collision, kira for sound,
winit for windows and input), and their code is not counted in its lines. At this stage the new
code is the workspace, the migration tools, the engine crates, the level walker and the example
game's first stage: it has no editor yet.

## 1. How it was measured

- **Tools:** cloc 1.98 (the version session 1 used) and cargo 1.100.1.
- **Command:** `scripts/metrics.sh`, run in a fresh `git clone` of the commit above. It prints
  sections 2 to 5 of this file, including the browser build.
- **Left out:** `target/`, `.git/` and `Cargo.lock`. The workspace has no generated or vendored
  source files.
- **Groups:**
  - **Engine:** `assets`, `scene`, `render`, `physics`, `audio`, `runtime` and `brush`.
  - **Migration tools:** `legacy-formats` and `migrate`.
  - **Editor:** `editor`.
  - **Other tools:** the level walker, `examples/walk`.
  - **Example game:** `examples/arena`.
- **Duplicates:** the new repository has no duplicated files, so its raw and "duplicates once"
  counts are the same.

## 2. Rust code

| Part | `.rs` files | Code | Comment | Blank |
|---|---|---|---|---|
| `assets` | 8 | 330 | 55 | 49 |
| `audio` | 9 | 1 111 | 187 | 150 |
| `legacy-formats` | 42 | 7 602 | 970 | 573 |
| `migrate` | 35 | 5 949 | 607 | 459 |
| `physics` | 10 | 1 739 | 253 | 154 |
| `render` | 21 | 2 684 | 266 | 202 |
| `runtime` | 11 | 1 362 | 233 | 165 |
| `scene` | 23 | 3 369 | 398 | 292 |
| `examples/arena` | 19 | 1 885 | 325 | 188 |
| `examples/walk` | 5 | 802 | 99 | 55 |
| **All Rust in `crates/` and `examples/`** | **183** | **26 833** | **3 393** | **2 287** |

| Group | `.rs` files | Code | Comment | Blank |
|---|---|---|---|---|
| Engine | 82 | 10 595 | 1 392 | 1 012 |
| Migration tools | 77 | 13 551 | 1 577 | 1 032 |
| Editor | — | — | — | — |
| Other tools | 5 | 802 | 99 | 55 |
| Example game | 19 | 1 885 | 325 | 188 |

The renderer's 2 WGSL shaders (157 code lines) belong to the engine but are not Rust; they appear
in section 4. The 9 fuzz targets in `fuzz/` (88 code lines) are outside `crates/` and also appear
only in section 4. Each group's figures include its tests; the migration tools' also include the
test-only file writers, and the example game's include `make-assets`, the program that makes its
level, model and sounds.

## 3. Tests

- **Test functions:** 297, plus 9 fuzz targets. The renderer's tests draw offscreen on the GPU (in
  CI on Mesa's software Vulkan driver) and read the pixels back.
- **Separate test files** (`tests/` folders): 29 files, with 4 567 code, 212 comment and 347 blank
  lines.
- **Inline test modules** (`#[cfg(test)]`) are in 60 source files. cloc cannot separate their lines,
  so they are counted as code in section 2.
- **Fuzzing** (local, nightly Rust and cargo-fuzz): on 2026-12-24, 5 minutes per target, about 202
  million inputs over the first 6 targets, no crash. The motion target found a slow, quadratic
  case, which is fixed. After the refactoring, the level and motion targets ran 1 minute each again
  (13 million and 2 million inputs), no crash. The actor target ran 2 minutes from two sample
  actors (480 000 inputs, larger than the others'), no crash. The editable-level target
  (2026-12-25) ran 5 minutes from the two sample levels (18 000 inputs of up to 1.4 MB each), and
  the sound target (2026-12-25) 5 minutes from four sample sounds (52.9 million inputs), both with
  no crash.
- **Line coverage** (`cargo llvm-cov`, all tests): 95.9% at `df0d632` (97.8% at `4b15bec`, before the engine crates; 96.7% at
  `6b992f3`, 89.6% at `2dd1a25`). What is left is mostly window and device code that tests do not
  open, and checks that cannot fail, kept because the parsers may not panic.

## 4. All files

| Language | Files | Code | Comment | Blank | What it is |
|---|---|---|---|---|---|
| Rust | 192 | 26 921 | 3 404 | 2 304 | Section 2, plus the fuzz targets |
| Markdown | 16 | 3 114 | 0 | 887 | Documentation, including the 5 session 1 documents in `docs/spec/` |
| TOML | 15 | 331 | 22 | 60 | Cargo manifests, formatter, lint, dependency and coverage settings |
| Bourne Shell | 8 | 322 | 56 | 50 | `scripts/`: checks, metrics, fuzzing, the sample run, the web build and the Claude Code hook |
| WGSL | 2 | 157 | 14 | 20 | The renderer's shaders |
| YAML | 3 | 115 | 10 | 27 | CI and Pages workflows, Codecov settings |
| JSON | 2 | 63 | 0 | 0 | Renovate and Claude Code settings |
| HTML | 1 | 54 | 1 | 0 | The example game's web page |
| Text | 1 | 3 | 0 | 0 | The allowlist of the file-size check |
| **All** | **240** | **31 080** | **3 507** | **3 348** | |

## 5. Dependencies, unsafe code and program sizes

| Measure | Value |
|---|---|
| Direct external dependencies | 18: `bytemuck`, `clap`, `font8x8`, `glam`, `gltf`, `gltf-json`, `js-sys`, `kira`, `png`, `rapier3d`, `serde_json`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys`, `web-time`, `wgpu` and `winit` (normal; `png` and `serde_json` are also used by tests), `pollster` (tests only) |
| Fuzzing only, outside the workspace | `libfuzzer-sys` |
| Total external packages in `Cargo.lock`, all platforms | 329 |
| Packages built for Linux (`x86_64-unknown-linux-gnu`) | 176 |
| Packages built for browsers (`wasm32-unknown-unknown`) | 148 |
| Lines using `unsafe` in workspace code | 0 (forbidden in the workspace lints) |

| Release program (Linux) | Size (bytes) |
|---|---|
| `migrate` | 2 644 672 |
| `arena` (example game) | 15 411 296 |
| `make-assets` (the example game's asset maker) | 1 138 080 |
| `walk` (level walker) | 15 354 960 |

**Browser download:** the example game's page, as `scripts/web-build.sh` builds it into
`target/web/arena` and GitHub Pages serves it. Servers usually compress files, so the size with
`gzip -9` is given too. `wasm-opt` is not used yet.

| File | Size (bytes) | With `gzip -9` (bytes) |
|---|---|---|
| `arena_bg.wasm` (the game and engine) | 7 181 566 | 2 104 670 |
| `arena.js` (wasm-bindgen's glue) | 155 594 | 23 969 |
| `index.html` | 1 312 | 701 |
| `assets/level.glb` | 53 812 | 29 966 |
| `assets/crystal.glb` | 2 152 | 746 |
| 4 sounds in `assets/` (`.wav`) | 159 376 | 154 091 |
| **All** | **7 553 812** | **2 314 143** |

All external dependencies are licensed under MIT, Apache-2.0, Unicode-3.0, Zlib or ISC, with one
exception approved by the owner: `triple_buffer` (MPL-2.0), which `kira` needs. `libfuzzer-sys`
adds NCSA. `cargo deny` enforces the policy for the workspace.

## 6. Migration results

Measured with `scripts/sample-run.sh` on the 154 files in the session 1 `samples/` folder. Each
image counts once: a library counts each entry. "With warnings" means the image differs from the
stored data in a way that shows; data that the engine rebuilds, such as smaller mip levels, is
listed in the report but is not a warning.

| Format | Images | Converted | With warnings | Failed |
|---|---|---|---|---|
| Texture library entries (`.txl`, 1 file) | 98 | 98 | 0 | 0 |
| Windows bitmaps (`.bmp`) | 102 | 102 | 0 | 0 |
| Old library entries (`EEGC`, 1 file) | 36 | 36 | 0 | 0 |
| WAD2 textures (1 file) | 41 | 41 | 0 | 0 |
| Editor images (`.gfx`) | 2 | 2 | 0 | 0 |
| Palettes (`.pal`, written as a swatch grid) | 1 | 1 | 0 | 0 |
| **All** | **280** | **280** | **0** | **0** |

- 6 `.bmp` images got their alpha channel from an `A_NAME.bmp` mask (the explosion frames).
- Dropped and listed in the report: smaller mip levels of 77 `EEGC` and WAD2 textures, and the
  unused bytes after the pixel data of 101 `.bmp` files.
- Not converted, by design: colour keys that the game sets after loading a `.bmp` (magenta and green
  backgrounds), because a `.bmp` carries none (spec 3.4). `CORONA_A.bmp` is not paired with
  `CORONA.bmp`, because only the `A_NAME` convention is known (ENGINE_REQUIREMENTS 7.13).
- The other 47 files are not textures (sounds, levels, actors, settings) and were left alone.

**Compiled levels** (`migrate levels`, the same run):

| Level | Converted | Triangles | Materials | Lights | Animations | Validator | `.glb` size |
|---|---|---|---|---|---|---|---|
| `genvs.bsp` | yes | 16 607 | 32 | 236 | 14 | 0 errors, 0 warnings | 2 577 088 bytes |
| `genvs2.bsp` | yes | 14 792 | 45 | 215 | 25 | 0 errors, 0 warnings | 2 656 272 bytes |

- Validator: Khronos glTF Validator 2.0.0-dev.3.10, all messages on: no errors, warnings, infos or
  hints.
- Since milestone 4 the motions are written as keys sampled at 30 frames per second (Blender
  ignores cubic-spline tangents); the file sizes above are from milestone 3 and grow slightly.
- Blender 5.3.1 imports both files: geometry, materials, lights and all 39 motions. Renders from
  the start points look right; each door and lift moves by its stored distance.
- Dropped and listed in the report: 85 and 108 sky faces (the sky shows through them), the baked
  lightmaps of 5 391 and 5 258 faces (lighting is rebuilt from the lights), and the BSP tree,
  visibility and areas.
- Re-run at `6b992f3`, after the refactoring: all 276 output files (PNG and `.glb`) are
  byte-identical to those of `2dd1a25`. At `d385bfc` geometry, materials, nodes and entities are
  unchanged; only the animation keys differ.

**Actors** (`migrate actors`, the same samples):

| Actor | Bones | Triangles | Materials used | Motions | `.glb` size |
|---|---|---|---|---|---|
| `armor.act` | 2 | 86 | 1 | 0 | 35 624 bytes |
| `dema.act` | 85 | 1 126 | 14 | 5 | 855 780 bytes |
| `glaunch.act` | 2 | 172 | 4 | 0 | 51 036 bytes |
| `grenade.act` | 2 | 156 | 1 | 0 | 37 696 bytes |
| `medkit.act` | 2 | 12 | 2 | 0 | 201 588 bytes |
| `rlaunch.act` | 2 | 184 | 1 | 0 | 35 180 bytes |
| `rocket.act` | 2 | 180 | 1 | 0 | 23 896 bytes |
| `sammo.act` | 2 | 60 | 1 | 0 | 5 672 bytes |
| `shredder.act` | 2 | 188 | 4 | 0 | 90 728 bytes |
| `turret.act` | 38 | 617 | 13 | 10 | 1 197 476 bytes |

- All 10 convert without warnings; the validator reports no errors, warnings, infos or hints.
- Blender 5.3.1 plays all 15 motions. Bone positions at every frame (30 per second) were compared
  with positions computed by a separate script straight from spec 5.8 and 5.10: 39 610 positions,
  largest difference 0.36 mm, in 10 of the 15 motions under 0.01 mm.
- Renders of `dema.act` walking look right, and its textures sit on the body (FN-004).
- Not written: the actors' placement in the world, which the files do not hold (SPEC_QUESTIONS
  Q-002). The sample actors have one detail level each, so nothing was dropped.

**Editable levels** (`migrate maps`, the same samples):

| Level | Brushes in the `.3dt` (simple) | Subtract brushes | Brushes written | Faces written | Entities written | `.map` size | Side file |
|---|---|---|---|---|---|---|---|
| `genvs.3dt` | 546 | 172 | 1 250 | 7 511 | 522 | 1 109 220 bytes | 2 322 146 bytes |
| `genvs2.3dt` | 481 | 87 | 1 166 | 7 069 | 505 | 1 047 945 bytes | 2 241 501 bytes |

- Both convert in about 4 seconds together. The only warning: `genvs.3dt` uses 2 textures that its
  library lacks ("grass3" and "sky"; spec 6.17 lists the same).
- More brushes are written than read because subtract and hollow brushes are carried out: each cut
  splits a brush into convex pieces. The entities are the level's own, plus worldspawn, one
  `func_group` per brush-flag value (5 and 3) and one `func_model` per model (16 and 59).
- Geometry check against the compiled level of the same name (FN-007): of 6 040 and 5 589 drawn
  compiled faces, 5 924 (98.1%) and 5 478 (98.0%) lie on a converted face facing the same way, with
  the same texture and the same texture coordinates. Another 58 and 81 are the back sides that the
  compiler adds to see-through and empty brushes. The rest, under 1%, are places where the compiled
  files were built from an earlier state of the levels, or touch coplanar faces.
- TrenchBroom 2026.2 opens both files with the configuration in `tools/trenchbroom`, without load
  warnings: 1 440 and 1 349 objects, textured, standing upright.

## 7. Old and new side by side

The old figures are from session 1, measured on 2026-12-23. "Once" counts identical files once.

| Measure | Genesis3D 1.x | exodus3d at `df0d632` |
|---|---|---|
| Engine: files | 470 (all languages, once; holds two separately evolved engine branches) | 82 `.rs` and 2 WGSL shaders |
| Engine: code lines | 105 000–120 000 for one copy (**estimate**, C, C++ and headers) | 10 595 Rust and 157 WGSL, tests included |
| Engine: comment lines | 31 538 (C, C++ and headers, both branches, once) | 1 392 Rust and 14 WGSL |
| Tools: code lines | 215 904 (editor, level compiler, actor and texture tools; C, C++ and headers, once) | 802: the level walker; no editor or other tools yet |
| Migration tools: code lines | No counterpart | 13 551, tests and test-file writers included |
| Sample game: code lines | 27 103 (GTest, C++ and headers) | 1 885 (`examples/arena`, stage 1, with its asset maker and tests) |
| Languages | C, C++, headers, one assembler file, plus IDL, Windows resource scripts, HTML help and MSBuild project files | Rust and WGSL, plus shell scripts, TOML, YAML, JSON, HTML and Markdown |
| Dependencies | Bundled third-party code: DirectX 8.1 SDK headers, zziplib, FreeImage and others, 147 499 code lines (once) | External crates, not bundled: 18 direct, 329 in total; their lines are not counted |

**Only on one side:**

- **Old only:** the assembler file, the Windows resource scripts and HTML help, bundled
  third-party source, and engine features deferred past milestone 6: light styles, mirrors, sky
  boxes, sprites, beams, procedural textures, rigid bodies and joints, blob shadows, shadows from
  lights, visibility data, and networking with demos.
- **New only:** the migration tools (textures to PNG, levels and actors to glTF, editable levels to
  `.map`), the asset-loading interface for disk and browser, the browser build (WebGPU and WebGL2),
  and fuzz testing.
- **Not comparable yet:** the tools row, until the editor arrives in milestone 7, and the sample
  game row: GTest is a full game, the arena is a first stage with one test level.
