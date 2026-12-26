use super::*;

const DT: f32 = 0.1;

/// Runs `steps` steps with the same presence; returns how many started.
fn run(m: &mut Mover, presence: Presence, steps: usize) -> usize {
    (0..steps)
        .filter(|_| {
            m.decide(presence, DT);
            m.advance(DT, false)
        })
        .count()
}

const NEAR: Presence = Presence {
    near: true,
    riding: false,
    waiting_at: None,
};
const AWAY: Presence = Presence {
    near: false,
    riding: false,
    waiting_at: None,
};
const RIDING: Presence = Presence {
    near: false,
    riding: true,
    waiting_at: None,
};

#[test]
fn a_door_opens_waits_and_shuts() {
    let mut door = Mover::new(Kind::Door, 1.0);
    assert_eq!(door.at(), Some(End::Near));
    assert_eq!(run(&mut door, NEAR, 12), 1);
    assert_eq!(door.at(), Some(End::Far));
    // It holds while the player has only just left ...
    run(&mut door, AWAY, 15);
    assert_eq!(door.at(), Some(End::Far));
    // ... and shuts after the hold time.
    run(&mut door, AWAY, 20);
    assert_eq!(door.at(), Some(End::Near));
}

#[test]
fn a_shutting_door_that_would_hit_the_player_opens_again() {
    let mut door = Mover::new(Kind::Door, 1.0);
    run(&mut door, NEAR, 12);
    run(&mut door, AWAY, 25);
    assert_eq!((door.at(), door.target()), (None, End::Near));
    door.blocked();
    assert_eq!(door.target(), End::Far);
    assert!(door.next_time(DT) > door.time());
}

#[test]
fn the_lift_rides_up_and_down_with_a_step_off_between() {
    let mut lift = Mover::new(Kind::Lift, 1.0);
    // Standing on it: it waits the ride delay, then rises.
    assert_eq!(run(&mut lift, RIDING, 5), 0);
    assert_eq!(run(&mut lift, RIDING, 16), 1);
    assert_eq!(lift.at(), Some(End::Far));
    // Still standing on it at the top, it stays there ...
    run(&mut lift, RIDING, 20);
    assert_eq!(lift.at(), Some(End::Far));
    // ... until the player steps off and on again.
    run(&mut lift, AWAY, 1);
    run(&mut lift, RIDING, 20);
    assert_eq!(lift.at(), Some(End::Near));
}

#[test]
fn the_lift_comes_when_called_and_waits_when_blocked() {
    let mut lift = Mover::new(Kind::Lift, 1.0);
    let at_top = Presence {
        waiting_at: Some(End::Far),
        ..AWAY
    };
    // Calls from the end where it already is do nothing.
    let at_bottom = Presence {
        waiting_at: Some(End::Near),
        ..AWAY
    };
    run(&mut lift, at_bottom, 5);
    assert_eq!(lift.at(), Some(End::Near));
    lift.decide(at_top, DT);
    assert!(!lift.advance(DT, true));
    assert_eq!(lift.at(), Some(End::Near));
    assert!(lift.advance(DT, false));
    run(&mut lift, AWAY, 12);
    assert_eq!(lift.at(), Some(End::Far));
    // A blocked lift is not turned back.
    lift.decide(at_bottom, DT);
    lift.blocked();
    assert_eq!(lift.target(), End::Near);
}
