//! The 3D views' camera: where it stands, where it looks, and how drags
//! move it (`EDITOR_WORKFLOWS.md` 1.3).

use std::f64::consts::{PI, TAU};

use brush::geometry::{V3, add, cross, dot, length, scale, sub};
use egui::{Pos2, Rect, Vec2, pos2};

use super::{EMPTY_EXTENT, FRAME_FILL};

/// The camera's vertical field of view, in degrees.
const FIELD_OF_VIEW_DEGREES: f64 = 60.0;
/// The nearest distance drawn, in units; lines closer are cut there.
const NEAR: f64 = 1.0;
/// How far a drag of one point walks or slides the camera, in units.
const MOVE_PER_POINT: f64 = 4.0;
/// How far a drag of one point turns the camera, in radians.
const TURN_PER_POINT: f64 = 0.005;
/// The heading of a new camera, in degrees anticlockwise from X seen from
/// above: it looks along X and Y.
const START_YAW_DEGREES: f64 = 45.0;
/// The tilt of a new camera, in degrees: it looks down a little.
const START_PITCH_DEGREES: f64 = -30.0;

/// The camera of the 3D views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Where it stands.
    pub position: V3,
    /// Its heading, in radians anticlockwise from X seen from above.
    pub yaw: f64,
    /// Its tilt, in radians: positive looks up. Past a quarter turn the
    /// camera is upside down.
    pub pitch: f64,
}

impl Default for Camera {
    fn default() -> Self {
        let mut camera = Self {
            position: [0.0; 3],
            yaw: START_YAW_DEGREES.to_radians(),
            pitch: START_PITCH_DEGREES.to_radians(),
        };
        camera.frame([-EMPTY_EXTENT; 3], [EMPTY_EXTENT; 3]);
        camera
    }
}

impl Camera {
    /// The direction it looks in, of length 1.
    #[must_use]
    pub fn forward(&self) -> V3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        [cp * cy, cp * sy, sp]
    }

    /// The direction to the right of the screen, of length 1.
    #[must_use]
    pub fn right(&self) -> V3 {
        let (sy, cy) = self.yaw.sin_cos();
        [sy, -cy, 0.0]
    }

    /// The direction up the screen, of length 1.
    #[must_use]
    pub fn up(&self) -> V3 {
        cross(self.right(), self.forward())
    }

    fn upside_down(&self) -> bool {
        self.pitch.cos() < 0.0
    }

    /// Turns by `turn` and tilts by `tilt` radians. When the camera is
    /// upside down, turning is reversed so that it follows the mouse.
    fn turn(&mut self, turn: f64, tilt: f64) {
        let turn = if self.upside_down() { -turn } else { turn };
        self.yaw = (self.yaw + turn).rem_euclid(TAU);
        self.pitch = (self.pitch + tilt + PI).rem_euclid(TAU) - PI;
    }

    /// A left drag of `delta` points: up and down walk forward and back,
    /// left and right turn.
    pub(crate) fn walk(&mut self, delta: Vec2) {
        let step = -f64::from(delta.y) * MOVE_PER_POINT;
        self.position = add(self.position, scale(self.forward(), step));
        self.turn(-f64::from(delta.x) * TURN_PER_POINT, 0.0);
    }

    /// A right drag of `delta` points: turns and tilts.
    pub(crate) fn look(&mut self, delta: Vec2) {
        self.turn(
            -f64::from(delta.x) * TURN_PER_POINT,
            -f64::from(delta.y) * TURN_PER_POINT,
        );
    }

    /// A drag with both buttons: slides sideways and up and down, with
    /// the pointer.
    pub(crate) fn slide(&mut self, delta: Vec2) {
        let side = scale(self.right(), f64::from(delta.x) * MOVE_PER_POINT);
        let up = scale(self.up(), -f64::from(delta.y) * MOVE_PER_POINT);
        self.position = add(self.position, add(side, up));
    }

    /// Moves back along its view until the box from `lo` to `hi` fills
    /// about [`FRAME_FILL`] of the view, looking at its centre.
    pub(crate) fn frame(&mut self, lo: V3, hi: V3) {
        let centre = scale(add(lo, hi), 0.5);
        let radius = length(sub(hi, lo)) * 0.5;
        let half_view = (FIELD_OF_VIEW_DEGREES.to_radians() * 0.5).tan() * FRAME_FILL;
        let distance = (radius / half_view).max(NEAR);
        self.position = sub(centre, scale(self.forward(), distance));
    }

    /// Turns to look at `target` from where it stands, upright.
    pub(crate) fn look_at(&mut self, target: V3) {
        let d = sub(target, self.position);
        if length(d) < NEAR {
            return;
        }
        self.yaw = d[1].atan2(d[0]).rem_euclid(TAU);
        self.pitch = d[2].atan2(d[0].hypot(d[1]));
    }

    /// Where the segment from `a` to `b` is drawn in `rect`, cut where
    /// it comes nearer than one unit; `None` when it is wholly behind.
    #[must_use]
    pub fn project_segment(&self, rect: Rect, a: V3, b: V3) -> Option<(Pos2, Pos2)> {
        let (forward, right, up) = (self.forward(), self.right(), self.up());
        let view = |p: V3| {
            let d = sub(p, self.position);
            [dot(d, right), dot(d, up), dot(d, forward)]
        };
        let (mut a, mut b) = (view(a), view(b));
        if a[2] < NEAR && b[2] < NEAR {
            return None;
        }
        let cut = |near: V3, far: V3| {
            let t = (NEAR - near[2]) / (far[2] - near[2]);
            add(near, scale(sub(far, near), t))
        };
        if a[2] < NEAR {
            a = cut(a, b);
        } else if b[2] < NEAR {
            b = cut(b, a);
        }
        let focal =
            f64::from(rect.height()) * 0.5 / (FIELD_OF_VIEW_DEGREES.to_radians() * 0.5).tan();
        let c = rect.center();
        let screen = |p: V3| {
            let x = f64::from(c.x) + p[0] / p[2] * focal;
            let y = f64::from(c.y) - p[1] / p[2] * focal;
            pos2(x as f32, y as f32)
        };
        Some((screen(a), screen(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::Camera;
    use brush::geometry::{dot, length, sub};
    use egui::{Rect, pos2, vec2};
    use std::f64::consts::FRAC_PI_2;

    fn level_camera() -> Camera {
        Camera {
            position: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    fn rect() -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0))
    }

    #[test]
    fn its_directions_are_square_to_each_other() {
        let camera = Camera::default();
        let (f, r, u) = (camera.forward(), camera.right(), camera.up());
        assert!(dot(f, r).abs() < 1e-12 && dot(f, u).abs() < 1e-12);
        assert!((length(u) - 1.0).abs() < 1e-12);
        assert!(u[2] > 0.0, "a new camera is upright");
    }

    #[test]
    fn a_point_ahead_is_drawn_at_the_centre_and_right_is_right() {
        let camera = level_camera();
        let (a, b) = camera
            .project_segment(rect(), [100.0, 0.0, 0.0], [100.0, -10.0, 10.0])
            .expect("ahead");
        assert_eq!(a, pos2(100.0, 50.0));
        assert!(b.x > a.x && b.y < a.y, "-Y is right of X, +Z is up");
    }

    #[test]
    fn lines_behind_are_dropped_and_lines_through_are_cut() {
        let camera = level_camera();
        let behind = camera.project_segment(rect(), [-10.0, 0.0, 0.0], [-20.0, 5.0, 0.0]);
        assert!(behind.is_none());
        let through = camera.project_segment(rect(), [-10.0, 0.0, 0.0], [10.0, 0.0, 0.0]);
        let back = camera.project_segment(rect(), [10.0, 0.0, 0.0], [-10.0, 0.0, 0.0]);
        let (through, back) = (through.expect("cut"), back.expect("cut"));
        assert_eq!(
            (through.0, through.1),
            (back.1, back.0),
            "cut the same either way"
        );
    }

    #[test]
    fn a_left_drag_up_walks_forward_and_sideways_turns() {
        let mut camera = level_camera();
        camera.walk(vec2(0.0, -10.0));
        assert!(camera.position[0] > 0.0);
        camera.walk(vec2(10.0, 0.0));
        assert!(camera.forward()[1] < 0.0, "dragging right turns right");
    }

    #[test]
    fn turning_follows_the_mouse_also_upside_down() {
        let mut upright = level_camera();
        upright.look(vec2(10.0, 0.0));
        let mut over = Camera {
            pitch: FRAC_PI_2 * 1.5,
            ..level_camera()
        };
        let right_before = over.right();
        over.look(vec2(10.0, 0.0));
        // Upright, a drag to the right turns the view to the right; upside
        // down the screen's right is the world's left, so the heading turns
        // the other way and the view still turns towards the screen's right.
        assert!(upright.yaw > std::f64::consts::PI, "turned clockwise");
        assert!(over.yaw > 0.0 && over.yaw < 1.0, "turned anticlockwise");
        assert!(dot(over.forward(), right_before) > 0.0);
    }

    #[test]
    fn both_buttons_slide_with_the_pointer() {
        let mut camera = level_camera();
        camera.slide(vec2(10.0, -10.0));
        assert!(camera.position[1] < 0.0, "right, which is -Y");
        assert!(camera.position[2] > 0.0, "up");
    }

    #[test]
    fn framing_and_looking_at_aim_the_camera_at_a_box() {
        let mut camera = Camera::default();
        camera.frame([0.0; 3], [100.0; 3]);
        let to_centre = sub([50.0; 3], camera.position);
        assert!((dot(to_centre, camera.forward()) - length(to_centre)).abs() < 1e-9);
        camera.position = [0.0, 0.0, 0.0];
        camera.look_at([0.0, 100.0, 0.0]);
        assert!((camera.yaw - FRAC_PI_2).abs() < 1e-12 && camera.pitch.abs() < 1e-12);
        let before = camera;
        camera.look_at([0.0, 0.0, 0.5]);
        assert_eq!(camera, before, "too close to look at");
    }
}
