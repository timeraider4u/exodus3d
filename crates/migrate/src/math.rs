//! Small vector and quaternion helpers. Quaternions are X, Y, Z, W, as
//! glTF stores them.

/// A point or vector, X, Y, Z.
pub(crate) type Vec3 = [f32; 3];

pub(crate) fn mul_q([ax, ay, az, aw]: [f32; 4], [bx, by, bz, bw]: [f32; 4]) -> [f32; 4] {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

pub(crate) fn conjugate([x, y, z, w]: [f32; 4]) -> [f32; 4] {
    [-x, -y, -z, w]
}

pub(crate) fn log_q([x, y, z, w]: [f32; 4]) -> [f32; 3] {
    let len = (x * x + y * y + z * z).sqrt();
    if len < 1e-9 {
        return [0.0; 3];
    }
    let angle = len.atan2(w);
    [x / len * angle, y / len * angle, z / len * angle]
}

pub(crate) fn exp_q([x, y, z]: [f32; 3]) -> [f32; 4] {
    let angle = (x * x + y * y + z * z).sqrt();
    if angle < 1e-9 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let s = angle.sin() / angle;
    [x * s, y * s, z * s, angle.cos()]
}

/// Along the arc between the two quaternions as they are (spec 5.10).
pub(crate) fn slerp(a: [f32; 4], b: [f32; 4], s: f32) -> [f32; 4] {
    let d = dot4(a, b).clamp(-1.0, 1.0);
    let angle = d.acos();
    if angle.abs() < 1e-6 {
        return a;
    }
    let sin = angle.sin();
    let (wa, wb) = (((1.0 - s) * angle).sin() / sin, (s * angle).sin() / sin);
    [
        a[0] * wa + b[0] * wb,
        a[1] * wa + b[1] * wb,
        a[2] * wa + b[2] * wb,
        a[3] * wa + b[3] * wb,
    ]
}

pub(crate) fn dot4(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

pub(crate) fn normalize4(q: [f32; 4]) -> [f32; 4] {
    let len = dot4(q, q).sqrt();
    if len > 0.0 {
        q.map(|c| c / len)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The unit normal of a polygon by Newell's method, pointing to the side
/// from which the vertices run counter-clockwise.
pub(crate) fn newell_normal(points: &[Vec3]) -> Option<Vec3> {
    let mut n = [0.0f32; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points.get(i.saturating_add(1)).or(points.first())?;
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let len = dot(n, n).sqrt();
    (len > 1e-12).then(|| n.map(|c| c / len))
}

pub(crate) fn bounds(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in points {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    (min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clockwise_faces_get_a_normal_towards_the_viewer() {
        // Spec 4.1: clockwise when seen from the front. This floor is
        // clockwise seen from above; reversed, its normal is +Y.
        let floor: [Vec3; 4] = [
            [-64.0, 0.0, -64.0],
            [64.0, 0.0, -64.0],
            [64.0, 0.0, 64.0],
            [-64.0, 0.0, 64.0],
        ];
        let ccw: Vec<Vec3> = floor.iter().rev().copied().collect();
        assert_eq!(newell_normal(&ccw), Some([0.0, 1.0, 0.0]));
    }

    #[test]
    fn newell_normal_points_to_the_counter_clockwise_side() {
        let square = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        assert_eq!(newell_normal(&square), Some([0.0, 0.0, 1.0]));
    }

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn quaternion_helpers_agree() {
        let identity = [0.0, 0.0, 0.0, 1.0];
        // A quarter turn about +Y.
        let (s, c) = std::f32::consts::FRAC_PI_4.sin_cos();
        let quarter = [0.0, s, 0.0, c];
        assert!(close(mul_q(quarter, conjugate(quarter)), identity));
        assert!(close(exp_q(log_q(quarter)), quarter));
        assert_eq!(log_q(identity), [0.0; 3]);
        assert_eq!(exp_q([0.0; 3]), identity);
        // Half-way to a quarter turn is an eighth turn.
        let (s8, c8) = std::f32::consts::FRAC_PI_8.sin_cos();
        assert!(close(slerp(identity, quarter, 0.5), [0.0, s8, 0.0, c8]));
        assert_eq!(slerp(quarter, quarter, 0.3), quarter);
        assert_eq!(normalize4([0.0; 4]), identity);
        assert!(close(normalize4([0.0, 0.0, 0.0, 2.0]), identity));
    }

    #[test]
    fn degenerate_polygons_have_no_normal() {
        assert_eq!(newell_normal(&[]), None);
        assert_eq!(newell_normal(&[[1.0, 2.0, 3.0]; 3]), None);
        assert_eq!(
            bounds(&[[1.0, -2.0, 3.0], [-1.0, 2.0, 0.0]]),
            ([-1.0, -2.0, 0.0], [1.0, 2.0, 3.0])
        );
        assert_eq!(
            add([1.0, 2.0, 3.0], sub([1.0; 3], [1.0; 3])),
            [1.0, 2.0, 3.0]
        );
    }
}
