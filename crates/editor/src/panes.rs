//! The four panes of a level window and what each one shows
//! (`EDITOR_WORKFLOWS.md` 1.1).

use egui::{Rect, TextureId, pos2};

use crate::view::Flat;

/// Panes in a level window: two rows of two.
pub const PANE_COUNT: usize = 4;
/// Panes in a row.
const COLUMNS: usize = 2;

/// What a pane shows. Any pane can show any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// A flat view looking down the vertical axis.
    Top,
    /// A flat view looking along Y.
    Front,
    /// A flat view looking along X.
    Side,
    /// The level through a movable camera, as outlines.
    Wireframe,
    /// The level through a movable camera, textured and lit.
    Textured,
}

impl Pane {
    /// Every kind, in the order the View menu lists them.
    pub const ALL: [Self; 5] = [
        Self::Top,
        Self::Front,
        Self::Side,
        Self::Wireframe,
        Self::Textured,
    ];

    /// The name the designer sees.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Front => "Front",
            Self::Side => "Side",
            Self::Wireframe => "3D Wireframe",
            Self::Textured => "Texture View",
        }
    }

    /// The axis a flat view looks along; `None` for the 3D views.
    #[must_use]
    pub fn flat(self) -> Option<Flat> {
        match self {
            Self::Top => Some(Flat::Top),
            Self::Front => Some(Flat::Front),
            Self::Side => Some(Flat::Side),
            Self::Wireframe | Self::Textured => None,
        }
    }
}

/// The panes of a new level window: the flat views and a wireframe 3D
/// view, top left to bottom right.
pub(crate) const DEFAULT_PANES: [Pane; PANE_COUNT] =
    [Pane::Top, Pane::Wireframe, Pane::Front, Pane::Side];

/// The pane after `pane`, or before it when `back` is set, wrapping
/// around: F6 and Shift+F6.
pub(crate) fn step(pane: usize, back: bool) -> usize {
    if back {
        (pane + PANE_COUNT - 1) % PANE_COUNT
    } else {
        (pane + 1) % PANE_COUNT
    }
}

/// The egui texture that pane `pane` shows when it is a Texture View:
/// the editor renders into it.
pub(crate) fn texture_id(pane: usize) -> TextureId {
    TextureId::User(pane as u64)
}

/// `area` cut into the panes' rectangles, row by row.
pub(crate) fn layout(area: Rect) -> [Rect; PANE_COUNT] {
    let rows = PANE_COUNT / COLUMNS;
    let width = area.width() / COLUMNS as f32;
    let height = area.height() / rows as f32;
    std::array::from_fn(|i| {
        let x = area.min.x + (i % COLUMNS) as f32 * width;
        let y = area.min.y + (i / COLUMNS) as f32 * height;
        Rect::from_min_max(pos2(x, y), pos2(x + width, y + height))
    })
}

#[cfg(test)]
mod tests {
    use super::{PANE_COUNT, Pane, layout, step};
    use egui::{Rect, pos2};

    #[test]
    fn f6_goes_round_the_panes_both_ways() {
        let forward: Vec<usize> = (0..PANE_COUNT).map(|p| step(p, false)).collect();
        assert_eq!(forward, [1, 2, 3, 0]);
        let back: Vec<usize> = (0..PANE_COUNT).map(|p| step(p, true)).collect();
        assert_eq!(back, [3, 0, 1, 2]);
    }

    #[test]
    fn panes_fill_the_area_in_two_rows() {
        let area = Rect::from_min_max(pos2(10.0, 20.0), pos2(210.0, 120.0));
        let [a, b, c, d] = layout(area);
        assert_eq!(a, Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 70.0)));
        assert_eq!(b, Rect::from_min_max(pos2(110.0, 20.0), pos2(210.0, 70.0)));
        assert_eq!(c, Rect::from_min_max(pos2(10.0, 70.0), pos2(110.0, 120.0)));
        assert_eq!(d, Rect::from_min_max(pos2(110.0, 70.0), pos2(210.0, 120.0)));
    }

    #[test]
    fn every_kind_has_its_own_name() {
        let mut names: Vec<_> = Pane::ALL.iter().map(|p| p.label()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Pane::ALL.len());
    }
}
