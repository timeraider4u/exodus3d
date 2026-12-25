# Metrics

Status: after milestone 5 (editable levels). Measured 2026-12-25 at commit `4b15bec`.

The figures for the original Genesis3D 1.x code come from session 1's
[`spec/METRICS.md`](spec/METRICS.md). Line counts show size, not quality. The new engine relies on
external crates for much of its work, and their code is not counted in its lines. At this stage
the new code is the workspace and the conversion of textures, compiled levels, actors and editable
levels: it has no renderer, editor or game yet.

## 1. How it was measured

- **Tools:** cloc 1.98 (the version session 1 used) and cargo 1.100.1.
- **Command:** `scripts/metrics.sh`, run in a fresh `git clone` of the commit above. It prints
  sections 2 to 6 of this file.
- **Left out:** `target/`, `.git/` and `Cargo.lock`. The workspace has no generated or vendored
  source files.
- **Groups:**
  - **Engine:** `assets`, `scene`, `render`, `physics`, `audio`, `runtime` and `brush`.
  - **Migration tools:** `legacy-formats` and `migrate`.
  - **Editor:** `editor`.
  - **Example game:** `examples/arena`.
- **Duplicates:** the new repository has no duplicated files, so its raw and "duplicates once"
  counts are the same.

## 2. Rust code

| Part | `.rs` files | Code | Comment | Blank |
|---|---|---|---|---|
| `assets` | 8 | 326 | 54 | 48 |
| `legacy-formats` | 36 | 7 404 | 918 | 532 |
| `migrate` | 33 | 6 154 | 602 | 463 |
| **All Rust in `crates/`** | **77** | **13 884** | **1 574** | **1 043** |

| Group | `.rs` files | Code | Comment | Blank |
|---|---|---|---|---|
| Engine | 8 | 326 | 54 | 48 |
| Migration tools | 69 | 13 558 | 1 520 | 995 |
| Editor | — | — | — | — |
| Other tools | — | — | — | — |
| Example game | — | — | — | — |

The 8 fuzz targets in `fuzz/` (84 code lines) are outside `crates/` and appear only in section 4.
The migration tools' figures include their tests and the test-only file writers.

## 3. Tests

- **Test functions:** 145, plus 8 fuzz targets.
- **Separate test files** (`tests/` folders): 13 files, with 2 329 code, 110 comment and 159 blank lines.
- **Inline test modules** (`#[cfg(test)]`) are in 21 source files. cloc cannot separate their lines,
  so they are counted as code in section 2.
- **Fuzzing** (2026-12-24, 5 minutes per target, local): about 202 million inputs over the 6
  targets, no crash. The motion target found a slow, quadratic case, which is fixed. After the
  refactoring, the level and motion targets ran 1 minute each again (13 million and 2 million
  inputs), no crash. The new actor target ran 2 minutes from two sample actors (480 000 inputs,
  larger than the others'), no crash. The editable-level target (2026-12-25) ran 5 minutes from
  the two sample levels (18 000 inputs of up to 1.4 MB each), no crash.
- **Line coverage** (`cargo llvm-cov`, all tests): 97.8% (97.6% at `d385bfc`, 96.7% at `6b992f3`, 89.6% at `2dd1a25`). What is
  left is mostly checks that cannot fail, kept because the parsers may not panic.

## 4. All files

| Language | Files | Code | Comment | Blank | What it is |
|---|---|---|---|---|---|
| Rust | 85 | 13 968 | 1 583 | 1 059 | Section 2, plus the fuzz targets |
| Markdown | 12 | 3 018 | 0 | 886 | Documentation, including the 5 session 1 documents in `docs/spec/` |
| Bourne Shell | 6 | 229 | 30 | 36 | `scripts/`: checks, metrics, fuzzing and the sample run |
| TOML | 8 | 167 | 11 | 34 | Cargo manifests, formatter, lint, dependency and coverage settings |
| YAML | 2 | 57 | 2 | 13 | CI workflow and Codecov settings |
| JSON | 1 | 47 | 0 | 0 | Renovate settings |
| **All** | **114** | **17 486** | **1 626** | **2 028** | |

## 5. Dependencies, unsafe code and program sizes

| Measure | Value |
|---|---|
| Direct external dependencies | 9: `clap`, `gltf-json`, `png`, `serde_json`, `js-sys`, `wasm-bindgen`, `wasm-bindgen-futures` and `web-sys` (normal; `png` is also used by tests), `pollster` (tests only) |
| Fuzzing only, outside the workspace | `libfuzzer-sys` |
| Total external packages in `Cargo.lock`, all platforms | 59 |
| Packages built for Linux (`x86_64-unknown-linux-gnu`) | 37 |
| Packages built for browsers (`wasm32-unknown-unknown`) | 51 |
| Lines using `unsafe` in workspace code | 0 (forbidden in the workspace lints) |
| `migrate` release program | 2 563 792 bytes |
| Browser download | Not measured yet: there is no browser program before milestone 6 |

All external dependencies are licensed MIT or Apache-2.0; `libfuzzer-sys` adds NCSA. `cargo deny`
enforces the policy for the workspace.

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

| Measure | Genesis3D 1.x | exodus3d at `4b15bec` |
|---|---|---|
| Engine: files | 470 (all languages, once; holds two separately evolved engine branches) | 8 `.rs` |
| Engine: code lines | 105 000–120 000 for one copy (**estimate**, C, C++ and headers) | 326 |
| Engine: comment lines | 31 538 (C, C++ and headers, both branches, once) | 54 |
| Tools: code lines | 215 904 (editor, level compiler, actor and texture tools; C, C++ and headers, once) | 0: no editor or tools yet |
| Migration tools: code lines | No counterpart | 13 558, of which about 4 900 are tests and test-file writers |
| Sample game: code lines | 27 103 (GTest, C++ and headers) | 0: `examples/arena` comes in milestone 6 |
| Languages | C, C++, headers, one assembler file, plus IDL, Windows resource scripts, HTML help and MSBuild project files | Rust, plus shell scripts, TOML, YAML, JSON and Markdown |
| Dependencies | Bundled third-party code: DirectX 8.1 SDK headers, zziplib, FreeImage and others, 147 499 code lines (once) | External crates, not bundled: 9 direct, 59 in total; their lines are not counted |

**Only on one side:**

- **Old only:** the assembler file, the Windows resource scripts and HTML help, and bundled
  third-party source.
- **New only:** the migration tools (textures to PNG, levels and actors to glTF, editable levels to `.map`), the asset-loading interface for
  disk and browser, the browser build, and fuzz testing.
- **Not comparable yet:** most rows, because the new side has only its workspace so far. The
  comparison becomes meaningful from milestone 6 (engine) and milestone 7 (editor).
