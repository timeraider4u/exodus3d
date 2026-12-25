//! The `WAD2` texture collection (spec 7.8).

use crate::error::invalid;
use crate::image::RGB_PALETTE_BYTES;
use crate::{ByteReader, ParseResult};

use super::{IndexedTexture, Palette256, count_field, padded_name, rgb_palette, side_product};

/// A `WAD2` texture collection (spec 7.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wad2 {
    /// The textures (entries of type 0x44), with the collection's palette.
    pub textures: Vec<IndexedTexture>,
    /// Names and types of entries that are neither textures nor the palette.
    pub skipped: Vec<(String, u8)>,
}

/// WAD2 entry type of a texture (spec 7.8).
const WAD_TEXTURE: u8 = 0x44;
/// WAD2 entry type of a palette (spec 7.8).
const WAD_PALETTE: u8 = 0x40;
/// WAD2 directory entry size (spec 7.8).
const WAD_ENTRY_LEN: u64 = 32;
/// Bytes of a zero-padded WAD2 name, in the directory and in a texture
/// (spec 7.8).
const WAD_NAME_LEN: usize = 16;
/// Mip levels of a WAD2 texture, including the full size (spec 7.8).
const WAD_MIP_LEVELS: u32 = 4;

impl Wad2 {
    /// Parses a `WAD2` file. Its textures use the palette stored in it.
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        struct Raw {
            offset: u64,
            size: u64,
            kind: u8,
            name: String,
        }
        let mut r = ByteReader::new(data);
        if &r.array::<4>()? != b"WAD2" {
            return Err(invalid(0, "not a WAD2 collection: no \"WAD2\" tag"));
        }
        let count = u64::try_from(count_field(&mut r, "entry count")?).unwrap_or(u64::MAX);
        let dir_at = u64::try_from(count_field(&mut r, "directory offset")?).unwrap_or(u64::MAX);
        let mut dir = r.sub_reader(dir_at, count.saturating_mul(WAD_ENTRY_LEN))?;
        let mut raw = Vec::new();
        while !dir.at_end() {
            let at = usize::try_from(dir_at)
                .unwrap_or(usize::MAX)
                .saturating_add(dir.position());
            let offset = u64::try_from(count_field(&mut dir, "entry offset")?).unwrap_or(u64::MAX);
            let size = u64::try_from(count_field(&mut dir, "entry size")?).unwrap_or(u64::MAX);
            let _size_in_memory = dir.i32_le()?;
            let kind = dir.u8()?;
            let compression = dir.u8()?;
            dir.skip(2)?;
            let name = padded_name(dir.take(WAD_NAME_LEN)?);
            if compression != 0 {
                return Err(invalid(
                    at,
                    format!("entry {name:?} is compressed, which is not supported"),
                ));
            }
            raw.push(Raw {
                offset,
                size,
                kind,
                name,
            });
        }
        // Spec 7.8: the palette is an entry of type 0x40, 256 × R, G, B.
        let palette: Palette256 = match raw.iter().find(|e| e.kind == WAD_PALETTE) {
            Some(entry) => {
                let bytes = r.slice_at(entry.offset, entry.size.min(RGB_PALETTE_BYTES as u64))?;
                rgb_palette(bytes).ok_or_else(|| {
                    invalid(
                        0,
                        format!("the palette entry has fewer than {RGB_PALETTE_BYTES} bytes"),
                    )
                })?
            }
            None => {
                return Err(invalid(
                    0,
                    "the collection has no palette entry (type 0x40)",
                ));
            }
        };
        let mut textures = Vec::new();
        let mut skipped = Vec::new();
        for entry in &raw {
            match entry.kind {
                WAD_TEXTURE => {
                    textures.push(read_wad_texture(data, entry.offset, entry.size, &palette)?);
                }
                WAD_PALETTE => {}
                other => skipped.push((entry.name.clone(), other)),
            }
        }
        Ok(Self { textures, skipped })
    }
}

/// Spec 7.8: a texture entry: 16-byte name, width, height and four level
/// offsets relative to the entry's start.
fn read_wad_texture(
    data: &[u8],
    offset: u64,
    size: u64,
    palette: &Palette256,
) -> ParseResult<IndexedTexture> {
    let at = usize::try_from(offset).unwrap_or(usize::MAX);
    let mut entry = ByteReader::new(data).sub_reader(offset, size)?;
    let name = padded_name(entry.take(WAD_NAME_LEN)?);
    let width = entry.u32_le()?;
    let height = entry.u32_le()?;
    if width == 0 || height == 0 {
        return Err(invalid(at, format!("texture {name:?} has a zero side")));
    }
    let level0 = u64::from(entry.u32_le()?);
    for _ in 1..WAD_MIP_LEVELS {
        entry.u32_le()?;
    }
    let len = side_product(width, height).ok_or_else(|| invalid(at, "texture is too large"))?;
    let indices = entry
        .slice_at(level0, u64::try_from(len).unwrap_or(u64::MAX))?
        .to_vec();
    Ok(IndexedTexture {
        name,
        width,
        height,
        mip_levels: WAD_MIP_LEVELS,
        indices,
        palette: palette.clone(),
    })
}
