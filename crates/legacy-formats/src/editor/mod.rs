//! The level editor's old texture and image files (spec 7.8): the `EEGC`
//! texture library, the `WAD2` texture collection, palettes and `.gfx`
//! images.

use crate::error::invalid;
use crate::image::{OPAQUE, PALETTE_COLORS, RGB_PALETTE_BYTES, decode_windows_1252};
use crate::{ByteReader, DecodeNotes, ParseResult, RgbaImage};

mod wad2;

pub use wad2::Wad2;

/// A palette of 256 colours as R, G, B.
pub type Palette256 = Vec<[u8; 3]>;

/// One indexed texture from an old library: palette indices and the colours
/// they refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedTexture {
    /// The texture's name.
    pub name: String,
    /// Width of the full-size level.
    pub width: u32,
    /// Height of the full-size level.
    pub height: u32,
    /// Number of mip levels stored, including the full size.
    pub mip_levels: u32,
    /// Palette indices of the full-size level, rows top to bottom.
    pub indices: Vec<u8>,
    /// The palette the indices refer to.
    pub palette: Palette256,
}

impl IndexedTexture {
    /// Converts the full-size level to an opaque RGBA image.
    pub fn to_rgba(&self) -> ParseResult<(RgbaImage, DecodeNotes)> {
        let mut notes = DecodeNotes::default();
        let image = indexed_to_rgba(self.width, self.height, &self.indices, &self.palette)?;
        if self.mip_levels > 1 {
            notes.dropped.push(format!(
                "{} smaller mip levels, which the engine rebuilds",
                self.mip_levels.saturating_sub(1)
            ));
        }
        Ok((image, notes))
    }
}

/// The most mip levels an `EEGC` texture may have. The sample has 4 (spec
/// 7.8); 16 levels already reach 1×1 from the largest possible side.
const MAX_EEGC_MIPS: u32 = 16;

/// The old texture library with the tag `EEGC` (spec 7.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EegcLibrary {
    /// The textures, in stored order.
    pub textures: Vec<IndexedTexture>,
    /// Bytes after the last texture, which are ignored.
    pub trailing_bytes: usize,
}

impl EegcLibrary {
    /// Parses an `EEGC` library.
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        if &r.array::<4>()? != b"EEGC" {
            return Err(invalid(0, "not an old texture library: no \"EEGC\" tag"));
        }
        expect_version(&mut r, "library")?;
        let _unknown = r.i32_le()?; // spec 7.8: 0 in the sample, meaning unknown
        let count = count_field(&mut r, "texture count")?;
        let mut textures = Vec::new();
        for _ in 0..count {
            let name_at = r.position();
            let name_len = count_field(&mut r, "name length")?;
            let name = zero_terminated(r.take(name_len)?, name_at)?;
            let tag_at = r.position();
            if &r.array::<4>()? != b"EEAF" {
                return Err(invalid(
                    tag_at,
                    format!("texture {name:?} does not start with \"EEAF\""),
                ));
            }
            expect_version(&mut r, "texture")?;
            let width = positive(&mut r, "width")?;
            let height = positive(&mut r, "height")?;
            let mip_levels = positive(&mut r, "mip level count")?;
            if mip_levels > MAX_EEGC_MIPS {
                return Err(invalid(
                    tag_at,
                    format!("{mip_levels} mip levels, at most {MAX_EEGC_MIPS} are allowed"),
                ));
            }
            // Spec 7.8 + FN-001: 256 entries of B, G, R, 0.
            let palette = r
                .take(PALETTE_COLORS * 4)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[b, g, cr, _]| [cr, g, b])
                .collect();
            // Spec 7.8: level k has (w / 2^k) × (h / 2^k) indices; rows top to
            // bottom (FN-002).
            let level0_len = side_product(width, height)
                .ok_or_else(|| invalid(tag_at, "texture is too large"))?;
            let indices = r.take(level0_len)?.to_vec();
            for level in 1..mip_levels {
                let w = width.checked_shr(level).unwrap_or(0);
                let h = height.checked_shr(level).unwrap_or(0);
                let len =
                    side_product(w, h).ok_or_else(|| invalid(tag_at, "mip level is too large"))?;
                r.skip(len)?;
            }
            textures.push(IndexedTexture {
                name,
                width,
                height,
                mip_levels,
                indices,
                palette,
            });
        }
        Ok(Self {
            textures,
            trailing_bytes: r.remaining(),
        })
    }
}

/// Reads a palette file of 256 × R, G, B (spec 7.8, `fusion.pal`).
pub fn parse_palette(data: &[u8]) -> ParseResult<Palette256> {
    if data.len() != RGB_PALETTE_BYTES {
        return Err(invalid(
            0,
            format!(
                "a palette file has {RGB_PALETTE_BYTES} bytes, this one has {}",
                data.len()
            ),
        ));
    }
    rgb_palette(data).ok_or_else(|| invalid(0, "palette is too short"))
}

/// Where a `.gfx` image's width follows its palette count and palette
/// (spec 7.8).
const GFX_SIZE_AT: usize = 4 + RGB_PALETTE_BYTES;

/// A `.gfx` editor image (spec 7.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gfx {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The palette.
    pub palette: Palette256,
    /// Palette indices, rows top to bottom.
    pub indices: Vec<u8>,
    /// Bytes after the image, which are ignored.
    pub trailing_bytes: usize,
}

impl Gfx {
    /// Parses a `.gfx` image.
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        let count = r.i32_le()?;
        if usize::try_from(count).ok() != Some(PALETTE_COLORS) {
            return Err(invalid(
                0,
                format!("{count} palette entries; only {PALETTE_COLORS} is known"),
            ));
        }
        let palette = rgb_palette(r.take(RGB_PALETTE_BYTES)?)
            .ok_or_else(|| invalid(4, "palette is too short"))?;
        let width = r.u32_le()?;
        let height = r.u32_le()?;
        if width == 0 || height == 0 {
            return Err(invalid(
                GFX_SIZE_AT,
                format!("image size {width}×{height} has a zero side"),
            ));
        }
        let len = side_product(width, height)
            .ok_or_else(|| invalid(GFX_SIZE_AT, "image is too large"))?;
        let indices = r.take(len)?.to_vec();
        Ok(Self {
            width,
            height,
            palette,
            indices,
            trailing_bytes: r.remaining(),
        })
    }

    /// Converts the image to an opaque RGBA image.
    pub fn to_rgba(&self) -> ParseResult<RgbaImage> {
        indexed_to_rgba(self.width, self.height, &self.indices, &self.palette)
    }
}

/// Draws a palette as a 16 × 16 grid of colour swatches, 8 pixels each, so
/// that it can be looked at. Entry 0 is at the top left, entries run left to
/// right.
pub fn palette_swatch(palette: &Palette256) -> ParseResult<RgbaImage> {
    const CELL: usize = 8;
    const CELLS_ACROSS: usize = 16;
    const SIDE: usize = CELLS_ACROSS * CELL;
    let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let index = (y / CELL).wrapping_mul(CELLS_ACROSS).wrapping_add(x / CELL);
            let [cr, cg, cb] = palette.get(index).copied().unwrap_or([0, 0, 0]);
            pixels.extend_from_slice(&[cr, cg, cb, OPAQUE]);
        }
    }
    RgbaImage::from_pixels(SIDE as u32, SIDE as u32, pixels)
        .ok_or_else(|| invalid(0, "swatch size"))
}

fn indexed_to_rgba(
    width: u32,
    height: u32,
    indices: &[u8],
    palette: &[[u8; 3]],
) -> ParseResult<RgbaImage> {
    let mut pixels = Vec::with_capacity(indices.len().saturating_mul(4));
    for &index in indices {
        let [cr, cg, cb] = palette
            .get(usize::from(index))
            .copied()
            .unwrap_or([0, 0, 0]);
        pixels.extend_from_slice(&[cr, cg, cb, OPAQUE]);
    }
    RgbaImage::from_pixels(width, height, pixels)
        .ok_or_else(|| invalid(0, "pixel data does not match the size"))
}

fn rgb_palette(bytes: &[u8]) -> Option<Palette256> {
    let entries: Palette256 = bytes
        .as_chunks::<3>()
        .0
        .iter()
        .take(PALETTE_COLORS)
        .copied()
        .collect();
    (entries.len() == PALETTE_COLORS).then_some(entries)
}

fn padded_name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    decode_windows_1252(bytes.get(..end).unwrap_or_default())
}

fn zero_terminated(bytes: &[u8], at: usize) -> ParseResult<String> {
    match bytes.split_last() {
        Some((0, name)) if !name.contains(&0) => Ok(decode_windows_1252(name)),
        _ => Err(invalid(at, "a name is not a single zero-terminated string")),
    }
}

fn expect_version(r: &mut ByteReader<'_>, what: &str) -> ParseResult<()> {
    let at = r.position();
    match r.i32_le()? {
        1 => Ok(()),
        other => Err(invalid(
            at,
            format!("{what} version {other} is not supported (only 1 is known)"),
        )),
    }
}

fn count_field(r: &mut ByteReader<'_>, what: &str) -> ParseResult<usize> {
    let at = r.position();
    let value = r.i32_le()?;
    usize::try_from(value).map_err(|_| invalid(at, format!("{what} {value} is negative")))
}

fn positive(r: &mut ByteReader<'_>, what: &str) -> ParseResult<u32> {
    let at = r.position();
    let value = r.i32_le()?;
    u32::try_from(value)
        .ok()
        .filter(|&v| v > 0)
        .ok_or_else(|| invalid(at, format!("{what} {value} is not positive")))
}

fn side_product(width: u32, height: u32) -> Option<usize> {
    usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)
}
