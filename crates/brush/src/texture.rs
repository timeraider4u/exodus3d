//! The old editor's texture projection (spec 6.6a), in its own axes and in
//! the map's. Converted levels keep it as explicit Valve 220 axes, and the
//! level editor uses it again for faces without texture lock.

use crate::geometry::V3;

/// From the old editor's axes (Y up) to the map's (Z up): (x, y, z) →
/// (x, −z, y). This is a rotation, so nothing is mirrored and faces keep
/// their winding.
pub fn to_map(p: V3) -> V3 {
    [p[0], -p[2], p[1]]
}

/// From the map's axes back to the old editor's: the inverse of
/// [`to_map`], (x, y, z) → (x, z, −y).
pub fn from_map(p: V3) -> V3 {
    [p[0], p[2], -p[1]]
}

/// The unscaled texture axes U₀ and V₀ of a face with `normal` and
/// rotation `rotate` in degrees (spec 6.6a), in the old editor's axes.
pub fn texture_axes(normal: V3, rotate: f64) -> (V3, V3) {
    let [nx, ny, nz] = normal.map(f64::abs);
    let axis = if ny > nx {
        if nz > ny { 2 } else { 1 }
    } else if nz > nx {
        2
    } else {
        0
    };
    let angle = (-rotate).to_radians();
    let (s, c) = angle.sin_cos();
    match axis {
        0 => ([0.0, s, c], [0.0, -c, s]),
        1 => ([c, 0.0, s], [-s, 0.0, c]),
        _ => ([c, s, 0.0], [s, -c, 0.0]),
    }
}

/// [`texture_axes`] for a face whose `normal` is in the old editor's axes,
/// given in the map's axes. Since the axis change is a rotation,
/// dot(map(P), map(U₀)) = dot(P, U₀), and the old formula
/// s = dot(P, U₀) ÷ a + h carries over unchanged.
pub fn map_axes(normal: V3, rotate: f64) -> (V3, V3) {
    let (u, v) = texture_axes(normal, rotate);
    (to_map(u), to_map(v))
}

/// [`texture_axes`] for a face whose `normal` is in the map's axes, given
/// in the map's axes: the projection the old editor would give the face.
pub fn map_axes_for_map_normal(normal: V3, rotate: f64) -> (V3, V3) {
    map_axes(from_map(normal), rotate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_change_round_trips() {
        let p = [1.0, 2.0, 3.0];
        assert_eq!(from_map(to_map(p)), p);
        assert_eq!(to_map(p), [1.0, -3.0, 2.0]);
    }

    #[test]
    fn a_floor_in_the_map_projects_from_above() {
        // A floor faces +Z in the map, +Y in the old axes: the Y row of
        // spec 6.6a, U₀ = (1, 0, 0) and V₀ = (0, 0, 1) at rotation 0.
        let (u, v) = map_axes_for_map_normal([0.0, 0.0, 1.0], 0.0);
        assert_eq!(u, [1.0, 0.0, 0.0]);
        assert_eq!(v, to_map([-0.0, 0.0, 1.0]));
    }

    #[test]
    fn texture_axes_follow_spec_6_6a() {
        // Rotation 0: the table's axes with c = 1, s = 0.
        assert_eq!(
            texture_axes([1.0, 0.0, 0.0], 0.0),
            ([0.0, -0.0, 1.0], [0.0, -1.0, -0.0])
        );
        assert_eq!(
            texture_axes([0.0, -1.0, 0.0], 0.0),
            ([1.0, 0.0, -0.0], [0.0, 0.0, 1.0])
        );
        assert_eq!(
            texture_axes([0.0, 0.0, 1.0], 0.0),
            ([1.0, -0.0, 0.0], [-0.0, -1.0, 0.0])
        );
        // Ties: |ny| = |nz| > |nx| picks Y; |nx| = |nz| picks X.
        let (u, _) = texture_axes([0.0, 0.7, 0.7], 0.0);
        assert_eq!(u, [1.0, 0.0, -0.0]);
        let (u, _) = texture_axes([0.7, 0.0, 0.7], 0.0);
        assert_eq!(u, [0.0, -0.0, 1.0]);
        // 90 degrees on the Z axis: c = 0, s = −1.
        let (u, v) = texture_axes([0.0, 0.0, -1.0], 90.0);
        assert!((u[1] + 1.0).abs() < 1e-12 && u[0].abs() < 1e-12);
        assert!((v[0] + 1.0).abs() < 1e-12);
    }
}
