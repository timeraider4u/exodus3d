//! The positional helper of requirement 5.3: volume, pan and rate of a sound
//! from where it is relative to the listener.

use glam::{Affine3A, Vec3};

use crate::Mix;

/// Speed of sound in the rate formula of requirement 5.3, in metres per
/// second (see `docs/SPEC_QUESTIONS.md` Q-003).
pub const SPEED_OF_SOUND: f32 = 331.0;

/// How many times farther a blocked sound seems (requirement 5.3).
const BLOCKED_DISTANCE_FACTOR: f32 = 1.5;
/// The pan of a sound straight to the side; −1 to 1 would be full left to
/// full right (requirement 5.3).
const MAX_PAN: f32 = 0.1;
/// Volume lost per minimum distance beyond the first (requirement 5.3).
const FALLOFF_PER_STEP: f32 = 0.1;
/// Beyond this many minimum distances a sound is silent (requirement 5.3).
const SILENT_BEYOND: f32 = 10.0;

/// Where the listener is and which way it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Listener {
    /// Position in the world, in metres.
    pub position: Vec3,
    /// View direction. Only its horizontal part counts.
    pub forward: Vec3,
}

impl Listener {
    /// The listener of a camera or head transform, which looks along its
    /// local −Z axis with +Y up, as the scene's cameras do.
    pub fn from_transform(transform: &Affine3A) -> Self {
        Self {
            position: transform.translation.into(),
            forward: transform.transform_vector3(Vec3::NEG_Z),
        }
    }

    /// The volume, pan and rate at which this listener hears `emitter`.
    pub fn hear(&self, emitter: &Emitter) -> Mix {
        let offset = emitter.position - self.position;
        let mut distance = offset.length();
        if emitter.blocked {
            distance *= BLOCKED_DISTANCE_FACTOR;
        }
        Mix {
            volume: falloff(distance, emitter.min_distance),
            pan: MAX_PAN * self.sine_to(offset),
            rate: (1.0 + emitter.speed / SPEED_OF_SOUND).max(0.0),
        }
        .clamped()
    }

    /// Sine of the horizontal angle from the view direction to `offset`,
    /// positive to the right. Y is up, so the horizontal plane is X–Z.
    fn sine_to(&self, offset: Vec3) -> f32 {
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or_zero();
        let right = flat(self.forward).cross(Vec3::Y);
        flat(offset).dot(right)
    }
}

/// A sound's place, as the positional helper needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emitter {
    /// Position in the world, in metres.
    pub position: Vec3,
    /// The minimum distance *m*: full volume up to it, silent beyond 10 *m*.
    pub min_distance: f32,
    /// Speed in metres per second for the rate formula, 1 + speed ÷ 331.
    /// Positive raises the pitch. Requirement 5.3 does not say whose speed
    /// this is; a game passes how fast the sound comes closer (Q-003).
    pub speed: f32,
    /// Whether solid or clip geometry blocks the straight line to the
    /// listener, which makes the distance count 1.5 times. The game finds
    /// this out, for example with a ray test in the `physics` crate.
    pub blocked: bool,
}

impl Emitter {
    /// A sound standing still at `position`, with nothing in the way.
    pub fn at(position: Vec3, min_distance: f32) -> Self {
        Self {
            position,
            min_distance,
            speed: 0.0,
            blocked: false,
        }
    }
}

/// Volume over distance: 1 within *m*, then 0.1 less for every further *m*,
/// and 0 beyond 10 *m* (requirement 5.3). Between whole steps the volume
/// falls in a straight line, and at 10 *m* it is still 0.1 (Q-003).
fn falloff(distance: f32, min_distance: f32) -> f32 {
    if distance <= min_distance {
        1.0
    } else if min_distance.is_nan()
        || min_distance <= 0.0
        || distance > SILENT_BEYOND * min_distance
    {
        0.0
    } else {
        1.0 - FALLOFF_PER_STEP * (distance - min_distance) / min_distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener() -> Listener {
        Listener {
            position: Vec3::ZERO,
            forward: Vec3::NEG_Z,
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn volume_falls_with_distance() {
        let cases = [
            (0.0, 1.0),
            (2.0, 1.0),
            (4.0, 0.9),
            (11.0, 0.55),
            (20.0, 0.1),
            (20.01, 0.0),
            (100.0, 0.0),
        ];
        for (d, v) in cases {
            let mix = listener().hear(&Emitter::at(Vec3::new(0.0, d, 0.0), 2.0));
            assert!(close(mix.volume, v), "{d} m: {} != {v}", mix.volume);
        }
    }

    #[test]
    fn blocked_lines_count_one_and_a_half_times() {
        let mut e = Emitter::at(Vec3::new(0.0, 0.0, -4.0), 2.0);
        e.blocked = true;
        // 4 m counts as 6 m: two steps beyond m.
        assert!(close(listener().hear(&e).volume, 0.8));
        e.position.z = -14.0;
        assert_eq!(listener().hear(&e).volume, 0.0);
    }

    #[test]
    fn a_zero_minimum_distance_is_silent_except_at_the_listener() {
        assert_eq!(listener().hear(&Emitter::at(Vec3::X, 0.0)).volume, 0.0);
        assert_eq!(listener().hear(&Emitter::at(Vec3::X, -1.0)).volume, 0.0);
        assert_eq!(listener().hear(&Emitter::at(Vec3::ZERO, 0.0)).volume, 1.0);
        assert_eq!(listener().hear(&Emitter::at(Vec3::X, f32::NAN)).volume, 0.0);
    }

    #[test]
    fn pan_follows_the_horizontal_angle() {
        let pan = |p: Vec3| listener().hear(&Emitter::at(p, 1.0)).pan;
        assert!(close(pan(Vec3::new(5.0, 0.0, 0.0)), 0.1));
        assert!(close(pan(Vec3::new(-5.0, 3.0, 0.0)), -0.1));
        assert!(close(pan(Vec3::new(1.0, 0.0, -1.0)), 0.1 * 0.5f32.sqrt()));
        assert!(close(pan(Vec3::new(0.0, 0.0, -5.0)), 0.0));
        assert!(close(pan(Vec3::new(0.0, 0.0, 5.0)), 0.0));
        assert_eq!(pan(Vec3::new(0.0, 5.0, 0.0)), 0.0);
        assert_eq!(pan(Vec3::ZERO), 0.0);
    }

    #[test]
    fn pan_turns_with_the_listener() {
        // Turned to look along +X, a sound at −Z is on the left.
        let turned =
            Listener::from_transform(&Affine3A::from_rotation_y(-std::f32::consts::FRAC_PI_2));
        assert!(close(turned.forward.x, 1.0));
        let mix = turned.hear(&Emitter::at(Vec3::new(0.0, 0.0, -3.0), 1.0));
        assert!(close(mix.pan, -0.1));
        // Looking straight up has no horizontal direction: no pan.
        let up = Listener {
            position: Vec3::ZERO,
            forward: Vec3::Y,
        };
        assert_eq!(up.hear(&Emitter::at(Vec3::X, 1.0)).pan, 0.0);
    }

    #[test]
    fn rate_follows_the_speed() {
        let mut e = Emitter::at(Vec3::ZERO, 1.0);
        e.speed = 33.1;
        assert!(close(listener().hear(&e).rate, 1.1));
        e.speed = -33.1;
        assert!(close(listener().hear(&e).rate, 0.9));
        e.speed = -1000.0;
        assert_eq!(listener().hear(&e).rate, 0.0);
    }

    #[test]
    fn listener_position_comes_from_the_transform() {
        let t = Affine3A::from_translation(Vec3::new(1.0, 2.0, 3.0));
        let l = Listener::from_transform(&t);
        assert_eq!(l.position, Vec3::new(1.0, 2.0, 3.0));
        let mix = l.hear(&Emitter::at(Vec3::new(1.0, 2.0, -1.0), 2.0));
        assert!(close(mix.volume, 0.9));
    }
}
