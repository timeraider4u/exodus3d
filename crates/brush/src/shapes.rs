//! New brushes from a few settings (`EDITOR_WORKFLOWS.md` 1.7). The spec
//! does not say how the old shape generators placed their corners (its
//! gap 6), so the shapes here use their own formulas.

use crate::geometry::{V3, add, cross, dot, normalize, sub};
use crate::map::{MapBrush, MapFace};
use crate::texture::map_axes_for_map_normal;

/// A face on the plane through `points`, whose normal
/// (p3 − p1) × (p2 − p1) points out of the brush, textured by the old
/// editor's projection (spec 6.6a) at rotation 0 and scale `scale`.
/// `None` when the points do not span a plane.
pub fn face(points: [V3; 3], texture: &str, scale: f64) -> Option<MapFace> {
    let [p1, p2, p3] = points;
    let normal = normalize(cross(sub(p3, p1), sub(p2, p1)))?;
    let (u, v) = map_axes_for_map_normal(normal, 0.0);
    Some(MapFace {
        points,
        texture: texture.to_owned(),
        u,
        v,
        shift: [0.0; 2],
        rotate: 0.0,
        scale: [scale; 2],
    })
}

/// A box from corner `min` to corner `max`, every face with `texture` at
/// scale `scale`. `None` unless `max` lies above `min` on every axis.
pub fn cuboid(min: V3, max: V3, texture: &str, scale: f64) -> Option<MapBrush> {
    if (0..3).any(|i| max[i] <= min[i]) {
        return None;
    }
    let mut faces = Vec::with_capacity(6);
    for k in 0..3 {
        // Spans along the next two axes: e(k+1) × e(k+2) = e(k).
        let along = |axis: usize| -> V3 {
            let mut d = [0.0; 3];
            d[axis] = max[axis] - min[axis];
            d
        };
        let (a, b) = (along((k + 1) % 3), along((k + 2) % 3));
        for up in [false, true] {
            let mut p1 = min;
            p1[k] = if up { max[k] } else { min[k] };
            // (p3 − p1) × (p2 − p1) is a × b facing up, b × a facing down.
            let (p2, p3) = if up {
                (add(p1, b), add(p1, a))
            } else {
                (add(p1, a), add(p1, b))
            };
            faces.push(face([p1, p2, p3], texture, scale)?);
        }
    }
    let brush = MapBrush { faces };
    debug_assert!(faces_point_out(&brush, min, max));
    Some(brush)
}

/// Whether every face's normal points away from the box's centre.
fn faces_point_out(brush: &MapBrush, min: V3, max: V3) -> bool {
    let centre: V3 = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
    brush.faces.iter().all(|f| {
        let [p1, p2, p3] = f.points;
        let n = cross(sub(p3, p1), sub(p2, p1));
        dot(n, sub(p1, centre)) > 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Plane, Solid};

    #[test]
    fn a_cuboid_is_the_box_between_its_corners() {
        let brush = cuboid([0.0, -16.0, 8.0], [64.0, 16.0, 40.0], "wall", 1.0).unwrap();
        assert_eq!(brush.faces.len(), 6);
        let solid = Solid {
            faces: brush
                .faces
                .iter()
                .map(|f| {
                    let [p1, p2, p3] = f.points;
                    (Plane::from_points(p1, p2, p3).unwrap(), ())
                })
                .collect(),
        };
        let (lo, hi) = solid.bounds().unwrap();
        assert_eq!(lo, [0.0, -16.0, 8.0]);
        assert_eq!(hi, [64.0, 16.0, 40.0]);
        assert!(brush.faces.iter().all(|f| f.texture == "wall"));
    }

    #[test]
    fn a_flat_or_inside_out_box_is_refused() {
        assert!(cuboid([0.0; 3], [1.0, 1.0, 0.0], "w", 1.0).is_none());
        assert!(cuboid([2.0; 3], [1.0; 3], "w", 1.0).is_none());
    }

    #[test]
    fn a_face_needs_three_points_that_span_a_plane() {
        assert!(face([[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]], "w", 1.0).is_none());
    }
}
