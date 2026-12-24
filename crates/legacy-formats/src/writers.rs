//! Writers for small files in the old formats, for tests and fuzz seeds only
//! (feature `test-support`). They follow the same spec sections as the
//! parsers, so a test checks that both read the spec the same way.
//!
//! These writers handle trusted, test-made input and may panic on nonsense.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_possible_truncation,
    missing_docs
)]

/// A member of a container to write.
pub struct Member<'a> {
    pub name: &'a str,
    pub data: &'a [u8],
}

/// Writes a plain "VF00" container with members in the root folder
/// (spec 2.2-2.4). With `key` set it writes a masked "CF00" container
/// (spec 2.5) whose member bytes are XOR-ed with the key.
#[must_use]
pub fn container(members: &[Member<'_>], key: Option<u8>) -> Vec<u8> {
    let mut data = Vec::new();
    let mut placed = Vec::new();
    for m in members {
        placed.push((m.name, 24 + data.len(), m.data.len()));
        data.extend(m.data.iter().map(|b| b ^ key.unwrap_or(0)));
    }
    let dir_offset = 24 + data.len();
    let mut dir = Vec::new();
    dir.extend_from_slice(b"DT01");
    dir.extend_from_slice(&[0; 4]); // block size, filled in below
    node(&mut dir, "", 2, 0, 0);
    // Spec 2.3: newest member first in the sibling chain.
    for (name, offset, size) in placed.iter().rev() {
        node(&mut dir, name, 0, *size, *offset);
        dir.extend_from_slice(&u32::MAX.to_le_bytes()); // no children
    }
    dir.extend_from_slice(&u32::MAX.to_le_bytes()); // end of the root's children
    dir.extend_from_slice(&u32::MAX.to_le_bytes()); // root has no sibling
    let block = dir.len() as u32;
    dir[4..8].copy_from_slice(&block.to_le_bytes());
    // The sibling slots: each node's sibling is the next node, written as
    // the next marker, so the chain above is already in the right shape.
    let end = dir_offset + dir.len();
    let mut out = Vec::new();
    out.extend_from_slice(if key.is_some() { b"CF00" } else { b"VF00" });
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&[0x7C, 0]);
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&(dir_offset as i32).to_le_bytes());
    out.extend_from_slice(&(dir_offset as i32).to_le_bytes());
    out.extend_from_slice(&(end as i32).to_le_bytes());
    out.extend_from_slice(&data);
    out.extend_from_slice(&dir);
    out
}

fn node(dir: &mut Vec<u8>, name: &str, attributes: u32, size: usize, offset: usize) {
    dir.extend_from_slice(&0u32.to_le_bytes());
    dir.extend_from_slice(&((name.len() + 1) as i32).to_le_bytes());
    dir.extend_from_slice(name.as_bytes());
    dir.push(0);
    dir.extend_from_slice(&0u64.to_le_bytes());
    dir.extend_from_slice(&attributes.to_le_bytes());
    dir.extend_from_slice(&(size as i32).to_le_bytes());
    dir.extend_from_slice(&(offset as i32).to_le_bytes());
    dir.extend_from_slice(&0i32.to_le_bytes());
}

/// A native bitmap to write (spec 3.2).
pub struct NativeBitmap<'a> {
    pub width: u32,
    pub height: u32,
    /// Pixel format code (spec 3.3).
    pub format: u8,
    /// Level 0 pixels in that format.
    pub pixels: &'a [u8],
    /// Palette entries in format 13 (B, G, R, unused).
    pub palette: Option<&'a [[u8; 4]]>,
    pub color_key: Option<u32>,
    /// A complete alpha bitmap to append.
    pub alpha: Option<Vec<u8>>,
}

/// Writes a native bitmap with only level 0 stored.
#[must_use]
pub fn native_bitmap(b: &NativeBitmap<'_>) -> Vec<u8> {
    let bpp = match b.format {
        1 | 2 => 1,
        3..=8 => 2,
        9..=11 => 3,
        _ => 4,
    };
    let mut flags = 0u8;
    let pow2 = b.width.is_power_of_two() && b.height.is_power_of_two();
    let small = b.width < 256 && b.height < 256;
    if pow2 {
        flags |= 1;
    } else if small {
        flags |= 1 << 5;
    }
    if b.color_key.is_some() {
        flags |= 1 << 1;
    }
    if b.alpha.is_some() {
        flags |= 1 << 2;
    }
    if b.palette.is_some() {
        flags |= 1 << 3;
    }
    let mut out = b"GeBm".to_vec();
    out.push(0x40);
    out.push(flags);
    out.push(b.format);
    out.push(0x00); // highest stored level 0
    if pow2 {
        out.push(((b.width.trailing_zeros() as u8) << 4) | b.height.trailing_zeros() as u8);
    } else if small {
        out.push(b.width as u8);
        out.push(b.height as u8);
    } else {
        out.extend_from_slice(&(b.width as u16).to_le_bytes());
        out.extend_from_slice(&(b.height as u16).to_le_bytes());
    }
    if let Some(key) = b.color_key {
        out.extend_from_slice(&key.to_le_bytes()[..bpp]);
    }
    if let Some(palette) = b.palette {
        if palette.len() == 256 {
            out.push(13 | (1 << 5));
        } else {
            out.push(13);
            out.push(palette.len() as u8);
        }
        for e in palette {
            out.extend_from_slice(e);
        }
    }
    out.push(0x00); // level 0 record
    out.extend_from_slice(b.pixels);
    out.push(0x0F); // end marker
    if let Some(alpha) = &b.alpha {
        out.extend_from_slice(alpha);
    }
    out
}

/// Writes an uncompressed Windows bitmap (spec 3.4). `pixels` are rows top
/// to bottom without padding: palette indices for 8 bits, otherwise the
/// file's own pixel bytes (B, G, R for 24 bits).
#[must_use]
pub fn bmp(
    width: u32,
    height: u32,
    bits: u16,
    palette: &[[u8; 3]],
    pixels: &[u8],
    top_down: bool,
) -> Vec<u8> {
    let bpp = usize::from(bits / 8);
    let row = width as usize * bpp;
    let stride = row.div_ceil(4) * 4;
    let table = if bits == 8 { palette.len() * 4 } else { 0 };
    let offset = 14 + 40 + table;
    let mut out = b"BM".to_vec();
    out.extend_from_slice(&((offset + stride * height as usize) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    let h = height as i32;
    out.extend_from_slice(&(if top_down { -h } else { h }).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&[0; 12]);
    out.extend_from_slice(&(if bits == 8 { palette.len() as u32 } else { 0 }).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    if bits == 8 {
        for [r, g, b] in palette {
            out.extend_from_slice(&[*b, *g, *r, 0]);
        }
    }
    let rows: Vec<&[u8]> = pixels.chunks(row).collect();
    let order: Vec<&[u8]> = if top_down {
        rows
    } else {
        rows.into_iter().rev().collect()
    };
    for r in order {
        out.extend_from_slice(r);
        out.resize(out.len() + stride - row, 0);
    }
    out
}

/// One `EEGC` texture: name, width, height, palette (R, G, B) and level-0
/// indices.
pub type EegcTexture<'a> = (&'a str, u32, u32, &'a [[u8; 3]], &'a [u8]);

/// Writes an `EEGC` library (spec 7.8) whose textures store only level 0.
/// Palettes are written B, G, R, 0 (FN-001), rows top to bottom (FN-002).
#[must_use]
pub fn eegc(textures: &[EegcTexture<'_>]) -> Vec<u8> {
    let mut out = b"EEGC".to_vec();
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&(textures.len() as i32).to_le_bytes());
    for (name, w, h, palette, indices) in textures {
        out.extend_from_slice(&((name.len() + 1) as i32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        out.extend_from_slice(b"EEAF");
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(&(*w as i32).to_le_bytes());
        out.extend_from_slice(&(*h as i32).to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        for i in 0..256 {
            let [r, g, b] = palette.get(i).copied().unwrap_or([0, 0, 0]);
            out.extend_from_slice(&[b, g, r, 0]);
        }
        out.extend_from_slice(indices);
    }
    out
}

/// Writes a `WAD2` file (spec 7.8) with one palette entry and textures with
/// four mip levels (the smaller levels are filled with index 0).
#[must_use]
pub fn wad2(palette: &[[u8; 3]; 256], textures: &[(&str, u32, u32, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut entries: Vec<(usize, usize, u8, String)> = Vec::new();
    let pal_offset = 12 + body.len();
    for c in palette {
        body.extend_from_slice(c);
    }
    entries.push((pal_offset, 768, 0x40, String::new()));
    for (name, w, h, indices) in textures {
        let start = 12 + body.len();
        let mut e = Vec::new();
        let mut n = [0u8; 16];
        n[..name.len()].copy_from_slice(name.as_bytes());
        e.extend_from_slice(&n);
        e.extend_from_slice(&w.to_le_bytes());
        e.extend_from_slice(&h.to_le_bytes());
        let mut off = 40u32;
        for level in 0..4 {
            e.extend_from_slice(&off.to_le_bytes());
            off += (w >> level) * (h >> level);
        }
        e.extend_from_slice(indices);
        for level in 1..4 {
            e.resize(e.len() + ((w >> level) * (h >> level)) as usize, 0);
        }
        entries.push((start, e.len(), 0x44, (*name).to_owned()));
        body.extend_from_slice(&e);
    }
    let dir_offset = 12 + body.len();
    let mut out = b"WAD2".to_vec();
    out.extend_from_slice(&(entries.len() as i32).to_le_bytes());
    out.extend_from_slice(&(dir_offset as i32).to_le_bytes());
    out.extend_from_slice(&body);
    for (offset, size, kind, name) in entries {
        out.extend_from_slice(&(offset as i32).to_le_bytes());
        out.extend_from_slice(&(size as i32).to_le_bytes());
        out.extend_from_slice(&(size as i32).to_le_bytes());
        out.push(kind);
        out.push(0);
        out.extend_from_slice(&[0, 0]);
        let mut n = [0u8; 16];
        n[..name.len()].copy_from_slice(name.as_bytes());
        out.extend_from_slice(&n);
    }
    out
}

/// Writes a `.gfx` image (spec 7.8).
#[must_use]
pub fn gfx(palette: &[[u8; 3]; 256], width: u32, height: u32, indices: &[u8]) -> Vec<u8> {
    let mut out = 256i32.to_le_bytes().to_vec();
    for c in palette {
        out.extend_from_slice(c);
    }
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(indices);
    out
}

/// A small compiled level (spec 4): a floor square in the world model, a
/// door model that slides up, one light and a player start. With `motions`
/// set, that text is the model motions chunk (spec 4.19); otherwise a
/// motion for the door is written.
#[must_use]
pub fn level(motions: Option<&str>) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: i32, size: i32, elements: &[Vec<u8>]) {
        out.extend(kind.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend((elements.len() as i32).to_le_bytes());
        for e in elements {
            assert_eq!(e.len(), size as usize, "chunk {kind}");
            out.extend(e);
        }
    }
    fn bytes(chunk_kind: i32, data: &[u8], out: &mut Vec<u8>) {
        out.extend(chunk_kind.to_le_bytes());
        out.extend(1i32.to_le_bytes());
        out.extend((data.len() as i32).to_le_bytes());
        out.extend(data);
    }
    fn ints(values: &[i32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    fn floats(values: &[f32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
        parts.concat()
    }
    let mut out = Vec::new();
    // Spec 4.4: header.
    let mut header = b"GBSP\0\0\0\0".to_vec();
    header.extend(15i32.to_le_bytes());
    header.extend(
        [1999u16, 5, 2, 11, 17, 17, 53, 680]
            .iter()
            .flat_map(|v| v.to_le_bytes()),
    );
    chunk(&mut out, 0, 28, &[header]);
    // Spec 4.15: models. The world has face 0, the door face 1.
    let model = |faces: [i32; 2], origin: [f32; 3], clusters: [i32; 2]| {
        cat(&[
            ints(&[0, 0]),
            floats(&[-64.0, 0.0, -64.0, 64.0, 128.0, 64.0]),
            floats(&origin),
            ints(&[faces[0], faces[1], 0, 1, clusters[0], clusters[1], 0, 0, 0]),
        ])
    };
    chunk(
        &mut out,
        1,
        80,
        &[
            model([0, 1], [0.0; 3], [0, 1]),
            model([1, 1], [0.0, 0.0, 32.0], [-1, 0]),
        ],
    );
    // Spec 4.8: one node with the leaf on both sides.
    chunk(
        &mut out,
        2,
        44,
        &[cat(&[
            ints(&[-1, -1, 1, 0, 0]),
            floats(&[-64.0, 0.0, -64.0, 64.0, 128.0, 64.0]),
        ])],
    );
    chunk(&mut out, 3, 12, &[]);
    // Spec 4.10: one empty leaf that sees both faces.
    chunk(
        &mut out,
        4,
        60,
        &[cat(&[
            ints(&[0]),
            floats(&[-64.0, 0.0, -64.0, 64.0, 128.0, 64.0]),
            ints(&[0, 2, -1, 0, 0, 0, -1, 0]),
        ])],
    );
    chunk(&mut out, 5, 4, &[ints(&[0])]);
    chunk(&mut out, 6, 8, &[ints(&[0, 0])]);
    chunk(&mut out, 7, 8, &[]);
    chunk(&mut out, 8, 8, &[]);
    chunk(&mut out, 9, 16, &[]);
    // Spec 4.5: the floor plane (+Y) and the door plane (+Z).
    chunk(
        &mut out,
        10,
        20,
        &[
            cat(&[floats(&[0.0, 1.0, 0.0, 0.0]), ints(&[1])]),
            cat(&[floats(&[0.0, 0.0, 1.0, 32.0]), ints(&[2])]),
        ],
    );
    // Spec 4.6: two quads; the floor has a 5 × 5 lightmap with style 0.
    chunk(
        &mut out,
        11,
        36,
        &[
            cat(&[ints(&[0, 4, 0, 0, 0, 0, 5, 5]), vec![0, 255, 255, 255]]),
            cat(&[ints(&[4, 4, 1, 0, 1, -1, 0, 0]), vec![255; 4]]),
        ],
    );
    chunk(&mut out, 12, 4, &[ints(&[0]), ints(&[1])]);
    chunk(
        &mut out,
        13,
        4,
        &(0..8).map(|i| ints(&[i])).collect::<Vec<_>>(),
    );
    // Spec 4.1: clockwise when seen from the front. The floor is seen from
    // above (+Y), the door from +Z.
    let vertices = [
        [-64.0, 0.0, -64.0],
        [64.0, 0.0, -64.0],
        [64.0, 0.0, 64.0],
        [-64.0, 0.0, 64.0],
        [-32.0, 0.0, 32.0],
        [-32.0, 64.0, 32.0],
        [32.0, 64.0, 32.0],
        [32.0, 0.0, 32.0],
    ];
    chunk(
        &mut out,
        14,
        12,
        &vertices.iter().map(|v| floats(v)).collect::<Vec<_>>(),
    );
    chunk(
        &mut out,
        15,
        12,
        &(0..8).map(|_| floats(&[255.0; 3])).collect::<Vec<_>>(),
    );
    // Spec 4.17: world, %Model%, light, player start, a class definition.
    let mut entities = Vec::new();
    let list: &[&[(&str, &str)]] = &[
        &[("TextureLib", "test.txl")],
        &[
            ("Model", "1"),
            ("classname", "%Model%"),
            ("%name%", "door"),
            ("origin", "0 0 32"),
        ],
        &[
            ("classname", "light"),
            ("light", "200"),
            ("color", "255 128 0"),
            ("origin", "0 96 0"),
            ("style", "0"),
        ],
        &[
            ("classname", "PlayerStart"),
            ("%name%", "start"),
            ("origin", "0 40 -32"),
        ],
        &[
            ("classname", "%typedef%"),
            ("%typename%", "PlayerStart"),
            ("origin", "point"),
            ("%defaultvalue%", ""),
        ],
    ];
    entities.extend((list.len() as i32).to_le_bytes());
    for e in list {
        entities.extend((e.len() as i32).to_le_bytes());
        for (k, v) in *e {
            for s in [k, v] {
                entities.extend((s.len() as i32 + 1).to_le_bytes());
                entities.extend(s.as_bytes());
                entities.push(0);
            }
        }
    }
    bytes(16, &entities, &mut out);
    // Spec 4.7: floor surface and a transparent door surface.
    let surface = |u: [f32; 3], v: [f32; 3], flags: i32, opacity: f32| {
        cat(&[
            floats(&u),
            floats(&v),
            floats(&[0.0, 0.0, 1.0, 1.0]),
            ints(&[flags]),
            floats(&[300.0, 1.0, opacity, 1.0]),
            ints(&[0]),
        ])
    };
    chunk(
        &mut out,
        17,
        64,
        &[
            surface([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0, 255.0),
            surface([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], 0x10, 100.0),
        ],
    );
    // Spec 4.11: one 8 × 8 texture with four mip levels and its palette.
    let mut name = b"floor".to_vec();
    name.resize(32, 0);
    chunk(&mut out, 18, 52, &[cat(&[name, ints(&[0, 8, 8, 0, 0])])]);
    let pixels: Vec<u8> = (0..64 + 16 + 4 + 1)
        .map(|i| if i % 7 == 0 { 255 } else { (i % 3) as u8 })
        .collect();
    bytes(19, &pixels, &mut out);
    // Spec 4.12: format byte, then 5 × 5 RGB samples.
    let mut light = vec![1u8];
    light.extend(std::iter::repeat_n(200u8, 75));
    bytes(20, &light, &mut out);
    // Spec 4.13: one cluster, one row of 4 bytes.
    bytes(21, &[1, 0, 0, 0], &mut out);
    chunk(
        &mut out,
        22,
        44,
        &[cat(&[
            floats(&[0.0, 1.0, 0.0, 5.0]),
            ints(&[-1; 6]),
            floats(&[1.0]),
        ])],
    );
    let mut palette = vec![0u8; 768];
    palette[..9].copy_from_slice(&[200, 0, 0, 0, 200, 0, 0, 0, 200]);
    chunk(&mut out, 23, 768, &[palette]);
    let default_motion = "Genesis_Motion_File v1.0\r\nNumMotions 1\r\nModelNum 1\r\n\
MOTN 0.F0\nNameID \nMaintainNames 1\nPathCount 1\nNameChecksum 0\nEvents 0\nNameArray 0\n\
PathArray 1\nPATH 0.F2\nRotation 1 4\nKeys 2 1 2 0\n0 2\n1 0 0 0\n1 0 0 0\n\
Translation 1 1\nKeys 3 1 0 0\n0 0 0 0\n1 0 64 0\n2 0 0 0\n";
    bytes(24, motions.unwrap_or(default_motion).as_bytes(), &mut out);
    out.extend(0xFFFFi32.to_le_bytes());
    out.extend([0u8; 8]);
    out
}
