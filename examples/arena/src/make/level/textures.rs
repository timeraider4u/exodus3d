//! The level's textures, drawn by code from simple patterns and noise.
//! Nothing is loaded or copied (see `ASSETS.md`).

use runtime::scene::Image;

/// Pixels along each side of every texture.
pub(crate) const SIZE: u32 = 64;
/// Pixels along each side of a floor tile.
const TILE: u32 = 16;
/// Pixels across and down one brick, mortar included.
const BRICK: (u32, u32) = (16, 8);
/// Pixels across one stripe of the door's warning pattern.
const STRIPE: u32 = 8;
/// Pixels of the dark frame around the door.
const DOOR_FRAME: u32 = 3;
/// Pixels between the raised dots of the metal plate.
const DOT_SPACING: u32 = 8;
/// Pixels along each side of a ceiling panel.
const PANEL: u32 = 32;

/// The three multipliers of the noise hash (any large odd numbers do).
const HASH: [u32; 3] = [0x9E37_79B1, 0x85EB_CA77, 0xC2B2_AE3D];

/// Noise from 0 to 1 at pixel `(x, y)`, the same on every run. Each
/// pattern passes its own `seed`, so that no two look alike.
fn noise(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(HASH[0]) ^ y.wrapping_mul(HASH[1]) ^ seed.wrapping_mul(HASH[2]);
    h ^= h >> 15;
    h = h.wrapping_mul(HASH[0]);
    h ^= h >> 13;
    h as f32 / u32::MAX as f32
}

/// An image whose pixel colours, 0 to 1 per channel, `paint` gives.
fn paint(name: &str, paint: impl Fn(u32, u32) -> [f32; 3]) -> Image {
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            for c in paint(x, y) {
                rgba.push((c.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8);
            }
            rgba.push(u8::MAX);
        }
    }
    Image {
        name: Some(name.to_owned()),
        width: SIZE,
        height: SIZE,
        rgba,
    }
}

/// Colours, 0 to 1 per channel, and how much the brightness of each
/// pattern varies, from one tile, brick or panel to the next and from
/// pixel to pixel (the grain).
const STONE: [f32; 3] = [0.42, 0.42, 0.40];
const STONE_JOINT: [f32; 3] = [0.18; 3];
const STONE_VARY: (f32, f32) = (0.15, 0.08);
const BRICK_RED: [f32; 3] = [0.50, 0.25, 0.17];
const MORTAR: [f32; 3] = [0.55, 0.52, 0.47];
const BRICK_VARY: (f32, f32) = (0.3, 0.1);
const WARNING_YELLOW: [f32; 3] = [0.85, 0.62, 0.08];
const WARNING_BLACK: [f32; 3] = [0.08; 3];
const DOOR_EDGE: [f32; 3] = [0.12; 3];
const STEEL: [f32; 3] = [0.48, 0.50, 0.53];
/// Brightness of a raised dot's lit top and of its shadow, against the plate.
const DOT_LIGHT: f32 = 1.4;
const DOT_SHADOW: f32 = 0.6;
const PANEL_GREY: [f32; 3] = [0.20, 0.21, 0.23];
const PANEL_SEAM: [f32; 3] = [0.35; 3];
const PANEL_VARY: (f32, f32) = (0.2, 0.05);
/// Grain of the door and the steel plate.
const FINE_GRAIN: f32 = 0.1;

/// `color` made lighter or darker by noise values (0 to 1), each
/// weighted by how much it may change the brightness.
fn vary(color: [f32; 3], changes: &[(f32, f32)]) -> [f32; 3] {
    let by = 1.0
        + changes
            .iter()
            .map(|(amount, n)| amount * (n - 0.5))
            .sum::<f32>();
    color.map(|c| c * by)
}

/// Grey stone tiles with dark joints; each tile a little lighter or darker.
pub(crate) fn floor() -> Image {
    paint("floor", |x, y| {
        if x % TILE == 0 || y % TILE == 0 {
            return STONE_JOINT;
        }
        let (tile, grain) = STONE_VARY;
        vary(
            STONE,
            &[
                (tile, noise(x / TILE, y / TILE, 1)),
                (grain, noise(x, y, 2)),
            ],
        )
    })
}

/// Red-brown bricks, every other row shifted by half a brick.
pub(crate) fn wall() -> Image {
    paint("wall", |x, y| {
        let (w, h) = BRICK;
        let row = y / h;
        let shifted = x + (row % 2) * (w / 2);
        if y % h == 0 || shifted % w == 0 {
            return MORTAR;
        }
        let (brick, grain) = BRICK_VARY;
        vary(
            BRICK_RED,
            &[(brick, noise(shifted / w, row, 3)), (grain, noise(x, y, 4))],
        )
    })
}

/// Yellow and black diagonal stripes inside a dark frame.
pub(crate) fn door() -> Image {
    paint("door", |x, y| {
        let edge = SIZE - 1 - DOOR_FRAME;
        if x < DOOR_FRAME || y < DOOR_FRAME || x > edge || y > edge {
            return DOOR_EDGE;
        }
        let stripe = if ((x + y) / STRIPE).is_multiple_of(2) {
            WARNING_YELLOW
        } else {
            WARNING_BLACK
        };
        vary(stripe, &[(FINE_GRAIN, noise(x, y, 5))])
    })
}

/// A steel plate with raised dots, for the lift, the dais and the ledge.
pub(crate) fn metal() -> Image {
    paint("metal", |x, y| {
        let (dx, dy) = (x % DOT_SPACING, y % DOT_SPACING);
        let middle = DOT_SPACING / 2;
        let base = vary(STEEL, &[(FINE_GRAIN, noise(x, y, 6))]);
        let light = if dx == middle && dy == middle {
            DOT_LIGHT
        } else if dx == middle + 1 && dy == middle + 1 {
            DOT_SHADOW
        } else {
            1.0
        };
        base.map(|c| c * light)
    })
}

/// Dark panels with lighter seams.
pub(crate) fn ceiling() -> Image {
    paint("ceiling", |x, y| {
        if x % PANEL == 0 || y % PANEL == 0 {
            return PANEL_SEAM;
        }
        let (panel, grain) = PANEL_VARY;
        vary(
            PANEL_GREY,
            &[
                (panel, noise(x / PANEL, y / PANEL, 7)),
                (grain, noise(x, y, 8)),
            ],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_are_square_opaque_and_not_flat() {
        for image in [floor(), wall(), door(), metal(), ceiling()] {
            assert_eq!((image.width, image.height), (SIZE, SIZE));
            assert_eq!(image.rgba.len(), (SIZE * SIZE * 4) as usize);
            assert!(image.rgba.chunks(4).all(|p| p[3] == u8::MAX));
            let first = &image.rgba[..3];
            assert!(image.rgba.chunks(4).any(|p| &p[..3] != first));
        }
    }

    #[test]
    fn noise_is_repeatable_and_in_range() {
        assert!((noise(3, 4, 5) - noise(3, 4, 5)).abs() < f32::EPSILON);
        assert!((0..100).all(|i| (0.0..=1.0).contains(&noise(i, i * 7, 9))));
    }
}
