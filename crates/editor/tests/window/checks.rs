//! How the window test's steps read the level: the box's bounds, flags,
//! textures and offset, and the sky.

use editor::Editor;

use super::steps::CHOSEN;

/// The textures of the box's faces.
pub(super) fn box_textures(editor: &Editor) -> Vec<String> {
    let mut brushes = editor.document().content().brushes();
    brushes.next().map_or_else(Vec::new, |(_, b)| {
        b.faces.iter().map(|f| f.map.texture.clone()).collect()
    })
}

/// Whether the sky's left side is on, with the chosen texture.
pub(super) fn left_sky(editor: &Editor) -> bool {
    let sky = editor.document().sky();
    sky.sides[0].used && sky.sides[0].texture == CHOSEN
}

/// The box's brush flags, or 0 without a box.
pub(super) fn box_flags(editor: &Editor) -> u32 {
    let mut brushes = editor.document().content().brushes();
    brushes.next().map_or(0, |(_, b)| b.flags)
}

/// The largest texture offset X among the box's faces.
pub(super) fn offset(editor: &Editor) -> f64 {
    let mut brushes = editor.document().content().brushes();
    brushes.next().map_or(f64::NAN, |(_, b)| {
        b.faces.iter().map(|f| f.map.shift[0]).fold(0.0, f64::max)
    })
}

/// The box's lower and upper corners, or NaN without a box.
pub(super) fn box_bounds(editor: &Editor) -> ([f64; 3], [f64; 3]) {
    let mut brushes = editor.document().content().brushes();
    brushes
        .next()
        .and_then(|(_, b)| b.bounds())
        .unwrap_or(([f64::NAN; 3], [f64::NAN; 3]))
}

/// Where the box starts along X; it starts at 0.
pub(super) fn box_min_x(editor: &Editor) -> f64 {
    box_bounds(editor).0[0]
}

/// Where the box ends along X; it ends at [`BOX_SIZE`].
pub(super) fn box_max_x(editor: &Editor) -> f64 {
    box_bounds(editor).1[0]
}
