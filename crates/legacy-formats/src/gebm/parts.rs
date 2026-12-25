//! The parts of a bitmap: size, palette, pixel format and alpha bitmap.

use super::*;

/// Spec 3.2: the alpha bitmap's pixel values are the opacity of the main
/// bitmap. Its grey level (or its alpha, for formats with alpha) is used.
pub(super) fn apply_alpha_bitmap(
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
pub(super) fn read_size(r: &mut ByteReader<'_>, flags: u8) -> ParseResult<(u32, u32)> {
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
pub(super) fn read_palette(r: &mut ByteReader<'_>) -> ParseResult<Palette> {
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
        PALETTE_COLORS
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

pub(super) fn pixel_format(at: usize, code: u8) -> ParseResult<PixelFormat> {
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
pub(super) fn mip_side(side: u32, level: u8) -> u32 {
    let divisor = 1u32.wrapping_shl(u32::from(level));
    side.div_ceil(divisor).max(1)
}

pub(super) fn pixel_bytes(width: u32, height: u32, format: PixelFormat) -> Option<usize> {
    usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(format.bytes_per_pixel())
}

/// The mip records up to the end marker (spec 3.2): levels up to `highest`
/// of a `size` image, each stored once and uncompressed.
pub(super) fn read_mip_levels(
    r: &mut ByteReader<'_>,
    highest: u8,
    (width, height): (u32, u32),
    format: PixelFormat,
) -> ParseResult<Vec<MipLevel>> {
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
    Ok(levels)
}
