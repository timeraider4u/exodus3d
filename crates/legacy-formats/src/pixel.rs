//! Pixel format codes of native bitmaps and their palettes (spec 3.3).

use crate::image::expand_bits;

/// A pixel format code from spec 3.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    /// Code 1: one-byte palette index.
    Palette8,
    /// Code 2: one-byte grey level.
    Grey8,
    /// Code 3: packed 5-5-5, red in the high bits.
    Rgb555,
    /// Code 4: packed 5-5-5, blue in the high bits.
    Bgr555,
    /// Code 5: packed 5-6-5, red in the high bits.
    Rgb565,
    /// Code 6: packed 5-6-5, blue in the high bits.
    Bgr565,
    /// Code 7: packed 4-4-4-4 with alpha in the high bits.
    Argb4444,
    /// Code 8: packed 1-5-5-5 with a one-bit alpha in the top bit.
    Argb1555,
    /// Code 9: bytes R, G, B.
    Rgb888,
    /// Code 10: bytes B, G, R.
    Bgr888,
    /// Code 11: bytes Y, U, V, read like code 9.
    Yuv888,
    /// Code 12: bytes unused, B, G, R.
    XBgr8888,
    /// Code 13: bytes B, G, R, unused.
    BgrX8888,
    /// Code 14: bytes unused, R, G, B.
    XRgb8888,
    /// Code 15: bytes R, G, B, unused.
    RgbX8888,
    /// Code 16: bytes A, B, G, R.
    Abgr8888,
    /// Code 17: bytes B, G, R, A.
    Bgra8888,
    /// Code 18: bytes A, R, G, B.
    Argb8888,
    /// Code 19: bytes R, G, B, A.
    Rgba8888,
}

/// A pixel format code that cannot be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedFormat {
    /// Code 0 means "no data" and is invalid in files.
    NoData,
    /// Code 20, wavelet compression, is not supported by version 1.x.
    Wavelet,
    /// A code above 20.
    Unknown(u8),
}

impl PixelFormat {
    /// The format for a code from a file (spec 3.3).
    pub fn from_code(code: u8) -> Result<Self, UnsupportedFormat> {
        Ok(match code {
            0 => return Err(UnsupportedFormat::NoData),
            1 => Self::Palette8,
            2 => Self::Grey8,
            3 => Self::Rgb555,
            4 => Self::Bgr555,
            5 => Self::Rgb565,
            6 => Self::Bgr565,
            7 => Self::Argb4444,
            8 => Self::Argb1555,
            9 => Self::Rgb888,
            10 => Self::Bgr888,
            11 => Self::Yuv888,
            12 => Self::XBgr8888,
            13 => Self::BgrX8888,
            14 => Self::XRgb8888,
            15 => Self::RgbX8888,
            16 => Self::Abgr8888,
            17 => Self::Bgra8888,
            18 => Self::Argb8888,
            19 => Self::Rgba8888,
            20 => return Err(UnsupportedFormat::Wavelet),
            other => return Err(UnsupportedFormat::Unknown(other)),
        })
    }

    /// Bytes per pixel (spec 3.3).
    #[must_use]
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Palette8 | Self::Grey8 => 1,
            Self::Rgb555
            | Self::Bgr555
            | Self::Rgb565
            | Self::Bgr565
            | Self::Argb4444
            | Self::Argb1555 => 2,
            Self::Rgb888 | Self::Bgr888 | Self::Yuv888 => 3,
            _ => 4,
        }
    }

    /// Whether each pixel carries its own alpha (spec 3.2, transparency
    /// rules: formats 7, 8 and 16-19).
    #[must_use]
    pub fn has_alpha(self) -> bool {
        matches!(
            self,
            Self::Argb4444
                | Self::Argb1555
                | Self::Abgr8888
                | Self::Bgra8888
                | Self::Argb8888
                | Self::Rgba8888
        )
    }

    /// Reads one stored pixel value: the bytes as a little-endian integer
    /// (spec 1, spec 3.3 "packed" formats). Shorter input gives 0.
    #[must_use]
    pub fn raw_value(self, bytes: &[u8]) -> u32 {
        bytes
            .iter()
            .take(self.bytes_per_pixel())
            .rev()
            .fold(0u32, |acc, &b| acc.wrapping_shl(8) | u32::from(b))
    }

    /// Converts one pixel to R, G, B, A. Palette indices are not resolved
    /// here: [`PixelFormat::Palette8`] returns the index as grey.
    #[must_use]
    pub fn to_rgba(self, bytes: &[u8]) -> [u8; 4] {
        let byte = |i: usize| bytes.get(i).copied().unwrap_or(0);
        let v = self.raw_value(bytes);
        let field = |shift: u32, bits: u32| expand_bits(v.wrapping_shr(shift), bits);
        // Spec 3.3: masks for packed formats, file byte order for the others.
        match self {
            Self::Palette8 | Self::Grey8 => [byte(0), byte(0), byte(0), 255],
            Self::Rgb555 => [field(10, 5), field(5, 5), field(0, 5), 255],
            Self::Bgr555 => [field(0, 5), field(5, 5), field(10, 5), 255],
            Self::Rgb565 => [field(11, 5), field(5, 6), field(0, 5), 255],
            Self::Bgr565 => [field(0, 5), field(5, 6), field(11, 5), 255],
            Self::Argb4444 => [field(8, 4), field(4, 4), field(0, 4), field(12, 4)],
            Self::Argb1555 => [field(10, 5), field(5, 5), field(0, 5), field(15, 1)],
            Self::Rgb888 | Self::Yuv888 => [byte(0), byte(1), byte(2), 255],
            Self::Bgr888 => [byte(2), byte(1), byte(0), 255],
            Self::XBgr8888 => [byte(3), byte(2), byte(1), 255],
            Self::BgrX8888 => [byte(2), byte(1), byte(0), 255],
            Self::XRgb8888 => [byte(1), byte(2), byte(3), 255],
            Self::RgbX8888 => [byte(0), byte(1), byte(2), 255],
            Self::Abgr8888 => [byte(3), byte(2), byte(1), byte(0)],
            Self::Bgra8888 => [byte(2), byte(1), byte(0), byte(3)],
            Self::Argb8888 => [byte(1), byte(2), byte(3), byte(0)],
            Self::Rgba8888 => [byte(0), byte(1), byte(2), byte(3)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_reject_invalid() {
        for code in 1..=19 {
            assert!(PixelFormat::from_code(code).is_ok());
        }
        assert_eq!(PixelFormat::from_code(0), Err(UnsupportedFormat::NoData));
        assert_eq!(PixelFormat::from_code(20), Err(UnsupportedFormat::Wavelet));
        assert_eq!(
            PixelFormat::from_code(21),
            Err(UnsupportedFormat::Unknown(21))
        );
    }

    #[test]
    fn byte_layouts_follow_spec_3_3() {
        // A colour with distinct channels: R = 0x10, G = 0x20, B = 0x30, A = 0x40.
        let want = [0x10, 0x20, 0x30, 0x40];
        assert_eq!(
            PixelFormat::Bgra8888.to_rgba(&[0x30, 0x20, 0x10, 0x40]),
            want
        );
        assert_eq!(
            PixelFormat::Rgba8888.to_rgba(&[0x10, 0x20, 0x30, 0x40]),
            want
        );
        assert_eq!(
            PixelFormat::Abgr8888.to_rgba(&[0x40, 0x30, 0x20, 0x10]),
            want
        );
        assert_eq!(
            PixelFormat::Argb8888.to_rgba(&[0x40, 0x10, 0x20, 0x30]),
            want
        );
        assert_eq!(
            PixelFormat::BgrX8888.to_rgba(&[0x30, 0x20, 0x10, 0x99]),
            [0x10, 0x20, 0x30, 255]
        );
        assert_eq!(
            PixelFormat::XBgr8888.to_rgba(&[0x99, 0x30, 0x20, 0x10]),
            [0x10, 0x20, 0x30, 255]
        );
        assert_eq!(
            PixelFormat::Bgr888.to_rgba(&[0x30, 0x20, 0x10]),
            [0x10, 0x20, 0x30, 255]
        );
    }

    #[test]
    fn packed_formats_use_their_masks() {
        // 5-5-5 pure red is 0x7C00, stored little-endian.
        assert_eq!(PixelFormat::Rgb555.to_rgba(&[0x00, 0x7C]), [255, 0, 0, 255]);
        assert_eq!(PixelFormat::Bgr555.to_rgba(&[0x00, 0x7C]), [0, 0, 255, 255]);
        // 5-6-5 pure green is 0x07E0.
        assert_eq!(PixelFormat::Rgb565.to_rgba(&[0xE0, 0x07]), [0, 255, 0, 255]);
        // 4-4-4-4: alpha in the top nibble.
        assert_eq!(PixelFormat::Argb4444.to_rgba(&[0x00, 0xF0]), [0, 0, 0, 255]);
        // 1-5-5-5: top bit is alpha.
        assert_eq!(PixelFormat::Argb1555.to_rgba(&[0x1F, 0x00]), [0, 0, 255, 0]);
        assert_eq!(
            PixelFormat::Argb1555.to_rgba(&[0x1F, 0x80]),
            [0, 0, 255, 255]
        );
    }
}
