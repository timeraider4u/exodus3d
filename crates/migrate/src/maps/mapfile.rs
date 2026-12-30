//! From the old editor's faces to Valve 220 faces: axes, texture
//! projection and plane points. The `.map` text itself is written by
//! `brush::map`, whose documentation gives the format's sources.

use brush::geometry::{Plane, V3, cross, dot, normalize, sub};
pub(crate) use brush::texture::{map_axes, to_map};

/// Three corners of a polygon (clockwise seen from outside) that are far
/// apart, in the order a `.map` plane wants them: (p3 − p1) × (p2 − p1)
/// points along `plane`'s normal. In the map's axes.
pub(crate) fn plane_points(polygon: &[V3], plane: &Plane) -> Option<[V3; 3]> {
    let a = *polygon.first()?;
    let far = |from: &[V3], key: &dyn Fn(V3) -> f64| {
        from.iter()
            .copied()
            .enumerate()
            .max_by(|x, y| key(x.1).total_cmp(&key(y.1)))
    };
    let (j, b) = far(polygon, &|p| {
        let d = sub(p, a);
        dot(d, d)
    })?;
    let (_, c) = far(polygon, &|p| {
        dot(cross(sub(b, a), sub(p, a)), plane.normal).abs()
    })?;
    if j == 0 {
        return None;
    }
    // Orient the triangle so that its normal (a − b) × (c − b) style
    // winding matches the plane, then map: p1 = b, p2 = c, p3 = a gives
    // (a − b) × (c − b).
    let n = cross(sub(a, b), sub(c, b));
    normalize(n)?;
    let (b, c) = if dot(n, plane.normal) > 0.0 {
        (b, c)
    } else {
        (c, b)
    };
    Some([to_map(b), to_map(c), to_map(a)])
}

/// The lowest common scale TrenchBroom accepts: it treats 0 as 1.
pub(crate) fn usable_scale(s: f64) -> bool {
    s.abs() > 1e-6
}
