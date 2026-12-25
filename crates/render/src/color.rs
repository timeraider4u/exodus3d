//! The sRGB transfer curve (IEC 61966-2-1), for colours that the GPU does
//! not convert itself.

/// Linear values up to here are encoded on a straight line.
const LINEAR_TOE: f32 = 0.003_130_8;
/// The same point on the encoded side: `LINEAR_TOE × TOE_SLOPE`.
const ENCODED_TOE: f32 = 0.040_45;
/// Slope of the straight part.
const TOE_SLOPE: f32 = 12.92;
/// Exponent of the curved part.
const GAMMA: f32 = 2.4;
/// Offset of the curved part, so that it meets the straight one.
const OFFSET: f32 = 0.055;

/// Linear 0–1 to sRGB-encoded.
pub(crate) fn linear_to_srgb(v: f32) -> f32 {
    if v <= LINEAR_TOE {
        v * TOE_SLOPE
    } else {
        (1.0 + OFFSET) * v.powf(1.0 / GAMMA) - OFFSET
    }
}

/// sRGB-encoded 0–1 to linear.
pub(crate) fn srgb_to_linear(v: f32) -> f32 {
    if v <= ENCODED_TOE {
        v / TOE_SLOPE
    } else {
        ((v + OFFSET) / (1.0 + OFFSET)).powf(GAMMA)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_encoding_has_a_linear_toe_and_keeps_its_ends() {
        assert_eq!(linear_to_srgb(0.0), 0.0);
        assert!((linear_to_srgb(1.0) - 1.0).abs() < 1e-6);
        assert!((linear_to_srgb(0.002) - 0.002 * 12.92).abs() < 1e-7);
        // Mid grey: 0.214 linear is about 0.5 in sRGB.
        assert!((linear_to_srgb(0.214) - 0.5).abs() < 2e-3);
    }

    #[test]
    fn srgb_decoding_undoes_encoding() {
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
        assert!((srgb_to_linear(0.5) - 0.214).abs() < 1e-3);
        for v in [0.001, LINEAR_TOE, 0.1, 0.5, 0.9] {
            assert!((srgb_to_linear(linear_to_srgb(v)) - v).abs() < 1e-5);
        }
    }
}
