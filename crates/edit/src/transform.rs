//! Affine maps of brushes: moves, turns, scales and shears.
//!
//! Textures (`EDITOR_WORKFLOWS.md` 1.8, spec 6.6a): a face with texture
//! lock keeps its texture on the same spots of the brush. Any other face
//! keeps its texture fixed in the world when the brush only moves, and
//! otherwise takes the old editor's projection for its new direction,
//! keeping its rotation, shift and scale.

use brush::extras::face_flags;
use brush::geometry::{V3, cross, dot, length, normalize, sub};
use brush::texture::map_axes_for_map_normal;
use glam::{DMat3, DVec3};

use crate::content::{Brush, Face};

/// The smallest texture-axis length kept: shorter axes come from a scale
/// that squashed the face flat and are left unchanged.
const MIN_AXIS_LENGTH: f64 = 1e-9;

/// p ↦ m·p + t.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Affine {
    pub(crate) m: DMat3,
    pub(crate) t: DVec3,
}

fn v(p: V3) -> DVec3 {
    DVec3::from_array(p)
}

impl Affine {
    pub(crate) fn translation(d: V3) -> Self {
        Self {
            m: DMat3::IDENTITY,
            t: v(d),
        }
    }

    /// `m` applied about `centre`, which stays in place.
    pub(crate) fn about(m: DMat3, centre: V3) -> Self {
        let c = v(centre);
        Self { m, t: c - m * c }
    }

    pub(crate) fn apply(&self, p: V3) -> V3 {
        (self.m * v(p) + self.t).to_array()
    }

    /// This map, then `next`.
    pub(crate) fn then(&self, next: &Self) -> Self {
        Self {
            m: next.m * self.m,
            t: next.m * self.t + next.t,
        }
    }

    pub(crate) fn inverse(&self) -> Self {
        let m = self.m.inverse();
        Self {
            m,
            t: -(m * self.t),
        }
    }

    fn is_translation(&self) -> bool {
        self.m == DMat3::IDENTITY
    }
}

fn locked(face: &Face) -> bool {
    face.extras
        .as_ref()
        .is_some_and(|e| e.flags & face_flags::TEXTURE_LOCK != 0)
}

/// The face's outward normal by the `.map` rule.
pub(crate) fn normal(face: &Face) -> Option<V3> {
    let [p1, p2, p3] = face.map.points;
    normalize(cross(sub(p3, p1), sub(p2, p1)))
}

/// Keeps the texture on the face's spots: with s = dot(P, U) ÷ a + h
/// before, the moved point P′ = m·P + t gets the same s from the axis
/// m⁻ᵀ·U, kept unit length with its length moved into the scale, and the
/// shift h − dot(t, m⁻ᵀ·U) ÷ a.
fn lock_texture(face: &mut Face, a: &Affine) {
    let inverse_t = a.m.inverse().transpose();
    let axes = [face.map.u, face.map.v];
    for (k, axis) in axes.into_iter().enumerate() {
        let moved = (inverse_t * v(axis)).to_array();
        let len = length(moved);
        let scale = face.map.scale[k];
        if len < MIN_AXIS_LENGTH || scale == 0.0 {
            continue;
        }
        face.map.shift[k] -= dot(a.t.to_array(), moved) / scale;
        face.map.scale[k] = scale / len;
        let unit = moved.map(|x| x / len);
        if k == 0 {
            face.map.u = unit;
        } else {
            face.map.v = unit;
        }
    }
}

/// Maps one face's plane and texture.
fn transform_face(face: &mut Face, a: &Affine, mirrored: bool) {
    let mut points = face.map.points.map(|p| a.apply(p));
    if mirrored {
        // A mirror turns the winding round; swapping two points turns
        // the normal back out of the brush.
        points.swap(1, 2);
    }
    face.map.points = points;
    if locked(face) {
        lock_texture(face, a);
    } else if !a.is_translation()
        && let Some(n) = normal(face)
    {
        let (u, v) = map_axes_for_map_normal(n, face.map.rotate);
        face.map.u = u;
        face.map.v = v;
    }
    face.map.round_to_file();
}

/// Maps a brush's faces.
pub(crate) fn transform_brush(brush: &mut Brush, a: &Affine) {
    let mirrored = a.m.determinant() < 0.0;
    for face in &mut brush.faces {
        transform_face(face, a, mirrored);
    }
}

/// A turn of `degrees` about axis `axis` (0, 1 or 2 for X, Y, Z),
/// counter-clockwise looking down the axis.
pub(crate) fn turn(axis: usize, degrees: f64) -> DMat3 {
    let r = degrees.to_radians();
    match axis {
        0 => DMat3::from_rotation_x(r),
        1 => DMat3::from_rotation_y(r),
        _ => DMat3::from_rotation_z(r),
    }
}

/// `m` with entries within rounding of a whole number made whole, so
/// that quarter turns map whole positions to whole positions.
pub(crate) fn cleaned(m: DMat3) -> DMat3 {
    /// How close to a whole number an entry is made whole.
    const WHOLE: f64 = 1e-12;
    let fix = |x: f64| {
        if (x - x.round()).abs() < WHOLE {
            x.round() + 0.0
        } else {
            x
        }
    };
    DMat3::from_cols_array(&m.to_cols_array().map(fix))
}

#[cfg(test)]
mod tests {
    use brush::shapes::cuboid;
    use glam::{DMat3, DVec3};

    use super::{Affine, transform_brush};
    use crate::content::{Brush, BrushId};

    /// No command mirrors yet, but a mirror must keep the faces pointing
    /// out: the brush stays solid, mirrored across the plane x = 0.
    #[test]
    fn a_mirror_keeps_the_brush_solid() {
        let map = cuboid([8.0, 0.0, 0.0], [24.0, 16.0, 16.0], "stone", 1.0).unwrap();
        let mut brush = Brush::new(BrushId(1), map, 0, 1.0);
        let mirror = Affine::about(DMat3::from_diagonal(DVec3::new(-1.0, 1.0, 1.0)), [0.0; 3]);
        transform_brush(&mut brush, &mirror);
        assert!(brush.solid().is_some());
        assert_eq!(
            brush.bounds(),
            Some(([-24.0, 0.0, 0.0], [-8.0, 16.0, 16.0]))
        );
    }
}
