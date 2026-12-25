//! Doors and lifts. In the converted levels each motion is a round trip:
//! the model starts at rest, moves furthest away at some "peak" time (a
//! door fully open, a lift at the top), and is back at rest at the end.
//!
//! The walker's own simple rule, not a game's: once triggered, a model
//! plays to its peak, waits there while the player is present and for
//! [`HOLD`] seconds after, then plays on back to rest. A door is
//! triggered and held by the player coming near, a lift by the player
//! standing on it. On the way back a model that would hit the player
//! waits (requirement 4.4), and a door the player comes back to opens
//! again.

/// Seconds a model waits at its peak after the player has left.
pub(crate) const HOLD: f32 = 2.0;

/// What starts and holds a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// The player comes near (doors, and models of no known class).
    Near,
    /// The player stands on it (lifts).
    StandOn,
}

/// Where a model is in its round trip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Phase {
    /// At rest, at the start of its motion.
    Rest,
    /// Moving towards the peak.
    Out,
    /// At the peak, for this many seconds without the player present.
    Peak(f32),
    /// Moving from the peak back to rest.
    Back,
}

/// One moving model's motion state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Door {
    /// Motion time, between `start` and `end`.
    pub(crate) time: f32,
    pub(crate) phase: Phase,
    pub(crate) trigger: Trigger,
    start: f32,
    peak: f32,
    end: f32,
}

impl Door {
    /// A model at rest whose motion runs from `start` to `end` and is
    /// furthest from rest at `peak`.
    pub(crate) fn new(trigger: Trigger, start: f32, peak: f32, end: f32) -> Self {
        let end = end.max(start);
        Self {
            time: start,
            phase: Phase::Rest,
            trigger,
            start,
            peak: peak.clamp(start, end),
            end,
        }
    }

    /// Advances by `dt` seconds. `present` says whether the player
    /// triggers or holds it now; `blocked` whether its next step back would
    /// hit the player. Returns whether it started to move out.
    pub(crate) fn advance(&mut self, present: bool, blocked: bool, dt: f32) -> bool {
        let mut started = false;
        let was = self.phase;
        self.phase = match self.phase {
            Phase::Rest if present => {
                started = true;
                Phase::Out
            }
            Phase::Back if present && self.trigger == Trigger::Near => Phase::Out,
            Phase::Peak(_) if present => Phase::Peak(0.0),
            Phase::Peak(waited) if waited + dt >= HOLD => Phase::Back,
            Phase::Peak(waited) => Phase::Peak(waited + dt),
            other => other,
        };
        // A model starts moving on the step after it changes direction.
        let turned = std::mem::discriminant(&was) != std::mem::discriminant(&self.phase);
        match self.phase {
            _ if turned => {}
            Phase::Out => {
                // Coming back from the return leg runs the motion backwards
                // to the peak, which shows the same path.
                if self.time > self.peak {
                    self.time = (self.time - dt).max(self.peak);
                } else {
                    self.time = (self.time + dt).min(self.peak);
                }
                #[expect(
                    clippy::float_cmp,
                    reason = "`min` and `max` above return `peak` itself once it is reached"
                )]
                if self.time == self.peak {
                    self.phase = Phase::Peak(0.0);
                }
            }
            Phase::Back if !blocked => {
                self.time = (self.time + dt).min(self.end);
                if self.time >= self.end {
                    self.time = self.start;
                    self.phase = Phase::Rest;
                }
            }
            _ => {}
        }
        started
    }

    /// The motion time one step of `dt` later on the way back, to test
    /// whether that step would hit the player.
    pub(crate) fn next_back_time(&self, dt: f32) -> Option<f32> {
        (self.phase == Phase::Back).then(|| (self.time + dt).min(self.end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door() -> Door {
        Door::new(Trigger::Near, 0.0, 1.0, 2.0)
    }

    #[test]
    fn plays_to_the_peak_holds_and_returns() {
        let mut d = door();
        assert!(!d.advance(false, false, 0.5));
        assert_eq!((d.phase, d.time), (Phase::Rest, 0.0));
        assert!(d.advance(true, false, 0.5));
        assert_eq!((d.phase, d.time), (Phase::Out, 0.0));
        d.advance(true, false, 0.5);
        assert_eq!(d.time, 0.5);
        d.advance(true, false, 0.6);
        assert_eq!((d.phase, d.time), (Phase::Peak(0.0), 1.0));
        d.advance(true, false, 5.0);
        assert_eq!(d.phase, Phase::Peak(0.0));
        d.advance(false, false, 1.0);
        assert_eq!(d.phase, Phase::Peak(1.0));
        d.advance(false, false, 1.0);
        assert_eq!((d.phase, d.time), (Phase::Back, 1.0));
        assert_eq!(d.next_back_time(0.25), Some(1.25));
        d.advance(false, false, 0.5);
        assert_eq!(d.time, 1.5);
        d.advance(false, false, 0.6);
        assert_eq!((d.phase, d.time), (Phase::Rest, 0.0));
        assert_eq!(d.next_back_time(0.25), None);
    }

    /// A door at its peak, then on its way back by `back` seconds.
    fn returning(trigger: Trigger, back: f32) -> Door {
        let mut d = Door::new(trigger, 0.0, 1.0, 2.0);
        d.advance(true, false, 0.0);
        d.advance(true, false, 1.0);
        d.advance(false, false, HOLD);
        d.advance(false, false, back);
        d
    }

    #[test]
    fn a_blocked_model_waits_on_the_way_back() {
        let mut d = returning(Trigger::Near, 0.3);
        assert_eq!((d.phase, d.time), (Phase::Back, 1.3));
        d.advance(false, true, 0.3);
        assert_eq!((d.phase, d.time), (Phase::Back, 1.3));
    }

    #[test]
    fn a_door_opens_again_but_a_lift_goes_on_down() {
        let mut d = returning(Trigger::Near, 0.5);
        d.advance(true, false, 0.1);
        assert_eq!((d.phase, d.time), (Phase::Out, 1.5));
        d.advance(true, false, 0.25);
        assert_eq!(d.time, 1.25);
        d.advance(true, false, 1.0);
        assert_eq!((d.phase, d.time), (Phase::Peak(0.0), 1.0));

        let mut lift = returning(Trigger::StandOn, 0.25);
        lift.advance(true, false, 0.25);
        assert_eq!((lift.phase, lift.time), (Phase::Back, 1.5));
    }

    #[test]
    fn odd_times_are_kept_in_order() {
        let d = Door::new(Trigger::Near, 2.0, 5.0, 1.0);
        assert_eq!((d.end, d.peak), (2.0, 2.0));
    }
}
