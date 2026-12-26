//! Doors and the lift: models that slide between two ends along their
//! motion, the near end (time 0: shut, or down) and the far end (open,
//! or up).
//!
//! A door opens while the player is near and shuts [`DOOR_HOLD`] seconds
//! after the player has left; if shutting would hit the player it opens
//! again (requirement 4.4). The lift moves to its other end when the
//! player has stood on it for [`RIDE_DELAY`] seconds, or when the player
//! calls it from the end where it is not. After a ride the player must
//! step off before the lift can be ridden again. A lift that would hit
//! the player waits.

/// Seconds a door stays open after the player has left.
pub(crate) const DOOR_HOLD: f32 = 2.0;
/// Seconds the player stands on the lift before it moves.
pub(crate) const RIDE_DELAY: f32 = 0.6;

/// One end of a motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// Motion time 0: a door shut, the lift down.
    Near,
    /// The motion's last time: a door open, the lift up.
    Far,
}

impl End {
    fn other(self) -> Self {
        match self {
            Self::Near => Self::Far,
            Self::Far => Self::Near,
        }
    }
}

/// What kind of model it is, which sets its rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Door,
    Lift,
}

/// What the player does near a mover in one step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Presence {
    /// A door: the player is near it.
    pub(crate) near: bool,
    /// The lift: the player stands on it.
    pub(crate) riding: bool,
    /// The lift: the player waits at this end of its way.
    pub(crate) waiting_at: Option<End>,
}

/// A door or lift's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mover {
    pub(crate) kind: Kind,
    /// Motion time, from 0 to `length`.
    time: f32,
    length: f32,
    target: End,
    /// Seconds waited: a door at its far end, or a rider on the lift.
    waited: f32,
    /// Whether standing on the lift starts it; not until the rider of
    /// the last ride has stepped off.
    armed: bool,
}

impl Mover {
    /// A mover at its near end whose motion takes `length` seconds.
    pub(crate) fn new(kind: Kind, length: f32) -> Self {
        Self {
            kind,
            time: 0.0,
            length: length.max(0.0),
            target: End::Near,
            waited: 0.0,
            armed: true,
        }
    }

    /// The motion time to pose the model at.
    pub(crate) fn time(&self) -> f32 {
        self.time
    }

    /// The end it rests at, or `None` while it moves.
    pub(crate) fn at(&self) -> Option<End> {
        if self.time <= 0.0 {
            Some(End::Near)
        } else if self.time >= self.length {
            Some(End::Far)
        } else {
            None
        }
    }

    /// Where it heads.
    #[cfg(test)]
    pub(crate) fn target(&self) -> End {
        self.target
    }

    /// The motion time after one more step of `dt` towards its target.
    pub(crate) fn next_time(&self, dt: f32) -> f32 {
        match self.target {
            End::Near => (self.time - dt).max(0.0),
            End::Far => (self.time + dt).min(self.length),
        }
    }

    /// Chooses where to head from what the player does.
    pub(crate) fn decide(&mut self, presence: Presence, dt: f32) {
        match self.kind {
            Kind::Door if presence.near => {
                self.target = End::Far;
                self.waited = 0.0;
            }
            Kind::Door if self.at() == Some(End::Far) => {
                self.waited += dt;
                if self.waited >= DOOR_HOLD {
                    self.target = End::Near;
                }
            }
            Kind::Door => {}
            Kind::Lift => self.decide_lift(presence, dt),
        }
    }

    fn decide_lift(&mut self, presence: Presence, dt: f32) {
        let Some(here) = self.at() else {
            return;
        };
        if !presence.riding {
            self.armed = true;
            self.waited = 0.0;
            if presence.waiting_at == Some(here.other()) {
                self.target = here.other();
            }
        } else if self.armed {
            self.waited += dt;
            if self.waited >= RIDE_DELAY {
                self.target = here.other();
                self.waited = 0.0;
                self.armed = false;
            }
        }
    }

    /// Tells it that its next step would hit the player: a shutting door
    /// opens again, the lift waits.
    pub(crate) fn blocked(&mut self) {
        if self.kind == Kind::Door && self.target == End::Near {
            self.target = End::Far;
            self.waited = 0.0;
        }
    }

    /// Moves `dt` seconds towards its target, unless `wait`. Returns
    /// whether it started to move from rest.
    pub(crate) fn advance(&mut self, dt: f32, wait: bool) -> bool {
        let resting = self.at();
        if wait {
            return false;
        }
        self.time = self.next_time(dt);
        resting.is_some() && resting != self.at()
    }
}

#[cfg(test)]
mod tests;
