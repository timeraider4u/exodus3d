//! Editor texture files: `EEGC` libraries, `WAD2` files and `.gfx` images
//! (spec 7.8).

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
