//! What a drag with the Move/Rotate tool does, worked out from where it
//! started and where the pointer is, and how a dragged selection is
//! drawn (`EDITOR_WORKFLOWS.md` 1.2, 1.5).
//!
//! Points are in a flat view's plane, in units, as
//! [`FlatView::to_world`](crate::view::FlatView::to_world) gives them.
//! The spec does not say how far a drag turns (gap 6): here the
//! selection turns by the angle the pointer sweeps about its centre.

use brush::geometry::V3;
use edit::{Axis, Side};

use crate::handles::Slant;

use crate::view::Flat;

/// How a selection is drawn while it is dragged, before the drag becomes
/// a command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Preview {
    /// Moved by this much.
    Shift(V3),
    /// Turned about an axis through `centre`, counter-clockwise looking
    /// down the axis.
    Turn {
        axis: Axis,
        degrees: f64,
        centre: V3,
    },
    /// Scaled from the box `from` to the box `to`.
    Scale { from: (V3, V3), to: (V3, V3) },
    /// Slanted as the Shear command does it, about the box `of`.
    Shear { slant: Slant, of: (V3, V3) },
}

impl Preview {
    /// Where `p` is drawn.
    pub(crate) fn apply(&self, p: V3) -> V3 {
        match *self {
            Self::Shift(d) => [p[0] + d[0], p[1] + d[1], p[2] + d[2]],
            Self::Turn {
                axis,
                degrees,
                centre,
            } => {
                // The two axes after `axis`, in turn: a quarter turn
                // takes the first onto the second.
                let a = (axis.index() + 1) % 3;
                let b = (axis.index() + 2) % 3;
                let (sin, cos) = degrees.to_radians().sin_cos();
                let (da, db) = (p[a] - centre[a], p[b] - centre[b]);
                let mut out = p;
                out[a] = centre[a] + da * cos - db * sin;
                out[b] = centre[b] + da * sin + db * cos;
                out
            }
            Self::Scale {
                from: (lo, hi),
                to: (min, max),
            } => std::array::from_fn(|a| {
                let size = hi[a] - lo[a];
                if size == 0.0 {
                    p[a] + min[a] - lo[a]
                } else {
                    min[a] + (p[a] - lo[a]) * (max[a] - min[a]) / size
                }
            }),
            Self::Shear {
                slant,
                of: (lo, hi),
            } => {
                let (a, b) = (slant.axis.index(), slant.along.index());
                let size = hi[b] - lo[b];
                let mut out = p;
                if size != 0.0 {
                    // The share of the way from the fixed side to the
                    // moving one.
                    let share = match slant.fixed {
                        Side::Lower => (p[b] - lo[b]) / size,
                        Side::Upper => (hi[b] - p[b]) / size,
                    };
                    out[a] += slant.amount * share;
                }
                out
            }
        }
    }
}

/// The axis that points out of `flat`'s screen, and whether it points
/// towards the viewer (`true`) or away.
pub(crate) fn view_axis(flat: Flat) -> (Axis, bool) {
    let (u, v) = flat.axes();
    let axis = match 3 - u - v {
        0 => Axis::X,
        1 => Axis::Y,
        _ => Axis::Z,
    };
    // Right cross up points at the viewer when the axes follow each
    // other in turn (x, y, z).
    (axis, (v + 3 - u) % 3 == 1)
}

/// How far a drag from `from` to `to` moves the selection in the view's
/// plane; a locked axis does not move.
pub(crate) fn plane_delta(flat: Flat, from: [f64; 2], to: [f64; 2], locked: [bool; 3]) -> V3 {
    let (u, v) = flat.axes();
    let mut delta = [0.0; 3];
    delta[u] = to[0] - from[0];
    delta[v] = to[1] - from[1];
    for (d, &lock) in delta.iter_mut().zip(&locked) {
        if lock {
            *d = 0.0;
        }
    }
    delta
}

/// The angle in degrees that the pointer sweeps about `centre` from
/// `from` to `to`, counter-clockwise on the screen, between -180 and 180.
pub(crate) fn swept(centre: [f64; 2], from: [f64; 2], to: [f64; 2]) -> f64 {
    let angle = |p: [f64; 2]| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    let turn = (angle(to) - angle(from)).to_degrees();
    (turn + 180.0).rem_euclid(360.0) - 180.0
}

/// The turn about the view's axis that a drag sweeping `degrees`
/// counter-clockwise on the screen stands for: the axis, and the angle
/// counter-clockwise looking down it.
pub(crate) fn turn_in_view(flat: Flat, degrees: f64) -> (Axis, f64) {
    let (axis, towards) = view_axis(flat);
    (axis, if towards { degrees } else { -degrees })
}

#[cfg(test)]
mod tests {
    use super::{Preview, plane_delta, swept, turn_in_view, view_axis};
    use crate::handles::Slant;
    use crate::view::Flat;
    use edit::{Axis, Side};

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn each_flat_view_looks_along_one_axis() {
        assert_eq!(view_axis(Flat::Top), (Axis::Z, true));
        assert_eq!(view_axis(Flat::Front), (Axis::Y, false));
        assert_eq!(view_axis(Flat::Side), (Axis::X, true));
    }

    #[test]
    fn a_drag_moves_along_the_views_axes_except_locked_ones() {
        let from = [10.0, 20.0];
        let to = [15.0, 12.0];
        assert_eq!(
            plane_delta(Flat::Front, from, to, [false; 3]),
            [5.0, 0.0, -8.0]
        );
        let locked = [false, false, true];
        assert_eq!(plane_delta(Flat::Side, from, to, locked), [0.0, 5.0, 0.0]);
    }

    #[test]
    fn the_sweep_is_the_pointers_angle_about_the_centre() {
        let centre = [1.0, 1.0];
        assert!((swept(centre, [2.0, 1.0], [1.0, 2.0]) - 90.0).abs() < 1e-9);
        assert!((swept(centre, [1.0, 2.0], [2.0, 1.0]) + 90.0).abs() < 1e-9);
        let back = swept(centre, [0.0, 1.1], [0.0, 0.9]);
        assert!(
            back > 0.0 && back < 20.0,
            "across the left, not the long way"
        );
    }

    #[test]
    fn a_turn_on_screen_is_the_same_turn_of_the_level() {
        // In every view, a point right of the centre turned a quarter
        // turn counter-clockwise on the screen ends up above it.
        for flat in Flat::ALL {
            let (u, v) = flat.axes();
            let (axis, degrees) = turn_in_view(flat, 90.0);
            let turn = Preview::Turn {
                axis,
                degrees,
                centre: [0.0; 3],
            };
            let mut right = [0.0; 3];
            right[u] = 1.0;
            let mut up = [0.0; 3];
            up[v] = 1.0;
            assert!(near(turn.apply(right), up), "{flat:?}");
        }
    }

    #[test]
    fn a_scale_maps_the_old_box_onto_the_new() {
        let scale = Preview::Scale {
            from: ([0.0; 3], [8.0, 8.0, 0.0]),
            to: ([0.0, -8.0, 4.0], [16.0, 8.0, 4.0]),
        };
        assert_eq!(scale.apply([4.0, 4.0, 0.0]), [8.0, 0.0, 4.0]);
    }

    #[test]
    fn a_shear_moves_the_free_side_and_keeps_the_fixed_one() {
        let of = ([0.0; 3], [16.0, 16.0, 32.0]);
        let slant = |fixed| Slant {
            axis: Axis::X,
            along: Axis::Z,
            amount: 16.0,
            fixed,
        };
        let lower = Preview::Shear {
            slant: slant(Side::Lower),
            of,
        };
        assert_eq!(lower.apply([0.0, 0.0, 32.0]), [16.0, 0.0, 32.0]);
        assert_eq!(lower.apply([0.0, 0.0, 0.0]), [0.0; 3]);
        let upper = Preview::Shear {
            slant: slant(Side::Upper),
            of,
        };
        assert_eq!(upper.apply([0.0, 0.0, 0.0]), [16.0, 0.0, 0.0]);
        assert_eq!(upper.apply([0.0, 0.0, 16.0]), [8.0, 0.0, 16.0]);
        let flat = Preview::Shear {
            slant: slant(Side::Lower),
            of: ([0.0; 3], [16.0, 16.0, 0.0]),
        };
        assert_eq!(flat.apply([4.0; 3]), [4.0; 3], "nothing to slant along");
    }

    #[test]
    fn a_shift_moves_every_point_alike() {
        let shift = Preview::Shift([1.0, 2.0, 3.0]);
        assert_eq!(shift.apply([1.0; 3]), [2.0, 3.0, 4.0]);
    }
}
