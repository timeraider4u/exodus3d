# Metrics

Status: after milestone 1 (workspace). Measured 2026-12-24 at commit `c710e19`.

The figures for the original Genesis3D 1.x code come from session 1's
[`spec/METRICS.md`](spec/METRICS.md). Line counts show size, not quality. The new engine relies on
external crates for much of its work, and their code is not counted in its lines. At this stage
the new code is only the workspace: it has no renderer, editor or game yet.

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
| `assets` | 8 | 294 | 53 | 46 |
| `legacy-formats` | 3 | 265 | 59 | 37 |
| `migrate` | 1 | 60 | 11 | 12 |
| **All Rust** | **12** | **619** | **123** | **95** |

| Group | `.rs` files | Code | Comment | Blank |
|---|---|---|---|---|
| Engine | 8 | 294 | 53 | 46 |
| Migration tools | 4 | 325 | 70 | 49 |
| Editor | — | — | — | — |
| Other tools | — | — | — | — |
| Example game | — | — | — | — |

## 3. Tests

- **Test functions:** 15.
- **Separate test files** (`tests/` folders): 1 file, with 30 code, 2 comment and 7 blank lines.
- **Inline test modules** (`#[cfg(test)]`) are in 3 source files. cloc cannot separate their lines,
  so they are counted as code in section 2.

## 4. All files

| Language | Files | Code | Comment | Blank | What it is |
|---|---|---|---|---|---|
| Markdown | 10 | 2 484 | 0 | 761 | Documentation, including the 5 session 1 documents in `docs/spec/` |
| Rust | 12 | 619 | 123 | 95 | Section 2 |
| Bourne Shell | 3 | 175 | 16 | 27 | `scripts/`: checks and metrics |
| TOML | 7 | 94 | 7 | 20 | Cargo manifests, formatter, lint and dependency settings |
| YAML | 1 | 23 | 0 | 7 | CI workflow |
| **All** | **33** | **3 395** | **146** | **910** | |

## 5. Dependencies, unsafe code and program sizes

| Measure | Value |
|---|---|
| Direct external dependencies | 6: `clap`, `js-sys`, `wasm-bindgen`, `wasm-bindgen-futures` and `web-sys` (normal), `pollster` (tests only) |
| Total external packages in `Cargo.lock`, all platforms | 38 |
| Packages built for Linux (`x86_64-unknown-linux-gnu`) | 18 |
| Packages built for browsers (`wasm32-unknown-unknown`) | 33 |
| Lines using `unsafe` in workspace code | 0 (forbidden in the workspace lints) |
| `migrate` release program | 1 044 984 bytes |
| Browser download | Not measured yet: there is no browser program before milestone 6 |

All external dependencies are licensed MIT or Apache-2.0. `cargo deny` enforces this.

## 6. Migration results

None yet. Texture conversion comes in milestone 2.

| Format | Samples | Converted | With warnings | Failed |
|---|---|---|---|---|
| — | — | — | — | — |

## 7. Old and new side by side

The old figures are from session 1, measured on 2026-12-23. "Once" counts identical files once.

| Measure | Genesis3D 1.x | exodus3d at `c710e19` |
|---|---|---|
| Engine: files | 470 (all languages, once; holds two separately evolved engine branches) | 8 `.rs` |
| Engine: code lines | 105 000–120 000 for one copy (**estimate**, C, C++ and headers) | 294 |
| Engine: comment lines | 31 538 (C, C++ and headers, both branches, once) | 53 |
| Tools: code lines | 215 904 (editor, level compiler, actor and texture tools; C, C++ and headers, once) | 0: no editor or tools yet |
| Migration tools: code lines | No counterpart | 325 |
| Sample game: code lines | 27 103 (GTest, C++ and headers) | 0: `examples/arena` comes in milestone 6 |
| Languages | C, C++, headers, one assembler file, plus IDL, Windows resource scripts, HTML help and MSBuild project files | Rust, plus shell scripts, TOML, YAML and Markdown |
| Dependencies | Bundled third-party code: DirectX 8.1 SDK headers, zziplib, FreeImage and others, 147 499 code lines (once) | External crates, not bundled: 6 direct, 38 in total; their lines are not counted |

**Only on one side:**

- **Old only:** the assembler file, the Windows resource scripts and HTML help, and bundled
  third-party source.
- **New only:** the migration tools, the asset-loading interface for disk and browser, and the
  browser build.
- **Not comparable yet:** most rows, because the new side has only its workspace so far. The
  comparison becomes meaningful from milestone 6 (engine) and milestone 7 (editor).
