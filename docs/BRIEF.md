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
