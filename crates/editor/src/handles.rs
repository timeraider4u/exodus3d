//! Where a Scale or Shear drag takes hold of the selection's box in a
//! flat view, and what it makes of the box (`EDITOR_WORKFLOWS.md` 1.2,
//! 1.5, 1.6).
//!
//! A drag that starts within a band along a side of the box takes hold of
//! that side, and one in a corner, where two bands cross, of two sides.
//! The spec does not give the bands' width (gap 6, Q-008 in
//! `docs/SPEC_QUESTIONS.md`), what a side does when it reaches the other
//! side (Q-009), or whether a shear snaps (Q-010). Points are in the
//! view's plane, in units.

use brush::geometry::V3;
use edit::{Axis, Side};
use egui::CursorIcon;

use crate::view::Flat;

/// How far from a side of the box, inside or out, a drag takes hold of
/// it, in points on screen.
pub(crate) const BAND_POINTS: f64 = 8.0;

/// The sides of the box a drag holds: one along the view's right axis,
/// one along its up axis, or both in a corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Grip {
    /// The left (lower) or right (upper) side.
    pub(crate) u: Option<Side>,
    /// The bottom (lower) or top (upper) side.
    pub(crate) v: Option<Side>,
}

/// The side of `lo`–`hi` that `x` lies within `band` of; the nearer one
/// when it is near both.
fn near_side(lo: f64, hi: f64, x: f64, band: f64) -> Option<Side> {
    let (to_lo, to_hi) = ((x - lo).abs(), (x - hi).abs());
    if to_lo.min(to_hi) > band {
        None
    } else if to_lo <= to_hi {
        Some(Side::Lower)
    } else {
        Some(Side::Upper)
    }
}

/// What a drag that starts at `at` holds of the box `lo`–`hi`, with bands
/// `band` units wide; nothing far from its sides or outside it.
pub(crate) fn grip(lo: [f64; 2], hi: [f64; 2], at: [f64; 2], band: f64) -> Option<Grip> {
    let inside = (0..2).all(|a| at[a] >= lo[a] - band && at[a] <= hi[a] + band);
    if !inside {
        return None;
    }
    let grip = Grip {
        u: near_side(lo[0], hi[0], at[0], band),
        v: near_side(lo[1], hi[1], at[1], band),
    };
    (grip.u.is_some() || grip.v.is_some()).then_some(grip)
}

impl Grip {
    /// Whether it holds two sides.
    pub(crate) fn is_corner(self) -> bool {
        self.u.is_some() && self.v.is_some()
    }

    /// The pointer over a Scale handle: which way the held sides move.
    pub(crate) fn scale_icon(self) -> CursorIcon {
        match (self.u, self.v) {
            (Some(_), None) => CursorIcon::ResizeHorizontal,
            (None, _) => CursorIcon::ResizeVertical,
            // Lower left and upper right lie on the same diagonal.
            (Some(u), Some(v)) if u == v => CursorIcon::ResizeNeSw,
            _ => CursorIcon::ResizeNwSe,
        }
    }

    /// The pointer over a Shear handle: an edge slides along itself, and
    /// a corner does nothing.
    pub(crate) fn shear_icon(self) -> Option<CursorIcon> {
        match (self.u, self.v) {
            (Some(_), None) => Some(CursorIcon::ResizeVertical),
            (None, Some(_)) => Some(CursorIcon::ResizeHorizontal),
            _ => None,
        }
    }
}

/// The axis with index `i`: 0, 1 or 2.
fn axis(i: usize) -> Axis {
    match i {
        0 => Axis::X,
        1 => Axis::Y,
        _ => Axis::Z,
    }
}

/// `x` on the grid of `step`.
fn snap(x: f64, step: f64) -> f64 {
    (x / step).round() * step
}

/// The box `lo`–`hi` with the sides that `grip` holds moved by `delta`,
/// in the view's plane, onto the grid of `step`, as the Scale command
/// snaps them. A moved side stops one grid line short of the other side,
/// so that the box never turns flat or inside out. Locked axes keep
/// their sides.
pub(crate) fn scaled(
    flat: Flat,
    (lo, hi): (V3, V3),
    grip: Grip,
    delta: [f64; 2],
    step: f64,
    locked: [bool; 3],
) -> (V3, V3) {
    let (u, v) = flat.axes();
    let (mut min, mut max) = (lo, hi);
    for (a, side, d) in [(u, grip.u, delta[0]), (v, grip.v, delta[1])] {
        if locked[a] {
            continue;
        }
        match side {
            Some(Side::Lower) => {
                let last = ((hi[a] / step).ceil() - 1.0) * step;
                min[a] = snap(lo[a] + d, step).min(last);
            }
            Some(Side::Upper) => {
                let first = ((lo[a] / step).floor() + 1.0) * step;
                max[a] = snap(hi[a] + d, step).max(first);
            }
            None => {}
        }
    }
    (min, max)
}

/// A shear as the command gives it: the axis positions move along, the
/// axis the move grows along, how far the moving side goes, and the side
/// that stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slant {
    pub(crate) axis: Axis,
    pub(crate) along: Axis,
    pub(crate) amount: f64,
    pub(crate) fixed: Side,
}

/// The shear that a drag of `delta` holding one edge stands for: the
/// held side slides along itself by the drag, onto the grid of `step`,
/// and the opposite side stays. A corner, or an edge that would slide
/// along a locked axis, gives none.
pub(crate) fn slant(
    flat: Flat,
    grip: Grip,
    delta: [f64; 2],
    step: f64,
    locked: [bool; 3],
) -> Option<Slant> {
    let (u, v) = flat.axes();
    let (side, along, moves, d) = match (grip.u, grip.v) {
        (Some(side), None) => (side, u, v, delta[1]),
        (None, Some(side)) => (side, v, u, delta[0]),
        _ => return None,
    };
    if locked[moves] {
        return None;
    }
    let fixed = match side {
        Side::Lower => Side::Upper,
        Side::Upper => Side::Lower,
    };
    Some(Slant {
        axis: axis(moves),
        along: axis(along),
        amount: snap(d, step),
        fixed,
    })
}

#[cfg(test)]
mod tests {
    use super::{Grip, grip, scaled, slant};
    use crate::view::Flat;
    use edit::{Axis, Side};
    use egui::CursorIcon;

    const LO: [f64; 2] = [0.0, 0.0];
    const HI: [f64; 2] = [64.0, 32.0];
    const BAND: f64 = 4.0;

    fn held(u: Option<Side>, v: Option<Side>) -> Grip {
        Grip { u, v }
    }

    #[test]
    fn a_band_holds_its_side_and_a_corner_two() {
        let at = |x, y| grip(LO, HI, [x, y], BAND);
        assert_eq!(at(66.0, 16.0), Some(held(Some(Side::Upper), None)));
        assert_eq!(at(30.0, 1.0), Some(held(None, Some(Side::Lower))));
        assert_eq!(
            at(-2.0, 34.0),
            Some(held(Some(Side::Lower), Some(Side::Upper)))
        );
        assert_eq!(at(30.0, 16.0), None, "the middle holds nothing");
        assert_eq!(at(80.0, 16.0), None, "nor does the outside");
    }

    #[test]
    fn in_a_thin_box_the_nearer_side_wins() {
        let thin = grip([0.0, 0.0], [4.0, 32.0], [3.0, 16.0], BAND);
        assert_eq!(thin, Some(held(Some(Side::Upper), None)));
    }

    #[test]
    fn the_pointer_shows_which_way_a_side_moves() {
        let right = Grip {
            u: Some(Side::Upper),
            v: None,
        };
        assert_eq!(right.scale_icon(), CursorIcon::ResizeHorizontal);
        assert_eq!(right.shear_icon(), Some(CursorIcon::ResizeVertical));
        let top_right = Grip {
            u: Some(Side::Upper),
            v: Some(Side::Upper),
        };
        assert_eq!(top_right.scale_icon(), CursorIcon::ResizeNeSw);
        assert_eq!(top_right.shear_icon(), None);
        let top_left = Grip {
            u: Some(Side::Lower),
            ..top_right
        };
        assert_eq!(top_left.scale_icon(), CursorIcon::ResizeNwSe);
        let bottom = Grip {
            u: None,
            v: Some(Side::Lower),
        };
        assert_eq!(bottom.scale_icon(), CursorIcon::ResizeVertical);
        assert_eq!(bottom.shear_icon(), Some(CursorIcon::ResizeHorizontal));
    }

    #[test]
    fn a_scale_moves_the_held_sides_onto_the_grid() {
        let corner = Grip {
            u: Some(Side::Upper),
            v: Some(Side::Lower),
        };
        let box3 = ([0.0; 3], [64.0, 16.0, 32.0]);
        let (min, max) = scaled(Flat::Front, box3, corner, [13.0, -11.0], 8.0, [false; 3]);
        assert_eq!((min, max), ([0.0, 0.0, -8.0], [80.0, 16.0, 32.0]));
        let locked = [false, false, true];
        let (min, _) = scaled(Flat::Front, box3, corner, [13.0, -11.0], 8.0, locked);
        assert_eq!(min, [0.0; 3], "a locked axis keeps its sides");
    }

    #[test]
    fn a_scale_stops_a_grid_line_short_of_the_other_side() {
        let left = Grip {
            u: Some(Side::Lower),
            v: None,
        };
        let box3 = ([0.0; 3], [12.0, 16.0, 32.0]);
        let (min, _) = scaled(Flat::Top, box3, left, [100.0, 0.0], 8.0, [false; 3]);
        assert_eq!(min[0], 8.0);
        let right = Grip {
            u: Some(Side::Upper),
            v: None,
        };
        let (_, max) = scaled(Flat::Top, box3, right, [-100.0, 0.0], 8.0, [false; 3]);
        assert_eq!(max[0], 8.0);
    }

    #[test]
    fn an_edge_slides_along_itself_and_the_other_side_stays() {
        let top = Grip {
            u: None,
            v: Some(Side::Upper),
        };
        let shear = slant(Flat::Side, top, [13.0, 2.0], 8.0, [false; 3]).expect("a shear");
        assert_eq!(shear.axis, Axis::Y);
        assert_eq!(shear.along, Axis::Z);
        assert_eq!(shear.amount, 16.0);
        assert_eq!(shear.fixed, Side::Lower);
        let left = Grip {
            u: Some(Side::Lower),
            v: None,
        };
        let shear = slant(Flat::Top, left, [0.0, -9.0], 8.0, [false; 3]).expect("a shear");
        assert_eq!((shear.axis, shear.along), (Axis::Y, Axis::X));
        assert_eq!((shear.amount, shear.fixed), (-8.0, Side::Upper));
        let locked = [false, true, false];
        assert_eq!(slant(Flat::Top, left, [0.0, -9.0], 8.0, locked), None);
        let corner = Grip {
            v: Some(Side::Lower),
            ..left
        };
        assert_eq!(slant(Flat::Top, corner, [5.0, 5.0], 8.0, [false; 3]), None);
    }
}
