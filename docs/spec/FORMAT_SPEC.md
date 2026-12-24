# Genesis3D 1.x file formats

Status: complete. Sections 1–7 are written and checked; gaps are listed at the end of each section.

This document describes the data files used by the Genesis3D 1.1 engine, its tools and its sample game. It describes what the bytes mean, not how the original programs were built.

**Marking.** Every fact is marked:

- **[V] verified**: checked on the sample files in `samples/` by a script, with the result recorded in the section's check table.
- **[U] unverified**: taken from reading the original programs only. Either no sample uses the feature, or the fact can't be observed in a file.

Field names are neutral descriptions chosen for this document. Names that appear literally in the files (signatures, entry names) are quoted exactly.

---

## 1. Conventions for all binary formats

| Topic | Rule | |
|---|---|---|
| Byte order | Little-endian for every multi-byte integer and float. | [V] |
| Integer sizes | "u8/u16/u32" are unsigned 8/16/32-bit; "i32" is signed 32-bit. There are no 64-bit fields. | [V] |
| Floats | "f32" is an IEEE 754 single-precision float. | [V] (sections 4 and 5) |
| Booleans | Stored as i32: 0 = false, 1 = true. | [V] |
| Alignment | None. Fields follow each other without padding unless a section says otherwise. Where a record has padding, its bytes are arbitrary and must be ignored. | [V] |
| Four-character signatures | Stored as four ASCII bytes in reading order, for example the bytes `56 46 30 30` for "VF00". | [V] |
| Text in binary files | Byte strings without a declared code page. All samples use plain ASCII. A reader should accept any byte from 0x20 upwards and treat the text as Windows-1252. | [V] for ASCII in samples, [U] for the code page |
| File names inside files | Compared case-insensitively. The path separator is a backslash (`\`). | [U] |

---

## 2. Container file ("VF00" virtual file system)

Several formats are not separate file types but **containers**: a small file system packed into one file, holding named members and folders. Texture libraries (`.txl`) and actor files (`.act`) use this container. Sections 3 and 5 describe what goes inside.

### 2.1 Layout

```
offset 0          header (24 bytes)
offset 24         member data, packed back to back
offset D          directory block (D = directory offset from the header)
end of file
```

The writer stores each member's bytes in the order the members were created, then the directory at the end, then goes back and fills in the header.

### 2.2 Header (24 bytes)

| Offset | Size | Type | Meaning | Valid values | |
|---|---|---|---|---|---|
| 0 | 4 | signature | "VF00" for a plain container; "CF00" for a masked container (see 2.5) | "VF00", "CF00" | [V] "VF00"; [U] "CF00" |
| 4 | 2 | u16 | Container format version | must be 0 | [V] |
| 6 | 2 | — | Padding; arbitrary content (a sample has `7C 00`) | ignore | [V] |
| 8 | 4 | bool | "Dispersed" flag. 1 would mean members stored outside this file, which no program supports. | must be 0 | [V] 0 in samples; [U] meaning of 1 |
| 12 | 4 | i32 | Directory offset: absolute position of the directory block | ≥ 24 | [V] |
| 16 | 4 | i32 | Data length: the header plus all member data, in bytes. Equal to the directory offset. | = directory offset | [V] |
| 20 | 4 | i32 | End position: total length of the container, including the directory. Equal to the file size when the container is a file of its own. | = file size | [V] |

All positions are measured from the start of the container. In every sample the container starts at file offset 0. [V]

### 2.3 Directory block

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | signature | "DT01" | [V] |
| 4 | 4 | i32 | Size of the directory block in bytes, counted from the start of the signature to the end of the last node | [V] |
| 8 | … | node list | The tree, starting with the root node | [V] |

**Node encoding.** The tree is stored depth-first. Each place where a node may appear starts with a 4-byte marker:

- `FF FF FF FF` means "no node here" (end of a list).
- `00 00 00 00` means a node follows.

A node is stored as:

| Size | Type | Meaning | |
|---|---|---|---|
| 4 | u32 | Marker `00 00 00 00` | [V] |
| 4 | i32 | Name length *n*, including the terminating zero byte | [V] |
| *n* | bytes | Name, zero-terminated | [V] |
| 8 | u64 | Modification time as a Windows file time: 100-nanosecond intervals since 1601-01-01 00:00 UTC. Low 32 bits first. 0 means "not set". | [V] layout and 0 in samples; [U] meaning |
| 4 | u32 | Attribute flags: bit 0 = read-only, bit 1 = folder | [V] bit 1; [U] bit 0 |
| 4 | i32 | Member size in bytes (0 for folders) | [V] |
| 4 | i32 | Member offset: absolute position of the member's first byte, from the start of the container (0 for folders) | [V] |
| 4 | i32 | Hint length *h* | [V] 0 in samples |
| *h* | bytes | Hint data. Its content is meaningless: one version of the writer stored memory contents instead of the intended data. Skip it. | [U] |
| … | node list | The node's **children**: either `FF FF FF FF`, or the first child node, which carries its own sibling chain | [V] |
| … | node list | The node's **next sibling**: either `FF FF FF FF` or the next node at the same level | [V] |

The **root node** has an empty name (name length 1, a single zero byte), the folder attribute, size 0 and offset 0. Its sibling slot is always `FF FF FF FF`. [V]

The directory block size field must equal the number of bytes actually used by the tree, otherwise the container is rejected. [V]

**Sibling order.** When a member is added it is put at the front of its folder's list, so the stored order is the reverse of the order in which members were created. Member offsets therefore decrease as you walk a list. Readers must not rely on any order. [V]

**Lookup.** Paths inside a container use `\` between folder names. Names are matched case-insensitively. A name is unique within its folder. [U]

### 2.4 Member data

A member is the byte range [offset, offset + size). Members do not overlap, and together with the header they fill the space up to the directory exactly. [V]

### 2.5 Masked variant "CF00" (RealityFactory engine only)

The RealityFactory copy of the engine can also read and write a masked container, recognised by the signature "CF00". [U: no sample]

- The header and the directory block are stored exactly as in "VF00", unmasked.
- Every byte of **member data** is combined with one key byte using exclusive-or (XOR), both when written and when read.
- The key byte comes from a password string supplied by the program, of which only the first 8 characters count. Each bit of the key byte is copied from the same bit of one password character:

| Key bit | Taken from password character (1-based) |
|---|---|
| 0 | 1 |
| 1 | 8 |
| 2 | 2 |
| 3 | 7 |
| 4 | 3 |
| 5 | 6 |
| 6 | 4 |
| 7 | 5 |

- With no password, the key byte is 0 and the writer produces "VF00".
- Because the key is a single byte, a reader without the password can recover it by trying all 256 values: the right key turns the first member's first bytes into a known signature such as "GeBm".

The paradoxnj engine rejects "CF00". [U]

---

## 3. Textures

### 3.1 Texture library (`.txl`)

A texture library is a container (section 2) with signature "VF00" whose members are **bitmaps** in the native format of section 3.2. [V]

| Aspect | Rule | |
|---|---|---|
| Folders | All bitmaps sit directly in the root folder. No sample has subfolders. | [V] |
| Member name | The texture's name, as shown in the editor and stored in levels to refer to the texture. It is the source image's file name without folder or extension, for example "Wall1". No extension is stored. | [V] |
| Name characters | Letters, digits and underscore in the sample; case is kept. | [V] |
| Pixel format | The original texture packer accepts only 8-bit palettised images, so libraries from it contain only palettised bitmaps. | [V] (all 98 entries) |
| Sizes | All sample entries have power-of-two sides: 32×32, 64×64, 128×128 and 256×256. The format itself allows any size up to 65535×65535. | [V] sample; [U] limit |
| Mip levels | Sample entries store only the full-size image (level 0). Smaller levels are made when the texture is loaded. | [V] |
| Timestamps | Zero in the sample. | [V] |

**Variant: RealityFactory texture packer.** The RealityFactory version of the packer also accepts true-colour images in other file types. It stores them as 24-bit bitmaps with bytes B, G, R (pixel format 10), or, when the source has 32 bits per pixel, as pixel format 18 (but see the warning at the end of 3.3 about the byte order of those entries). A library can therefore contain non-palettised entries. Recognise this per entry by its pixel-format byte; the container is unchanged. [U: no sample]

**Legacy editor library.** The level editor ships a second file with the `.txl` extension (`samples/editor/gedit.txl`) that starts with "EEGC" instead of "VF00". No program in the repositories reads it. It is described separately in the "Other formats" section.

### 3.2 Native bitmap ("GeBm")

This is the engine's own image format. It appears as members of texture libraries and inside actor files, and can also be a file of its own.

#### Overall structure

```
signature "GeBm"                 4 bytes
version                          1 byte
info block                       4 to 13 bytes
palette block                    only if the info flags say so
mip records                      one per stored level, then an end marker
alpha bitmap                     only if the info flags say so: a complete nested "GeBm" bitmap
```

#### Signature and version

| Offset | Size | Type | Meaning | Valid values | |
|---|---|---|---|---|---|
| 0 | 4 | signature | "GeBm" | — | [V] |
| 4 | 1 | u8 | Version: major version in the high 4 bits, minor version in the low 4 bits | major must be 4; the current writer stores `0x40` (4.0); any minor value is accepted | [V] |

#### Info block

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 1 | u8 | Info flags (below) | [V] |
| 2 | 1 | u8 | Pixel format code (table 3.3) | [V] |
| 3 | 1 | u8 | High 4 bits: **highest stored mip level** *M* (0–7). Low 4 bits: **requested mip count**, how many levels the engine should make when the bitmap is loaded for drawing (0 = no preference). | [V] layout, both 0 in samples; [U] meaning |
| 4 | 1, 2 or 4 | — | Size, in one of three encodings chosen by the flags (below) | [V] power-of-two form; [U] others |
| 5 | 0–4 | — | Colour key, present only if flag bit 1 is set: one pixel value in the bitmap's own format, using the number of bytes per pixel from table 3.3 | [U] |

Info flags:

| Bit | Meaning | |
|---|---|---|
| 0 | Width and height are powers of two. The size is **one byte**: high 4 bits = log₂ of the width, low 4 bits = log₂ of the height. Example: `0x88` = 256×256. | [V] |
| 1 | A colour key follows the size. | [U] |
| 2 | An alpha bitmap follows the mip records. | [U] |
| 3 | A palette block follows the info block. | [V] |
| 4 | Unused, always 0. | [V] |
| 5 | Used only when bit 0 is clear: width and height are each **one byte** (both sides below 256). | [U] |
| 6, 7 | Unused, always 0. | [V] |

When bits 0 and 5 are both clear, width and height are each a **u16**, width first. The writer picks the smallest encoding: powers of two first, then single bytes, then u16. [U]

Size limits: 1 to 65535 pixels per side. Power-of-two sides cannot exceed 2¹⁵. [U]

#### Palette block

Present when info flag bit 3 is set.

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 1 | u8 | Bits 0–4: pixel format of the palette entries (table 3.3). Bit 5: the palette has exactly 256 entries. Bit 6: compressed palette (never written; readers reject it). Bit 7: unused. | [V] bits 0–5; [U] bit 6 |
| 2 | 0 or 1 | u8 | Entry count (1–255), present only if bit 5 is clear | [V] |
| 3 | count × bytes per pixel | — | The entries, each one pixel value in the palette's format | [V] |

The palette may have fewer than 256 entries. Image pixels index into it with values from 0 to count − 1. In the sample, palettes have between 111 and 256 entries, always in format 13 (4 bytes per entry, stored B, G, R, unused). [V]

A palette is allowed on a bitmap that is not palettised; it is then ignored when drawing. [U]

#### Mip records

Mip level *m* has width ⌈W / 2^m⌉ and height ⌈H / 2^m⌉ (rounded up), where W×H is the full size. [V for m = 0; U for m > 0]

The records are read one after another. Each record starts with a flag byte:

| Bits | Meaning | |
|---|---|---|
| 0–3 | Mip level number *m* | [V] |
| 4 | Level data is compressed. No program in the repositories can produce or decode it. Treat it as unsupported. | [U] |
| 5 | Level data is filtered with a predictor. Never written; readers reject it. | [U] |
| 6, 7 | Unused, 0 | [V] |

- If *m* > *M* (the highest stored level from the info block), the record is the **end marker** and has no data. The writer always uses `0x0F` as the end marker. [V]
- Otherwise the flag byte is followed by the level's pixels: width × height × bytes per pixel, rows from top to bottom, pixels left to right, no row padding. [V]
- The writer always stores level 0. It stores other levels only if a program put its own image into them; levels the engine could make by downsampling are not stored. [V level 0 only in samples; U rest]
- Levels missing from the file are made by the engine when it needs them, by halving the previous level in each direction. The original uses a simple box filter. Matching it exactly is not required. [U]

A bitmap in pixel format 20 (wavelet) has **no** mip records and no end marker. That format is not supported by version 1.x, and such bitmaps cannot be read. [U]

#### Alpha bitmap

If info flag bit 2 is set, a second complete native bitmap ("GeBm" signature included) follows the end marker. Its pixel values are the opacity of the main bitmap, pixel for pixel (0 = transparent, 255 = opaque). It is normally in format 2 (8-bit grey) and has the same size as the main bitmap. [U]

#### Transparency rules

| Mechanism | Effect | |
|---|---|---|
| Colour key | Pixels whose stored value equals the colour key are fully transparent. For palettised bitmaps the key is a palette index. | [U] |
| Alpha bitmap | Per-pixel opacity, as above. | [U] |
| Pixel formats with alpha | Formats 7, 8 and 16–19 carry alpha in each pixel. | [U] |
| None of these | The bitmap is opaque. All sample library entries are opaque. | [V] |

### 3.3 Pixel format codes

The pixel format code is stored in bitmaps and palettes. "Packed" formats are read as one little-endian integer of 2 or 4 bytes and split with the masks shown. "Byte" formats list the bytes in file order.

| Code | Bytes per pixel | Layout | Alpha | |
|---|---|---|---|---|
| 0 | — | No data (invalid in files) | — | [U] |
| 1 | 1 | Palette index | from palette or colour key | [V] |
| 2 | 1 | Grey level, 0 = black, 255 = white | — | [U] |
| 3 | 2 | Packed: red `0x7C00`, green `0x03E0`, blue `0x001F` (5-5-5) | — | [U] |
| 4 | 2 | Packed: blue `0x7C00`, green `0x03E0`, red `0x001F` | — | [U] |
| 5 | 2 | Packed: red `0xF800`, green `0x07E0`, blue `0x001F` (5-6-5) | — | [U] |
| 6 | 2 | Packed: blue `0xF800`, green `0x07E0`, red `0x001F` | — | [U] |
| 7 | 2 | Packed: alpha `0xF000`, red `0x0F00`, green `0x00F0`, blue `0x000F` (4-4-4-4) | yes | [U] |
| 8 | 2 | Packed: alpha `0x8000` (1 bit), red `0x7C00`, green `0x03E0`, blue `0x001F` | yes | [U] |
| 9 | 3 | Bytes: R, G, B | — | [U] |
| 10 | 3 | Bytes: B, G, R | — | [U] |
| 11 | 3 | Bytes: Y, U, V (only for internal use; treat like code 9) | — | [U] |
| 12 | 4 | Packed: red `0xFF000000`, green `0x00FF0000`, blue `0x0000FF00`, low byte unused. Bytes in file: unused, B, G, R. | — | [U] |
| 13 | 4 | Packed: red `0x00FF0000`, green `0x0000FF00`, blue `0x000000FF`, high byte unused. Bytes in file: B, G, R, unused. | — | [V] |
| 14 | 4 | Packed: blue `0xFF000000`, green `0x00FF0000`, red `0x0000FF00`. Bytes in file: unused, R, G, B. | — | [U] |
| 15 | 4 | Packed: blue `0x00FF0000`, green `0x0000FF00`, red `0x000000FF`. Bytes in file: R, G, B, unused. | — | [U] |
| 16 | 4 | Packed: red `0xFF000000`, green `0x00FF0000`, blue `0x0000FF00`, alpha `0x000000FF`. Bytes in file: A, B, G, R. | yes | [U] |
| 17 | 4 | Packed: alpha `0xFF000000`, red `0x00FF0000`, green `0x0000FF00`, blue `0x000000FF`. Bytes in file: B, G, R, A. | yes | [U] |
| 18 | 4 | Packed: blue `0xFF000000`, green `0x00FF0000`, red `0x0000FF00`, alpha `0x000000FF`. Bytes in file: A, R, G, B. | yes | [U] |
| 19 | 4 | Packed: alpha `0xFF000000`, blue `0x00FF0000`, green `0x0000FF00`, red `0x000000FF`. Bytes in file: R, G, B, A. | yes | [U] |
| 20 | — | Wavelet-compressed; not supported in 1.x | — | [U] |

Alpha 0 is transparent and the maximum value is opaque. Expanding 4-, 5- and 6-bit channels to 8 bits is the reader's choice; the original shifts left and does not replicate bits. [U]

Watch out for one inconsistency. The RealityFactory texture packer (3.1) labels its 32-bit entries with code 18, but copies the source image's bytes in the order B, G, R, A, which is the layout of code 17. Both engine copies decode code 18 as the table says, so these entries show with swapped channels in the original engine. The file gives no way to tell such entries apart from correct code-18 data. A reader that wants to show RealityFactory-packed libraries with the intended colours can treat code 18 in a `.txl` entry as B, G, R, A. [U]

### 3.4 Windows bitmap (`.bmp`)

Plain `.bmp` files are loaded directly wherever the engine expects a bitmap. A loader looks at the first bytes: "GeBm" means a native bitmap (3.2), "BM" means a Windows bitmap. [V]

The engine accepts only this subset of the Windows format:

| Field | Accepted values | |
|---|---|---|
| File header | 14 bytes: "BM", file size (u32), two reserved u16, pixel data offset (u32) | [V] |
| Info header size | 40 or more. Extra header bytes beyond 40 are skipped. Below 40 is rejected (no OS/2 headers). | [V] 40 in samples |
| Compression | Only 0 (uncompressed); all others rejected | [V] |
| Bits per pixel | 8, 16, 24 or 32; others rejected | [V] 8 and 24 in samples |
| Height | Positive = rows stored bottom-up; negative = top-down | [V] bottom-up; [U] top-down |
| Colour table | Only for 8 bits: "colours used" entries (256 if that field is 0), 4 bytes each (B, G, R, unused) | [V] |
| Pixel data | Starts at the pixel data offset. Rows padded to a multiple of 4 bytes. | [V] |
| Trailing bytes | Allowed and ignored. Many samples have 2–1121 extra bytes after the last row. | [V] |

How the loaded image is classified:

| Bits per pixel | Becomes | |
|---|---|---|
| 8 | Palettised (code 1) with a palette in code 13; the palette keeps the file's colour count | [V] |
| 16 | 5-5-5 (code 3); the top bit is ignored | [U] |
| 24 | 3 bytes B, G, R (code 10) | [V] |
| 32 | Code 13 (B, G, R, unused); the fourth byte is **not** used as alpha | [U] |

A `.bmp` file never carries a colour key or alpha. Programs that want transparency in a `.bmp` set it after loading, for example by attaching a second image as alpha or by choosing a key colour. [U]

### 3.5 Targa images (`.tga`, RealityFactory engine only)

The RealityFactory copy of the engine also loads Targa images. [U: no sample]

- **Recognition:** used only when the data starts with neither "GeBm" nor "BM". The file is a Targa if its last 18 bytes are the standard Targa footer signature, or if its header has colour-map type 0 or 1, image type 1, 2, 9 or 10, and 8, 16, 24 or 32 bits per pixel.
- **Accepted:** uncompressed colour-mapped (1), uncompressed true-colour (2), and their run-length-encoded forms (9, 10). The descriptor's direction bits decide whether rows are flipped.
- **Result:** 8 bits → palettised; 16 bits → 5-5-5; 24 bits → B, G, R (code 10); 32 bits → B, G, R colour plus a separate 8-bit grey alpha bitmap built from the fourth byte.

### 3.6 Worked example

From `samples/gtest/levels/gedit.txl`, bytes 0–47:

```
00000000: 56 46 30 30 00 00 7c 00 00 00 00 00 17 f8 24 00
00000010: 17 f8 24 00 f3 08 25 00 47 65 42 6d 40 09 01 00
00000020: 88 0d 6f ff ff ff 00 08 08 08 00 18 21 18 00 21
```

| Bytes | Value | Meaning |
|---|---|---|
| 0–3 | "VF00" | Plain container |
| 4–5 | 0 | Container version 0 |
| 6–7 | `7C 00` | Padding, ignored |
| 8–11 | 0 | Not dispersed |
| 12–15 | 0x0024F817 = 2 422 807 | Directory starts at byte 2 422 807 |
| 16–19 | 2 422 807 | Header plus data length, same as the directory offset |
| 20–23 | 0x002508F3 = 2 427 123 | End position = file size |
| 24–27 | "GeBm" | First member (the directory names it "cloudbox_UP", 65 993 bytes) |
| 28 | `0x40` | Bitmap version 4.0 |
| 29 | `0x09` | Flags: power-of-two size (bit 0), palette present (bit 3) |
| 30 | 1 | Pixel format 1: palette index |
| 31 | `0x00` | Highest stored level 0, no requested mip count |
| 32 | `0x88` | Width 2⁸ = 256, height 2⁸ = 256 |
| 33 | `0x0D` | Palette in format 13, fewer than 256 entries |
| 34 | `0x6F` | 111 entries |
| 35–38 | `FF FF FF 00` | Entry 0: B = 255, G = 255, R = 255, white |
| 39–42 | `08 08 08 00` | Entry 1: dark grey (8, 8, 8) |

After the 444 palette bytes come the mip record flag `0x00` (level 0), 65 536 index bytes and the end marker `0x0F`: 4 + 1 + 4 + 2 + 444 + 1 + 65 536 + 1 = 65 993 bytes, exactly the member size. [V]

Start of the directory at byte 2 422 807:

```
0024f817: 44 54 30 31 dc 10 00 00 00 00 00 00 01 00 00 00
0024f827: 00 00 00 00 00 00 00 00 00 02 00 00 00 00 00 00
0024f837: 00 00 00 00 00 00 00 00 00 00 00 00 00 09 00 00
0024f847: 00 62 6c 75 65 72 6f 63 6b 00 ...
```

"DT01", block size 0x10DC = 4316 bytes. Root node: marker 0, name length 1, empty name, time 0, attributes 2 (folder), size 0, offset 0, hint length 0. Then the root's children list starts with marker 0 and a 9-byte name "bluerock" (the member created last, so it comes first). [V]

### 3.7 Checks

Script: a parser written from this section, run on every matching sample. It checks the container header, the directory size, that every member uses up exactly its stored size, and the full bitmap structure.

| Check | Files | Pass | Fail | Notes |
|---|---|---|---|---|
| `.txl` container libraries | 1 | 1 | 0 | `gtest/levels/gedit.txl`; the legacy "EEGC" file is covered under "Other formats" |
| Native bitmaps inside libraries | 98 entries | 98 | 0 | All palettised, palette format 13, level 0 only, opaque |
| `.bmp` files | 102 | 102 | 0 | 101 with 8 bits, 1 with 24 bits; all bottom-up |

Container members inside `.act` files are checked in section 5.

### 3.8 Gaps

- **Compressed mip data** (mip flag bit 4): no program in the repositories can decompress it, so its format is unknown. Readers should reject such bitmaps.
- **Wavelet format** (code 20): not supported by version 1.x; its data layout is not described.
- **Masked containers**, Targa loading, colour keys, alpha bitmaps and non-palettised library entries have no samples and are unverified.

---

## 4. Compiled level (`.bsp`)

A compiled level holds everything the engine needs to show and collide with a level: the world geometry split into a binary space partition, lightmaps, visibility between regions, the textures with their palettes, the entities (game objects) and the motion paths of moving parts. The level compiler produces it from the editor's output (section 6). A compiled level does not refer to any other file: the textures it uses are copied into it. [V]

### 4.1 World coordinates and units

| Topic | Rule | |
|---|---|---|
| Handedness | Right-handed. | [U] |
| Up axis | +Y is up. Gravity in the sample game pulls towards −Y. | [U] |
| Camera convention | A camera with no rotation looks along −Z, with +X to the right of the screen and +Y up. | [U] |
| Units | Unitless. The editor calls one unit a "texel", because at draw scale 1 one texture pixel covers one unit. In the sample game a human-sized character's collision box is 60 units wide and deep and 170 units tall, with the eye about 140 units above the character's origin. The sample levels span about 7 500 units. | [V] extents; [U] rest |
| Angles in entity values | Text, in degrees. | [U] |
| Polygon winding | Face vertices are listed **clockwise when seen from the front** of the face (the side the face's normal points to). | [V] all 11 629 faces |

### 4.2 Overall layout

The file is a sequence of **chunks** and nothing else. Each chunk starts with a 12-byte chunk header, followed by its elements:

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | i32 | Chunk type (table 4.3) | [V] |
| 4 | 4 | i32 | Size of one element in bytes | [V] |
| 8 | 4 | i32 | Number of elements | [V] |
| 12 | size × count | — | The elements, back to back | [V] |

- The first chunk is the level header (type 0). [V]
- The file ends with an **end chunk**: type 65535 (`0xFFFF`), element size 0, count 0. Nothing follows it. [V]
- Every other chunk type appears exactly once. The order varies: the samples use a different order from the current compiler. Readers must accept any order, with one exception: the motions chunk (type 24) needs the models chunk (type 1) to come before it. [V order in samples; U rest]
- The original engine rejects the file if a chunk's element size differs from the size listed below, or if it meets an unknown chunk type. [U]
- All counts below refer to elements. Index fields are 0-based positions in the named chunk. [V]

### 4.3 Chunk types

| Type | Content | Element size | Element |
|---|---|---|---|
| 0 | Level header | 28 | 4.4 |
| 1 | Models | 80 | 4.15 |
| 2 | Render nodes | 44 | 4.8 |
| 3 | Collision nodes (unused) | 12 | 4.9 |
| 4 | Leaves | 60 | 4.10 |
| 5 | Clusters | 4 | 4.13 |
| 6 | Areas | 8 | 4.14 |
| 7 | Area portals | 8 | 4.14 |
| 8 | Leaf sides | 8 | 4.10 |
| 9 | Portals (unused) | 16 | 4.16 |
| 10 | Planes | 20 | 4.5 |
| 11 | Faces | 36 | 4.6 |
| 12 | Leaf face list | 4 | i32 index into faces |
| 13 | Vertex index list | 4 | i32 index into vertices |
| 14 | Vertices | 12 | three f32: X, Y, Z |
| 15 | Vertex colours | 12 | three f32: R, G, B |
| 16 | Entity data | 1 | byte stream, 4.17 |
| 17 | Surface descriptions | 64 | 4.7 |
| 18 | Texture headers | 52 | 4.11 |
| 19 | Texture pixels | 1 | byte stream, 4.11 |
| 20 | Light data | 1 | byte stream, 4.12 |
| 21 | Visibility data | 1 | byte stream, 4.13 |
| 22 | Sky settings | 44 | 4.18 (exactly one element) |
| 23 | Palettes | 768 | 4.11 |
| 24 | Model motions | 1 | byte stream, 4.19 |
| 65535 | End | 0 | — |

[V] for all sizes and types: both samples contain exactly these chunks.

### 4.4 Level header (chunk 0)

| Offset | Size | Type | Meaning | Valid values | |
|---|---|---|---|---|---|
| 0 | 5 | text | "GBSP" followed by a zero byte | exactly that | [V] |
| 5 | 3 | — | Padding | ignore | [V] zero in samples |
| 8 | 4 | i32 | Format version | must be 15 | [V] |
| 12 | 16 | 8 × u16 | Build time: year, month (1–12), day of week (0 = Sunday), day, hour, minute, second, millisecond | informational | [V] |

### 4.5 Planes (chunk 10)

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 12 | 3 × f32 | Unit normal (X, Y, Z) | [V] |
| 12 | 4 | f32 | Distance: the plane holds all points P with dot(normal, P) = distance | [V] |
| 16 | 4 | i32 | Plane class: 0, 1, 2 = normal is exactly the X, Y or Z axis (possibly negated); 3, 4, 5 = X, Y or Z is the largest component of the normal; 6 = not classified | [V] |

The signed distance of a point P from a plane is dot(normal, P) − distance. For classes 0–2 this equals the point's coordinate on that axis minus the distance, multiplied by the sign of the normal. [V]

### 4.6 Faces (chunk 11)

A face is a convex polygon that is drawn.

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | i32 | First entry in the vertex index list (chunk 13) | [V] |
| 4 | 4 | i32 | Number of vertices (at least 3) | [V] |
| 8 | 4 | i32 | Plane index | [V] |
| 12 | 4 | i32 | Plane side: 0 = the face's normal is the plane's normal; 1 = the face points the opposite way | [V] |
| 16 | 4 | i32 | Surface description index (chunk 17) | [V] |
| 20 | 4 | i32 | Light data offset into chunk 20, or −1 for no lightmap | [V] |
| 24 | 4 | i32 | Lightmap width in samples | [V] |
| 28 | 4 | i32 | Lightmap height in samples | [V] |
| 32 | 4 | 4 × u8 | Light styles, one byte each; 255 ends the list early | [V] |

- The face's vertex *k* is the vertex whose number is stored at position *first* + *k* of the vertex index list. [V]
- The vertex colour of face vertex *k* is element `first + k` of chunk 15. That chunk always has as many elements as the vertex index list. [V]
- The face vertices should lie on the face's plane. In the samples, 47 of 11 629 faces (all on the world) have vertices hundreds of units off their stored plane. A reader that needs the exact plane should check it against the vertices. [V]

### 4.7 Surface descriptions (chunk 17)

A surface description says how a texture is laid onto faces and how the faces behave.

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 12 | 3 × f32 | U axis | [V] |
| 12 | 12 | 3 × f32 | V axis | [V] |
| 24 | 8 | 2 × f32 | Shift in U and V, in texture pixels | [V] |
| 32 | 8 | 2 × f32 | Draw scale in U and V. Sample values range from −0.45 to 1.667. A negative value mirrors the texture. | [V] |
| 40 | 4 | i32 | Surface flags (below) | [V] |
| 44 | 4 | f32 | Light emitted by the face when it is a light source, used only by the compiler. Usually 300. | [V] values; [U] meaning |
| 48 | 4 | f32 | Reflectivity used by the compiler's light bouncing, usually 1.0 | [V] values; [U] meaning |
| 52 | 4 | f32 | Opacity for translucent and mirror faces, 0–255 (255 = opaque). Samples use 255, 100 and 50. | [V] values; [U] meaning |
| 56 | 4 | f32 | Mip-map bias, always 1.0 in the samples; not used by the engine | [V] values; [U] meaning |
| 60 | 4 | i32 | Texture index (chunk 18) | [V] |

Surface flags:

| Bit | Value | Meaning | |
|---|---|---|---|
| 0 | `0x0001` | Mirror: the world is drawn reflected in this face, then the face is drawn over it with the opacity above | [U] |
| 1 | `0x0002` | Full bright: no lightmap; not affected by dynamic lights | [V] occurs; [U] effect |
| 2 | `0x0004` | Sky: the face is not drawn; the sky (4.18) shows through it | [V] occurs; [U] effect |
| 3 | `0x0008` | Light source: the compiler made light from this face | [V] occurs |
| 4 | `0x0010` | Transparent: the face is drawn after opaque geometry, sorted back to front, with the opacity above. Its texture's palette index 255 becomes fully transparent. | [V] occurs; [U] effect |
| 5 | `0x0020` | Gouraud: lit by the vertex colours (chunk 15) instead of a lightmap | [V] occurs |
| 6 | `0x0040` | Flat: also lit by the vertex colours | [U] |
| 15 | `0x8000` | No lightmap | [V] occurs |

Combinations seen in the samples: 0, `0x0008`, `0x0010`, `0x0011`, `0x8002`, `0x8006`, `0x8020`. Every face without light data has one of 0, `0x0010`, `0x8002`, `0x8006` or `0x8020` [V]. Faces that are neither Gouraud nor flat are drawn with vertex colour white. [U]

**Texture coordinates.** For a vertex P of a face:

1. u = dot(P, U axis) and v = dot(P, V axis), in world units. [V]
2. The texture pixel coordinates are s = u ÷ draw scale U + shift U and t = v ÷ draw scale V + shift V. [U]
3. To get normalised coordinates, divide s by the texture width and t by the texture height. The texture repeats in both directions. [U]

The U and V axis vectors are not always unit length. In the samples their length is 1 or a simple fraction (1/8, 1/6, 1/5, 1/4, 1/3, 1/2, 2/3), and the same face's draw scale is often equal to that length. The rule above holds in every case. [V values; U rule]

**Lightmap placement.** Lightmaps use the unscaled u and v from step 1, not s and t:

- Let umin and umax be the smallest and largest u of the face's vertices, and likewise for v.
- The lightmap's first sample sits at u₀ = 16 × floor(umin / 16), v₀ = 16 × floor(vmin / 16).
- Width = ceil(umax / 16) − floor(umin / 16) + 1, height likewise from v.
- Sample (i, j) belongs to the surface point with u = u₀ + 16 i, v = v₀ + 16 j: samples are 16 units apart, and the first one sits on the face's lower edge, not in the middle of a cell.
- When sampling a lightmap texture, the lightmap coordinate of a point is ((u − u₀ + 8) / 16, (v − v₀ + 8) / 16) in sample units.

The formula reproduces the stored width and height exactly **only when computed in 32-bit floating point**: each product and sum of the dot product rounded to single precision, in the order x, then y, then z, and the division by 16 also in single precision. In double precision about 9 % of the sample faces come out 1 or 2 samples too large, because many vertices lie almost exactly on the 16-unit grid. A reader should simply use the stored size. [V: 10 649 of 10 649 lit faces with single precision] Maximum lightmap size: 18 × 18 samples (largest in samples: 17). [V sample; U limit]

### 4.8 Render nodes (chunk 2)

Each model (4.15) has a tree of nodes. Each node splits space by a plane.

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 8 | 2 × i32 | Children: [0] = the front side (signed distance ≥ 0), [1] = the back side. A value ≥ 0 is a node index. A negative value *c* means leaf number −(c + 1). | [V] |
| 8 | 4 | i32 | Number of faces lying on this node's plane | [V] |
| 12 | 4 | i32 | First such face (index into faces) | [V] |
| 16 | 4 | i32 | Plane index | [V] |
| 20 | 12 | 3 × f32 | Bounding box minimum | [V] |
| 32 | 12 | 3 × f32 | Bounding box maximum | [V] |

The same tree is used for drawing and for collision. [U]

### 4.9 Collision nodes (chunk 3)

12 bytes each: two children (i32, negative = contents) and a plane index. The chunk is **empty** in both samples and is not used by the engine. [V empty]

### 4.10 Leaves (chunk 4) and leaf sides (chunk 8)

A leaf is a convex region at the bottom of the tree.

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | u32 | Contents flags (table below); 0 = empty space | [V] |
| 4 | 12 | 3 × f32 | Bounding box minimum | [V] |
| 16 | 12 | 3 × f32 | Bounding box maximum | [V] |
| 28 | 4 | i32 | First entry in the leaf face list (chunk 12) | [V] |
| 32 | 4 | i32 | Number of entries | [V] |
| 36 | 4 | i32 | First portal (chunk 9); unused, always −1 in the samples | [V] |
| 40 | 4 | i32 | Number of portals; unused, always 0 | [V] |
| 44 | 4 | i32 | Cluster index (chunk 5), or −1 for a leaf with no visibility information (solid) | [V] |
| 48 | 4 | i32 | Area index (chunk 6) | [V] |
| 52 | 4 | i32 | First leaf side (chunk 8), or −1 when the leaf has no sides | [V] |
| 56 | 4 | i32 | Number of leaf sides | [V] |

The leaf face list holds the faces that can be seen from inside the leaf. [V ranges; U meaning]

**Leaf sides** (8 bytes each): a plane index (i32) and a side (i32, 0 or 1). Together a leaf's sides are the planes that bound the leaf, plus extra bevel planes, which make collision tests with boxes reliable. Only leaves whose contents block movement (Solid, Window or Clip) have sides; all other leaves have first side −1 and count 0. [V: 3 893 blocking leaves with sides, 3 813 other leaves without] With side = 1 the plane is used with its normal and distance negated. Points inside the leaf then have negative signed distance from every side plane. [V ranges; U meaning]

**Contents flags.** The editor shows these names, so they are used here.

| Bit | Name | Meaning | |
|---|---|---|---|
| 0 | Solid | Solid and visible | [V] occurs |
| 1 | Window | Solid, visible, see-through | [V] occurs |
| 2 | Empty | Not solid but visible (water, lava and the like) | [V] occurs |
| 3 | Translucent | Visibility calculation sees through it | [V] occurs |
| 4 | Wavy | Visible, drawn with a wave effect | [U] |
| 5 | Detail | Not used to block visibility | [V] occurs |
| 6 | Clip | Solid but invisible | [U] |
| 7 | Hint | Extra split for the compiler, not visible | [V] occurs |
| 8 | Area | Separates areas (4.14), not visible | [V] occurs |
| 9 | Flocking | Marker, not a real content | [U] |
| 10 | Sheet | Thin surface | [U] |
| 11–15 | — | Reserved | [U] |
| 16–31 | User 1–16 | Free for the game | [V] bits 16 and 17 occur |

Contents values found in the samples include 0, `0x1`, `0x4`, `0x9`, `0x2A`, `0x2B`, `0x80`, `0x101`, `0x120`, `0x1000C`, `0x20001`, `0x2000C` and `0x2000D`. [V]

The contents that block movement are Solid, Window and Clip. The visible contents are Solid, Window, Empty and Wavy. [U]

### 4.11 Textures: headers (chunk 18), pixels (chunk 19) and palettes (chunk 23)

Texture header, 52 bytes:

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 32 | text | Texture name, zero-terminated, zero-padded. This is the name in the texture library the level was built from (3.1). | [V] |
| 32 | 4 | u32 | Flags: bit 0 = sky texture (used only for the sky box, made without smaller mip levels when drawn) | [V] |
| 36 | 4 | i32 | Width in pixels | [V] |
| 40 | 4 | i32 | Height in pixels | [V] |
| 44 | 4 | i32 | Offset of the pixels in chunk 19 | [V] |
| 48 | 4 | i32 | Palette index (chunk 23) | [V] |

Pixels: each texture has **four** mip levels stored back to back at its offset: W×H bytes, then (W/2)×(H/2), (W/4)×(H/4) and (W/8)×(H/8). Each byte is a palette index; rows run from top to bottom without padding. The original engine uses only the first level and makes smaller levels itself. [V layout and sizes; U usage]

Palettes: 768 bytes each, 256 entries of three bytes R, G, B. In the samples every texture has its own palette (palette count = texture count). [V]

Transparency: if any face that uses a texture has the Transparent surface flag (4.7), palette index 255 of that texture is fully transparent everywhere it is drawn. Otherwise textures are opaque. [U]

Sample textures are 32×32 to 256×256, all powers of two. [V]

### 4.12 Light data (chunk 20)

For a face with light data offset *o* ≥ 0, width W and height H:

| Position | Size | Meaning | |
|---|---|---|---|
| *o* | 1 | Format byte, always 1 (meaning RGB) | [V] 10 649 faces |
| *o* + 1 | W × H × 3 | Lightmap for the face's first light style | [V] |
| following | W × H × 3 each | One more lightmap for each further style in the face's style list | [V] |

Each lightmap is W × H samples in rows (row j = v direction, sample i = u direction), each sample three bytes R, G, B, 0–255. [V layout; U row direction]

**Light styles.** The four style bytes of a face list which styles its lightmaps belong to, in order; 255 ends the list. A face has 0 to 4 styles. The final light of a sample is the sum, over the face's styles, of the stored value × the style's current intensity, clamped to 255. [V style lists; U rule]

| Style | Behaviour | |
|---|---|---|
| 0 | Always full strength (factor 1) | [V] used by almost every lit face |
| 1–10 | Animated. The game supplies a pattern of letters for each style; each frame the pattern advances by one letter and wraps at its end. Letter *x* gives intensity (code(*x*) − 96) / 27, so "a" ≈ 0.04, "m" ≈ 0.48, "z" ≈ 0.96. | [U] |
| 11 | Animated wave effect computed by the engine instead of a letter pattern. The exact effect is not specified. | [U] |

Style lists found in the samples: (none), (0), (5), (0, 3), (0, 5), (0, 7), (0, 11), (0, 3, 5), (0, 3, 7), (0, 5, 11). [V]

Lights that the game adds while running (dynamic lights) and fog are added on top of the lightmap. They are not stored in the file. [U]

### 4.13 Visibility: clusters (chunk 5) and visibility data (chunk 21)

Leaves are grouped into **clusters**. For each cluster the file says which other clusters may be visible from it.

- Cluster element: one i32, the offset of the cluster's row in chunk 21, or −1 if it has no visibility row (everything is then treated as visible). [V]
- A row is a bit set with one bit per cluster of the world model (model 0's cluster count). Bit *i* is bit (*i* mod 8) of byte ⌊*i* / 8⌋, lowest bit first. A set bit means cluster *i* may be visible. [V layout; U meaning]
- The rows are **not compressed**. Each row is padded to a multiple of 4 bytes, and row *n* starts at *n* × padded length. Chunk 21 is exactly cluster count × padded length bytes. [V]

### 4.14 Areas (chunk 6) and area portals (chunk 7)

Areas are larger regions that doors can close off from each other.

- Area, 8 bytes: number of area portals (i32), first area portal (i32). [V]
- Area portal, 8 bytes: model index (i32) and the area on the far side (i32). [V]
- A region is visible only if its area can be reached from the viewer's area through area portals whose model the game currently counts as **open**. Models start closed or open as the game decides. [U]
- Area 0 is the "no area" entry. [U] The sample levels have 9 and 13 areas. [V]

### 4.15 Models (chunk 1)

Model 0 is the static world. Each further model is a group of brushes that can move as one, such as a door or a lift.

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | i32 | Root render node (chunk 2) | [V] |
| 4 | 4 | i32 | Root collision node (chunk 3); always 0 and unused | [V] |
| 8 | 12 | 3 × f32 | Bounding box minimum | [V] |
| 20 | 12 | 3 × f32 | Bounding box maximum | [V] |
| 32 | 12 | 3 × f32 | Origin: the point the model rotates about. Taken from the model's entity. (0, 0, 0) for the world. | [V] |
| 44 | 4 | i32 | First face | [V] |
| 48 | 4 | i32 | Number of faces | [V] |
| 52 | 4 | i32 | First leaf | [V] |
| 56 | 4 | i32 | Number of leaves | [V] |
| 60 | 4 | i32 | First cluster | [V] |
| 64 | 4 | i32 | Number of clusters | [V] |
| 68 | 8 | 2 × i32 | The areas on the two sides of the model, for models that separate areas; 0 otherwise | [V] |
| 76 | 4 | — | Slot used in memory only; arbitrary content in files | [V] |

A model's geometry is stored at its position in the editor, which is its closed or rest position. When the game moves a model, it applies a rotation about the model's origin plus a translation to all of the model's faces, nodes and leaves. [U]

### 4.16 Portals (chunk 9)

16 bytes each: a centre point (3 × f32) and a leaf index (i32). The chunk is empty in both samples and not used by the engine. [V empty]

### 4.17 Entity data (chunk 16)

Entities are the level's game objects: lights, player starts, items, doors and so on. They are stored as lists of text key/value pairs, exactly as the editor wrote them, except for the "Model" key described below.

Layout:

| Size | Type | Meaning | |
|---|---|---|---|
| 4 | i32 | Number of entities | [V] |
| per entity: 4 | i32 | Number of key/value pairs | [V] |
| per pair: 4 | i32 | Key length *k*, including the terminating zero | [V] |
| *k* | text | Key, zero-terminated | [V] |
| 4 | i32 | Value length *n*, including the terminating zero | [V] |
| *n* | text | Value, zero-terminated; may be empty (length 1) | [V] |

Keys are compared case-insensitively. [U]

**Special keys and entities.** These names are stored in the files:

| Key or value | Meaning | |
|---|---|---|
| Entity 0 | The world entity. It has no "classname". It holds level-wide settings: "TextureLib" (path of the texture library used at compile time, informational), "SkyAxis", "SkyRotation", "SkyDrawScale", and "SkyLeft", "SkyRight", "SkyTop", "SkyBottom", "SkyFront", "SkyBack" (texture names of the sky box). | [V] |
| "classname" | The entity's class. | [V] |
| "%name%" | The entity's unique name, used for references between entities. | [V] |
| classname "%Model%" | Marks the entity that owns a model's brushes. Its "Model" key holds the **model number** as decimal text (1, 2, …); the compiler writes it. Its "origin" is the model's rotation origin. | [V] |
| classname "%typedef%" | A class definition (below), not a real object. | [V] |
| "%typename%", "%defaultvalue%" | Used only inside class definitions. | [V] |
| Keys starting with "%" | Reserved; never treated as fields. | [U] |

**Class definitions.** A level carries the definitions of its entity classes, written by the editor from entity definition files (section 7.2). Each "%typedef%" entity contains:

- "%typename%" = the class name.
- Then, for each field of the class in order: a pair *field name* = *field type*, immediately followed by a pair "%defaultvalue%" = default value (often empty).

Field types:

| Type name | Value text | Meaning | |
|---|---|---|---|
| "int" | decimal integer | | [V] |
| "float" | decimal number | | [V] |
| "point" | three numbers separated by spaces | a position or vector in world coordinates | [V] |
| "color" | three numbers separated by spaces, R G B, 0–255 | a colour | [V] |
| "string" | any text | | [V] |
| "model" | the "%name%" of a "%Model%" entity | a reference to a moving model | [V] |
| "ptr" | ignored | space for the game to use while running; always starts empty | [V] |
| *a class name* | the "%name%" of another entity of that class | a reference to another entity | [V] |

An entity whose class has a definition becomes a typed object: each key matching a field is converted by its type. Classes without a definition are kept as plain key/value lists that the game can still query. Entity references may point forwards to entities later in the list. [U]

The sample levels define 32 classes, including "light", "spotlight", "PlayerStart", "DeathMatchStart", "Door", "MovingPlat", "ChangeLevel", item classes, "PathPoint" and effect classes. What the sample game does with each class is game behaviour, not part of this document. [V]

**Fog entities.** "FogLight" is the only class that the engine itself reads from the entity data, regardless of the game. Each one becomes a static fog sphere: "Origin" (point, centre), "Color" (R G B), "Brightness" (float) and "Radius" (float, world units). The sample levels contain 2 and 3 of them. Their visual effect is described in `ENGINE_REQUIREMENTS.md`. [V keys and counts; U effect]

**Light entities** are used by the compiler, not by the engine: "light" (intensity), "color" (R G B), "style" (light style 0–254) and "origin". The engine sees only their result in the lightmaps. [V keys; U use]

### 4.18 Sky settings (chunk 22)

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 12 | 3 × f32 | Rotation axis of the sky box | [V] |
| 12 | 4 | f32 | Rotation speed in degrees per minute | [V] value 5.0 |
| 16 | 24 | 6 × i32 | Texture index of each side, in this order: top, bottom, left, right, front, back; −1 = no texture | [V] |
| 40 | 4 | f32 | Draw scale of the sky textures (1.0 if the editor gave 0) | [V] |

The sky textures carry the sky flag (4.11). The sky is drawn wherever a face with the Sky surface flag is visible, as a box around the viewer that does not move with the viewer's position. [V flags; U rest]

### 4.19 Model motions (chunk 24)

This chunk holds **text**: the motion paths along which models move (for example a lift's route). Lines end with CR LF in the header and LF inside the motions.

```
Genesis_Motion_File v1.0
NumMotions <n>
ModelNum <m>
<one motion in the text motion format of section 5>
ModelNum <m>
<one motion>
...
```

- The first word must be "Genesis_Motion_File"; the version text after it is not checked. [V]
- "NumMotions" gives the number of motions that follow; each is preceded by a "ModelNum" line naming the model it belongs to. [V header lines; U rest]
- Each motion is a text motion as described in section 5 (it starts with "MOTN"). [V first motion]
- The original engine reads the motions one after another and then expects the next chunk header. A reader should instead jump to the end of the chunk, using its element count. [V chunk length; U advice]

A model's motion describes position and rotation over time relative to its stored position. The game decides when to play it. [U]

### 4.20 Worked example

From `samples/gtest/levels/genvs.bsp`, bytes 0–111:

```
00000000: 00 00 00 00 1c 00 00 00 01 00 00 00 47 42 53 50
00000010: 00 00 00 00 0f 00 00 00 cf 07 05 00 02 00 0b 00
00000020: 11 00 11 00 35 00 a8 02 01 00 00 00 50 00 00 00
00000030: 11 00 00 00 00 00 00 00 00 00 00 00 00 00 80 c5
00000040: 00 00 a0 c4 02 00 1d c5 00 00 56 45 00 00 80 44
00000050: 04 00 23 45 00 00 00 00 00 00 00 00 00 00 00 00
```

| Bytes | Value | Meaning |
|---|---|---|
| 0–11 | 0, 28, 1 | Chunk type 0 (header), element size 28, one element |
| 12–16 | "GBSP", 0 | Tag |
| 17–19 | 0 0 0 | Padding |
| 20–23 | 15 | Version 15 |
| 24–39 | 1999, 5, 2, 11, 17, 17, 53, 680 | Built Tuesday 11 May 1999, 17:17:53.680 |
| 40–51 | 1, 80, 17 | Chunk type 1 (models), 80 bytes per element, 17 models |
| 52–55 | 0 | Model 0 (the world): root render node 0 |
| 56–59 | 0 | Root collision node (unused) |
| 60–63 | `00 00 80 C5` = −4096.0 | Bounding box minimum X |
| 64–67 | `00 00 A0 C4` = −1280.0 | Minimum Y |
| 68–71 | `02 00 1D C5` ≈ −2512.0 | Minimum Z |
| 72–83 | 3424.0, 1024.0, ≈ 2608.0 | Bounding box maximum X, Y, Z |
| 84–95 | 0, 0, 0 | Origin of the world model |

The world model then continues with its face, leaf, cluster and area ranges and the unused 4-byte slot, followed by the other 16 models. The next chunk header (type 2, render nodes, 44 bytes, 3467 elements) starts at byte 40 + 12 + 17 × 80 = 1412. [V]

Further decoded values from the same file:

- First face: vertices 0–3 of the index list, plane 19, side 1, surface description 151, light data at offset 0, lightmap 5 × 2 samples, styles (0, 255, 255, 255) = style 0 only. [V]
- Surface description 151: U axis (1, 0, 0), V axis (0, −1, 0), shift (28, 32), draw scale (1, 1), flags 0, face light 300, reflectivity 1, opacity 255, mip bias 1, texture 14. [V]
- Sky settings: axis (0, 0, 1), 5 degrees per minute, side textures 31–36, draw scale 1. [V]
- Entity 0 (the world entity) begins: entity count 548, then 10 pairs, then key length 11, "TextureLib", value length 24, "D:\RC4\levels\gedit.txl". [V]

### 4.21 Checks

Script: a reader written from this section. For each `.bsp` it checks the chunk structure, element sizes, every index and offset range, plane normals and classes, polygon winding, that vertices lie on their plane, the lightmap size rule, the light data format byte, the visibility row layout, area portals, sky textures, the entity data and class references, and the motion text header.

| Check | Files | Pass | Fail | Notes |
|---|---|---|---|---|
| `.bsp` structure, sizes, ranges, entities, visibility | 2 | 2 | 0 | |
| Face vertices on their stored plane | 11 629 faces | 11 582 | 47 | Observation only (4.6); not counted as a file failure |
| Lightmap size formula in single precision | 10 649 lit faces | 10 649 | 0 | |
| Winding clockwise from the front | 11 629 faces | 11 629 | 0 | |

### 4.22 Gaps

- **Light style 11** (wave effect): the exact modulation is an internal effect and is not described.
- **How models move**: playing a model's motion and deciding when a door is "open" is game behaviour; see `ENGINE_REQUIREMENTS.md`.
- **Mirror, translucent and flat surfaces, hint, clip, wavy, flocking and sheet contents**: the flags are defined, but their exact drawing and collision effects are unverified.
- **The off-plane faces** in the samples (47 faces) are unexplained.

---

## 5. Actors (`.act`), bodies (`.bdy`) and motions (`.mot`)

An **actor** is an animated model: a skinned mesh (the *body*) with a bone hierarchy, its materials and bitmaps, plus any number of named animations (*motions*). The sample game uses actors for the player and enemy models, weapons, items and the turret. Actors do not refer to other files; everything is inside. [V]

Three file kinds are involved:

| Extension | Content | Samples |
|---|---|---|
| `.act` | Complete actor: header, body, motions | 10 [V] |
| `.bdy` | A body on its own, as made by the actor build tool. Same content as the "Body" member of an actor (5.3). | none [U] |
| `.mot` | One motion on its own, as made by the actor build tool, normally in the text form (5.6) | none [U] |

### 5.1 Overall structure

An actor file is a container (section 2) with these members:

| Member | Kind | Content | |
|---|---|---|---|
| "Header" | file, 16 bytes | Actor header (5.2) | [V] |
| "Body" | file | A complete **nested container** holding the body (5.3). Present only if the header says so. | [V] |
| "Motions" | folder | One member per motion, named "0", "1", "2", … in decimal, each a motion in binary form (5.5). The folder exists even when it is empty. | [V] |

Member names are matched without regard to case. [U] The order of the directory entries carries no meaning. [V]

### 5.2 Actor header

| Offset | Size | Type | Meaning | Valid values | |
|---|---|---|---|---|---|
| 0 | 4 | text | Signature "ACTR" | exactly that | [V] |
| 4 | 4 | u32 | Version | 0xF1 (241) | [V] |
| 8 | 4 | i32 | Has body: 1 = the "Body" member exists, 0 = none | 0 or 1 | [V] all samples 1 |
| 12 | 4 | i32 | Number of motions (members "0" … *n*−1 of "Motions") | ≥ 0 | [V] 0, 5 and 10 occur |

### 5.3 Body container

The body is itself a container (section 2) with:

| Member | Kind | Content | |
|---|---|---|---|
| "Geometry" | file | Mesh, bones and materials (5.4) | [V] |
| "Bitmaps" | folder | One bitmap per textured material, named by the material's index in decimal ("0", "3", "12", …). Each member is a complete bitmap file: native (section 3.2) or Windows BMP (section 3.4). | [V] all 43 sample bitmaps are 8-bit BMPs, 32 to 256 pixels per side |

### 5.4 Body geometry

All numbers are little-endian. Counts in this structure are **16-bit**; the largest allowed count is 61 439 (0xEFFF). [V layout; U limit]

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 4 | text | Signature "BOD^" (the fourth byte is `0x5E`) | [V] |
| 2 | 4 | u32 | Version 0xF1 | [V] |
| 3 | 24 | 6 × f32 | Overall bounding box (min X, Y, Z, max X, Y, Z). **Not valid** in the samples: every byte is `0xA5`. Readers must compute the box from the vertices. | [V] |
| 4 | 2 | i16 | Vertex count *V* | [V] |
| 5 | 24 × *V* | records | Vertices (table below) | [V] |
| 6 | 2 | i16 | Normal count *N* | [V] |
| 7 | 16 × *N* | records | Normals | [V] |
| 8 | 2 | i16 | Bone count *B* | [V] |
| 9 | 76 × *B* | records | Bones | [V] |
| 10 | — | string list | Bone names, *B* entries, in bone order (5.7) | [V] |
| 11 | 2 | i16 | Material count *M* | [V] |
| 12 | 16 × *M* | records | Materials | [V] |
| 13 | — | string list | Material names, *M* entries (5.7) | [V] |
| 14 | 4 | i32 | Number of detail levels *L*, 1 to 4 | [V] all samples 1 |
| 15 | per level | — | For each detail level, highest detail first: a u32 triangle count *T*, then 14 × *T* bytes of triangles | [V] |

The geometry member ends exactly after the last triangle list. [V]

**Vertex record (24 bytes).** Vertices are listed grouped by bone, in increasing bone order. [V]

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 12 | 3 × f32 | Position, **in the coordinate frame of the vertex's bone** (not in model space) | [V] |
| 12 | 4 | f32 | Texture coordinate u | [V] |
| 16 | 4 | f32 | Texture coordinate v | [V] |
| 20 | 1 | u8 | Detail-level mask: bit *k* set = the vertex is used at detail level *k* | [V] always 1 in samples |
| 21 | 1 | — | Padding (arbitrary) | [V] |
| 22 | 2 | i16 | Bone index | [V] |

**Normal record (16 bytes).**

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 12 | 3 × f32 | Unit normal, in the coordinate frame of its bone | [V] |
| 12 | 1 | u8 | Detail-level mask, as for vertices | [V] always 1 |
| 13 | 1 | — | Padding | [V] |
| 14 | 2 | i16 | Bone index | [V] |

**Bone record (76 bytes).**

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 12 | 3 × f32 | Bounding box minimum of the bone's own vertices, in the bone's frame | [V] |
| 12 | 12 | 3 × f32 | Bounding box maximum | [V] |
| 24 | 48 | transform | **Attachment**: the bone's placement relative to its parent bone (transform layout in 5.8) | [V] |
| 72 | 2 | i16 | Parent bone index, or −1 for a root bone | [V] |
| 74 | 2 | — | Padding | [V] |

- A parent always comes before its children in the list. [V]
- For a bone without vertices, the box is "empty": minimum 9·10⁹ on all axes, maximum −9·10⁹. [V]
- For a bone with vertices, the box is exactly the extent of those vertices' stored positions. [V 43 of 43 bones]

**Material record (16 bytes).**

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | u32 | Has-bitmap flag: non-zero = the "Bitmaps" folder holds a bitmap for this material. The value itself is meaningless. | [V] |
| 4 | 12 | 3 × f32 | Colour R, G, B, 0–255. The actor's computed lighting is multiplied by this colour ÷ 255 and clamped to 0–255. | [V values; U use] |

Sample values: all 43 textured materials have colour (255, 255, 255). All 16 untextured materials have (0, 0, 0), and only one of them is used by any triangle. [V]

**Triangle record (14 bytes).** Within a detail level, triangles are sorted by material. [V]

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 6 | 3 × i16 | Vertex indices | [V] |
| 6 | 6 | 3 × i16 | Normal indices, one per corner | [V] |
| 12 | 2 | i16 | Material index | [V] |

**Winding.** Seen from the side the corner normals face, triangle corners run **counter-clockwise** (2 730 of 2 765 sample triangles; the remaining 35 disagree with their normals). This is the opposite of level faces (4.1). [V]

**Texture coordinates.** (0, 0) and (1, 1) are opposite corners of the material's bitmap. Values outside 0–1 repeat the bitmap; samples range from −1.02 to 2.01. Which bitmap row v = 0 refers to is unverified. [V range; U rest]

### 5.5 Motion, binary form (members of "Motions")

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 4 | text | Signature "MTNB" | [V] |
| 2 | 4 | u32 | Version 0xF0 | [V] |
| 3 | 4 | u32 | Packed word: bits 0–15 = name length *n* including its terminating zero (0 = no name); bit 16 = keeps names (1 in all samples); bits 24–31 = node type (2 = simple motion; see below) | [V] |
| 4 | *n* | text | Motion name, zero-terminated, e.g. "Walk" | [V] |
| 5 | 4 | i32 | Path count *P* | [V] |
| 6 | 4 | i32 | Name checksum (5.7) of the bone-name list below | [V 15 of 15] |
| 7 | 4 | u32 | Flags: bit 0 = an event list follows; bit 1 = a bone-name list follows | [V] all samples 2 |
| 8 | — | event list | Only if flag bit 0 (5.9) | [U] no sample |
| 9 | — | string list | Only if flag bit 1: *P* bone names; path *i* animates the bone named in entry *i* (5.7) | [V] |
| 10 | — | paths | *P* paths in binary form (5.10) | [V] |

Node types: 0 = empty motion (nothing follows the name), 1 = a blend of other motions (cannot be stored in this version; such files are rejected), 2 = simple motion. [U, except 2: V]

The motion name is the name the game uses to request an animation. Name comparisons are **case-sensitive**. [V names; U comparison]

### 5.6 Motion, text form

The text form appears inside compiled levels (4.19) and in `.mot` files. It is a sequence of lines, ended by LF (a CR before the LF is allowed). [V] Keywords are matched case-insensitively at the start of the line. [U]

```
MOTN 0.F0
NameID <name, may be empty>
MaintainNames <0|1>
PathCount <P>
NameChecksum <decimal checksum>
Events <0|1>
  (if 1: an event list in text form, 5.9)
NameArray <0|1>
  (if 1: a string list in text form, 5.7)
PathArray <P>
  (P paths in text form, 5.10)
```

- The first line is the 4 signature bytes "MOTN", a space and the version: two hexadecimal numbers separated by a dot. Major × 256 + minor must be at least 0xF0. [V]
- "NameID" is optional. The other six keywords must all be present; the motion ends once all six have been read. [V order in samples; U rest]
- The bone names and checksum mean the same as in the binary form. [V]

### 5.7 String lists and the name checksum

A string list is an ordered list of short text strings (at most 254 characters each).

**Binary form:**

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 4 | text | "SBKB" | [V] |
| 2 | 4 | i32 | Number of strings *k* | [V] |
| 3 | 4 | u32 | Size *s* of the block that follows, in bytes | [V] |
| 4 | *s* | block | First *k* i32 offsets, then the strings, each zero-terminated. Offset *i* is the position of string *i*, counted from the start of this block (so the first offset is 4 *k*). | [V] |

**Text form:**

```
SBLK 0.F0
Strings <k>
<string 0>
...
<string k-1>
```

Each string occupies one whole line. [V]

**Name checksum.** Start with 0. For each string in order: add the character code of each of its characters (as signed 8-bit values), then multiply the total by 3. Use 32-bit signed arithmetic that wraps around. Example: the single string "FixedPath" has character sum 893, so its checksum is 893 × 3 = 2679. [V]

When a motion's checksum equals the checksum of the body's bone-name list, the paths line up with the bones one to one, in order. Otherwise each path is matched to the bone with the same name (case-sensitive). Either way the result is the same: each path drives the bone that has its name. Bones that no path names keep their previous local pose. [V checksums; U rest]

### 5.8 Transforms and the pose of a body

A stored transform is 12 f32 (48 bytes): a 3 × 3 rotation matrix row by row (first row first), then a translation (X, Y, Z). It maps a point p to R·p + t, with p a column vector. [V layout; U convention]

A **rotation key** is a unit quaternion stored as W, X, Y, Z. A rotation by angle θ (radians) about a unit axis a is (cos θ/2, a·sin θ/2). A positive angle turns counter-clockwise when you look down the axis from its tip (right-handed). As a matrix:

| Row | Column 1 | Column 2 | Column 3 |
|---|---|---|---|
| 1 | 1 − 2(Y² + Z²) | 2(XY − ZW) | 2(XZ + YW) |
| 2 | 2(XY + ZW) | 1 − 2(X² + Z²) | 2(YZ − XW) |
| 3 | 2(XZ − YW) | 2(YZ + XW) | 1 − 2(X² + Y²) |

[V quaternions are unit length in all samples; U convention]

**Posing.** At time *t*, each bone gets a local rotation R(t) and local translation T(t) from its path (5.10). Let L = the transform [R(t) | T(t)] and A = the bone's attachment. Then:

- the bone's world transform W = W(parent) · A · L;
- for a root bone, W(parent) is the actor's placement in the world;
- a vertex is drawn at W(its bone) · position, and its normal is the rotation part of W(its bone) applied to the stored normal.

With no motion applied (L = identity for every bone) the body is in its rest pose. Each vertex follows exactly one bone; there are no blend weights. [U]

### 5.9 Event lists

An event list attaches text strings to points in time, for the game to react to (for example footstep sounds). None of the samples contain events.

**Binary form:** "TKEB"; u32 version 0xF0; u32 text size *d*; *d* bytes of zero-terminated strings; i32 event count *e*; i32 record size (8); then *e* records of (f32 time, u32 offset of the event's string within the text bytes), in increasing time order. [U]

**Text form:**

```
TKEV 0.F0
DataSize <d>
TimeKeys <e>
<time> <offset>
<event text>
...   (one pair of lines per event)
```

[U]

### 5.10 Paths and key lists

A **path** animates one bone: a rotation channel (quaternion keys) and a translation channel (vector keys). Either channel may be absent. Times are in seconds. [V presence; U unit]

**Interpolation codes.** Each key list carries its own code (0–2):

| Channel | Code | Meaning |
|---|---|---|
| Translation | 0 | Linear |
| Translation | 1 | Cubic Hermite, tangents from neighbouring keys |
| Translation | 2 | Cubic Hermite with all tangents zero (ease in and out at every key) |
| Rotation | 0 | Linear on the four quaternion components, then normalised |
| Rotation | 1 | Spherical linear (slerp) |
| Rotation | 2 | Spherical quadrangle (squad) |

The path header also stores a code per channel, on a combined scale: 0–2 for translation as above, and rotation as 3 + its key-list code. [V] The key list's own code takes precedence. [U] Samples use translation code 1 and rotation code 1 (header: 1 and 4) throughout. [V]

**Binary path:**

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 4 | u32 | Header: bits 16–31 = 0x1001; bit 0 = rotation keys present; bit 1 = translation keys present; bits 2–8 = rotation code (combined scale); bits 9–15 = translation code | [V] |
| 2 | — | key block | Translation keys, if bit 1 | [V] |
| 3 | — | key block | Rotation keys, if bit 0 | [V] |

Note the order: translation comes first in the binary form but second in the text form. [V]

**Binary key block:**

| Order | Size | Type | Meaning | |
|---|---|---|---|---|
| 1 | 4 | i32 | Size of the rest of the block, in bytes | [V] |
| 2 | 4 | u32 | Packed word: bits 16–23 = interpolation code (0–2); bits 8–15 = storage options; bit 0 = looped | [V] |
| 3 | 4 | u32 | Key count *k* | [V] |
| 4 | — | f32 | Times: if storage bit 1 is set, two values (first time, step), with key *i* at first + *i* × step; otherwise *k* times | [V] |
| 5 | — | f32 | Values: for translation, *k* × (X, Y, Z). For rotation with storage bit 0 set ("hinge"), an axis (X, Y, Z) followed by *k* angles in radians, each key being the rotation by that angle about the axis. For rotation without bit 0, *k* × (W, X, Y, Z). | [V] |

Storage options seen in samples: 0, 1 (rotation only), 2 and 3. [V]

**Text path:**

```
PATH 0.F2
Rotation <present 0|1> <rotation code, combined scale>
  (if present: a text key list)
Translation <present 0|1> <translation code>
  (if present: a text key list)
```

**Text key list:**

```
Keys <k> <interpolation code 0-2> <storage options> <looped 0|1>
<first time> <step> ...        (only if storage bit 1; extra words on the line are ignored)
<X> <Y> <Z> ...                (only for rotation with storage bit 0: the hinge axis)
<one line per key>
```

Each key line holds the key's time (omitted when storage bit 1 is set) followed by its value: W X Y Z for a rotation, a single angle for a hinge rotation, or X Y Z for a translation. [V for storage 0 and 2]

Older text path versions: version 0.F1 lines have no code after the present flag (code 0). Version 0.F0 starts with a line "Looped <0|1>", followed by "Rotation" and "Translation" lines in a different channel format. Neither occurs in the samples. [U]

**Sampling a channel at time *t*:**

- Looped: *t* is wrapped into the range from the first to the last key time. Otherwise, times before the first key take the first key's value and times after the last key take the last key's value. [U]
- Between keys *i* and *i*+1: s = (t − tᵢ) / (tᵢ₊₁ − tᵢ). [U]
- Linear translation: Pᵢ + s (Pᵢ₊₁ − Pᵢ). [U]
- Hermite translation: P(s) = (2s³ − 3s² + 1) Pᵢ + (−2s³ + 3s²) Pᵢ₊₁ + (s³ − 2s² + s) Doutᵢ + (s³ − s²) Dinᵢ₊₁. With Nᵢ = tᵢ₊₁ − tᵢ, an inner key has Doutᵢ = (Pᵢ₊₁ − Pᵢ₋₁) · Nᵢ / (Nᵢ₋₁ + Nᵢ) and Dinᵢ = (Pᵢ₊₁ − Pᵢ₋₁) · Nᵢ₋₁ / (Nᵢ₋₁ + Nᵢ). For a list that is not looped, both tangents of the first key are P₁ − P₀ and both of the last key are Pₙ − Pₙ₋₁. A looped list with at least 3 keys treats key *n*−2 as the predecessor of key 0 (spacing tₙ − tₙ₋₁) and key 1 as the successor of the last key (spacing t₁ − t₀). With code 2 every tangent is zero. [U]
- Slerp and squad: first, starting from the second key, each key's quaternion is negated where needed so that it lies on the same side as the previous key (non-negative dot product). Slerp then interpolates along the arc between the two keys as they are (it does not pick the shorter arc again). Squad uses the standard construction: for each key a corner quaternion aᵢ = qᵢ · exp(−(ln(qᵢ⁻¹ qᵢ₋₁) + ln(qᵢ⁻¹ qᵢ₊₁)) / 4), with the same rules at the ends as Hermite. The result is slerp(slerp(qᵢ, qᵢ₊₁, s), slerp(aᵢ, aᵢ₊₁, s), 2s(1 − s)). [U]

The length of a motion is the largest key time over all its paths. [U]

### 5.11 Worked example

`samples/gtest/Actors/sammo.act` (4 596 bytes). Its container directory lists "Header" (16 bytes at file offset 24), "Body" (4 379 bytes at offset 40) and an empty "Motions" folder.

Header member, file bytes 24–39:

```
41 43 54 52  f1 00 00 00  01 00 00 00  00 00 00 00
```

"ACTR", version 0xF1, has body = 1, motion count = 0.

Inside the body container: "Geometry" (2 077 bytes) and "Bitmaps/0" (2 102 bytes, a Windows BMP starting `42 4d`, 32 × 32 pixels, 8 bits per pixel). Geometry bytes 0–63:

```
42 4f 44 5e f1 00 00 00 a5 a5 a5 a5 a5 a5 a5 a5
a5 a5 a5 a5 a5 a5 a5 a5 a5 a5 a5 a5 a5 a5 a5 a5
18 00 ba f9 c4 3f 34 75 b0 40 bb 5f 85 3e f5 bb
28 3f e4 84 19 3e 01 00 00 00 9b 90 c1 40 b2 54
```

| Bytes | Value | Meaning |
|---|---|---|
| 0–3 | "BOD^" | Signature |
| 4–7 | 0xF1 | Version |
| 8–31 | `a5` × 24 | Bounding box: not valid |
| 32–33 | 24 | 24 vertices |
| 34–45 | 1.5389, 5.5143, 0.2605 | Vertex 0 position, in bone 0's frame |
| 46–53 | 0.6591, 0.1499 | Vertex 0 u, v |
| 54 | 1 | Detail-level mask |
| 55 | 0 | Padding |
| 56–57 | 0 | Bone 0 |
| 58– | | Vertex 1 … |

Further on: 24 normals (the first is (0.9784, −0.2066, 0) on bone 0); 2 bones at byte 996; then the bone-name list:

```
53 42 4b 42  02 00 00 00  15 00 00 00  08 00 00 00  0d 00 00 00
52 4f 4f 54 00  52 4f 54 41 54 4f 52 00
```

"SBKB", 2 strings, block size 21; offsets 8 and 13; "ROOT" and "ROTATOR". Bone 0 ("ROOT") is a root with an identity attachment. Bone 1 ("ROTATOR") has parent 0, attachment translation (0, 0, 62.07) and no vertices, so its box is the empty marker. One material, "Material #4", textured, colour (255, 255, 255). One detail level with 60 triangles; the first uses vertices 0, 1, 2, normals 0, 1, 2 and material 0. [V]

### 5.12 Checks

Script: a reader written from this section. For each `.act` it reads the container, header, body and every motion, then checks: exact member sizes, the counts and every index, parent order, bone boxes against their vertices, material bitmap flags against the bitmap members, triangle winding against the normals, motion checksums against the stored names, motion names against the body's bone names, key-block sizes and increasing key times. A second script reads the text motions in both compiled levels.

| Check | Items | Pass | Fail | Notes |
|---|---|---|---|---|
| `.act` files, all checks | 10 | 10 | 0 | |
| Binary motions (parse to exact length, checksum) | 15 | 15 | 0 | 5 in one actor, 10 in another |
| Motion bone names equal the body's bone list | 15 | 15 | 0 | |
| Bone box equals the bone's vertex extent | 43 bones with vertices | 43 | 0 | 96 bones without vertices all use the empty marker |
| Triangle winding counter-clockwise from the normal side | 2 765 | 2 730 | 35 | Observation, not a file failure |
| Text motions inside levels (parse, checksum, uses the whole chunk) | 39 | 39 | 0 | 14 + 25 |

### 5.13 Gaps

- **Event lists**, **hinge rotation in text form**, **looped key lists**, **squad** and **linear** interpolation, **more than one detail level** and **node types 0 and 1**: described from what the files allow but absent from the samples.
- **v direction of texture coordinates** and the treatment of back faces when drawing actors: unverified.
- **How the game chooses detail levels**, blends motions and lights actors: engine behaviour, see `ENGINE_REQUIREMENTS.md`.
- **`.key` and `.nfo` files** (inputs and side files of the actor build tool): see section 7.9.

---

## 6. Editable level (`.3dt`)

The editable level is the level editor's own save file. It holds the level as the designer built it: convex **brushes** (solid blocks and cutting blocks) with per-face texture settings, the **entities** (game objects), **models** (groups of brushes that can move, with their motion), **groups** (editor organisation), the **sky** settings, the **compiler settings**, and editor view state. The level compiler never reads it directly. The editor converts it into a compiler input file (section 7.1), and the compiler turns that into a compiled level (section 4). Section 6.15 lists what is known about that conversion. [V]

The samples are version **1.31**. The original editor writes 1.32. A later editor variant (RealityFactory) writes 1.33 and 1.34 (6.14). [V samples; U rest]

### 6.1 Lexical rules

- Plain 8-bit text. Lines end with LF; CR characters are ignored wherever they appear. [V LF; U CR]
- The file is a sequence of **tokens** separated by spaces, tabs, CR or LF. Indentation, line breaks and blank space carry no meaning. [V]
- **Keywords** are words such as `Brush` or `NumPoints`. They are case-sensitive and must appear exactly where this section shows them. A reader can treat a keyword as a label for the value(s) that follow. [V order; U case]
- **Numbers**: integers in decimal (optionally with a leading `-`); floating-point values written with six decimals (e.g. `671.999878`), read as ordinary decimal numbers. [V]
- **Quoted strings**: text between double quotes. Inside, a backslash makes the next character literal: `\"` is a quote and `\\` is a backslash. Paths therefore appear as `".\\gedit.txl"`. A quoted string may be empty (`""`). [V]
- **Unquoted words** consist of letters, digits, `_`, `%`, `*` and path punctuation. Entity keys are unquoted words (e.g. `%name%`). [V]
- Other control characters (0–8, 11, 12, 14–31) are not allowed outside quoted strings. [U]
- Exception: each model's motion (6.8) is embedded as raw lines in the text motion format of section 5.6 and must be read line by line. [V]

### 6.2 Overall order

Each part follows the previous one directly. *Version* gives the first file version that contains the part; files of older versions omit it.

| # | Part | Since version | |
|---|---|---|---|
| 1 | Header (6.3) | all | [V] |
| 2 | Brush list (6.4–6.6) | 1.15 (earlier: a flat list of brushes) | [V] |
| 3 | Entity list (6.7) | all | [V] |
| 4 | Model list (6.8) | 1.2 | [V] |
| 5 | Group list (6.9) | 1.3 | [V] |
| 6 | Sky (6.10) | 1.12 | [V] |
| 7 | Compiler settings (6.11) | 1.20 | [V] |
| 8 | Editor state: `ShowGroups`, entity visibility, grid, `BspRebuild`, views, brush templates, `TemplatePos` (6.12) | 1.20 | [V] |
| 9 | `DrawScale`, `LightmapScale` (6.12) | 1.22 | [V] |

Nothing follows the last value. [V]

### 6.3 Header

```
3dtVersion 1.31
TextureLib ".\\gedit.txl"
HeadersDir "..\\src;..\\src\\fx;..\\src\\game"
NumEntities 500
NumModels 16
NumGroups 6
```

| Keyword | Value | Meaning | |
|---|---|---|---|
| `3dtVersion` | *major*.*minor* | File version, read as two integers (1.31 = major 1, minor 31; 1.4 is minor 4, which is older than 1.31). Files with a major version above 1 are rejected. | [V] |
| `TextureLib` | quoted path | Texture library (section 3.1) holding every texture named in the level, relative to the level file's folder | [V] |
| `HeadersDir` | quoted list | Folders, separated by `;`, that hold the entity definition files (7.2) the editor reads to learn the entity classes. Relative to the level file. Since 1.31. | [V] |
| `NumEntities` | integer | Number of entities in the entity list | [V] |
| `NumModels` | integer | Number of models in the model list | [V] |
| `NumGroups` | integer | Number of groups in the group list. Since 1.3. | [V] |

Older versions: before 1.16 a `PalLoc` path came before the texture library, and before 1.18 the library was given as `WadLoc` followed by an unquoted path. Before 1.15 a `NumBrushes` count followed `TextureLib`. [U]

### 6.4 Brush list

```
Brushlist <count>
<count brushes>
```

A brush list holds *count* brushes in order. **The order matters** (6.6). Brushes of all models and of the world are mixed in one list. [V]

### 6.5 Brush

```
Brush "grass3"
	Flags 1025
	ModelId 0
	GroupId 3
	HullSize 16.000000
	Type 1
	<Brushlist ... if Type is 1, BrushFaces ... if Type is 2>
```

| Keyword | Value | Meaning | |
|---|---|---|---|
| `Brush` | quoted name | Brush name for the designer, often the texture name; "NoName" if none. Unquoted before 1.24. | [V] |
| `Flags` | integer | Brush flags (table below) | [V] |
| `ModelId` | integer | 0 = part of the static world; otherwise the id of the model (6.8) the brush belongs to | [V] |
| `GroupId` | integer | Group (6.9) the brush belongs to; 0 = the default group | [V] |
| `HullSize` | float ≥ 1 | For hollow brushes: the wall thickness in world units. Values below 1 are raised to 1. | [V] |
| `Type` | 1 or 2 | 1 = **group brush**: a nested brush list follows. 2 = **simple brush**: a face list follows. | [V] |

Versions 1.17 to 1.26 have a `Translucency` integer (0–255) after `HullSize`, which applies to every face of the brush. [U]

A simple brush is a closed convex solid: its faces are the boundary of the intersection of the half-spaces behind their planes. It has at least 4 faces. [V]

**Brush flags.** The names are shown in the editor's brush dialog.

| Bit | Value | Name | Meaning | |
|---|---|---|---|---|
| 0 | 0x1 | Solid | Solid, visible | [V] |
| 1 | 0x2 | Window | Solid, visible, see-through | [V] |
| 2 | 0x4 | Wavy | Visible with wave effect | [U] |
| 3 | 0x8 | Detail | Not used to split visibility | [V] |
| 4 | 0x10 | Hollow cut | The inner cutting part of a hollow brush | [V] |
| 5 | 0x20 | Translucent | Old files only. On loading, the flag is removed and every face of the brush gets the face Transparent flag instead. | [U] |
| 6 | 0x40 | Empty | Not solid but visible (water and the like) | [V] |
| 7 | 0x80 | Subtract | A cutting brush (6.6) | [V] |
| 8 | 0x100 | Clip | Solid but invisible | [U] |
| 9 | 0x200 | Flocking | Marker for flocking objects | [U] |
| 10 | 0x400 | Hollow | Group brush forming a hollow shell (6.6) | [V] |
| 11 | 0x800 | Sheet | Thin brush made of one double-sided face. Since 1.29. | [U] |
| 12 | 0x1000 | Hidden | Hidden in the editor | [U] |
| 13 | 0x2000 | Locked | Cannot be edited in the editor | [U] |
| 14 | 0x4000 | Hint | Extra split for the visibility calculation | [V] |
| 15 | 0x8000 | Area | Area separator (section 4.14) | [V] |
| 16–31 | | User 1–16 | Passed unchanged to the compiled contents (4.10) | [V] bits 16 and 17 occur |

Values found in the samples: 1, 9, 10, 64, 72, 128, 145, 153, 1025, 1033, 16384, 32769, 65608, 131144. [V]

### 6.6 How brushes combine

These rules give the level's solid geometry. They are what the designer sees in the editor, and what the compiler is given.

- **Ordinary brushes** (no Subtract flag) add their volume, with the contents their flags give. [V]
- **Subtract brushes** remove their volume from every ordinary brush **of the same model that comes earlier in the brush list**. They do not affect brushes that come after them, and they never appear in the compiled level themselves. [U]
- **Hollow brushes** are group brushes (Type 1, flag 0x400) with two children. The first is the outer simple brush, carrying the same flags. The second is an inner simple brush flagged Hollow cut + Subtract + Solid (value 145, plus Detail if the outer one has it). The inner brush is the outer shape shrunk inward by `HullSize`, and it removes its volume from the outer brush only, leaving a shell of that thickness. [V structure; U semantics]
- **Other group brushes** simply hold their children, which follow the same rules as top-level brushes. [V]
- Brushes of a model (`ModelId` ≠ 0) form that model's geometry, separately from the world. [V]

### 6.6a Face list and face

```
	BrushFaces 6
		NumPoints 4
		Flags 512
		Light 300
		MipMapBias 1.000000
		Translucency 0.000000
		Reflectivity 1.000000
			Vec3d 1024.000000 671.999878 -527.999756
			Vec3d 1024.000000 671.999878 967.999756
			Vec3d -1296.000000 671.999878 967.999756
			Vec3d -1296.000000 671.999878 -527.999756
			TexInfo Rotate 0 Shift 0 0 Scale 1.000000 1.000000 Name "bkrock"
		LightScale 1.000000 1.000000
```

| Keyword | Value | Meaning | |
|---|---|---|---|
| `BrushFaces` | integer ≥ 4 | Number of faces that follow | [V] |
| `NumPoints` | integer ≥ 3 | Number of `Vec3d` points | [V] |
| `Flags` | integer | Face flags (table below) | [V] |
| `Light` | integer | Light emitted when the face is a light source (Light flag); default 300 | [V values; U meaning] |
| `MipMapBias` | float | Always 1.0 in samples; copied to the compiled level | [V] |
| `Translucency` | float 0–255 | Opacity for transparent and mirror faces; copied to the compiled level's opacity (4.7). Samples use 0, 50, 100, 255. | [V] |
| `Reflectivity` | float | Copied to the compiled level (4.7); samples 0.5 and 1.0 | [V] |
| `Vec3d` × NumPoints | 3 floats | Corner points in world coordinates (section 4.1), **clockwise as seen from outside the brush** | [V 6 235 faces] |
| `TexInfo Rotate` | integer, degrees | Texture rotation | [V] |
| `Shift` | 2 integers | Texture shift in U and V, in texture pixels | [V] |
| `Scale` | 2 floats | Texture scale in U and V: world units per texture pixel | [V] |
| `Name` | quoted text | Texture name in the texture library (unquoted before 1.24); the lookup ignores case | [V] |
| `LightScale` | 2 floats | Lightmap scale in U and V: lightmap samples are 16 × LightScale world units apart (6.15). Since 1.17. | [V] |
| `Transform` | 12 floats | Only from 1.32: the texture-lock orientation (layout as in section 5.8) | [U] |
| `Pos` | 3 floats | Only from 1.32: the texture-lock reference point | [U] |

Faces are flat and convex. The plane normal is the normalised cross product (P₀ − P₁) × (P₂ − P₁); it points out of the brush. In the samples 4 of 6 235 faces are not quite flat (more than 0.01 units off). [V]

Older versions: before 1.8 there is no `Flags`; from 1.8 to 1.24 a `FaceValue` float follows `Flags`. `Light` appears from 1.13, `MipMapBias` from 1.25, `Translucency` and `Reflectivity` from 1.27. Before 1.4 the file used left-handed coordinates: points are in reverse order and Z is negated. [U]

**Face flags.**

| Bit | Value | Meaning | Compiled flag (4.7) | |
|---|---|---|---|---|
| 0 | 0x1 | Mirror | Mirror | [V] |
| 1 | 0x2 | Full bright | Full bright + No lightmap | [V] |
| 2 | 0x4 | Sky | Sky + Full bright + No lightmap | [V] |
| 3 | 0x8 | Light source | Light source | [V] |
| 4 | 0x10 | Selected (editor only, cleared on loading) | — | [U] |
| 5 | 0x20 | Fixed hull: the face does not move when the brush is hollowed | — | [V occurs; U meaning] |
| 6 | 0x40 | Gouraud | Gouraud + No lightmap | [V] |
| 7 | 0x80 | Flat | Flat + No lightmap | [U] |
| 8 | 0x100 | Texture locked: texture follows the brush when it is moved or rotated (uses `Transform` and `Pos`) | — | [U] |
| 9 | 0x200 | Visible | — | [V] set on almost all faces |
| 10 | 0x400 | Sheet: visible from both sides | — | [U] |
| 11 | 0x800 | Transparent (since 1.30) | Transparent | [V] |

Values found: 512, 514, 516, 520, 544, 576, 608, 2560, 2561. [V]

**Texture projection.** Every face uses a world-aligned projection chosen by its normal n = (nx, ny, nz):

- If |ny| > |nx|: use the Z axis if |nz| > |ny|, otherwise the Y axis.
- Otherwise use the Z axis if |nz| > |nx|, otherwise the X axis.

With r the face's `Rotate` in degrees, let c = cos(−r) and s = sin(−r). The unscaled texture axes U₀ and V₀ are:

| Axis chosen | U₀ | V₀ |
|---|---|---|
| X | (0, s, c) | (0, −c, s) |
| Y | (c, 0, s) | (−s, 0, c) |
| Z | (c, s, 0) | (s, −c, 0) |

Let *a* and *b* be the face's two `Scale` values and *h* and *k* its two `Shift` values. A point P on the face gets texture pixel coordinates s = dot(P, U₀) ÷ *a* + *h* and t = dot(P, V₀) ÷ *b* + *k*. [V via 6.15]

Faces with the texture-locked flag (1.32) instead take U₀ and V₀ from the first and second **columns** of `Transform` after a further rotation by −r about the local Z axis. Their shifts are reduced by dot(axis ÷ scale, `Pos`). [U]

### 6.7 Entity list

```
Class CEntList
EntCount 500
CurEnt 0
CEntity
eStyle 0
eOrigin -64 927 1965 2
eFlags 0
eGroup 1
ePairCount 6
Key classname Value "light"
Key color Value "139 197 231"
Key light Value "400"
Key origin Value "-64 927 1965"
Key style Value "0"
Key %name% Value "light1"
End CEntity
...
```

| Keyword | Value | Meaning | |
|---|---|---|---|
| `Class CEntList` | — | Fixed start of the list | [V] |
| `EntCount` | integer | Number of entities (equals `NumEntities`) | [V] |
| `CurEnt` | integer | Ignored | [V] |
| `CEntity` | — | Start of an entity | [V] |
| `eStyle` | 0 or 1 | 0 = point entity (has a position); 1 = brush-related entity (samples: the "ModelController" class) | [V values; U meaning] |
| `eOrigin` | 3 numbers + 1 integer | Entity position in world coordinates, then an integer that is always 2 in the samples and is ignored | [V] |
| `eFlags` | integer | Editor state: 1 selected, 2 active, 4 hidden, 8 locked | [V 0 and 4 occur] |
| `eGroup` | integer | Group id (6.9) | [V] |
| `ePairCount` | integer | Number of key/value pairs | [V] |
| `Key` *k* `Value` "*v*" | word, quoted text | One property. The key is an unquoted word, the value a quoted string. | [V] |
| `End CEntity` | — | End of the entity | [V] |

Before 1.21 an `eRenderOrigin` (3 numbers + 1 integer) followed `eOrigin`. Before 1.14 the key/value pairs were lines beginning `K ` and `V `. [U]

Entity semantics:

- `classname` names the entity's class, defined in the entity definition files (7.2). The same keys and value formats are used as in the compiled level (4.17). [V]
- The editor keeps the class's position field (usually `origin`) equal to `eOrigin`, written as three whole numbers: the fractional part is cut off. [V]
- `%name%` is a unique name made from the class name and a running number ("light1", "light2", …). Entities refer to each other by these names. [V]
- Entities of class "Camera" are editor-only (they store the editor's view camera) and are not passed to the compiled level. [V]
- There is no world entity in the file; the compiled level's world entity is built from the header and the sky settings (6.15). [V]

### 6.8 Model list

```
Model "lift1"
	ModelId 1
	CurrentKeyTime 0.000000
	Transform
1.000000 0.000000 0.000000 0.000000 1.000000 0.000000 0.000000 0.000000 1.000000 2360.000000 -924.000000 0.000000 
	Motion 1
MOTN 0.F0
...  (a text motion, section 5.6)
```

| Keyword | Value | Meaning | |
|---|---|---|---|
| `Model` | quoted name | Model name; unique; used as the "%name%" of its "%Model%" entity in the compiled level and by entity fields of type "model". Unquoted before 1.19. | [V] |
| `ModelId` | integer ≥ 1 | Id used by brushes' `ModelId` | [V] |
| `CurrentKeyTime` | float, seconds | The motion time at which the editor currently shows the model. Since 1.7. | [V] |
| `Transform` | 12 floats | The model's current placement (layout as in 5.8). Its translation is the model's **origin**, the point it rotates about. | [V] |
| `Motion` | 0 or 1 | 1 = a text motion follows (since 1.5) | [V] |

The motion follows immediately, as raw lines. It has one path, whose bone name is "PathInfo". Key times are seconds from the start; translation keys are offsets from the model's position at time 0. Each model has at least one key (time 0, no movement). [V]

### 6.9 Group list

```
Group "power_station"
	GroupId 1
	Visible 1
	Locked 0
Color 255.000000 255.000000 255.000000
```

Groups only organise the level in the editor. `Visible` and `Locked` are 0/1 editor states. `Color` (since 1.9) is the colour the group is drawn in, R G B 0–255. Group 0 ("Default") always exists. [V]

### 6.10 Sky

```
Sky
1 "cloudbox_LF"
1 "cloudbox_RT"
1 "cloudbox_UP"
1 "cloudbox_DN"
1 "cloudbox_FR"
1 "cloudbox_BK"
Axis 0.000000 0.000000 1.000000
Speed 5.000000
Scale 1.000000
```

Six lines, each with a use flag (0/1) and a texture name, in this order: **left, right, top, bottom, front, back**. Then the rotation axis, the speed in degrees per minute (since 1.26) and the texture scale (since 1.28). Before 1.14 the names were unquoted. [V]

### 6.11 Compiler settings

The settings the designer last used for compiling. Fixed order:

| Keyword | Type | Meaning | |
|---|---|---|---|
| `CompileInfo` | — | Start | [V] |
| `Filename` | quoted path | Compiler input file to write (section 7.1) | [V] |
| `Vis` | 0/1 | Calculate visibility | [U] |
| `Light` | 0/1 | Calculate lighting | [U] |
| `Bsp` | 0/1 | Build the partition | [U] |
| `Preview` | 0/1 | Start the preview program afterwards | [U] |
| `MinLight` | 0/1 | Apply the minimum light below | [U] |
| `SuppressHidden` | 0/1 | Leave out hidden brushes | [U] |
| `EntitiesOnly` | 0/1 | Update only the entities of an existing compiled level | [U] |
| `VisDetail` | 0/1 | Treat detail brushes as normal brushes for visibility | [U] |
| `Verbose` | 0/1 | Lighting: detailed messages | [U] |
| `ExtraSamples` | 0/1 | Lighting: extra samples per lightmap sample | [U] |
| `LightScale` | float | Lighting: overall intensity scale | [U] |
| `Radiosity` | 0/1 | Lighting: bounce light between surfaces | [U] |
| `NumBounce` | integer | Lighting: number of bounces | [U] |
| `PatchSize` | float | Lighting: size of the surface pieces used for bouncing | [U] |
| `FastPatch` | 0/1 | Lighting: faster, less exact bouncing | [U] |
| `ReflectScale` | float | Lighting: scale applied to bounced light | [U] |
| `MinLight` | 3 floats | Lighting: minimum light, R G B | [U] |
| `VisVerbose`, `FullVis`, `SortPortals` | 0/1 each | Visibility: messages, full (slow) calculation, portal sorting | [U] |
| `BspVerbose`, `EntityVerbose` | 0/1 each | Messages | [U] |

Note that `MinLight` occurs twice: first as an on/off flag, then as a colour. [V]

### 6.12 Editor state

None of this affects the compiled level. Fixed order:

| Keyword | Value | Meaning | |
|---|---|---|---|
| `ShowGroups` | integer | Which groups are shown | [V] |
| `EntityVis` *n* | integer, then *n* × (quoted class name, 0/1) | Whether each entity class is shown in the editor | [V] |
| `Grid`, `Type`, `Snap`, `Metric`, `Texel`, `Rotation` | integers | Grid on/off, grid and snap kinds, snap size in metric and texel modes, rotation snap in degrees | [V values; U meaning] |
| `BspRebuild` | 0/1 | The editor's preview partition needs rebuilding | [U] |
| `TexturedView`, `TopView`, `FrontView`, `SideView` | each: integer, then `Zoom` float, `PitchRollYaw` 3 floats, `CamPos` 3 floats | Saved state of the four editor views | [V] |
| `ArchTemplate`, `BoxTemplate`, `ConeTemplate`, `CylinderTemplate`, `SpheroidTemplate`, `StaircaseTemplate` | keyword followed by named values | Last-used settings of the editor's shape generators (6.12a) | [V] |
| `TemplatePos` | 3 floats | Where the next generated shape is placed | [V] |
| `DrawScale` | float | Default texture scale for new faces; 1.0 in samples | [V value; U meaning] |
| `LightmapScale` | float | Default lightmap scale for new faces; 3.0 in samples | [V value; U meaning] |

**6.12a Template blocks** (keywords in order; i = integer, f = float):

| Block | Values |
|---|---|
| `ArchTemplate` | NumSlits i, Thickness f, Width f, Radius f, WallSize f, Style i, EndAngle f, StartAngle f, TCut i |
| `BoxTemplate` | Solid i, TCut i, TSheet i (since 1.29), Thickness f, XSizeBot f, XSizeTop f, YSize f, ZSizeBot f, ZSizeTop f |
| `ConeTemplate` | Style i, Width f, Height f, VerticalStrips i, Thickness f, TCut i |
| `CylinderTemplate` | BotXOffset f, BotXSize f, BotZOffset f, BotZSize f, Solid i, Thickness f (since 1.23), TopXOffset f, TopXSize f, TopZOffset f, TopZSize f, VerticalStripes i, YSize f, RingLength f, TCut i |
| `SpheroidTemplate` | HorizontalBands i, VerticalBands i, YSize f, Solid i, Thickness f, TCut i |
| `StaircaseTemplate` | Height f, Length f, NumberOfStairs i, Width f, MakeRamp i, TCut i |

[V for 1.31]. "Solid" 0 means the shape is made hollow with the given thickness; "TCut" 1 means the shape is made as a subtract brush. [U]

### 6.13 Version summary

| Version | Change |
|---|---|
| 1.2 | Model list added |
| 1.3 | Groups added; brushes get `ModelId` and `GroupId` (before: `EntityId`) |
| 1.4 | Change from left-handed to right-handed coordinates |
| 1.5 | Models may carry a motion |
| 1.7 | `CurrentKeyTime` in models |
| 1.8 | Face `Flags` |
| 1.9 | Group colour |
| 1.10 | One world unit = one texture pixel at scale 1 (earlier files are scaled when loaded) |
| 1.12 | Sky part |
| 1.13 | Face `Light`; new face flag values |
| 1.14 | Entity pairs as `Key`/`Value`; quoted sky names |
| 1.15 | Nested brush lists and brush `Type` |
| 1.16 | No palette path |
| 1.17 | Face `LightScale`; brush `Translucency` |
| 1.18 | `TextureLib` as a quoted path |
| 1.19 | Quoted model and group names |
| 1.20 | Compiler settings and editor state |
| 1.21 | `eRenderOrigin` removed |
| 1.22 | `DrawScale` and `LightmapScale` |
| 1.23 | Cylinder template `Thickness` |
| 1.24 | Quoted brush and texture names |
| 1.25 | Gouraud and flat faces; face `MipMapBias`; `FaceValue` removed |
| 1.26 | Sky axis and speed |
| 1.27 | Face `Translucency` and `Reflectivity`; brush `Translucency` removed |
| 1.28 | Sky scale |
| 1.29 | Sheet brushes; box template `TSheet` |
| 1.30 | Face Transparent flag |
| 1.31 | `HeadersDir` |
| 1.32 | Face `Transform` and `Pos` for texture lock |

[U except 1.31: V]

### 6.14 Variant: versions 1.33 and 1.34 (RealityFactory editor)

- 1.33: two quoted paths follow `HeadersDir`: `ActorsDir` (folder of actor files) and `PawnIni` (a settings file of that engine). The face `Rotate` value may be a decimal number. [U]
- 1.34: the arch template gains Sides i, CW i, Shape i, Radius2 f, Height f, Massive i, Steps i after TCut. [U]

To recognise a variant, read the version number in the first line. [U]

### 6.15 From editable level to compiled level

Verified by comparing each sample `.3dt` with the `.bsp` of the same name:

- **Surface descriptions** (4.7). For a face with projection axes U₀, V₀ (6.6a), Scale (σu, σv), Shift (δu, δv) and LightScale (λu, λv), the compiled level has U axis = U₀ ÷ λu, V axis = V₀ ÷ λv, draw scale = (σu ÷ λu, σv ÷ λv), shift = (δu, δv), and the face's texture. This reproduces 752 of the 754 compiled surface descriptions exactly; the 2 others differ only in shift. [V] It means that lightmap samples are 16 × LightScale world units apart, and that the texture formula in 4.7 gives the same pixels as the formula in 6.6a. [V]
- **Face flags** map as in the face flag table (6.6a). [V]
- **Brush flags** map to compiled contents (4.10): Solid → bit 0, Window → 1, Empty → 2, Wavy → 4, Detail → 5, Clip → 6, Hint → 7, Area → 8, Flocking → 9, Sheet → 10, user bits unchanged. Translucent and the editor-only flags are not passed on. The compiler setting `VisDetail` = 1 clears Detail. [U]
- **Entities** are copied unchanged (350 of 499 and 388 of 441 sample entities are identical; the rest show edits made between the two saved files). Camera entities are left out. [V] The compiled level adds: [V]
  - a world entity first, with `TextureLib` and the sky keys `SkyAxis`, `SkyRotation`, `SkyDrawScale`, `SkyLeft`, `SkyRight`, `SkyTop`, `SkyBottom`, `SkyFront`, `SkyBack` from the sky part;
  - one "%Model%" entity per model, with `%name%` = model name, `origin` = model origin, `Model` = model number (16 of 16 and 59 of 59);
  - the class definitions ("%typedef%") from the entity definition files.
- **Sky** textures are reordered from left, right, top, bottom, front, back to the compiled order top, bottom, left, right, front, back. [V]
- **Model motions**: a model's motion appears in the compiled level only if it has more than one key (14 of 16 models in one sample). Its path is renamed "FixedPath" (checksum 2679 instead of 2379), with the keys unchanged when the model is not rotated. For a rotated model, each key is turned into the model's rotation frame: key′ = R · key · Rᵀ, where R is the rotation part of the model's transform. [V rename and key equality; U rotation rule]
- **Model geometry** is compiled at the model's position at motion time 0. [U]

### 6.16 Worked example

`samples/gtest/levels/genvs.3dt` begins:

```
3dtVersion 1.31
TextureLib ".\\gedit.txl"
HeadersDir "..\\src;..\\src\\fx;..\\src\\game"
NumEntities 500
NumModels 16
NumGroups 6
Brushlist 497
Brush "grass3"
	Flags 1025
	ModelId 0
	GroupId 3
	HullSize 16.000000
	Type 1
Brushlist 2
Brush "grass3"
	Flags 1025
	...
	Type 2
	BrushFaces 6
		NumPoints 4
		Flags 512
		...
			Vec3d 1024.000000 671.999878 -527.999756
			Vec3d 1024.000000 671.999878 967.999756
			Vec3d -1296.000000 671.999878 967.999756
			Vec3d -1296.000000 671.999878 -527.999756
			TexInfo Rotate 0 Shift 0 0 Scale 1.000000 1.000000 Name "bkrock"
		LightScale 1.000000 1.000000
```

Decoded: version 1.31; textures from `gedit.txl` next to the level; 500 entities, 16 models, 6 groups; 497 top-level brushes. The first is a hollow group brush (1025 = Solid + Hollow) in the world (model 0), group 3, wall thickness 16, with two children. The first child is the outer box. Its first face lies in the plane y ≈ 672, with normal (P₀ − P₁) × (P₂ − P₁) = (0, +1, 0), pointing up and out of the box. The face is Visible (512), and its texture "bkrock" uses the Y-axis projection with U₀ = (1, 0, 0), V₀ = (0, 0, 1), scale 1, shift 0, lightmap scale 1. The second child (flags 145 = Solid + Hollow cut + Subtract) is the inner box. [V]

### 6.17 Checks

Scripts: a reader for the whole file written from this section (every keyword in order, the embedded motions, nothing left over), plus a comparison with the compiled level of the same name.

| Check | Items | Pass | Fail | Notes |
|---|---|---|---|---|
| `.3dt` parse to end; counts; model and group references; at least 4 faces per brush; known face flags | 2 files | 2 | 0 | |
| Texture names found in the level's texture library | 6 235 faces | 6 227 | 8 | "grass3" (2) and "sky" (6) are missing from the library; observation |
| Face normal points out of the brush; brushes convex | 6 235 faces | 6 235 | 0 | |
| Faces flat within 0.01 | 6 235 | 6 231 | 4 | Observation |
| Compiled surface descriptions predicted (6.15) | 754 | 752 | 2 | |
| Model entities match model name and origin | 75 | 75 | 0 | |
| Sky order | 2 files | 2 | 0 | |
| Embedded text motions parse; checksum matches | 75 | 75 | 0 | |

### 6.18 Gaps

- **Exact geometry of hollow brushes** (how the inner shape is shrunk) and the result of subtract brushes in edge cases: only the rule is described; no sample compiler input exists to verify it.
- **Texture lock** (1.32) and **sheet brushes**: no samples.
- **The meaning of the compiler settings** is taken from their names; their effect on compiled output is not verified.
- **Shape generator templates**: what each value does in the editor is outside the file format; see `EDITOR_WORKFLOWS.md`.

## 7. Other files

This section covers the remaining formats: the compiler input file and the entity definition files used between editor and compiler, then the GTest game's own data files, then the editor's settings and resource files. Several of them have no sample; their facts are marked [U].

### 7.1 Compiler input file (`.map`, binary)

The level editor writes this file when the designer compiles a level (`Filename` in the compiler settings, 6.11). The level compiler reads it and produces the compiled level (section 4). It is the only way brushes reach the compiler. Hollow and subtract brushes (6.6) have already been resolved by the editor: the file holds only convex brushes. **No sample exists.** Every fact below is [U], except where the compiled levels confirm it.

All numbers are little-endian. Integers are 32-bit and floats are IEEE single precision. Strings are a 32-bit length followed by that many bytes, **with no terminating zero** (unlike the compiled level, 4.17). A zero length is an empty string.

**Header (12 bytes):**

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | i32 | Version, 1 | [U] |
| 4 | 4 | bytes | Tag, the four characters `NCBF` | [U] |
| 8 | 4 | i32 | Number of entities that follow | [U] |

**Entity record**, repeated:

| Size | Type | Meaning | |
|---|---|---|---|
| 4 | i32 | Number of brushes | [U] |
| varies | brush records | The brushes (below) | [U] |
| 4 | u32 | Motion flag: 1 = a motion follows; 0 = none. No other values. | [U] |
| varies | motion | Only when the flag is 1: one motion in the **binary form of section 5.5**, written as a complete motion block (the `MTNB` form). | [U] |
| 4 | i32 | Number of key/value pairs | [U] |
| varies | strings | Each pair: key string, then value string | [U] |

**Order of entities** (the same order appears in the compiled level's entity data; [V] on both sample levels: world, then all "%Model%" entities, then the ordinary entities, then all "%typedef%" entities):

1. **World entity.** Its brushes are all world brushes (model 0). Motion flag 0. Its keys, in order, are `TextureLib` (texture library path), `SkyAxis` ("x y z"), `SkyRotation`, `SkyDrawScale`, then one key for each sky face that has a texture applied, in the order `SkyLeft`, `SkyRight`, `SkyTop`, `SkyBottom`, `SkyFront`, `SkyBack`. It has no "classname". Numbers are written with six decimals. [V keys in compiled level; U order in this file]
2. **One entity per model**, in model order. Its brushes are the model's brushes, placed where they are at motion time 0. Its motion flag is 1 when the model has a motion with more than one key. That motion is the model's motion with its path renamed "FixedPath" and its keys turned into the model's rotation frame (6.15). Its keys are `classname` = "%Model%", `%name%` = model name, `origin` = model origin as "x y z". The compiler adds the `Model` key (4.17). [V by compiled level]
3. **Ordinary entities** in editor order. Camera entities are left out. Brush count 0, motion flag 0. Only `classname`, `%name%` and keys that are fields of the entity's class (7.2) are written. A field that refers to another entity or to a model is left out when no entity or model of that name exists. [U]
4. **One class definition per class** (classname "%typedef%"), brush count 0, motion flag 0. The keys are exactly those of section 4.17: `classname`, `%typename%`, and then per field the pair *field name* = *type name* followed by `%defaultvalue%` = default. [V by compiled level]

**Brush record:**

| Size | Type | Meaning | |
|---|---|---|---|
| 4 | u32 | Contents flags (below) | [U] |
| 4 | i32 | Number of faces | [U] |
| varies | face records | One per face | [U] |

Contents flags use the compiled level's numbering (4.10), **not** the editor's (6.5):

| Bit | Value | Meaning | From editor flag | |
|---|---|---|---|---|
| 0 | 0x1 | Solid | Solid | [U] |
| 1 | 0x2 | Window | Window | [U] |
| 2 | 0x4 | Empty | Empty | [U] |
| 3 | 0x8 | Translucent | never written by the editor; set by the compiler (below) | [U] |
| 4 | 0x10 | Wavy | Wavy | [U] |
| 5 | 0x20 | Detail | Detail, unless the compiler setting `VisDetail` is 1 | [U] |
| 6 | 0x40 | Clip | Clip | [U] |
| 7 | 0x80 | Hint | Hint | [U] |
| 8 | 0x100 | Area | Area | [U] |
| 9 | 0x200 | Flocking | Flocking | [U] |
| 10 | 0x400 | Sheet | Sheet | [U] |
| 11–15 | | reserved, 0 | | [U] |
| 16–31 | | User flags 1–16 | copied unchanged | [U] |

**Face record (108 bytes).** A face is given by its plane only. The file holds no corner points: the compiler rebuilds each face polygon by cutting the brush's planes against each other.

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | i32 | Face flags (below) | [U] |
| 4 | 4 | f32 | Mip-map bias (6.6a) | [U] |
| 8 | 4 | f32 | Opacity, 0–255 (the editor's `Translucency`) | [U] |
| 12 | 4 | f32 | Emitted light (the editor's `Light`) | [U] |
| 16 | 4 | f32 | Reflectivity | [U] |
| 20 | 32 | text | Texture name, zero-terminated. Bytes after the terminator are undefined. | [U] |
| 52 | 12 | 3 × f32 | U axis | [U] |
| 64 | 4 | f32 | Draw scale U | [U] |
| 68 | 4 | f32 | Shift U | [U] |
| 72 | 12 | 3 × f32 | V axis | [U] |
| 84 | 4 | f32 | Draw scale V | [U] |
| 88 | 4 | f32 | Shift V | [U] |
| 92 | 12 | 3 × f32 | Plane normal, pointing out of the brush | [U] |
| 104 | 4 | f32 | Plane distance: dot(normal, P) = distance for points P on the face | [U] |

The U axis, V axis, draw scales and shifts already have the values of the compiled surface description (4.7), computed as in 6.15 (axis = projection axis ÷ LightScale, draw scale = Scale ÷ LightScale). [V by the compiled levels; U that the file stores them so]

Face flags use the compiled level's numbering (4.7), not the editor's:

| Bit | Value | Meaning | |
|---|---|---|---|
| 0 | 0x1 | Mirror | [U] |
| 1 | 0x2 | Full bright | [U] |
| 2 | 0x4 | Sky | [U] |
| 3 | 0x8 | Light source | [U] |
| 4 | 0x10 | Transparent | [U] |
| 5 | 0x20 | Gouraud | [U] |
| 6 | 0x40 | Flat | [U] |

The "No lightmap" flag (0x8000) and the extra Full bright on sky faces in the compiled level are added by the compiler (6.6a). [U]

**How the compiler interprets these values** (required results, as seen in the compiled levels):

- A face whose plane normal is zero is ignored. A second face with the same plane as an earlier face of the same brush is ignored. [U]
- A face without the Transparent flag gets opacity 255, whatever is stored. [U]
- A mirror face is also treated as transparent. [U]
- If any face of a brush is transparent and not a mirror, the brush gets contents Translucent (bit 3). [U]
- Contents 0 are treated as Empty. A brush with Sheet and Solid becomes Clip instead of Solid. Clip brushes produce no visible faces. Clip and Sheet brushes are always Detail. [U]
- Area brushes in models also count as area separators for the world. [U]

There is no worked example because there is no sample file.

### 7.2 Entity definition files

The editor learns the entity classes, their fields and default values from definition files. The `HeadersDir` setting of a level (6.3) or the editor's `Headers` setting (7.7) names their folders. The editor reads every file ending in `.h` (any case) in those folders. These files are written in a small subset of the C language, so that the game's programmers can include the same files in the game. The editor ignores everything except the parts described here. [U; the class definitions they produce are V in the compiled levels]

**Tokens.** The files contain words, numbers, quoted strings, punctuation and `#pragma` lines. Comments in both C styles are skipped. [U]

**Class declaration.** A line `#pragma GE_Type("icon")` marks the next type definition as a class. *icon* is the file name of a small bitmap that the editor shows for entities of that class. The next `typedef struct` … `}` *Name* `;` declares the class. The name after the closing brace is the class name stored as "%typename%" (4.17). Type definitions without a preceding `GE_Type` pragma are not classes. A forward declaration (`typedef struct X X;`) after the pragma is allowed. [U]

**Fields.** Each declaration inside the braces is one field, with a type and a name ended by `;`. Allowed field types and the type name they get in the class definition:

| Declared type | Type name in the level (4.17) | |
|---|---|---|
| `int` | int | [U] |
| `geBoolean` | int | [U] |
| `float`, `geFloat` | float | [U] |
| `GE_RGBA` | color | [U] |
| `geVec3d` | point | [U] |
| `char *` | string | [U] |
| `geWorld_Model *` | model | [U] |
| *ClassName* `*` (pointer to another class) | the class name | [U] |
| `void *` and other pointers | ptr (only in the private part) | [U] |

**Field pragmas** inside the braces:

| Pragma | Meaning | |
|---|---|---|
| `GE_Published` | The following fields appear in the editor's property list, so the designer can set them. | [U] |
| `GE_Private` | The following fields are hidden in the editor. They are still part of the class definition. | [U] |
| `GE_DefaultValue(field, "text")` | Default value text for the field; stored as "%defaultvalue%" in the level | [U] |
| `GE_Origin(field)` | This point field is the entity's position. The editor saves it under that name and moves it when the entity is dragged. | [U] |
| `GE_Angles(field)` | This point field holds the entity's rotation (degrees about x, y, z) for the editor's rotate tool | [U] |
| `GE_Arc(field)` | This float field holds a cone angle (for spot lights) shown in the editor | [U] |
| `GE_Radius(field)` | This float field holds a radius shown in the editor | [U] |
| `GE_Documentation(field, "text")` | Help text shown for the field | [U] |

Fields are written to the class definition in declaration order. [U]

**Brush content names.** A line `#pragma GE_BrushContents` before a `typedef enum { Name = value, … } TypeName;` gives names to the user content flags (bits 16–31 of the brush flags, 6.5). The editor lists these names as brush options. The GTest files define "Water" = 0x10000 and "Lava" = 0x20000. [U]

**Built-in classes.** Besides the classes from the definition files, the editor always defines four classes of its own. They appear in every compiled level's class definitions, after the others: [V: both sample levels]

| Class | Fields (type) | Defaults and editor hints | |
|---|---|---|---|
| "light" | `light` (int, intensity), `color` (color), `style` (int, light style), `origin` (point) | light 150; origin is the position | [V fields; U defaults] |
| "spotlight" | `DummyRadius` (int, shown as the radius only), `light`, `color`, `style`, `origin`, `angles` (point, direction in degrees), `arc` (int, cone angle in degrees) | radius 150, light 150, angles "0 0 0", arc 45 | [V fields; U defaults] |
| "ModelOrigin" | `origin` (point) | marks a model's rotation origin in the editor | [V fields; U use] |
| "Camera" | `origin` (point), `angles` (point) | the editor's 3D view camera; angles "180 0 0"; never compiled as an entity (6.15) | [V fields] |

The definitions used for the sample levels belong to the sample game. Their result is in the compiled levels: 32 and 31 classes, including the four built-in ones. [V]

### 7.3 Procedural texture settings (`.prc`)

GTest optionally reads a text file with the same name as the level and the extension `.prc` (for example `levels/genvs.prc`). It lists textures of the level that are animated by built-in effects instead of their stored pixels. [U] One sample exists (`example.prc`), not tied to any level.

Layout:

1. Any text up to the word `procedurals`, then any text up to `{`.
2. One entry per line. A line that contains `}` ends the list.
3. An active entry starts with `wbm:` (case ignored), optionally after spaces. Then come, separated by spaces or tabs: the **texture name** in the level, then the **effect name**. An optional parameter text in parentheses may follow the effect name, directly or after spaces. The effect receives that text unchanged.
4. Lines that do not start with `wbm:` are ignored. The sample uses `_bm:` to switch entries off.

[V: the sample parses into 2 active entries (Wall1 → "Fuzz", Wall4 → "Smoke") and 2 ignored ones; U: the rest]

Effect names known to GTest: "ElectricFx", "BumpMap", "Fire", "Particles", "Plasma", "SetFormat", "Water", "Smoke". An unknown effect name (such as "Fuzz" in the sample) or an unknown texture name is skipped without an error. [U] What each effect draws and its parameters are game behaviour; see `ENGINE_REQUIREMENTS.md`. [gap]

### 7.4 Demo recordings (`.dem`) and the demo list (`demo.ini`)

A demo records what the GTest server sent to the player's client during a game, so it can be replayed. [U]

- A `.dem` file is a sequence of records. Each record is a **32-bit little-endian size** followed by that many bytes of message. There is no header and no end marker. The file ends after the last complete record. Message sizes in the samples range from 2 to 18 029 bytes. [V: demo2.dem 6 776 records, demo3.dem 7 210 records, each consumed exactly]
- When playback reaches the end, the game moves on to the next demo in the list and starts from its first record. [U]
- The message contents are GTest's network protocol. That protocol is game code, not an engine format, so it is not described here. [gap] The first byte of a message appears to be a message type; values 4 and 19 make up about 90 % of the records. [V counts; U meaning]
- `demo.ini` is a plain list of demo file names, one per line, relative to the game folder. It is not a settings file. Blank lines are ignored. The game plays them in order when started without a level. [V: 2 names, both present; U: use]

### 7.5 Game menu settings (`GMenu.Dat`)

GTest saves the player's control settings in this binary file next to the game (1 120 bytes):

| Offset | Size | Type | Meaning | |
|---|---|---|---|---|
| 0 | 4 | i32 | Version, 0x100. A file with another version is ignored. | [V] |
| 4 | 84 | 7 × 12 bytes | Key bindings, one per action: action number (i32), Windows virtual key code (i32) and the keyboard message's extra data (i32, which holds the scan code and is used to show the key's name) | [V] |
| 88 | 1 024 | 256 × i32 | Key translation table: entry *k* is the key that acts as key *k*. Identity in the sample. | [V] |
| 1 112 | 4 | i32 | Invert mouse: 0 or 1 | [V] |
| 1 116 | 4 | i32 | Number of computer-controlled opponents, 0–4 (larger values are reduced to 4) | [V] |

Actions in the stored order (the action numbers are 29–35 in the sample): shoot, jump, strafe left, strafe right, forward, backward, next weapon. Their sample keys: left mouse button, right mouse button, left arrow, right arrow, up arrow, down arrow, Ctrl. [V] The file belongs to the game, not the engine. A new game may use its own settings format.

### 7.6 Sound files (`.wav`)

All sound samples are standard RIFF WAVE files with uncompressed PCM data: 16-bit mono at 22 050 Hz (most files), one 16-bit stereo file, and 8-bit mono at 11 025 or 22 050 Hz. The engine must accept 8- and 16-bit PCM, mono and stereo. [V: every `.wav` in the samples identifies as PCM; U: other WAVE encodings are not supported]

### 7.7 Editor settings

**`gedit.ini`** is a standard Windows settings file: `[Section]` lines, then `Key=Value` lines. The editor reads these keys: [V keys in samples; U meanings]

| Section | Key | Default | Meaning |
|---|---|---|---|
| `Paths` | `TxlName` | gedit.txl | Texture library for new levels |
| `Paths` | `TxlSearchPath` | `.\` | Folders searched for texture libraries |
| `Paths` | `PreviewPath` | gpreview.exe | Program started to preview a compiled level |
| `Paths` | `Headers` | `.\Headers` | Folders with entity definition files (7.2), separated by `;` |
| `Paths` | `ObjectsDir` | `.\Objects` | Folder of saved prefab objects: pieces of levels for reuse, each stored as an editable level file (`.3dt`, section 6) |
| `Paths` | `ProjectDir` | `.\Levels` | Default folder for levels |
| `Grid` | `Background`, `Color`, `SnapColor` | 0x808080, 0x646464, 0x464646 | Colours of the 2D views as decimal numbers 0x00BBGGRR |

Duplicate keys occur in the samples. The first one in a section is used. [U] The sections `[GEdit]` (`TXLSearchPath`, `ProjectDir`, `DefaultWad`, `GPreviewPath`, `ExtensionsPath`, `ObjectsDir`) and `[DESKTOP-…]` (toolbar positions written by the Windows UI library) appear in one sample. The editor does not read the `[GEdit]` section; it is a leftover from an older version. [U] The RealityFactory sample `rfEdit.ini` has the same keys with absolute paths. [V]

**`FUSION.CFG`** is a leftover from an early editor version. No version in the repositories reads it. It is text: `ConfigFilePaths` … `End ConfigFilePaths` holding the program, palette and WAD paths, then `ConfigFaceAttributes` … `End ConfigFaceAttributes` holding two increment sets of four numbers each. [V layout; U meaning]

### 7.8 Editor resource files

None of these files is read by any program in the repositories. They are leftovers kept next to the editor. Session 2 needs them only to import old texture collections. [V: no reader found]

**Old texture library (`gedit.txl` in the editor samples; tag `EEGC`).** This is an older format, not the container used by current texture libraries (section 3, which uses `VF00`).

| Size | Type | Meaning | |
|---|---|---|---|
| 4 | bytes | Tag `EEGC` | [V] |
| 4 | i32 | Version, 1 | [V] |
| 4 | i32 | 0 in the sample; meaning unknown | [V value] |
| 4 | i32 | Number of entries (36) | [V] |
| per entry: 4 | i32 | Name length, including the terminating zero | [V] |
| *n* | text | Texture name, zero-terminated | [V] |
| 4 | bytes | Tag `EEAF` | [V] |
| 4 | i32 | Version, 1 | [V] |
| 4 | i32 | Width | [V] |
| 4 | i32 | Height | [V] |
| 4 | i32 | Number of mip levels (4) | [V] |
| 1 024 | 256 × 4 bytes | Palette: three colour bytes then a zero byte. The colour byte order is not known. | [V layout; U order] |
| varies | bytes | Mip levels: level *k* has (width ÷ 2^k) × (height ÷ 2^k) one-byte palette indices, rows top to bottom | [V sizes; U row order] |

Sizes in the sample: 16×16 to 256×256, all square powers of two. [V]

**WAD2 texture collection (`fusion.wad`).** This is the common WAD2 layout: [V on the sample: 42 entries, sizes and offsets consistent, entries contiguous]

| Size | Type | Meaning |
|---|---|---|
| 4 | bytes | Tag `WAD2` |
| 4 | i32 | Number of entries |
| 4 | i32 | Offset of the directory (at the end of the file) |

Directory entries are 32 bytes each: data offset (i32), size on disk (i32), size in memory (i32), type (1 byte), compression (1 byte, always 0), 2 padding bytes, and a 16-byte zero-padded name. There are two entry types:

- **0x44: a texture.** A 16-byte name, then width (u32) and height (u32). Then come four offsets (u32), relative to the entry's start, of the four mip levels. Each level is half the size of the previous one, with one-byte palette indices. Offsets in the sample are always 40, 40 + w·h, and so on.
- **0x40: a palette.** 768 bytes, 256 × R, G, B. In the sample its name is empty, and it is identical to `fusion.pal`.

**Palette (`fusion.pal`).** 768 bytes: 256 entries of R, G, B, one byte each, 0–255. [V]

**Editor images (`.gfx`).** Small 8-bit images: [V on both samples]

| Size | Type | Meaning |
|---|---|---|
| 4 | i32 | Number of palette entries, 256 |
| 768 | 256 × 3 bytes | Palette, R, G, B |
| 4 | u32 | Width |
| 4 | u32 | Height |
| width × height | bytes | Palette indices |

`font.gfx` is 1 024 × 14 (5 distinct colours; apparently a strip of character images) and `spot.gfx` is 64 × 64. [V sizes; U use]

### 7.9 Actor tool project and source files (`.apj`, `.nfo`, `.key`)

The actor build tool combines a body, materials and motions into an actor (section 5). No samples of these files exist. [U]

**Actor project (`.apj`)** is text with CR LF line ends. Its first line is `APJ Version 0.90`. A newer version is refused. Blank lines are skipped. The sections follow:

| Section | Lines | |
|---|---|---|
| `[Paths]` … `[EndPaths]` | `ForceRelative 0/1`; `MaterialsPath` *folder*; `TempFiles` *folder* | [U] |
| `[Output]` … `[EndOutput]` | `Filename` *path of the .act*; `Format 0/1` (0 = text, 1 = binary) | [U] |
| `[Body]` … `[EndBody]` | `Filename` *path*; `Format` *n* (1 = modelling-program scene, 2 = `.nfo` export, 3 = `.bdy`, 4 = `.act`) | [U] |
| `[Materials]` … `[EndMaterials]` | `Count` *n*, then *n* lines `"name",kind,"file",r,g,b,a`. Kind 0 = colour only, 1 = texture file. The colour values are floats 0–255. | [U] |
| `[Motions]` … `[EndMotions]` | `Count` *n*, then *n* lines `"name",format,"file",optimise,level,"bone"`. Format 1 = modelling-program scene, 2 = `.key` export, 3 = `.mot`. *optimise* is 0/1. *level* is one digit (how strongly keys are reduced). *bone* optionally names the root bone the motion applies to. | [U] |

Values are separated by commas, so names cannot contain commas. [U]

**`.nfo` and `.key`** are text exports of a mesh with its skeleton and of an animation, written by an exporter plug-in for a commercial modelling program. Their layout is a **gap**: no samples exist and the program is not available. A new tool should import a current open format instead (see `ENGINE_REQUIREMENTS.md`).

### 7.9a Leak file (`.pnt`) and imported text maps

**Leak file.** When the level compiler finds that the outside of the level can be reached from an entity (the level is not sealed), it writes a leak file. The original compiler always names it `Test.Pnt` and writes it to its current working folder, whatever the level is called. The editor can load it to show the path (`EDITOR_WORKFLOWS.md`, 1.12). No sample exists. [U]

| Size | Type | Meaning | |
|---|---|---|---|
| 4 | bytes | Tag `LEAK` | [U] |
| 4 | i32 | Number of points *n* | [U] |
| 12 × *n* | 3 × f32 each | Points in world coordinates. The first is the origin of the entity from which the outside was reached. The others lie on the path, each in the middle of an opening the path passes through, the last outside the level. | [U] |

**Text maps.** The level editor can add brushes from a plain-text map file of the kind written by editors for older Quake-family games. It is a well-known third-party format, not a Genesis3D format. Only the facts that matter for import are given here (the editor's behaviour is in `EDITOR_WORKFLOWS.md`, 1.13). Brushes are lists of faces in braces. Each face line gives three points on the face plane in parentheses, a texture name, two integer offsets, an integer rotation and two float scales, optionally followed by three integers (contents, surface flags, value). The file's axes (x, y, z with z up) become the editor's (x, z, y). [U] No sample exists. A full description is a **gap**, because such files are not part of the Genesis3D data.

### 7.10 Checks

Script: one checker for this section's sample formats, written from the text above.

| Check | Items | Pass | Fail | Notes |
|---|---|---|---|---|
| `.dem` records consume the file exactly | 2 files (13 986 records) | 2 | 0 | |
| `demo.ini` names existing demo files | 1 | 1 | 0 | |
| `GMenu.Dat` size, version, ranges | 1 | 1 | 0 | |
| `.prc` parse | 1 | 1 | 0 | 2 active, 2 ignored entries |
| `gedit.ini` / `rfEdit.ini` parse as settings files | 3 | 3 | 0 | |
| `EEGC` library: header, 36 entries, palette padding, mip sizes, end of file | 1 | 1 | 0 | |
| `WAD2`: directory, 41 textures + 1 palette, offsets, contiguity | 1 | 1 | 0 | |
| WAD2 palette equals `fusion.pal` | 1 | 1 | 0 | |
| `.gfx` size = header + palette + width × height | 2 | 2 | 0 | |
| `.wav` are PCM WAVE | all | all | 0 | via a standard file identifier |
| Compiled entity order: world, models, entities, class definitions | 2 levels | 2 | 0 | supports 7.1 |
| Compiler input file | — | — | — | no samples |

### 7.11 Gaps

- **Compiler input file**: no sample; the whole of 7.1 is unverified. It should be checked by having a new editor write one and comparing the compiled result with the sample levels.
- **Entity definition files**: the grammar is described only for the constructs used; there is no verified list of what the editor rejects.
- **Procedural effects**: what each effect draws and its parameter text.
- **Demo message contents**: GTest's network messages.
- **`.nfo` and `.key`** exporter formats.
- **Colour byte order in `EEGC` palettes**.
- **Leak file**: no sample.
- **Text maps** from other editors: only outlined (7.9a).
