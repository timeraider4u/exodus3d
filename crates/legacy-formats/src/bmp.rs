//! Windows bitmaps (`.bmp`), in the subset the engine accepts (spec 3.4).

use crate::{ByteReader, DecodeNotes, ParseError, ParseResult, RgbaImage};

/// File header size in bytes (spec 3.4).
const FILE_HEADER_LEN: u64 = 14;
/// Smallest accepted info header (spec 3.4: no OS/2 headers).
const MIN_INFO_HEADER_LEN: u32 = 40;

/// A Windows bitmap read into memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bmp {
    /// Bits per pixel: 8, 16, 24 or 32.
    pub bits_per_pixel: u16,
    /// The colour table of an 8-bit image, as R, G, B.
    pub palette: Vec<[u8; 3]>,
    /// The image, rows top to bottom. A `.bmp` never carries alpha, so every
    /// pixel is opaque (spec 3.4).
    pub image: RgbaImage,
    /// For 8-bit images, the palette index of every pixel, rows top to
    /// bottom; empty otherwise.
    pub indices: Vec<u8>,
    /// Bytes after the last row, which are ignored.
    pub trailing_bytes: usize,
}

impl Bmp {
    /// Parses a `.bmp` file.
    pub fn parse(data: &[u8]) -> ParseResult<(Self, DecodeNotes)> {
        let mut notes = DecodeNotes::default();
        let mut r = ByteReader::new(data);
        // Spec 3.4: file header, 14 bytes.
        if &r.array::<2>()? != b"BM" {
            return Err(invalid(0, "not a Windows bitmap: no \"BM\" signature"));
        }
        let _file_size = r.u32_le()?; // not checked: the samples carry extra bytes
        r.skip(4)?; // two reserved u16
        let pixel_offset = u64::from(r.u32_le()?);

        // Info header.
        let info_at = r.position();
        let info_len = r.u32_le()?;
        if info_len < MIN_INFO_HEADER_LEN {
            return Err(invalid(
                info_at,
                format!("info header of {info_len} bytes is not supported (needs 40 or more)"),
            ));
        }
        let width = r.i32_le()?;
        let raw_height = r.i32_le()?;
        let _planes = r.u16_le()?;
        let bits_per_pixel = r.u16_le()?;
        let compression = r.u32_le()?;
        r.skip(12)?; // image size, horizontal and vertical resolution
        let colours_used = r.u32_le()?;
        r.skip(4)?; // important colours

        if compression != 0 {
            return Err(invalid(
                info_at.saturating_add(16),
                format!("compression {compression} is not supported (only uncompressed)"),
            ));
        }
        if !matches!(bits_per_pixel, 8 | 16 | 24 | 32) {
            return Err(invalid(
                info_at.saturating_add(14),
                format!("{bits_per_pixel} bits per pixel is not supported"),
            ));
        }
        let width = u32::try_from(width)
            .ok()
            .filter(|&w| w > 0)
            .ok_or_else(|| {
                invalid(
                    info_at.saturating_add(4),
                    format!("width {width} is not positive"),
                )
            })?;
        // Spec 3.4: positive height = bottom-up rows, negative = top-down.
        let top_down = raw_height < 0;
        let height = raw_height.unsigned_abs();
        if height == 0 {
            return Err(invalid(info_at.saturating_add(8), "height is 0"));
        }

        // Spec 3.4: extra header bytes beyond 40 are skipped; the colour
        // table follows the header, only for 8 bits.
        let table_at = FILE_HEADER_LEN.saturating_add(u64::from(info_len));
        let palette = if bits_per_pixel == 8 {
            let count = if colours_used == 0 { 256 } else { colours_used };
            if count > 256 {
                return Err(invalid(
                    info_at.saturating_add(32),
                    format!("{count} colours in the colour table, at most 256 allowed"),
                ));
            }
            let table = r.slice_at(table_at, u64::from(count).saturating_mul(4))?;
            table
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[b, g, cr, _]| [cr, g, b])
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        // Spec 3.4: rows padded to a multiple of 4 bytes.
        let row_bytes = u64::from(width)
            .checked_mul(u64::from(bits_per_pixel))
            .map(|bits| bits.div_ceil(32).saturating_mul(4))
            .ok_or_else(|| invalid(info_at, "rows are too long"))?;
        let pixel_len = row_bytes.saturating_mul(u64::from(height));
        let pixel_data = r.slice_at(pixel_offset, pixel_len)?;
        let end = pixel_offset.saturating_add(pixel_len);
        let trailing_bytes = usize::try_from(
            u64::try_from(data.len())
                .unwrap_or(u64::MAX)
                .saturating_sub(end),
        )
        .unwrap_or(usize::MAX);

        let row_len =
            usize::try_from(row_bytes).map_err(|_| invalid(info_at, "rows are too long"))?;
        let width_px = usize::try_from(width).map_err(|_| invalid(info_at, "image is too wide"))?;
        let mut pixels = Vec::with_capacity(pixel_data.len().saturating_mul(4) / 3);
        let mut indices = Vec::new();
        let mut bad_indices = 0usize;
        let rows: Vec<&[u8]> = pixel_data.chunks_exact(row_len).collect();
        let ordered: Box<dyn Iterator<Item = &&[u8]>> = if top_down {
            Box::new(rows.iter())
        } else {
            Box::new(rows.iter().rev())
        };
        for row in ordered {
            match bits_per_pixel {
                8 => {
                    for &index in row.iter().take(width_px) {
                        indices.push(index);
                        match palette.get(usize::from(index)) {
                            Some(&[cr, cg, cb]) => pixels.extend_from_slice(&[cr, cg, cb, 255]),
                            None => {
                                bad_indices = bad_indices.saturating_add(1);
                                pixels.extend_from_slice(&[0, 0, 0, 255]);
                            }
                        }
                    }
                }
                16 => {
                    // Spec 3.4: 5-5-5, the top bit is ignored.
                    for px in row.as_chunks::<2>().0.iter().take(width_px) {
                        pixels.extend_from_slice(&crate::PixelFormat::Rgb555.to_rgba(px));
                    }
                }
                24 => {
                    for px in row.as_chunks::<3>().0.iter().take(width_px) {
                        pixels.extend_from_slice(&crate::PixelFormat::Bgr888.to_rgba(px));
                    }
                }
                _ => {
                    // Spec 3.4: 32 bits is B, G, R, unused; not alpha.
                    for px in row.as_chunks::<4>().0.iter().take(width_px) {
                        pixels.extend_from_slice(&crate::PixelFormat::BgrX8888.to_rgba(px));
                    }
                }
            }
        }
        if bad_indices > 0 {
            notes.warnings.push(format!(
                "{bad_indices} pixels use colour indices beyond the table's {} entries; drawn black",
                palette.len()
            ));
        }
        let image = RgbaImage::from_pixels(width, height, pixels)
            .ok_or_else(|| invalid(info_at, "pixel data does not match the size"))?;
        Ok((
            Self {
                bits_per_pixel,
                palette,
                image,
                indices,
                trailing_bytes,
            },
            notes,
        ))
    }
}

fn invalid(offset: usize, reason: impl Into<String>) -> ParseError {
    ParseError::Invalid {
        offset,
        reason: reason.into(),
    }
}
