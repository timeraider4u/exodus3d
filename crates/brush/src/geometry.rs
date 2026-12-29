//! Planes, convex polygons and convex brushes, in `f64`.

/// A point or direction.
pub type V3 = [f64; 3];

/// `a − b`.
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a + b`.
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a` times `s`.
pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// The dot product.
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product.
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The length of `a`.
pub fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// `a` scaled to length 1, or `None` when it is (almost) zero.
pub fn normalize(a: V3) -> Option<V3> {
    let l = length(a);
    (l > 1e-9).then(|| scale(a, 1.0 / l))
}

/// Points this close to a plane count as on it.
pub const ON_PLANE: f64 = 1e-3;

/// Pieces thinner than this, in world units, are dropped as slivers.
pub const MIN_THICKNESS: f64 = 0.05;

/// Half the size of the square a polygon starts from; larger than any
/// level.
const HUGE: f64 = 1.0e6;

/// A plane: the points p with dot(normal, p) = distance. The normal has
/// length 1 and points out of the solid behind the plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// Unit normal, pointing out of the solid.
    pub normal: V3,
    /// Distance of the plane from the origin along `normal`.
    pub distance: f64,
}

impl Plane {
    /// The plane through three points, with normal (a − b) × (c − b):
    /// the rule of spec 6.6a for points P0, P1, P2.
    pub fn from_points(a: V3, b: V3, c: V3) -> Option<Self> {
        let normal = normalize(cross(sub(a, b), sub(c, b)))?;
        Some(Self {
            normal,
            distance: dot(normal, b),
        })
    }

    /// Signed distance of `p`: positive in front, outside the solid.
    pub fn side(&self, p: V3) -> f64 {
        dot(self.normal, p) - self.distance
    }

    /// The same plane facing the other way.
    #[must_use]
    pub fn flipped(&self) -> Self {
        Self {
            normal: scale(self.normal, -1.0),
            distance: -self.distance,
        }
    }

    /// Whether both describe the same plane, facing the same way.
    pub fn same_as(&self, other: &Self) -> bool {
        dot(self.normal, other.normal) > 1.0 - 1e-9
            && (self.distance - other.distance).abs() < ON_PLANE
    }

    /// A huge square on the plane, its corners clockwise seen from the
    /// front (the side the normal points to).
    fn huge_square(&self) -> Vec<V3> {
        let n = self.normal;
        let helper = if n[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = normalize(cross(helper, n)).unwrap_or([1.0, 0.0, 0.0]);
        let v = cross(n, u);
        let centre = scale(n, self.distance);
        let corner = |a: f64, b: f64| add(centre, add(scale(u, a * HUGE), scale(v, b * HUGE)));
        // u, v, n are right-handed: (1,1) → (1,−1) → (−1,−1) turns
        // clockwise seen from the front.
        vec![
            corner(1.0, 1.0),
            corner(1.0, -1.0),
            corner(-1.0, -1.0),
            corner(-1.0, 1.0),
        ]
    }
}

/// Keeps the part of `polygon` behind `plane` (inside the solid).
pub fn clip_behind(polygon: &[V3], plane: &Plane) -> Vec<V3> {
    let mut out = Vec::with_capacity(polygon.len().saturating_add(1));
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (plane.side(a), plane.side(b));
        if da <= ON_PLANE {
            out.push(a);
        }
        if (da > ON_PLANE && db < -ON_PLANE) || (da < -ON_PLANE && db > ON_PLANE) {
            let t = da / (da - db);
            out.push(add(a, scale(sub(b, a), t)));
        }
    }
    out
}

/// Twice the area of a polygon.
fn double_area(polygon: &[V3]) -> f64 {
    let Some(&first) = polygon.first() else {
        return 0.0;
    };
    let mut sum = [0.0; 3];
    for w in polygon.windows(2).skip(1) {
        sum = add(sum, cross(sub(w[0], first), sub(w[1], first)));
    }
    length(sum)
}

/// The area of a flat polygon.
pub fn polygon_area(polygon: &[V3]) -> f64 {
    double_area(polygon) * 0.5
}

/// A convex solid: the points behind all of its planes.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid<F> {
    /// Each plane with what its face carries (texture and so on).
    pub faces: Vec<(Plane, F)>,
}

impl<F: Clone> Solid<F> {
    /// The polygon of each face, clockwise seen from outside; empty for
    /// planes that do not touch the solid.
    pub fn polygons(&self) -> Vec<Vec<V3>> {
        self.faces
            .iter()
            .enumerate()
            .map(|(i, (plane, _))| {
                let mut polygon = plane.huge_square();
                for (j, (other, _)) in self.faces.iter().enumerate() {
                    if i != j && !polygon.is_empty() {
                        if other.same_as(plane) {
                            // A duplicate plane: only the first one counts.
                            if j < i {
                                polygon.clear();
                            }
                            continue;
                        }
                        polygon = clip_behind(&polygon, other);
                    }
                }
                if polygon.len() < 3 || double_area(&polygon) < 1e-6 {
                    polygon.clear();
                }
                polygon
            })
            .collect()
    }

    /// The solid without the planes that do not touch it, or `None` when
    /// it is empty or thinner than [`MIN_THICKNESS`].
    pub fn trimmed(&self) -> Option<Self> {
        let polygons = self.polygons();
        let corners: Vec<V3> = polygons.iter().flatten().copied().collect();
        // A corner near the huge starting squares means the planes leave
        // the solid open on some side.
        if corners.iter().flatten().any(|c| c.abs() > HUGE / 2.0) {
            return None;
        }
        let mut faces = Vec::new();
        for ((plane, face), polygon) in self.faces.iter().zip(&polygons) {
            if polygon.is_empty() {
                continue;
            }
            let depth = corners.iter().map(|&p| -plane.side(p)).fold(0.0, f64::max);
            if depth < MIN_THICKNESS {
                return None;
            }
            faces.push((*plane, face.clone()));
        }
        (faces.len() >= 4).then_some(Self { faces })
    }

    /// The corners of the solid.
    pub fn corners(&self) -> Vec<V3> {
        self.polygons().into_iter().flatten().collect()
    }

    /// The smallest box around the solid, as minimum and maximum corner.
    pub fn bounds(&self) -> Option<(V3, V3)> {
        let corners = self.corners();
        let first = *corners.first()?;
        Some(corners.iter().fold((first, first), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(lo: f64, hi: f64) -> Solid<u8> {
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut faces = Vec::new();
        for (i, a) in axes.iter().enumerate() {
            let n = *a;
            faces.push((
                Plane {
                    normal: n,
                    distance: hi,
                },
                u8::try_from(2 * i).unwrap(),
            ));
            faces.push((
                Plane {
                    normal: scale(n, -1.0),
                    distance: -lo,
                },
                u8::try_from(2 * i + 1).unwrap(),
            ));
        }
        Solid { faces }
    }

    #[test]
    fn plane_from_points_follows_the_spec_rule() {
        // Spec 6.16: the first face of the sample's box faces +Y.
        let p = Plane::from_points(
            [1024.0, 672.0, -528.0],
            [1024.0, 672.0, 968.0],
            [-1296.0, 672.0, 968.0],
        )
        .unwrap();
        assert_eq!(p.normal, [0.0, 1.0, 0.0]);
        assert!((p.distance - 672.0).abs() < 1e-9);
        assert!(Plane::from_points([0.0; 3], [1.0; 3], [2.0; 3]).is_none());
        assert!(p.same_as(&p.flipped().flipped()));
        assert!(!p.same_as(&p.flipped()));
    }

    #[test]
    fn cube_polygons_and_trimming() {
        let c = cube(0.0, 16.0);
        let polygons = c.polygons();
        assert!(polygons.iter().all(|p| p.len() == 4));
        // Clockwise from outside: the normal of (p0 − p1) × (p2 − p1)
        // matches the plane's.
        for (p, (plane, _)) in polygons.iter().zip(&c.faces) {
            let n = normalize(cross(sub(p[0], p[1]), sub(p[2], p[1]))).unwrap();
            assert!(dot(n, plane.normal) > 0.999);
        }
        let (lo, hi) = c.bounds().unwrap();
        assert_eq!((lo, hi), ([0.0; 3], [16.0; 3]));
        let mut extra = c.clone();
        extra.faces.push((
            Plane {
                normal: [1.0, 0.0, 0.0],
                distance: 99.0,
            },
            9,
        ));
        extra.faces.push(c.faces[0]);
        assert_eq!(extra.trimmed().unwrap(), c);
        let mut thin = c.clone();
        thin.faces[0].0.distance = 0.01;
        assert!(thin.trimmed().is_none());
        let mut empty = c;
        empty.faces[0].0.distance = -1.0;
        assert!(empty.trimmed().is_none());
        assert!(empty.bounds().is_none());
    }
}
