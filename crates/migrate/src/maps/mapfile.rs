//! Writing Valve 220 `.map` text: entities with key/value pairs and
//! brushes of three-point planes with explicit texture axes.
//!
//! Format facts: the TrenchBroom manual (a plane's normal is the cross
//! product (p3 − p1) × (p2 − p1) and points out of the brush; Z is up)
//! and TrenchBroom's source (its Valve face reader, and its texture
//! coordinates u = dot(P, U ÷ scale) + offset in pixels). See PROVENANCE.

use std::fmt::Write as _;

use super::geometry::{Plane, V3, cross, dot, normalize, sub};

/// From the old editor's axes (Y up) to the map's (Z up): (x, y, z) →
/// (x, −z, y). This is a rotation, so nothing is mirrored and faces keep
/// their winding.
pub(crate) fn to_map(p: V3) -> V3 {
    [p[0], -p[2], p[1]]
}

/// A number with at most six decimals and no trailing zeros.
pub(crate) fn number(v: f64) -> String {
    let text = format!("{v:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" || text.is_empty() {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

pub(crate) fn vector(v: V3) -> String {
    format!("{} {} {}", number(v[0]), number(v[1]), number(v[2]))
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

/// A quoted key or value. Quotes are escaped as TrenchBroom writes them;
/// a trailing backslash would escape the closing quote, so it is dropped,
/// and line breaks become spaces. Returns whether anything changed.
pub(crate) fn quoted(text: &str) -> (String, bool) {
    let mut changed = false;
    let mut body: String = text
        .chars()
        .map(|c| {
            if c == '\n' || c == '\r' {
                changed = true;
                ' '
            } else {
                c
            }
        })
        .collect();
    while body.ends_with('\\') {
        body.pop();
        changed = true;
    }
    (format!("\"{}\"", body.replace('"', "\\\"")), changed)
}

/// One face line in Valve 220 form.
pub(crate) struct FaceLine<'a> {
    pub(crate) points: [V3; 3],
    pub(crate) texture: &'a str,
    pub(crate) u: V3,
    pub(crate) v: V3,
    pub(crate) shift: [f64; 2],
    pub(crate) rotate: f64,
    pub(crate) scale: [f64; 2],
}

impl FaceLine<'_> {
    pub(crate) fn write(&self, out: &mut String) {
        let [p1, p2, p3] = self.points;
        // Texture names have been through `safe_name`, so they hold no
        // spaces or quotes and are written bare, as every map tool reads them.
        let texture = self.texture;
        let _ = writeln!(
            out,
            "( {} ) ( {} ) ( {} ) {texture} [ {} {} ] [ {} {} ] {} {} {}",
            vector(p1),
            vector(p2),
            vector(p3),
            vector(self.u),
            number(self.shift[0]),
            vector(self.v),
            number(self.shift[1]),
            number(self.rotate),
            number(self.scale[0]),
            number(self.scale[1]),
        );
    }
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
