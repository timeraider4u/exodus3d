//! The 2D overlay (requirement 7.12): images and text placed in pixels on
//! top of the 3D view, for status bars, menus, consoles and cross-hairs.

use crate::ImageHandle;
use crate::texture::OPAQUE_WHITE;

/// Width and height of one cell of the debug font: the glyphs of the
/// `font8x8` crate.
const DEBUG_CELL: u32 = 8;
/// Cells across the debug font's image.
const DEBUG_COLUMNS: u32 = 16;
/// Cells down the debug font's image: 16 × 8 cells hold all of ASCII.
const DEBUG_ROWS: u32 = 8;

/// An sRGB colour with alpha, each 0–1, as user interfaces give colours.
pub type Rgba = [f32; 4];

/// White, fully opaque.
pub const WHITE: Rgba = [1.0; 4];

/// One textured, tinted rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    /// The image to show.
    pub image: ImageHandle,
    /// Left, top, width and height on the target, in pixels.
    pub rect: [f32; 4],
    /// Left, top, right and bottom of the part of the image shown, 0–1.
    pub uv: [f32; 4],
    /// Multiplied with the image's colour and alpha.
    pub color: Rgba,
}

/// A font drawn from a grid of equal cells in an image: the cell at column
/// *c*, row *r* shows the character `first + r × columns + c`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitmapFont {
    /// The uploaded font image.
    pub image: ImageHandle,
    /// The image's width and height in pixels.
    pub image_size: [u32; 2],
    /// Width and height of one cell in pixels.
    pub cell: [u32; 2],
    /// Number of cells across.
    pub columns: u32,
    /// The character of the first cell.
    pub first: char,
    /// Pixels from one character to the next, if not the cell width.
    pub advance: Option<f32>,
}

impl BitmapFont {
    /// The renderer's own 8 × 8 font, covering printable ASCII.
    pub const DEBUG: Self = Self {
        image: ImageHandle::DEBUG_FONT,
        image_size: [DEBUG_COLUMNS * DEBUG_CELL, DEBUG_ROWS * DEBUG_CELL],
        cell: [DEBUG_CELL; 2],
        columns: DEBUG_COLUMNS,
        first: '\0',
        advance: None,
    };

    fn uv(&self, c: char) -> Option<[f32; 4]> {
        let index = u32::from(c).checked_sub(u32::from(self.first))?;
        let columns = self.columns.max(1);
        let (col, row) = (index % columns, index / columns);
        let [cw, ch] = self.cell;
        let [iw, ih] = self.image_size.map(|v| v.max(1) as f32);
        let (x, y) = ((col * cw) as f32, (row * ch) as f32);
        (y + ch as f32 <= ih).then(|| [x / iw, y / ih, (x + cw as f32) / iw, (y + ch as f32) / ih])
    }
}

/// The 2D items of one frame, drawn in the order they were added.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    /// The rectangles, back to front.
    pub quads: Vec<Quad>,
}

impl Overlay {
    /// An empty overlay.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes everything, keeping the memory for the next frame.
    pub fn clear(&mut self) {
        self.quads.clear();
    }

    /// A whole image at `x`, `y`, scaled to `width` × `height` pixels.
    pub fn image(&mut self, image: ImageHandle, rect: [f32; 4], color: Rgba) {
        self.quads.push(Quad {
            image,
            rect,
            uv: [0.0, 0.0, 1.0, 1.0],
            color,
        });
    }

    /// A plain coloured rectangle.
    pub fn rect(&mut self, rect: [f32; 4], color: Rgba) {
        self.image(ImageHandle::WHITE, rect, color);
    }

    /// One line of text with its top left at `x`, `y`, each cell drawn
    /// `scale` times its size. Characters the font lacks are skipped.
    /// Returns the width drawn, in pixels.
    pub fn text(
        &mut self,
        font: &BitmapFont,
        x: f32,
        y: f32,
        scale: f32,
        color: Rgba,
        text: &str,
    ) -> f32 {
        let [cw, ch] = font.cell.map(|v| v as f32 * scale);
        let advance = font.advance.map_or(cw, |a| a * scale);
        let mut pen = x;
        for c in text.chars() {
            if c != ' '
                && let Some(uv) = font.uv(c)
            {
                self.quads.push(Quad {
                    image: font.image,
                    rect: [pen, y, cw, ch],
                    uv,
                    color,
                });
            }
            pen += advance;
        }
        pen - x
    }
}

/// The image of [`BitmapFont::DEBUG`]: white glyphs on transparent ground.
pub(crate) fn debug_font_image() -> scene::Image {
    let [width, height] = BitmapFont::DEBUG.image_size;
    let (cell, columns, stride) = (DEBUG_CELL as usize, DEBUG_COLUMNS as usize, width as usize);
    let mut rgba = vec![0u8; stride * height as usize * OPAQUE_WHITE.len()];
    for (index, glyph) in font8x8::legacy::BASIC_LEGACY.iter().enumerate() {
        let (cx, cy) = ((index % columns) * cell, (index / columns) * cell);
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..cell {
                if bits >> col & 1 == 1 {
                    let i = ((cy + row) * stride + cx + col) * OPAQUE_WHITE.len();
                    if let Some(p) = rgba.get_mut(i..i + OPAQUE_WHITE.len()) {
                        p.copy_from_slice(&OPAQUE_WHITE);
                    }
                }
            }
        }
    }
    scene::Image {
        name: None,
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_places_cells_and_skips_unknown_characters() {
        let mut overlay = Overlay::new();
        let width = overlay.text(&BitmapFont::DEBUG, 10.0, 20.0, 2.0, WHITE, "A b\u{263a}");
        assert_eq!(width, 64.0); // four characters of 16 pixels
        assert_eq!(overlay.quads.len(), 2); // the space and the smiley draw nothing
        let a = overlay.quads[0];
        assert_eq!(a.rect, [10.0, 20.0, 16.0, 16.0]);
        // 'A' is 65: column 1, row 4.
        assert_eq!(a.uv, [8.0 / 128.0, 32.0 / 64.0, 16.0 / 128.0, 40.0 / 64.0]);
        assert_eq!(overlay.quads[1].rect[0], 42.0);
        overlay.rect([0.0; 4], WHITE);
        assert_eq!(overlay.quads[2].image, ImageHandle::WHITE);
        overlay.clear();
        assert!(overlay.quads.is_empty());
    }

    #[test]
    fn fonts_with_an_offset_and_advance() {
        let font = BitmapFont {
            image: ImageHandle::WHITE,
            image_size: [64, 16],
            cell: [8, 16],
            columns: 8,
            first: ' ',
            advance: Some(6.0),
        };
        assert_eq!(font.uv('!'), Some([8.0 / 64.0, 0.0, 16.0 / 64.0, 1.0]));
        assert_eq!(font.uv('\u{1f}'), None); // before the first cell
        assert_eq!(font.uv('z'), None); // past the image
        let mut overlay = Overlay::new();
        assert_eq!(overlay.text(&font, 0.0, 0.0, 1.0, WHITE, "!!"), 12.0);
    }

    #[test]
    fn debug_font_has_glyphs() {
        let image = debug_font_image();
        assert_eq!((image.width, image.height), (128, 64));
        assert_eq!(image.rgba.len(), 128 * 64 * 4);
        assert!(image.rgba.contains(&255));
    }
}
