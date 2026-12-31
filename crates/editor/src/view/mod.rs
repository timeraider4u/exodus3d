//! Where each pane looks from, and how the designer moves it
//! (`EDITOR_WORKFLOWS.md` 1.3).
//!
//! Levels have Z up and one unit is one centimetre. A flat view looks
//! along one axis and has a centre and a zoom; the 3D views look through
//! one [`Camera`].

mod camera;
pub(crate) mod saved;

pub use camera::Camera;

use brush::geometry::V3;
use egui::{Pos2, Rect, Vec2, pos2};

/// Points on screen per unit in a new flat view: 4 m are 100 points.
const DEFAULT_ZOOM: f64 = 0.25;
/// The smallest zoom, in points per unit.
const MIN_ZOOM: f64 = 1.0 / 256.0;
/// The largest zoom, in points per unit.
const MAX_ZOOM: f64 = 64.0;
/// How fast a right drag zooms: the zoom changes by e to the power of
/// this times the points dragged.
const ZOOM_PER_POINT: f64 = 0.01;
/// How much one press of the number pad's `+` zooms in.
pub(crate) const ZOOM_STEP: f64 = 1.25;
/// The share of a pane that a framed box fills, across its longer side.
pub(crate) const FRAME_FILL: f64 = 0.8;
/// Half the side of the box that a view of an empty level frames, in
/// units.
pub(crate) const EMPTY_EXTENT: f64 = 256.0;

/// The axis a flat view looks along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flat {
    /// Looking down Z: X to the right, Y up the screen.
    Top,
    /// Looking along Y: X to the right, Z up.
    Front,
    /// Looking along X: Y to the right, Z up.
    Side,
}

impl Flat {
    /// Every flat view, in the order the editor keeps their views.
    pub const ALL: [Self; 3] = [Self::Top, Self::Front, Self::Side];

    /// Its place in [`Self::ALL`].
    pub(crate) fn index(self) -> usize {
        self as usize
    }

    /// The world axes along the screen's right and up.
    #[must_use]
    pub fn axes(self) -> (usize, usize) {
        match self {
            Self::Top => (0, 1),
            Self::Front => (0, 2),
            Self::Side => (1, 2),
        }
    }

    /// The point's place in the view's plane.
    #[must_use]
    pub fn project(self, p: V3) -> [f64; 2] {
        let (u, v) = self.axes();
        [p[u], p[v]]
    }
}

/// What a flat view shows: the point at its centre, and its zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatView {
    /// The point at the pane's centre, along the view's two axes.
    pub centre: [f64; 2],
    /// Points on screen per unit.
    pub zoom: f64,
}

impl Default for FlatView {
    fn default() -> Self {
        Self {
            centre: [0.0; 2],
            zoom: DEFAULT_ZOOM,
        }
    }
}

impl FlatView {
    /// Where `p`, in the view's plane, is drawn in `rect`.
    #[must_use]
    pub fn to_screen(&self, rect: Rect, p: [f64; 2]) -> Pos2 {
        let c = rect.center();
        let x = f64::from(c.x) + (p[0] - self.centre[0]) * self.zoom;
        let y = f64::from(c.y) - (p[1] - self.centre[1]) * self.zoom;
        pos2(x as f32, y as f32)
    }

    /// The point in the view's plane drawn at `pos` in `rect`.
    #[must_use]
    pub fn to_world(&self, rect: Rect, pos: Pos2) -> [f64; 2] {
        let d = pos - rect.center();
        [
            self.centre[0] + f64::from(d.x) / self.zoom,
            self.centre[1] - f64::from(d.y) / self.zoom,
        ]
    }

    /// Scrolls by a drag of `delta` points: the level follows the pointer.
    pub(crate) fn scroll(&mut self, delta: Vec2) {
        self.centre[0] -= f64::from(delta.x) / self.zoom;
        self.centre[1] += f64::from(delta.y) / self.zoom;
    }

    /// Zooms by a right drag of `delta` points: up zooms in.
    pub(crate) fn drag_zoom(&mut self, delta: Vec2) {
        self.zoom_by((-f64::from(delta.y) * ZOOM_PER_POINT).exp());
    }

    /// Multiplies the zoom by `factor`, within its limits.
    pub(crate) fn zoom_by(&mut self, factor: f64) {
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    }

    /// Centres the box from `lo` to `hi` and zooms so that it fills
    /// [`FRAME_FILL`] of `rect`.
    pub(crate) fn frame(&mut self, rect: Rect, lo: [f64; 2], hi: [f64; 2]) {
        self.centre = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
        let size = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let side = f64::from(rect.width().min(rect.height()));
        if size > 0.0 && side > 0.0 {
            self.zoom = (side * FRAME_FILL / size).clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }

    /// The grid spacing drawn at this zoom: `grid` units, doubled until
    /// the lines stand at least `min_points` apart.
    #[must_use]
    pub fn grid_spacing(&self, grid: u32, min_points: f64) -> f64 {
        let mut spacing = f64::from(grid.max(1));
        while spacing * self.zoom < min_points {
            spacing *= 2.0;
        }
        spacing
    }
}

#[cfg(test)]
mod tests {
    use super::{Flat, FlatView, MAX_ZOOM};
    use egui::{Rect, pos2, vec2};

    fn rect() -> Rect {
        Rect::from_min_max(pos2(100.0, 50.0), pos2(300.0, 250.0))
    }

    #[test]
    fn flat_views_show_two_axes_with_z_up() {
        assert_eq!(Flat::Top.project([1.0, 2.0, 3.0]), [1.0, 2.0]);
        assert_eq!(Flat::Front.project([1.0, 2.0, 3.0]), [1.0, 3.0]);
        assert_eq!(Flat::Side.project([1.0, 2.0, 3.0]), [2.0, 3.0]);
    }

    #[test]
    fn screen_and_world_points_match_both_ways() {
        let view = FlatView {
            centre: [10.0, 20.0],
            zoom: 2.0,
        };
        assert_eq!(view.to_screen(rect(), [10.0, 20.0]), pos2(200.0, 150.0));
        assert_eq!(view.to_screen(rect(), [15.0, 30.0]), pos2(210.0, 130.0));
        assert_eq!(view.to_world(rect(), pos2(210.0, 130.0)), [15.0, 30.0]);
    }

    #[test]
    fn a_left_drag_moves_the_level_with_the_pointer() {
        let mut view = FlatView::default();
        let before = view.to_screen(rect(), [64.0, 64.0]);
        view.scroll(vec2(30.0, -10.0));
        let after = view.to_screen(rect(), [64.0, 64.0]);
        assert_eq!(after - before, vec2(30.0, -10.0));
    }

    #[test]
    fn a_right_drag_up_zooms_in_within_limits() {
        let mut view = FlatView::default();
        let zoom = view.zoom;
        view.drag_zoom(vec2(0.0, -20.0));
        assert!(view.zoom > zoom);
        view.drag_zoom(vec2(0.0, 20.0));
        assert!((view.zoom - zoom).abs() < 1e-12);
        view.drag_zoom(vec2(0.0, -1e6));
        assert!((view.zoom - MAX_ZOOM).abs() < f64::EPSILON);
    }

    #[test]
    fn framing_centres_a_box_and_fills_most_of_the_pane() {
        let mut view = FlatView::default();
        view.frame(rect(), [0.0, 0.0], [400.0, 100.0]);
        assert_eq!(view.centre, [200.0, 50.0]);
        assert!((view.zoom - 0.4).abs() < 1e-12, "160 of 200 points");
        view.frame(rect(), [5.0, 5.0], [5.0, 5.0]);
        assert_eq!(view.centre, [5.0, 5.0]);
        assert!((view.zoom - 0.4).abs() < 1e-12, "a point keeps the zoom");
    }

    #[test]
    fn the_grid_thins_out_as_the_view_zooms_out() {
        let near = FlatView {
            zoom: 1.0,
            ..FlatView::default()
        };
        assert!((near.grid_spacing(8, 6.0) - 8.0).abs() < f64::EPSILON);
        let far = FlatView {
            zoom: 0.1,
            ..FlatView::default()
        };
        assert!((far.grid_spacing(8, 6.0) - 64.0).abs() < f64::EPSILON);
    }
}
