//! The walking character on small built levels.

mod support;

use physics::glam::{Mat4, Vec3};
use physics::{Filter, Hit, Walker, WalkerSettings, World};
use scene::ModelId;
use support::{LevelBuilder, floor, v};

const DT: f32 = 1.0 / 60.0;

fn run(walker: &mut Walker, world: &mut World, walk: Vec3, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        walker.update(world, walk, DT);
    }
}

fn world(boxes: &[(Vec3, Vec3)]) -> World {
    let mut all = vec![floor()];
    all.extend_from_slice(boxes);
    World::from_level(&LevelBuilder::default().world(&all).build()).unwrap()
}

#[test]
fn falls_and_lands_on_the_floor() {
    let mut w = world(&[]);
    let mut walker = Walker::new(WalkerSettings::default(), v(0.0, 2.0, 0.0));
    assert!(!walker.on_ground());
    run(&mut walker, &mut w, Vec3::ZERO, 1.5);
    assert!(walker.on_ground());
    assert_eq!(walker.ground().unwrap().hit, Hit::World);
    assert!(
        walker.position.y >= 0.0 && walker.position.y < 0.01,
        "{:?}",
        walker.position
    );
    assert_eq!(walker.velocity.y, 0.0);
}

#[test]
fn walks_and_slides_along_walls() {
    // A wall across x = 2.
    let mut w = world(&[(v(2.0, 0.0, -10.0), v(2.5, 3.0, 10.0))]);
    let mut walker = Walker::new(WalkerSettings::default(), v(0.0, 0.0, 0.0));
    run(&mut walker, &mut w, Vec3::ZERO, 0.1);
    // Diagonally into the wall: it stops at the wall and keeps going in z.
    run(&mut walker, &mut w, v(3.0, 0.0, 3.0), 2.0);
    let p = walker.position;
    assert!(p.x < 1.7 && p.x > 1.69, "{p:?}");
    assert!(p.z > 5.5, "{p:?}");
    assert!(walker.on_ground());
}

#[test]
fn stops_in_a_corner() {
    let mut w = world(&[
        (v(2.0, 0.0, -10.0), v(2.5, 3.0, 10.0)),
        (v(-10.0, 0.0, 2.0), v(10.0, 3.0, 2.5)),
    ]);
    let mut walker = Walker::new(WalkerSettings::default(), Vec3::ZERO);
    run(&mut walker, &mut w, v(3.0, 0.0, 3.0), 2.0);
    let p = walker.position;
    assert!(p.x < 1.7 && p.z < 1.7 && p.x > 1.69 && p.z > 1.69, "{p:?}");
}

#[test]
fn climbs_low_steps_but_not_high_ones() {
    // A 0.3 m step at x = 2, and a 0.6 m ledge at z = 2.
    let mut w = world(&[
        (v(2.0, 0.0, -1.0), v(6.0, 0.3, 1.0)),
        (v(-1.0, 0.0, 2.0), v(1.0, 0.6, 6.0)),
    ]);
    let mut walker = Walker::new(WalkerSettings::default(), Vec3::ZERO);
    run(&mut walker, &mut w, v(2.0, 0.0, 0.0), 2.0);
    assert!(walker.position.x > 3.5, "{:?}", walker.position);
    assert!(
        (walker.position.y - 0.3).abs() < 0.01,
        "{:?}",
        walker.position
    );
    // Back down off the step, staying on the floor.
    run(&mut walker, &mut w, v(-2.0, 0.0, 0.0), 2.0);
    assert!(
        walker.position.x < 1.0 && walker.position.y < 0.01,
        "{:?}",
        walker.position
    );
    assert!(walker.on_ground());
    let mut walker = Walker::new(WalkerSettings::default(), Vec3::ZERO);
    run(&mut walker, &mut w, v(0.0, 0.0, 2.0), 2.0);
    assert!(
        walker.position.z < 1.71 && walker.position.y < 0.01,
        "{:?}",
        walker.position
    );
}

#[test]
fn walks_up_gentle_slopes_but_not_steep_ones() {
    // 30° along z = 0, 60° along z = 5; both rise along +x from x = 1.
    let rise30 = 3.0 * 30f32.to_radians().tan();
    let rise60 = 1.0 * 60f32.to_radians().tan();
    let level = LevelBuilder::default()
        .ramps(&[
            (v(1.0, 0.0, -1.0), v(4.0, rise30, 1.0)),
            (v(1.0, 0.0, 4.0), v(2.0, rise60, 6.0)),
        ])
        .build();
    let mut w = World::from_level(&level).unwrap();
    let mut walker = Walker::new(WalkerSettings::default(), v(0.0, 0.0, 0.0));
    run(&mut walker, &mut w, v(2.0, 0.0, 0.0), 1.2);
    let p = walker.position;
    assert!(p.x > 2.0 && p.x < 4.0, "{p:?}");
    let on_slope = (p.x + 0.3 - 1.0) * 30f32.to_radians().tan();
    assert!((p.y - on_slope).abs() < 0.02, "{p:?} vs {on_slope}");
    assert!(walker.on_ground());
    let mut walker = Walker::new(WalkerSettings::default(), v(0.0, 0.0, 5.0));
    run(&mut walker, &mut w, v(2.0, 0.0, 0.0), 2.0);
    let p = walker.position;
    assert!(p.x < 0.8 && p.y < 0.45, "{p:?}");
}

#[test]
fn jumps_and_bumps_its_head() {
    // A ceiling at 2.5 m.
    let mut w = world(&[(v(-10.0, 2.5, -10.0), v(10.0, 3.0, 10.0))]);
    let mut walker = Walker::new(WalkerSettings::default(), Vec3::ZERO);
    run(&mut walker, &mut w, Vec3::ZERO, 0.1);
    assert!(walker.jump(5.0));
    assert!(!walker.jump(5.0));
    let mut top: f32 = 0.0;
    for _ in 0..120 {
        walker.update(&mut w, Vec3::ZERO, DT);
        top = top.max(walker.position.y);
    }
    assert!(top > 0.7 && top < 0.81, "{top}");
    assert!(walker.on_ground());
}

#[test]
fn rides_a_lift() {
    // A lift platform (model 1) at x = 0; the walker stands on it.
    let level = LevelBuilder::default()
        .world(&[floor()])
        .model(1, v(0.0, 0.0, 0.0), v(-1.0, 0.0, -1.0), v(1.0, 0.2, 1.0))
        .build();
    let mut w = World::from_level(&level).unwrap();
    let mut walker = Walker::in_world(&mut w, WalkerSettings::default(), v(0.0, 0.3, 0.0));
    run(&mut walker, &mut w, Vec3::ZERO, 0.5);
    assert_eq!(walker.ground().unwrap().hit, Hit::Model(ModelId(1)));
    for step in 1..=120 {
        let height = step as f32 * DT; // up 1 m per second
        w.set_model_transform(ModelId(1), Mat4::from_translation(v(0.0, height, 0.0)));
        walker.update(&mut w, Vec3::ZERO, DT);
    }
    assert!(
        (walker.position.y - 2.2).abs() < 0.02,
        "{:?}",
        walker.position
    );
    // Its actor box follows it, and its own moves pass through it.
    let actor = walker.actor().unwrap();
    assert_eq!(w.actor(actor).unwrap().0, walker.position);
    // Down again.
    for step in (0..120).rev() {
        let height = step as f32 * DT;
        w.set_model_transform(ModelId(1), Mat4::from_translation(v(0.0, height, 0.0)));
        walker.update(&mut w, Vec3::ZERO, DT);
    }
    assert!(
        (walker.position.y - 0.2).abs() < 0.02,
        "{:?}",
        walker.position
    );
    assert!(walker.on_ground());
}

#[test]
fn is_stopped_by_another_actor() {
    let mut w = world(&[]);
    let s = WalkerSettings::default();
    // A person-sized actor 2 m ahead, as the level walker places one.
    w.add_actor(v(2.0, 0.0, 0.0), s.min, s.max);
    let mut walker = Walker::in_world(&mut w, s, Vec3::ZERO);
    run(&mut walker, &mut w, v(3.0, 0.0, 0.0), 2.0);
    // The two 0.6 m boxes meet at x = 1.4.
    let p = walker.position;
    assert!(p.x < 1.4 && p.x > 1.39, "{p:?}");
}

#[test]
fn walks_through_actors_that_are_not_solid() {
    let mut w = world(&[]);
    let s = WalkerSettings::default();
    // A pickup 2 m ahead: the walker passes through and the contents
    // query still finds it.
    let pickup = w.add_actor(v(2.0, 0.0, 0.0), s.min, s.max);
    w.set_actor_solid(pickup, false);
    let mut walker = Walker::in_world(&mut w, s, Vec3::ZERO);
    run(&mut walker, &mut w, v(3.0, 0.0, 0.0), 2.0);
    assert!(walker.position.x > 5.9, "{:?}", walker.position);
    let me = walker.actor().map(Filter::skipping).unwrap_or_default();
    let hits = w.overlaps(v(2.0, 0.0, 0.0), s.min, s.max, &me);
    assert!(hits.contains(&Hit::Actor(pickup)), "{hits:?}");
}
