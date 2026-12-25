//! Frame time and the fixed update step (requirement 9.1).

use std::time::Duration;

use web_time::Instant;

/// Longest frame time the game loop accepts. A longer pause (a debugger
/// stop, a hidden browser tab) counts as this, so the game does not run
/// minutes of updates at once.
pub const MAX_FRAME_TIME: Duration = Duration::from_millis(250);

/// Time as the game sees it in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Time {
    /// Seconds since the last frame, at most [`MAX_FRAME_TIME`].
    pub delta: f32,
    /// Seconds since the game started, summed from `delta`.
    pub elapsed: f64,
    /// Seconds of one fixed update.
    pub step: f32,
    /// How far the next fixed update is, as a fraction of a step from 0 to
    /// 1, for drawing moving things between two updates.
    pub blend: f32,
    /// Number of frames before this one.
    pub frame: u64,
}

/// A clock with the resolution of the platform: nanoseconds natively,
/// microseconds or better in browsers.
pub fn now() -> Instant {
    Instant::now()
}

/// Turns frame times into a whole number of fixed updates, carrying the
/// rest over to the next frame.
#[derive(Debug, Clone)]
pub(crate) struct FixedStep {
    step: Duration,
    max_steps: u32,
    carry: Duration,
    last: Option<Instant>,
    time: Time,
}

impl FixedStep {
    pub(crate) fn new(step: Duration, max_steps: u32) -> Self {
        let step = step.max(Duration::from_micros(100));
        Self {
            step,
            max_steps: max_steps.max(1),
            carry: Duration::ZERO,
            last: None,
            time: Time {
                delta: 0.0,
                elapsed: 0.0,
                step: step.as_secs_f32(),
                blend: 0.0,
                frame: 0,
            },
        }
    }

    /// Starts a frame at `now` and returns how many fixed updates it runs.
    /// Updates that would pass `max_steps` are dropped, so a slow machine
    /// runs the game slower instead of falling ever further behind.
    pub(crate) fn begin(&mut self, now: Instant) -> u32 {
        let delta = match self.last {
            Some(last) => now.saturating_duration_since(last).min(MAX_FRAME_TIME),
            None => Duration::ZERO,
        };
        if self.last.is_some() {
            self.time.frame += 1;
        }
        self.last = Some(now);
        self.time.delta = delta.as_secs_f32();
        self.time.elapsed += delta.as_secs_f64();
        self.carry += delta;
        let mut steps = 0;
        while self.carry >= self.step {
            self.carry -= self.step;
            steps += 1;
        }
        if steps > self.max_steps {
            steps = self.max_steps;
        }
        self.time.blend = self.carry.as_secs_f32() / self.step.as_secs_f32();
        steps
    }

    pub(crate) fn time(&self) -> Time {
        self.time
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn frames_turn_into_whole_steps() {
        let t0 = now();
        let mut clock = FixedStep::new(ms(10), 8);
        assert_eq!(clock.begin(t0), 0);
        assert_eq!(clock.time().frame, 0);
        assert_eq!(clock.begin(t0 + ms(25)), 2);
        let time = clock.time();
        assert_eq!(time.frame, 1);
        assert!((time.delta - 0.025).abs() < 1e-6);
        assert!((time.blend - 0.5).abs() < 1e-4);
        assert!((time.step - 0.01).abs() < 1e-6);
        // The 5 ms left over count towards the next frame.
        assert_eq!(clock.begin(t0 + ms(30)), 1);
        assert!(clock.time().blend.abs() < 1e-4);
        assert!((clock.time().elapsed - 0.03).abs() < 1e-9);
    }

    #[test]
    fn long_pauses_are_cut() {
        let t0 = now();
        let mut clock = FixedStep::new(ms(10), 100);
        clock.begin(t0);
        assert_eq!(clock.begin(t0 + Duration::from_secs(60)), 25);
        assert!((clock.time().delta - 0.25).abs() < 1e-6);

        let mut slow = FixedStep::new(ms(10), 4);
        slow.begin(t0);
        assert_eq!(slow.begin(t0 + ms(200)), 4);
        // Time going backwards counts as no time.
        assert_eq!(slow.begin(t0), 0);
        assert_eq!(slow.time().delta, 0.0);
    }

    #[test]
    fn tiny_steps_are_raised() {
        let clock = FixedStep::new(Duration::ZERO, 0);
        assert!(clock.time().step > 0.0);
    }
}
