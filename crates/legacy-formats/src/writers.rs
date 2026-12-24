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
