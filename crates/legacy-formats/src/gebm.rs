//! The engine's native bitmap, "GeBm" (spec 3.2).

use crate::pixel::{PixelFormat, UnsupportedFormat};
use crate::{ByteReader, DecodeNotes, ParseError, ParseResult, RgbaImage};

/// Info flag: width and height are powers of two, stored in one byte (spec 3.2).
const FLAG_POW2: u8 = 1 << 0;
/// Info flag: a colour key follows the size.
const FLAG_COLOR_KEY: u8 = 1 << 1;
/// Info flag: an alpha bitmap follows the mip records.
const FLAG_ALPHA: u8 = 1 << 2;
/// Info flag: a palette block follows the info block.
const FLAG_PALETTE: u8 = 1 << 3;
/// Info flag: width and height are one byte each (only without `FLAG_POW2`).
const FLAG_BYTE_SIZE: u8 = 1 << 5;
/// Palette flag: exactly 256 entries, no count byte.
const PALETTE_256: u8 = 1 << 5;
/// Palette flag: compressed palette, never written.
const PALETTE_COMPRESSED: u8 = 1 << 6;
/// Mip record flag: compressed level data, which no program can decode.
const MIP_COMPRESSED: u8 = 1 << 4;
/// Mip record flag: predictor-filtered level data, never written.
const MIP_FILTERED: u8 = 1 << 5;
/// The highest mip level the info block may name (spec 3.2: 0-7).
const MAX_MIP_LEVEL: u8 = 7;

/// A parsed native bitmap. Pixel data is copied out of the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    /// Version byte: major version in the high 4 bits (spec 3.2).
    pub version: u8,
    /// Full width in pixels.
    pub width: u32,
    /// Full height in pixels.
    pub height: u32,
    /// The pixel format.
    pub format: PixelFormat,
    /// How many levels the engine should make when loading; 0 = no
    /// preference (spec 3.2, info block).
    pub requested_mips: u8,
    /// The palette, if stored.
    pub palette: Option<Palette>,
    /// The colour key, if stored: one raw pixel value in [`Self::format`].
    pub color_key: Option<u32>,
    /// The stored mip levels, in file order. Level 0 is always present.
    pub levels: Vec<MipLevel>,
    /// The alpha bitmap, if stored.
    pub alpha: Option<Box<Bitmap>>,
}

/// A palette block (spec 3.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// The pixel format of the entries.
    pub format: PixelFormat,
    /// The entries, converted to R, G, B, A.
    pub entries: Vec<[u8; 4]>,
}

/// One stored mip level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MipLevel {
    /// The level number; 0 is the full size.
    pub level: u8,
    /// Width of this level.
    pub width: u32,
    /// Height of this level.
    pub height: u32,
    /// The pixels, rows top to bottom, in the bitmap's format.
    pub data: Vec<u8>,
}

/// How to read pixel format 18 (spec 3.3, final warning).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format18 {
    /// As the format table says: bytes A, R, G, B.
    #[default]
    AsSpecified,
    /// As the RealityFactory texture packer actually wrote it: bytes
    /// B, G, R, A.
    RealityFactoryPacker,
}

impl Bitmap {
    /// Parses a bitmap that fills `data` up to its end; trailing bytes are an
    /// error.
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        let bitmap = Self::read(&mut r, true)?;
        if !r.at_end() {
            return Err(ParseError::Invalid {
                offset: r.position(),
                reason: format!("{} unexpected bytes after the bitmap", r.remaining()),
            });
        }
        Ok(bitmap)
    }

    /// Reads one bitmap at the reader's position, leaving the reader after
    /// it. An alpha bitmap is allowed only if `allow_alpha` is set, so nesting
    /// is at most one level deep.
    pub fn read(r: &mut ByteReader<'_>, allow_alpha: bool) -> ParseResult<Self> {
        // Spec 3.2: signature and version.
        let start = r.position();
        if &r.array::<4>()? != b"GeBm" {
            return Err(invalid(start, "not a native bitmap: no \"GeBm\" signature"));
        }
        let version = r.u8()?;
        if version >> 4 != 4 {
            return Err(invalid(
                start.saturating_add(4),
                format!("bitmap major version {} is not 4", version >> 4),
            ));
        }

        // Spec 3.2: info block.
        let flags_at = r.position();
        let flags = r.u8()?;
        let format = pixel_format(r.position(), r.u8()?)?;
        let mips = r.u8()?;
        let highest = mips >> 4;
        let requested_mips = mips & 0x0F;
        if highest > MAX_MIP_LEVEL {
            return Err(invalid(
                flags_at.saturating_add(2),
                format!("highest stored mip level {highest} is above 7"),
            ));
        }
        let (width, height) = read_size(r, flags)?;
        let color_key = if flags & FLAG_COLOR_KEY != 0 {
            Some(format.raw_value(r.take(format.bytes_per_pixel())?))
        } else {
            None
        };
        let palette = if flags & FLAG_PALETTE != 0 {
            Some(read_palette(r)?)
        } else {
            None
        };
        if format == PixelFormat::Palette8 && palette.is_none() {
            return Err(invalid(flags_at, "a palettised bitmap has no palette"));
        }

        // Spec 3.2: mip records, up to the end marker.
        let mut levels: Vec<MipLevel> = Vec::new();
        loop {
            let record_at = r.position();
            let record = r.u8()?;
            let level = record & 0x0F;
            if level > highest {
                break; // end marker
            }
            if record & MIP_COMPRESSED != 0 {
                return Err(invalid(
                    record_at,
                    "compressed mip data is not supported (spec 3.8)",
                ));
            }
            if record & MIP_FILTERED != 0 {
                return Err(invalid(
                    record_at,
                    "predictor-filtered mip data is not supported",
                ));
            }
            if levels.iter().any(|l| l.level == level) {
                return Err(invalid(
                    record_at,
                    format!("mip level {level} is stored twice"),
                ));
            }
            // Spec 3.2: level m is ceil(W / 2^m) by ceil(H / 2^m).
            let (w, h) = (mip_side(width, level), mip_side(height, level));
            let len = pixel_bytes(w, h, format)
                .ok_or_else(|| invalid(record_at, "mip level is too large"))?;
            levels.push(MipLevel {
                level,
                width: w,
                height: h,
                data: r.take(len)?.to_vec(),
            });
        }
        if !levels.iter().any(|l| l.level == 0) {
            return Err(invalid(
                start,
                "the bitmap stores no full-size image (mip level 0)",
            ));
        }

        // Spec 3.2: alpha bitmap.
        let alpha = if flags & FLAG_ALPHA != 0 {
            if !allow_alpha {
                return Err(invalid(
                    flags_at,
                    "an alpha bitmap has an alpha bitmap of its own",
                ));
            }
            Some(Box::new(Self::read(r, false)?))
        } else {
            None
        };

        Ok(Self {
            version,
            width,
            height,
            format,
            requested_mips,
            palette,
            color_key,
            levels,
            alpha,
        })
    }

    /// The full-size image (mip level 0).
    #[must_use]
    pub fn level0(&self) -> Option<&MipLevel> {
        self.levels.iter().find(|l| l.level == 0)
    }

    /// Converts the full-size image to RGBA, applying the colour key, the
    /// per-pixel alpha of the format and the alpha bitmap (spec 3.2,
    /// transparency rules).
    pub fn to_rgba(&self, format18: Format18) -> ParseResult<(RgbaImage, DecodeNotes)> {
        let mut notes = DecodeNotes::default();
        let level0 = self
            .level0()
            .ok_or_else(|| invalid(0, "no full-size image"))?;
        let format = match (self.format, format18) {
            (PixelFormat::Argb8888, Format18::RealityFactoryPacker) => PixelFormat::Bgra8888,
            (format, _) => format,
        };
        let bpp = format.bytes_per_pixel();
        let mut pixels = Vec::with_capacity(
            level0
                .data
                .len()
                .saturating_mul(4)
                .checked_div(bpp)
                .unwrap_or(0),
        );
        let mut bad_indices = 0usize;
        let palette = self.palette.as_ref().map(|p| p.entries.as_slice());
        for px in level0.data.chunks_exact(bpp) {
            let mut rgba = if format == PixelFormat::Palette8 {
                let index = usize::from(px.first().copied().unwrap_or(0));
                match palette.and_then(|p| p.get(index)) {
                    Some(&entry) => entry,
                    None => {
                        bad_indices = bad_indices.saturating_add(1);
                        [0, 0, 0, 255]
                    }
                }
            } else {
                format.to_rgba(px)
            };
            if let Some(key) = self.color_key
                && format.raw_value(px) == key
            {
                rgba[3] = 0;
            }
            pixels.extend_from_slice(&rgba);
        }
        if bad_indices > 0 {
            notes.warnings.push(format!(
                "{bad_indices} pixels use palette indices beyond the palette's {} entries; drawn opaque black",
                palette.map_or(0, <[_]>::len)
            ));
        }
        let mut image = RgbaImage::from_pixels(level0.width, level0.height, pixels)
            .ok_or_else(|| invalid(0, "pixel data does not match the size"))?;
        let extra: Vec<u8> = self
            .levels
            .iter()
            .map(|l| l.level)
            .filter(|&l| l != 0)
            .collect();
        if !extra.is_empty() {
            notes.dropped.push(format!(
                "stored smaller mip levels {extra:?}, which the engine rebuilds"
            ));
        }
        if self.requested_mips != 0 {
            notes
                .dropped
                .push(format!("requested mip count {}", self.requested_mips));
        }
        if let Some(alpha) = &self.alpha {
            apply_alpha_bitmap(&mut image, alpha, format18, &mut notes)?;
        }
        Ok((image, notes))
    }
}

/// Spec 3.2: the alpha bitmap's pixel values are the opacity of the main
/// bitmap. Its grey level (or its alpha, for formats with alpha) is used.
fn apply_alpha_bitmap(
    image: &mut RgbaImage,
    alpha: &Bitmap,
    format18: Format18,
    notes: &mut DecodeNotes,
) -> ParseResult<()> {
    if (alpha.width, alpha.height) != (image.width(), image.height()) {
        notes.warnings.push(format!(
            "alpha bitmap is {}×{} but the image is {}×{}; alpha bitmap ignored",
            alpha.width,
            alpha.height,
            image.width(),
            image.height()
        ));
        return Ok(());
    }
    let (mask, mask_notes) = alpha.to_rgba(format18)?;
    notes.extend(DecodeNotes {
        warnings: mask_notes
            .warnings
            .into_iter()
            .map(|w| format!("alpha bitmap: {w}"))
            .collect(),
        dropped: mask_notes
            .dropped
            .into_iter()
            .map(|d| format!("alpha bitmap: {d}"))
            .collect(),
    });
    let use_alpha_channel = alpha.format.has_alpha();
    for (dst, src) in image
        .pixels_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(mask.pixels().as_chunks::<4>().0)
    {
        let opacity = if use_alpha_channel { src[3] } else { src[0] };
        dst[3] = u8::try_from(u32::from(dst[3]).wrapping_mul(u32::from(opacity)) / 255)
            .unwrap_or(u8::MAX);
    }
    Ok(())
}

/// Spec 3.2: the size in one of three encodings.
fn read_size(r: &mut ByteReader<'_>, flags: u8) -> ParseResult<(u32, u32)> {
    let at = r.position();
    let (width, height) = if flags & FLAG_POW2 != 0 {
        let sides = r.u8()?;
        let (lw, lh) = (u32::from(sides >> 4), u32::from(sides & 0x0F));
        // Spec 3.2: power-of-two sides cannot exceed 2^15.
        (1u32.wrapping_shl(lw), 1u32.wrapping_shl(lh))
    } else if flags & FLAG_BYTE_SIZE != 0 {
        (u32::from(r.u8()?), u32::from(r.u8()?))
    } else {
        (u32::from(r.u16_le()?), u32::from(r.u16_le()?))
    };
    if width == 0 || height == 0 {
        return Err(invalid(
            at,
            format!("bitmap size {width}×{height} has a zero side"),
        ));
    }
    Ok((width, height))
}

/// Spec 3.2: the palette block.
fn read_palette(r: &mut ByteReader<'_>) -> ParseResult<Palette> {
    let at = r.position();
    let flags = r.u8()?;
    if flags & PALETTE_COMPRESSED != 0 {
        return Err(invalid(at, "compressed palettes are not supported"));
    }
    let format = pixel_format(at, flags & 0x1F)?;
    if format == PixelFormat::Palette8 {
        return Err(invalid(at, "a palette's entries cannot be palette indices"));
    }
    let count = if flags & PALETTE_256 != 0 {
        256
    } else {
        let count = r.u8()?;
        if count == 0 {
            return Err(invalid(at.saturating_add(1), "palette entry count is 0"));
        }
        usize::from(count)
    };
    let bpp = format.bytes_per_pixel();
    let bytes = r.take(count.saturating_mul(bpp))?;
    let entries = bytes
        .chunks_exact(bpp)
        .map(|px| format.to_rgba(px))
        .collect();
    Ok(Palette { format, entries })
}

fn pixel_format(at: usize, code: u8) -> ParseResult<PixelFormat> {
    PixelFormat::from_code(code).map_err(|err| match err {
        UnsupportedFormat::Wavelet => invalid(
            at,
            "wavelet bitmaps (pixel format 20) are not supported by 1.x files",
        ),
        UnsupportedFormat::NoData => invalid(at, "pixel format 0 means no data"),
        UnsupportedFormat::Unknown(code) => invalid(at, format!("unknown pixel format {code}")),
    })
}

/// Spec 3.2: a level's side is the full side divided by 2^m, rounded up.
fn mip_side(side: u32, level: u8) -> u32 {
    let divisor = 1u32.wrapping_shl(u32::from(level));
    side.div_ceil(divisor).max(1)
}

fn pixel_bytes(width: u32, height: u32, format: PixelFormat) -> Option<usize> {
    usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(format.bytes_per_pixel())
}

fn invalid(offset: usize, reason: impl Into<String>) -> ParseError {
    ParseError::Invalid {
        offset,
        reason: reason.into(),
    }
}
