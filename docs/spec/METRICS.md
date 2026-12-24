# Metrics of the original code

Status: complete. Measured 2026-12-23.

This file measures the original Genesis3D 1.x code, so that it can be compared with the new engine later. It gives **totals only**: no file names, folder layout or identifiers.

## 1. How it was measured

- **Tool**: cloc 1.98.
- **Repositories and commits**:

| Repository | Commit |
|---|---|
| paradoxnj/Genesis3D | `7e54465b0f20925a4e98bb9456053ff2211c564c` |
| RealityFactory/Genesis3D | `f85b288ff54873e93879791ee9eb1367a311909f` |
| RealityFactory/Genesis3D-Tools | `af31407053f467cb5bce191caf83bbcf7ea25f68` |
| RealityFactory/Fusion2 | `bcd8527d97ae82d4868679f5f39adaae47b7d4ca` |
| RealityFactory/GBSPLib | `83a4d532eb4fef9edcdf8cabe35f35dd043776e5` |
| RealityFactory/mkactor | `0d60f412473f95d364e3df36d3a9693f705fe523` |
| RealityFactory/ActView | `e9be2ebf7bc8d607e6369dc5e93da7be2662a429` |
| RealityFactory/TPack | `a8020f39624a82451856542337590aff8485ae9f` |
| RealityFactory/GPreview | `102f61978705a3b5e4ad8211bc0c3db660419dab` |

- **Commands**, run in the folder that holds one checkout per repository:

```
cloc --skip-uniqueness --exclude-dir=.git <repository>        # each repository, raw
cloc --skip-uniqueness --exclude-dir=.git .                   # all repositories, raw
cloc --exclude-dir=.git .                                     # all repositories, duplicates once
cloc --skip-uniqueness --list-file=<group list>               # each group, raw
cloc --list-file=<group list>                                 # each group, duplicates once
```

- **Duplicates.** Without `--skip-uniqueness`, cloc counts files with identical content only once. "Raw" counts every copy.
- **cloc's language groups.** cloc sorts files by extension: "C" is lower-case `.c`; "C++" is `.cpp`, upper-case `.C`, `.CPP` and `.inl`; "C/C++ Header" is `.h` and `.H`. So the C and C++ columns can differ by a few files from a plain count by extension (section 2.2).
- **Groups** (section 4):
  - **Engine**: the engine repository, plus the engine part of the combined repository and its public headers.
  - **Tools**: the level editor, level compiler, actor tools, texture packer and viewers in every repository.
  - **GTest**: the sample game.
  - **Third party**: bundled software by other authors. That is the DirectX 8.1 SDK, zziplib and FreeImage, the 3D Studio importer headers, one logger header under a different licence, and one small debug helper with no licence.
  
  Project-generated resource headers stay with the program they belong to.

## 2. Per repository

### 2.1 C, C++ and headers (cloc, raw)

Lines are code / comment / blank.

| Repository | C files | C lines | C++ files | C++ lines | Header files | Header lines |
|---|---|---|---|---|---|---|
| paradoxnj/Genesis3D | 85 | 83 773 / 5 382 / 17 794 | 220 | 130 122 / 18 977 / 30 595 | 545 | 171 177 / 37 300 / 66 538 |
| RealityFactory/Genesis3D | 89 | 79 492 / 8 169 / 13 171 | 36 | 18 895 / 4 846 / 6 164 | 123 | 7 360 / 4 829 / 2 764 |
| RealityFactory/Genesis3D-Tools | 53 | 35 508 / 3 203 / 8 244 | 80 | 38 521 / 6 282 / 8 803 | 141 | 8 725 / 4 029 / 2 136 |
| RealityFactory/Fusion2 | 0 | — | 65 | 45 478 / 5 163 / 10 572 | 70 | 4 739 / 2 417 / 1 087 |
| RealityFactory/GBSPLib | 0 | — | 19 | 11 306 / 2 019 / 3 201 | 15 | 937 / 386 / 280 |
| RealityFactory/mkactor | 17 | 7 385 / 704 / 1 396 | 18 | 4 805 / 1 044 / 935 | 36 | 1 150 / 1 008 / 402 |
| RealityFactory/ActView | 8 | 3 966 / 702 / 762 | 0 | — | 9 | 281 / 205 / 72 |
| RealityFactory/TPack | 1 | 1 269 / 309 / 295 | 0 | — | 1 | 135 / 6 / 1 |
| RealityFactory/GPreview | 3 | 1 459 / 122 / 362 | 0 | — | 3 | 68 / 6 / 28 |

### 2.2 Files by extension (plain count, case ignored)

| Repository | `.c` | `.cpp` | `.h` | other |
|---|---|---|---|---|
| paradoxnj/Genesis3D | 89 | 214 | 545 | 3 `.inl`, 1 `.asm` |
| RealityFactory/Genesis3D | 92 | 33 | 123 | — |
| RealityFactory/Genesis3D-Tools | 57 | 77 | 141 | — |
| RealityFactory/Fusion2 | 0 | 65 | 70 | — |
| RealityFactory/GBSPLib | 0 | 20 | 15 | — |
| RealityFactory/mkactor | 19 | 16 | 36 | — |
| RealityFactory/ActView | 8 | 0 | 9 | — |
| RealityFactory/TPack | 1 | 0 | 1 | — |
| RealityFactory/GPreview | 3 | 0 | 3 | — |

### 2.3 All languages per repository (cloc, raw)

| Repository | Files | Code | Comment | Blank |
|---|---|---|---|---|
| paradoxnj/Genesis3D | 1 038 | 438 462 | 62 276 | 124 740 |
| RealityFactory/Genesis3D | 257 | 112 943 | 17 867 | 22 188 |
| RealityFactory/Genesis3D-Tools | 334 | 87 554 | 13 838 | 19 682 |
| RealityFactory/Fusion2 | 185 | 54 004 | 7 663 | 11 938 |
| RealityFactory/GBSPLib | 37 | 12 683 | 2 422 | 3 560 |
| RealityFactory/mkactor | 76 | 14 224 | 2 817 | 2 867 |
| RealityFactory/ActView | 22 | 5 546 | 965 | 950 |
| RealityFactory/TPack | 9 | 2 235 | 383 | 418 |
| RealityFactory/GPreview | 9 | 1 981 | 155 | 475 |

## 3. All repositories together

| Language | Raw: files | Raw: code / comment / blank | Duplicates once: files | Duplicates once: code / comment / blank |
|---|---|---|---|---|
| C | 256 | 212 852 / 18 591 / 42 024 | 211 | 172 722 / 17 086 / 40 171 |
| C++ | 438 | 249 127 / 38 331 / 60 270 | 356 | 229 531 / 34 025 / 56 173 |
| C/C++ Header | 943 | 194 572 / 50 186 / 73 308 | 686 | 179 331 / 40 121 / 68 031 |
| **C, C++ and headers** | **1 637** | **656 551 / 107 108 / 175 602** | **1 253** | **581 584 / 91 232 / 164 375** |
| All languages | 1 967 | 729 632 / 108 386 / 186 818 | 1 422 | 644 101 / 92 053 / 174 579 |

### 3.1 Other languages (all repositories)

| Language | Raw files | Raw lines (all kinds) | Files, duplicates once | What it is |
|---|---|---|---|---|
| IDL | 29 | 31 861 | 29 | DirectX SDK interface files (third party) |
| Assembly | 1 | 13 922 | 1 | engine, one file |
| HTML | 185 | 12 844 | 68 | tool help pages and documentation |
| Windows resource script | 26 | 9 875 | 14 | tool and game dialogs, menus |
| MSBuild | 8 | 7 534 | 8 | project files |
| Text | 21 | 4 773 | 10 | licence copies, build logs |
| XML | 17 | 3 297 | 14 | project files |
| Markdown | 9 | 501 | 9 | read-me and licence |
| DOS batch | 15 | 657 | 5 | help build scripts |
| INI | 9 | 163 | 4 | tool settings |
| CMake | 3 | 67 | 3 | build files |
| Visual Studio solution | 1 | 44 | 1 | build file |
| Module definition | 2 | 14 | 1 | library export list |
| awk | 3 | 12 | 1 | help build script |
| "Oracle PL/SQL" | 1 | 11 | 1 | a game project file that cloc misrecognises |

## 4. By group

Lines are code / comment / blank. "Raw" counts every copy in every repository; "once" counts identical files once within the group.

| Group | | C files | C lines | C++ files | C++ lines | Header files | Header lines | All languages: files / code |
|---|---|---|---|---|---|---|---|---|
| Engine | raw | 119 | 127 657 / 10 336 / 22 699 | 129 | 82 809 / 12 951 / 19 450 | 257 | 14 912 / 9 980 / 5 784 | 523 / 242 906 |
| Engine | once | 104 | 95 984 / 9 952 / 22 492 | 123 | 81 228 / 12 679 / 19 154 | 227 | 13 866 / 8 907 / 5 280 | 470 / 208 536 |
| Tools | raw | 135 | 85 091 / 8 247 / 19 303 | 262 | 138 630 / 20 791 / 32 314 | 491 | 32 082 / 18 193 / 9 916 | 1 089 / 274 179 |
| Tools | once | 106 | 76 686 / 7 130 / 17 668 | 186 | 120 615 / 16 757 / 28 513 | 268 | 18 603 / 9 262 / 5 255 | 642 / 225 213 |
| GTest | raw = once | 0 | — | 44 | 24 739 / 4 395 / 7 828 | 47 | 2 364 / 720 / 807 | 98 / 27 858 |
| Third party | raw | 2 | 104 / 8 / 22 | 3 | 2 949 / 194 / 678 | 148 | 145 214 / 21 293 / 56 801 | 182 / 175 982 |
| Third party | once | 1 | 52 / 4 / 11 | 3 | 2 949 / 194 / 678 | 144 | 144 498 / 21 232 / 56 689 | 177 / 175 214 |

- The engine has **one assembler file** with 9 049 code lines (in the engine group, both counts).
- The two engine copies are separately evolved branches, so many engine files differ slightly and are not counted as duplicates. The "once" figures therefore still contain much of the engine twice. **A single engine copy is estimated at 105 000–120 000 code lines of C, C++ and headers** (estimate: the RealityFactory engine counts 105 747, the engine part of the combined repository 119 631).
- Third-party code is almost all DirectX SDK headers.

## 5. Sample data in `samples/`

| Set | Type | Files | Bytes |
|---|---|---|---|
| GTest | `.bsp` compiled levels | 2 | 7 681 706 |
| GTest | `.3dt` editable levels | 2 | 2 841 540 |
| GTest | `.txl` texture library | 1 | 2 427 123 |
| GTest | `.dem` demos | 2 | 3 197 598 |
| GTest | `.act` actors | 10 | 1 164 393 |
| GTest | `.bmp` images | 102 | 986 661 |
| GTest | `.wav` sounds | 22 | 932 282 |
| GTest | `.dat` menu settings | 1 | 1 120 |
| GTest | `.prc` procedural script | 1 | 105 |
| GTest | `.ini` demo list | 1 | 20 |
| Editor | `.txl` texture library | 1 | 872 424 |
| Editor | `.wad` texture archive | 1 | 810 244 |
| Editor | `.gfx` images | 2 | 19 992 |
| Editor | `.ini` settings | 3 | 1 877 |
| Editor | `.wav` sound | 1 | 1 758 |
| Editor | `.pal` palette | 1 | 768 |
| Editor | `.cfg` settings | 1 | 212 |
| **Total** | | **154** | **20 939 823** |

## 6. The specification

| Item | Figure |
|---|---|
| Formats covered in `FORMAT_SPEC.md` | 18: container (VF00, with the CF00 variant), texture library, native bitmap, BMP, compiled level, actor, body, motion, editable level, compiler input, entity definitions, procedural script, demo, menu settings, WAV, editor settings, old texture formats (EEGC, WAD2, palette, GFX), actor project |
| Formats named only as gaps | 4: `.nfo`, `.key`, compressed texture mips, wavelet textures; text maps from other editors are outlined only |
| Verification marks in `FORMAT_SPEC.md` | 488 verified, 253 unverified (counted marks; one table row can carry two marks, so this is an **estimate** of facts) |
| Verification marks in `ENGINE_REQUIREMENTS.md` | 15 verified, 47 unverified, plus game-side items |
| `EDITOR_WORKFLOWS.md` | all statements unverified (the tools were not run) |
| Open gaps | 23 in `FORMAT_SPEC.md`, 4 in `EDITOR_WORKFLOWS.md` |

**Sample checks** (each is a check script run over every matching sample):

| Format | Checked | Pass | Fail |
|---|---|---|---|
| Texture library entries and BMP images | 1 library with 98 entries, 102 BMPs (the editor's library is the old format, counted under other files) | 1 + 98 + 102 | 0 |
| Compiled levels | 2 files; lightmap size rule on 10 649 faces | 2 | 0 |
| Actors and motions | 10 actors, 15 motions | 25 | 0 |
| Editable levels | 2 files; 75 model motions | 2 (+75) | 0 |
| Editable vs compiled level | texture mapping prediction | 752 of 754 faces | 2 faces off (listed as unexplained) |
| Other files | old texture library 1, WAD2 1, demo 2, menu settings 1, procedural script 1, palette 1, settings 3, demo list 1, GFX 2 | 13 | 0 |

## 7. Summary

| Measure | Value |
|---|---|
| Repositories | 9 |
| C/C++ files, raw / duplicates once | 1 637 / 1 253 |
| C/C++ code lines, raw / duplicates once | 656 551 / 581 584 |
| Engine code lines (one copy) | 105 000–120 000 (**estimate**) |
| Tools code lines, duplicates once | 215 904 (C, C++ and headers) |
| GTest code lines | 27 103 (C++ and headers) |
| Third-party code lines | 147 499 (C, C++ and headers, once) |
| Sample files / bytes | 154 / 20 939 823 |
| Formats specified | 18 |
| Sample checks failed | 0 (2 of 754 faces in one cross-check are unexplained) |
| Open gaps | 27 |
