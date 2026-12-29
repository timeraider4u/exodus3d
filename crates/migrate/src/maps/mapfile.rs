//! From the old editor's faces to Valve 220 faces: axes, texture
//! projection and plane points. The `.map` text itself is written by
//! `brush::map`, whose documentation gives the format's sources.

use brush::geometry::{Plane, V3, cross, dot, normalize, sub};

/// From the old editor's axes (Y up) to the map's (Z up): (x, y, z) →
/// (x, −z, y). This is a rotation, so nothing is mirrored and faces keep
/// their winding.
pub(crate) fn to_map(p: V3) -> V3 {
    [p[0], -p[2], p[1]]
}

/// The unscaled texture axes U₀ and V₀ of a face with `normal` and
/// rotation `rotate` in degrees (spec 6.6a), in the old editor's axes.
pub(crate) fn texture_axes(normal: V3, rotate: f64) -> (V3, V3) {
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

/// The texture axes and offsets of a face, in the map's axes: since the
/// axis change is a rotation, dot(map(P), map(U₀)) = dot(P, U₀) and the
/// old formula s = dot(P, U₀) ÷ a + h carries over unchanged.
pub(crate) fn map_axes(normal: V3, rotate: f64) -> (V3, V3) {
    let (u, v) = texture_axes(normal, rotate);
    (to_map(u), to_map(v))
}

/// The lowest common scale TrenchBroom accepts: it treats 0 as 1.
pub(crate) fn usable_scale(s: f64) -> bool {
    s.abs() > 1e-6
}
