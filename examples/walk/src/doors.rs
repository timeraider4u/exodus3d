//! Doors and lifts: each moving model plays its motion forward when the
//! player comes near, waits, and plays it back once the player has left.
//! These are the walker's own simple rules, not a game's.

/// Seconds a door stays open after the player has left.
pub(crate) const HOLD_OPEN: f32 = 2.0;

/// Where a door is in its motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Phase {
    /// At the start of its motion.
    Closed,
    /// Playing forward.
    Opening,
    /// At the end of its motion, for this many seconds without the player near.
    Open(f32),
    /// Playing backward.
    Closing,
}

/// One moving model's motion state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Door {
    /// Motion time, between `start` and `end`.
    pub(crate) time: f32,
    /// Where it is.
    pub(crate) phase: Phase,
    start: f32,
    end: f32,
    looped: bool,
}

impl Door {
    /// A closed door whose motion runs from `start` to `end` seconds. A
    /// looped motion plays all the time.
    pub(crate) fn new(start: f32, end: f32, looped: bool) -> Self {
        Self {
            time: start,
            phase: Phase::Closed,
            start,
            end: end.max(start),
            looped,
        }
    }

    /// Advances by `dt` seconds. `near` says whether the player is close
    /// enough to open it. Returns whether the door started to move.
    pub(crate) fn advance(&mut self, near: bool, dt: f32) -> bool {
        if self.looped {
            let length = (self.end - self.start).max(f32::EPSILON);
            self.time = self.start + (self.time - self.start + dt).rem_euclid(length);
            self.phase = Phase::Opening;
            return false;
        }
        let was = self.phase;
        self.phase = match self.phase {
            Phase::Closed if near => Phase::Opening,
            Phase::Closing if near => Phase::Opening,
            Phase::Open(_) if near => Phase::Open(0.0),
            Phase::Open(waited) if waited + dt >= HOLD_OPEN => Phase::Closing,
            Phase::Open(waited) => Phase::Open(waited + dt),
            other => other,
        };
        // A door starts moving on the step after it changes direction.
        let turned = std::mem::discriminant(&was) != std::mem::discriminant(&self.phase);
        match self.phase {
            _ if turned => {}
            Phase::Opening => {
                self.time = (self.time + dt).min(self.end);
                if self.time >= self.end {
                    self.phase = Phase::Open(0.0);
                }
            }
            Phase::Closing => {
                self.time = (self.time - dt).max(self.start);
                if self.time <= self.start {
                    self.phase = Phase::Closed;
                }
            }
            _ => {}
        }
        matches!(was, Phase::Closed | Phase::Open(_))
            && matches!(self.phase, Phase::Opening | Phase::Closing)
    }

    /// The door would close on someone: it opens again instead, from where
    /// it was before this step (requirement 4.4).
    pub(crate) fn blocked(&mut self, previous_time: f32) {
        if self.phase == Phase::Closing || self.phase == Phase::Closed {
            self.time = previous_time;
            self.phase = Phase::Opening;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_near_holds_and_closes() {
        let mut d = Door::new(0.0, 1.0, false);
        assert!(!d.advance(false, 0.5));
        assert_eq!((d.phase, d.time), (Phase::Closed, 0.0));
        assert!(d.advance(true, 0.5));
        assert_eq!((d.phase, d.time), (Phase::Opening, 0.0));
        d.advance(true, 0.5);
        assert_eq!(d.time, 0.5);
        d.advance(true, 0.6);
        assert_eq!((d.phase, d.time), (Phase::Open(0.0), 1.0));
        // Stays open while the player is near, then waits HOLD_OPEN.
        d.advance(true, 5.0);
        assert_eq!(d.phase, Phase::Open(0.0));
        d.advance(false, 1.0);
        assert_eq!(d.phase, Phase::Open(1.0));
        assert!(d.advance(false, 1.0));
        assert_eq!(d.phase, Phase::Closing);
        d.advance(false, 0.5);
        d.advance(false, 0.6);
        assert_eq!((d.phase, d.time), (Phase::Closed, 0.0));
    }

    #[test]
    fn coming_back_while_closing_opens_again() {
        let mut d = Door::new(0.0, 1.0, false);
        d.advance(true, 0.0);
        d.advance(true, 2.0);
        d.advance(false, HOLD_OPEN);
        d.advance(false, 0.25);
        assert_eq!(d.phase, Phase::Closing);
        d.advance(true, 0.1);
        assert_eq!(d.phase, Phase::Opening);
    }

    #[test]
    fn a_blocked_door_opens_again() {
        let mut d = Door::new(0.0, 1.0, false);
        d.advance(true, 0.0);
        d.advance(true, 2.0);
        d.advance(false, HOLD_OPEN);
        d.advance(false, 0.0);
        let before = d.time;
        d.advance(false, 0.1);
        d.blocked(before);
        assert_eq!((d.phase, d.time), (Phase::Opening, before));
        // An opening door is not affected.
        d.blocked(0.0);
        assert_eq!(d.time, before);
    }

    #[test]
    fn looped_motions_always_play() {
        let mut d = Door::new(1.0, 3.0, true);
        assert!(!d.advance(false, 2.5));
        assert!((d.time - 1.5).abs() < 1e-6);
        let empty = Door::new(2.0, 1.0, false);
        assert_eq!(empty.end, 2.0);
    }
}
