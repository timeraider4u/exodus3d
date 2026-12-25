use scene::glam::{Mat4, Vec3, Vec4};

/// Where the view is drawn from, and how wide it is.
///
/// The camera looks along its −Z axis with +Y up, as glTF cameras do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The camera's world transform (position and rotation; scale is
    /// ignored).
    pub transform: Mat4,
    /// The zoom value *z* of requirement 7.2: the projection scale is
    /// (the larger of width and height) ÷ *z* pixels per unit of view-space
    /// slope, alike across and up. *z* = 2 gives a 90° view across the
    /// wider side; larger values widen the view.
    pub zoom: f32,
    /// Distance of the near clipping plane, in metres.
    pub near: f32,
    /// Distance beyond which nothing is drawn (requirement 7.10), in metres.
    pub far: f32,
}

impl Default for Camera {
    /// At the origin, 90° across the wider side, drawing from 5 cm to 1 km.
    fn default() -> Self {
        Self {
            transform: Mat4::IDENTITY,
            zoom: 2.0,
            near: 0.05,
            far: 1000.0,
        }
    }
}

impl Camera {
    /// A camera at `eye` looking at `target`, with +Y up. Looking straight
    /// up or down, the camera's top points along −Z.
    #[must_use]
    pub fn looking_at(eye: Vec3, target: Vec3) -> Self {
        let forward = (target - eye).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(forward);
        Self {
            transform: Mat4::from_cols(
                right.extend(0.0),
                up.extend(0.0),
                (-forward).extend(0.0),
                eye.extend(1.0),
            ),
            ..Self::default()
        }
    }

    /// The camera's world position.
    #[must_use]
    pub fn position(&self) -> Vec3 {
        self.transform.w_axis.truncate()
    }

    /// The matrix from world space into view space.
    #[must_use]
    pub fn view(&self) -> Mat4 {
        let (_, rotation, translation) = self.transform.to_scale_rotation_translation();
        Mat4::from_rotation_translation(rotation, translation).inverse()
    }

    /// The projection for a view `width` × `height` pixels in size, into
    /// wgpu's clip space (depth 0 near, 1 far).
    #[must_use]
    pub fn projection(&self, width: u32, height: u32) -> Mat4 {
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let scale = w.max(h) / self.zoom.max(f32::EPSILON);
        // A view-space slope s lands s × scale pixels from the centre, which
        // is (s × scale) ÷ (size ÷ 2) in clip units.
        let sx = 2.0 * scale / w;
        let sy = 2.0 * scale / h;
        let (n, f) = (self.near.max(1e-4), self.far.max(self.near + 1e-3));
        Mat4::from_cols(
            Vec4::new(sx, 0.0, 0.0, 0.0),
            Vec4::new(0.0, sy, 0.0, 0.0),
            Vec4::new(0.0, 0.0, f / (n - f), -1.0),
            Vec4::new(0.0, 0.0, n * f / (n - f), 0.0),
        )
    }

    /// The view and projection together.
    #[must_use]
    pub fn view_projection(&self, width: u32, height: u32) -> Mat4 {
        self.projection(width, height) * self.view()
    }
}

/// The six planes of a view volume, for culling boxes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    /// The planes of a wgpu view-projection matrix (depth 0–1), pointing in.
    pub(crate) fn new(view_projection: Mat4) -> Self {
        let m = view_projection.transpose();
        let (x, y, z, w) = (m.x_axis, m.y_axis, m.z_axis, m.w_axis);
        let planes = [w + x, w - x, w + y, w - y, z, w - z].map(|p| {
            let length = p.truncate().length();
            if length > 0.0 { p / length } else { p }
        });
        Self { planes }
    }

    /// Whether any part of the box may be inside.
    pub(crate) fn may_see(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|p| {
            let normal = p.truncate();
            let corner = Vec3::select(normal.cmpge(Vec3::ZERO), max, min);
            normal.dot(corner) + p.w >= 0.0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(m: Mat4, p: Vec3) -> Vec3 {
        let c = m * p.extend(1.0);
        c.truncate() / c.w
    }

    #[test]
    fn zoom_two_is_ninety_degrees_across_the_wider_side() {
        let camera = Camera::default();
        let p = camera.projection(800, 400);
        // 45° to the right reaches the right edge of the wider side…
        assert!((clip(p, Vec3::new(1.0, 0.0, -1.0)).x - 1.0).abs() < 1e-5);
        // …and the same slope upwards goes beyond the shorter side's edge.
        assert!((clip(p, Vec3::new(0.0, 1.0, -1.0)).y - 2.0).abs() < 1e-5);
        // A larger zoom widens the view.
        let wide = Camera {
            zoom: 4.0,
            ..camera
        }
        .projection(800, 400);
        assert!((clip(wide, Vec3::new(1.0, 0.0, -1.0)).x - 0.5).abs() < 1e-5);
    }

    #[test]
    fn depth_runs_from_near_to_far() {
        let camera = Camera {
            near: 1.0,
            far: 100.0,
            ..Camera::default()
        };
        let p = camera.projection(100, 100);
        assert!(clip(p, Vec3::new(0.0, 0.0, -1.0)).z.abs() < 1e-5);
        assert!((clip(p, Vec3::new(0.0, 0.0, -100.0)).z - 1.0).abs() < 1e-5);
    }

    #[test]
    fn view_follows_the_transform() {
        let camera = Camera::looking_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        assert_eq!(camera.position(), Vec3::new(0.0, 0.0, 5.0));
        let v = camera.view().transform_point3(Vec3::ZERO);
        assert!(v.abs_diff_eq(Vec3::new(0.0, 0.0, -5.0), 1e-5));
    }

    #[test]
    fn frustum_culls_boxes_behind_and_beside() {
        let camera = Camera::looking_at(Vec3::ZERO, Vec3::NEG_Z);
        let frustum = Frustum::new(camera.view_projection(100, 100));
        let unit = Vec3::splat(0.5);
        assert!(frustum.may_see(
            Vec3::new(0.0, 0.0, -5.0) - unit,
            Vec3::new(0.0, 0.0, -5.0) + unit
        ));
        assert!(!frustum.may_see(
            Vec3::new(0.0, 0.0, 5.0) - unit,
            Vec3::new(0.0, 0.0, 5.0) + unit
        ));
        assert!(!frustum.may_see(
            Vec3::new(20.0, 0.0, -5.0) - unit,
            Vec3::new(20.0, 0.0, -5.0) + unit
        ));
        // A box round the camera is always seen.
        assert!(frustum.may_see(-unit, unit));
    }
}
