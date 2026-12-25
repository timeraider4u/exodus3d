/// Alpha of a fully opaque pixel.
pub(crate) const OPAQUE: u8 = 255;
/// A black, fully opaque RGBA pixel: what palette indices beyond the
/// palette are drawn as.
pub(crate) const OPAQUE_BLACK: [u8; 4] = [0, 0, 0, OPAQUE];
/// Colours in an 8-bit palette.
pub(crate) const PALETTE_COLORS: usize = 256;
/// Bytes of an 8-bit palette stored as R, G, B.
pub(crate) const RGB_PALETTE_BYTES: usize = PALETTE_COLORS * 3;

/// A decoded image with 8-bit red, green, blue and alpha per pixel.
///
/// Rows run from top to bottom, pixels from left to right, with no padding.
/// Alpha 0 is transparent and 255 opaque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl RgbaImage {
    /// Wraps pixel data. Returns `None` unless `pixels` holds exactly
    /// `width × height × 4` bytes.
    #[must_use]
    pub fn from_pixels(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let expected = u64::from(width)
            .checked_mul(u64::from(height))?
            .checked_mul(4)?;
        (u64::try_from(pixels.len()).ok() == Some(expected)).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels as R, G, B, A bytes.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The pixels as R, G, B, A bytes, for changing them in place.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Whether every pixel is fully opaque.
    #[must_use]
    pub fn is_opaque(&self) -> bool {
        self.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255)
    }
}

/// What a decoder had to change or leave out. A decode with notes still
/// produces an image; the notes say how it differs from the stored data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecodeNotes {
    /// Changes that affect how the image looks.
    pub warnings: Vec<String>,
    /// Stored data left out because it can be rebuilt, such as smaller mip
    /// levels.
    pub dropped: Vec<String>,
}

impl DecodeNotes {
    /// Whether there is nothing to report.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.warnings.is_empty() && self.dropped.is_empty()
    }

    /// Adds the notes of a part, such as an alpha bitmap.
    pub fn extend(&mut self, other: Self) {
        self.warnings.extend(other.warnings);
        self.dropped.extend(other.dropped);
    }
}

/// Expands a channel of `bits` bits to 8 bits by repeating its bits, so
/// that the maximum value becomes 255.
///
/// Spec 3.3 leaves the expansion to the reader; repeating the bits keeps
/// full white white.
pub(crate) fn expand_bits(value: u32, bits: u32) -> u8 {
    let v = value & 1u32.wrapping_shl(bits).wrapping_sub(1);
    let out = match bits {
        1 => v.wrapping_mul(255),
        4 => v.wrapping_mul(17),
        5 => v.wrapping_shl(3) | v.wrapping_shr(2),
        6 => v.wrapping_shl(2) | v.wrapping_shr(4),
        _ => v,
    };
    u8::try_from(out).unwrap_or(u8::MAX)
}

/// Spec 1: bytes without a declared code page are read as Windows-1252.
/// 0x80–0x9F differ from Latin-1; the five unassigned bytes become U+FFFD.
const HIGH: [char; 32] = [
    '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}', '\u{017D}', '\u{FFFD}',
    '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
];

/// Decodes Windows-1252 text, as spec 1 asks for text in binary files.
#[must_use]
pub fn decode_windows_1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => HIGH
                .get(usize::from(b.wrapping_sub(0x80)))
                .copied()
                .unwrap_or('\u{FFFD}'),
            _ => char::from(b),
        })
        .collect()
}

/// The Windows-1252 byte of `c`, the reverse of [`decode_windows_1252`].
/// `None` for characters that code page lacks, and for U+FFFD, which
/// stands for any of the five unassigned bytes.
pub(crate) fn encode_windows_1252(c: char) -> Option<u8> {
    if let Some(i) = HIGH.iter().position(|&h| h == c && h != '\u{FFFD}') {
        return u8::try_from(i).ok().and_then(|i| i.checked_add(0x80));
    }
    u8::try_from(u32::from(c))
        .ok()
        .filter(|b| !(0x80..=0x9F).contains(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_expansion_reaches_full_range() {
        assert_eq!(expand_bits(0, 5), 0);
        assert_eq!(expand_bits(31, 5), 255);
        assert_eq!(expand_bits(63, 6), 255);
        assert_eq!(expand_bits(15, 4), 255);
        assert_eq!(expand_bits(1, 1), 255);
        assert_eq!(expand_bits(16, 5), 0x84);
    }

    #[test]
    fn windows_1252_high_range() {
        assert_eq!(decode_windows_1252(b"A\x80\xe4"), "A\u{20AC}\u{e4}");
        for b in (0..=255u8).filter(|b| ![0x81, 0x8D, 0x8F, 0x90, 0x9D].contains(b)) {
            let text = decode_windows_1252(&[b]);
            let c = text.chars().next().unwrap();
            assert_eq!(encode_windows_1252(c), Some(b));
        }
        assert_eq!(encode_windows_1252('\u{FFFD}'), None);
        assert_eq!(encode_windows_1252('\u{0101}'), None);
    }

    #[test]
    fn image_size_must_match() {
        assert!(RgbaImage::from_pixels(2, 2, vec![0; 16]).is_some());
        assert!(RgbaImage::from_pixels(2, 2, vec![0; 15]).is_none());
    }
}
