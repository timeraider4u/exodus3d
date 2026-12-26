use arena::make::level::layout::{CRYSTALS, LEDGE_TOP, LIFT_AT};

use super::*;
use crate::load::{Assets, committed};

const DT: f32 = 1.0 / 60.0;
const SPEED: f32 = 4.0;

/// Walks towards `to` (only x and z count) for at most `seconds`, then
/// stands still for `rest` seconds. Returns every mover that started.
fn walk_to(round: &mut Round, level: &Level, to: Vec3, seconds: f32, rest: f32) -> Vec<usize> {
    let mut started = Vec::new();
    for i in 0..((seconds + rest) / DT) as usize {
        let p = round.walker.position;
        let left = Vec3::new(to.x - p.x, 0.0, to.z - p.z);
        let walk = if i as f32 * DT < seconds && left.length() > 0.1 {
            left.normalize() * SPEED
        } else {
            Vec3::ZERO
        };
        started.extend(round.step(level, walk, DT).started);
    }
    started
}

fn kind_of(round: &Round, index: usize) -> Kind {
    round.mover(index).unwrap().0
}

#[test]
fn the_door_opens_and_the_lift_carries_the_player_to_the_ledge() {
    let Assets { level, crystal, .. } = committed();
    let mut round = Round::new(&level, &crystal).unwrap();
    assert_eq!(round.mover_count(), 2);
    // Over the dais (picking up its crystal) and through the door.
    let started = walk_to(&mut round, &level, Vec3::new(0.0, 0.0, -12.0), 8.0, 0.0);
    assert!(started.iter().any(|&i| kind_of(&round, i) == Kind::Door));
    assert!(
        round.walker.position.z < -11.5,
        "{:?}",
        round.walker.position
    );
    assert_eq!(round.crystals.score, 1);
    // Onto the lift, which rises after a moment.
    let started = walk_to(&mut round, &level, LIFT_AT, 2.0, 4.0);
    assert!(started.iter().any(|&i| kind_of(&round, i) == Kind::Lift));
    let p = round.walker.position;
    assert!((p.y - LEDGE_TOP).abs() < 0.05, "{p:?}");
    // Off the lift onto the ledge, to a crystal worth 5.
    walk_to(&mut round, &level, Vec3::new(-4.0, 0.0, -19.0), 3.0, 0.0);
    assert_eq!(round.crystals.score, 6);
    // Back onto the lift, and it takes the player down again.
    walk_to(&mut round, &level, LIFT_AT, 3.0, 4.0);
    assert!(round.walker.position.y < 0.3, "{:?}", round.walker.position);
}

#[test]
fn the_lift_comes_up_when_called_from_the_ledge() {
    let Assets { level, crystal, .. } = committed();
    let mut round = Round::new(&level, &crystal).unwrap();
    let ledge = Vec3::new(0.0, LEDGE_TOP, -17.0);
    round.walker.position = ledge;
    let started = walk_to(&mut round, &level, ledge, 0.0, 3.0);
    assert_eq!(started.len(), 1);
    let (kind, middle) = round.mover(started[0]).unwrap();
    assert_eq!(kind, Kind::Lift);
    assert!(middle.y > LEDGE_TOP - 0.2, "{middle:?}");
}

#[test]
fn the_round_ends_when_every_crystal_is_found() {
    let Assets { level, crystal, .. } = committed();
    let mut round = Round::new(&level, &crystal).unwrap();
    let mut finished = 0;
    for (at, _) in CRYSTALS {
        round.walker.position = at - Vec3::Y * 0.5;
        round.walker.velocity = Vec3::ZERO;
        let events = round.step(&level, Vec3::ZERO, DT);
        assert_eq!(events.picked, 1, "{at}");
        finished += usize::from(events.finished);
    }
    assert_eq!(finished, 1);
    assert!(round.finished.is_some());
    let time = round.elapsed;
    round.step(&level, Vec3::ZERO, DT);
    assert!((round.elapsed - time).abs() < f32::EPSILON);
}
