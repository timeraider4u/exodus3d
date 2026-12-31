# Provenance: session 2

How this repository was written. Session 1's own record is
`docs/spec/PROVENANCE.md`.

## Summary

The engine, the migration tools and the editor are written from the session 1
documents in `docs/spec/` and from observation of sample files. No Genesis3D
1.x source code is used. This is a documented independent rewrite, not a
legal guarantee: the model may have seen the public Genesis3D source during
training. The clean-room rules apply to everything this session writes,
whatever the model already knew.

## Who and when

- Model: Claude Opus 5.5 (`claude-opus-5-5`) in Claude Code, working with
  the owner.
- It runs as a different Linux user from session 1 and cannot read session
  1's private working folder.
- Started 2026-12-24.

## Inputs

- The session 1 hand-off folder, treated as read-only (files mode 444,
  folders 555). It holds the five documents in `docs/spec/`, the sample files
  and their `SHA256SUMS`.
- The owner's brief for this session, quoted below.
- Answers from the owner in the working session.

## The owner's brief

The brief is dated 2026-12-22 and was first committed as `docs/BRIEF.md` in
commit `c52a60a`. That copy left out its local setup section (machine, Linux
users, folder paths and the start prompt) and the owner's name, and its
mentions of the working plan say that the plan is kept outside the
repository; nothing else differed from the owner's original. On 2026-12-30
the brief moved here, keeping only the sections below. The rest had gone out
of date and is kept in the working plan.

### Goal

Build a new game engine in Rust that carries on the Genesis3D 1.x way of working, using modern crates and file formats. The same repository holds one-time migration tools for old levels, actors and textures, plus new versions of the level editor and the other tools.

### Fixed requirements

- MIT licence for all code
- Must build and run on Linux Mint
- Modern standard file formats, with no DirectX or Windows-only dependencies
- Old formats are read only by the migration tools, never by the engine
- The editor keeps the existing workflows, and a small original example game shows the engine in use
- An own project name: the official [Genesis3D 3.x](https://genesis3d.com/licensing.html) is a different, unrelated MIT engine

### Clean-room rules

This session works only from the hand-off folder made by session 1.

- Never open, search for, clone or download Genesis3D 1.x source code, including forks, mirrors and the old tools (all RealityFactory repositories on GitHub).
- Don’t use [GBSPConverter](https://github.com/frankvollebregt/GBSPConverter). Its author consulted the old source, and no licence is stated.
- Don’t read session 1’s private files, or work around their permissions.
- Don’t read GTest’s source code either. What it needs from the engine is in ENGINE\_REQUIREMENTS.md. Don’t fill gaps in the spec from memory of the old code. Work them out from sample files, or ask.
- Write unanswered format questions to `SPEC_QUESTIONS.md`. The owner takes them to session 1.
- Note the origin of each format fact in the code: a spec section or a sample-file observation.
- If source code turns up in the hand-off folder, stop, don’t read it, and tell the owner.

This gives a documented independent rewrite, not a legal guarantee: the model may have seen the public source during training. Say so in `PROVENANCE.md`.

### Start check

- [ ] List the file names in the hand-off folder before opening any. Stop if there are source files
- [ ] `FORMAT_SPEC.md`, `EDITOR_WORKFLOWS.md`, `PROVENANCE.md` and `samples/`, plus ENGINE\_REQUIREMENTS.md and METRICS.md, are there
- [ ] The leak check in session 1 was completed
- [ ] `cargo` works and can download crates
- [ ] A GPU with Vulkan or OpenGL is available, or tests will use software rendering
- [ ] A desktop is available for trying the runtime and editor, since a remote shell alone can’t show them

### Specs in the repository

After the start check, copy the session 1 documents unchanged into `docs/spec/` and make them the first commit, before any code. The Git history then shows that the spec came first.

- **Check in:** `FORMAT_SPEC.md`, `EDITOR_WORKFLOWS.md`, `ENGINE_REQUIREMENTS.md`, `PROVENANCE.md`, and this session’s `SPEC_QUESTIONS.md` and `docs/BRIEF.md`. The working plan is kept outside the repository.
- **Never check in:** `samples/`, anything from `gtest-handoff/`, or any other original game file. Add these to `.gitignore`.
- Don’t edit the session 1 documents here. Corrections come from session 1 as a new version, in a commit of their own.
- Record this session’s own findings from sample files in `docs/FORMAT_NOTES.md`, not in the spec.
- Record this session’s own provenance details in `docs/PROVENANCE.md`, separate from the session 1 file.
- Before the first public push, the owner reads `docs/spec/` once more for copied code or private details.

## Rules followed

- No Genesis3D 1.x source code, forks, mirrors or old tools are opened,
  searched for, cloned or downloaded, including the RealityFactory
  repositories.
- GBSPConverter is not used.
- GTest's source is not read. What a game needs from the engine comes from
  `docs/spec/ENGINE_REQUIREMENTS.md`.
- Gaps in the spec are not filled from memory. They are worked out from
  sample files and recorded in `docs/FORMAT_NOTES.md`, or asked in
  `docs/SPEC_QUESTIONS.md`.
- Each format fact in the code cites a spec section or a `FORMAT_NOTES.md`
  entry.
- Original game files are never checked in.

## Start check (2026-12-24)

- Hand-off file names were listed before any file was opened: 5 documents,
  `samples/SHA256SUMS` and 154 sample files. No source files (`.c .cpp .h
  .rc .dsp .dsw`) were found.
- `sha256sum -c SHA256SUMS` passed for all 154 samples.
- Session 1's `PROVENANCE.md` reports that its leak check passed on
  2026-12-23 and that the owner's review finished on 2026-12-24.

## Spec copy

Commit 1 holds the five session 1 documents, copied byte for byte. Their
SHA-256 sums match the hand-off folder:

```text
ecb107476bcc693113ed10094e1f0c60d5ea5e8dea4cec9b46e117f50f44f7ca  FORMAT_SPEC.md
95f66949c406475705c71612bb4a12d0b3513566fb66b60d71cb04b5f8698c9d  EDITOR_WORKFLOWS.md
83fe745a0ecd5150661b78b1e2c3415e48d81cbd46798f4dc95a9819f1dd3b2f  ENGINE_REQUIREMENTS.md
610f335c018c847e5c2068e426246b83c594a47ad445aa15ccb4f0b6b22f31cf  PROVENANCE.md
4f989ee3c15dc5ba23e38498f153522aefd0badb30949557757bf5d998f3d4a1  METRICS.md
```

## Files opened so far

- From the hand-off folder: `PROVENANCE.md` (leak check section) and
  `ENGINE_REQUIREMENTS.md` section 10. The sample files were checksummed but
  not opened.
- From `docs/spec/`: `METRICS.md` in full, for the old figures in
  `docs/METRICS.md`.
- From `docs/spec/FORMAT_SPEC.md`, for the texture converter: sections 1-3 in full,
  and 7.8, 7.10 and 7.11. From `ENGINE_REQUIREMENTS.md`: the lines about
  alpha and transparency (7.5, 7.6, 7.7, 7.12, 7.13).
- Sample files, for the texture converter: all texture and image samples were
  converted by `scripts/sample-run.sh`. Two short observation scripts read
  `editor/gedit.txl`, `editor/fusion.pal`, `editor/fusion.wad` and
  `gtest/levels/gedit.txl` to settle `FORMAT_NOTES.md` FN-001 and FN-002.
  The scripts were written from the spec and kept outside the repository.
- From `docs/spec/FORMAT_SPEC.md`, for the level converter: section 4 in full and
  sections 5.5-5.10 (motions, which compiled levels contain). From
  `ENGINE_REQUIREMENTS.md`: the lines found by searching for units, scale,
  glTF and lightmaps (the coordinate note and 1.2, 2.5, 4.1, 6.1, 6.7, 7.2,
  7.3, 7.13, 8.4).
- Sample files, for the level converter: both compiled levels were converted by
  `migrate levels`. One short observation script, written from spec 4.2 and
  4.15 and kept outside the repository, read their models chunks to settle
  `FORMAT_NOTES.md` FN-003.
- From `docs/spec/FORMAT_SPEC.md`, for the actor converter: section 5 in full. From
  `ENGINE_REQUIREMENTS.md`: section 6 (actors).
- Sample files, for the actor converter: all 10 sample actors were converted by
  `migrate actors`. Short observation scripts, written from spec 5 and kept
  outside the repository, read their bones, triangles and motions to settle
  `FORMAT_NOTES.md` FN-005 and to compute bone positions from spec 5.8 and
  5.10 for comparison with Blender. Blender renders of `dema.act` settled
  FN-004. The fuzzer started from two sample actors copied to a scratch
  folder.
- From `docs/spec/FORMAT_SPEC.md`, for the `.map` converter: section 6 in full,
  section 5.8 (transform layout) and the text-map lines of 7.9a; in
  `EDITOR_WORKFLOWS.md` the lines about importing text maps.
- Sample files, for the `.map` converter: both editable levels were converted by
  `migrate maps`, and the level texture library by `migrate textures`.
  Observation scripts, written from spec 4, 5.10 and 6 and kept outside the
  repository, compared the converted `.map` files with the compiled levels
  of the same name to settle `FORMAT_NOTES.md` FN-006 and FN-007. The
  fuzzer started from the two sample levels copied to a scratch folder.
- From `docs/spec/ENGINE_REQUIREMENTS.md`, for the `audio` crate:
  section 5. Sample files: the 23 `.wav` samples were decoded by the
  `audio` crate's `soundcheck` example and compared with Python's `wave`
  module (`FORMAT_NOTES.md` FN-008). The fuzzer started from four sample
  sounds copied to the ignored corpus folder.
- From `docs/spec/ENGINE_REQUIREMENTS.md`, for the other engine crates
  and the example game (2026-12-25 to 2026-12-27): the sections the code cites. These are 1.6,
  2.1, 2.2, 4.2, 4.3 and 6.1-6.3 in `scene`; 1.6, 7.2, 7.4, 7.9-7.12 and
  11.2 in `render`; 3.1-3.3, 3.7 and 4.4 in `physics`; 1.6, 9.1, 9.2 and
  11.2 in `runtime`; and 3.3, 4.4 and 5.3 in the example game. This entry
  was written afterwards from those citations, the commits and the working
  plan; it was not kept up as the work went on, as the others were.
- Sample files, for the engine crates: the converted sample levels and actors
  (output of `migrate`, not the originals) were loaded by `scene`, drawn
  by `render`'s snapshot example and walked through with `examples/walk`.
  The example game uses none of them: its level, model, textures and
  sounds are made by its own code (`examples/arena/ASSETS.md`).
- From `docs/spec/EDITOR_WORKFLOWS.md`, for planning the level editor
  (2026-12-29): sections 1 (level editor), 2 (level previewer) and 6
  (gaps) in full.
- Sample files, for the `brush` crate: the two editable levels were
  converted by `migrate maps` before and after the change, to show that
  the output is unchanged byte for byte, and the converted files were read
  and written again by the `brush` crate. The `.map` fuzzer started from
  the two converted levels copied to the ignored corpus folder.
- From `docs/spec/EDITOR_WORKFLOWS.md`, `docs/spec/FORMAT_SPEC.md` and
  `docs/FORMAT_NOTES.md`, for the `edit` crate: the
  sections its code cites. These are 1.2 and 1.4-1.11 of the workflows;
  5.10, 6.5, 6.6, 6.6a, 6.7, 6.8, 6.9, 6.10 and 7.2 of the format spec;
  and FN-006. Sample files: the two editable levels were converted by
  `migrate maps` before and after the change, to show that the output is
  unchanged byte for byte, and the converted files were opened and saved
  again as `edit` documents. The command fuzzer starts from nothing.
- `docs/BRIEF.md`.

## Web use

- 2026-12-24, choosing the project name: crates.io and GitHub name lookups
  for `origo`, `exodus3d` and `kiln`, and web searches for those names as
  game engines. No format information was looked up, and no Genesis3D
  material was opened.
- crates.io and GitHub, to check crate versions and licences before each
  dependency is added (recorded in the commit that adds it).
- No web search was used for the texture converter: every format fact comes from the
  spec or from the samples.
- Level converter, 2026-12-24: tools for checking the output, downloaded to a
  scratch folder outside the repository: the Khronos glTF Validator
  2.0.0-dev.3.10 (Apache-2.0, from its GitHub releases page) and Blender
  5.3.1 (GPL, from download.blender.org, checksum verified). No format
  information was looked up.
- Actor converter, 2026-12-24: no web search. To find out why Blender played
  cubic-spline animations differently from the file, two files of Blender's
  own glTF importer (`io_scene_gltf2/blender/imp/animation_utils.py` and
  `animation_node.py`, part of the Blender download above) were read: it
  keeps only the key values and draws its own curve. Nothing was copied;
  the converter now writes sampled linear keys instead.
- `.map` converter, 2026-12-25, facts about the Valve 220 `.map` format, which
  is not a Genesis3D format:
  - A web search for the format. The Valve Developer wiki pages it found
    refused automated reading (HTTP 403) and were not opened.
  - Read: the TrenchBroom manual (trenchbroom.github.io/manual/latest), the
    `quake-util` crate documentation (docs.rs) and the Quake Wiki page on
    the Quake map format. They give the face syntax, the plane rule
    (normal (p3 − p1) × (p2 − p1), pointing out of the brush) and Z up, but
    not the Valve 220 texture formula.
  - TrenchBroom's public source (GPL-3.0, GitHub, tag v2026.2), read for
    facts only, nothing copied: `ParallelUVCoordSystem.cpp`,
    `UVCoordSystem.cpp` and `UVCoordSystem.h` (texture coordinates are
    dot(P, axis ÷ scale) + offset, in pixels; the rotation value is stored
    but not applied when reading); `StandardMapParser.cpp` (token order of a
    Valve face); `NodeSerializer.cpp` (quotes in values are escaped with a
    backslash, a trailing backslash is dropped); the Generic
    `GameConfig.cfg` (game configuration keys); and, to run TrenchBroom
    without dialogs, `Preferences.h`, `Preferences.cpp`, `SystemPaths.cpp`,
    `GameManager.cpp`, `tst_GameManager.cpp`, `GamesPreferencePane.cpp`,
    `UpdatePreferencePane.cpp`, `AppController.cpp` and `Updater.cpp`
    (preference names and the user data folder). The configuration in
    `tools/trenchbroom` is written for this project.
  - TrenchBroom 2026.2 (GPL-3.0, Linux AppImage from its GitHub releases
    page, checksum verified) was downloaded to a scratch folder and run
    under Xvfb to look at converted levels.
- `audio` crate, 2026-12-25: no web search. The `.wav` layout (RIFF
  chunks, the `fmt ` fields, the extensible header) is the public Microsoft
  and IBM RIFF WAVE format, written from general knowledge; it is not a
  Genesis3D format. kira 0.12.6's own source (MIT or Apache-2.0, from
  crates.io) was read for its interfaces: sound data, handles, backends and
  the pan law.
- Window, input and browser build, 2026-12-25 to 2026-12-27: crate versions and
  licences were checked as above (winit, web-time, wasm-bindgen). Tools
  downloaded outside the repository: wasm-bindgen-cli from crates.io, at
  the version in `Cargo.lock`, and Playwright 1.66.1 with its Chromium
  build, to test the browser build locally. `.github/workflows/pages.yml`
  uses GitHub's own Pages actions. No Genesis3D material was opened.
- Planning the level editor, 2026-12-29: crates.io pages for the current
  versions, licences and `wgpu`/`winit` requirements of egui, egui-wgpu,
  egui-winit, eframe and egui_dock; the name lookups for `exodus3d` crates;
  and wgpu's changelog (CHANGELOG.md on GitHub), to compare wgpu 30 and 31.
  No format information was looked up.
- `brush` crate, 2026-12-29: serde 1.0.230 (MIT or Apache-2.0) is
  added for the side file. No web search.
- Level build from brushes, 2026-12-29: no web search and no new dependency.
- `edit` crate, 2026-12-30: no web search and no new dependency.
- `editor` crate, 2026-12-30 to 2026-12-31: egui 0.38.1 and egui-winit
  0.38.1 (MIT or Apache-2.0) are added; versions, licences and their
  `wgpu`/`winit` requirements were checked on crates.io. Through them come
  `epaint_default_fonts`, whose fonts are under the SIL Open Font Licence
  1.1 and the Ubuntu Font Licence 1.0, and on Windows `clipboard-win` and
  `error-code` (BSL-1.0). The owner allowed these licences for those crates
  only, on 2026-12-31. egui's painter is written for this project, from
  egui's own interfaces; egui-wgpu was not used because it needs wgpu 30.
