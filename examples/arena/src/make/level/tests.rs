use physics::{Filter, Hit, World};
use runtime::glam::{Mat4, Vec3};
use runtime::scene::{Level, Pose, Value};

use super::layout::LEDGE_TOP;
use super::*;

fn test_level() -> Level {
    Level::new(super::test_level())
}

#[test]
fn the_engine_reads_it_as_a_level() {
    let level = test_level();
    assert_eq!(level.player_start(), Some(START));
    let door = level.model_by_name(DOOR_NAME).unwrap();
    let lift = level.model_by_name(LIFT_NAME).unwrap();
    assert!(door.animation.is_some() && lift.animation.is_some());
    assert_eq!(level.moving_models().count(), 2);
    let crystals: Vec<_> = level.entities.of_class(CRYSTAL_CLASS).collect();
    assert_eq!(crystals.len(), CRYSTALS.len());
    let total: i64 = crystals
        .iter()
        .filter_map(|&id| level.entities.int(id, VALUE_KEY))
        .sum();
    assert_eq!(total, CRYSTALS.iter().map(|(_, v)| v).sum::<i64>());
    let id = crystals[0];
    assert!(matches!(
        level.entities.field(id, VALUE_KEY),
        Some(Value::String(_))
    ));
    assert_eq!(level.scene.placed_lights().len(), layout::LIGHTS.len());
    assert!(
        level
            .scene
            .meshes
            .iter()
            .flat_map(|m| &m.primitives)
            .all(|p| p.indices.iter().all(|&i| (i as usize) < p.positions.len()))
    );
}

#[test]
fn the_player_starts_on_the_floor_and_crystals_float_free() {
    let level = test_level();
    let world = World::from_level(&level).unwrap();
    let all = Filter::default();
    let down = world.ray(START + Vec3::Y, START - Vec3::Y, &all).unwrap();
    assert_eq!(down.hit, Hit::World);
    assert!(down.point.y.abs() < 1e-4);
    let half = Vec3::splat(0.3);
    for (at, _) in CRYSTALS {
        assert!(world.overlaps(at, -half, half, &all).is_empty(), "{at}");
        let below = world.ray(at, at - Vec3::Y * 2.0, &all).unwrap();
        assert!(below.fraction > 0.2, "{at}");
    }
}

#[test]
fn the_lift_rises_to_the_ledge_and_the_door_clears_the_doorway() {
    let level = test_level();
    let mut world = World::from_level(&level).unwrap();
    let scene = &level.scene;
    let mut pose = Pose::rest(scene);
    for m in level.moving_models() {
        let a = &scene.animations[m.animation.unwrap()];
        pose.apply(a, a.end, 1.0);
    }
    let matrices = pose.world_matrices(scene, Mat4::IDENTITY);
    world.place_models(&level, &matrices);
    let all = Filter::default();
    let above = LIFT_AT + Vec3::Y * (LEDGE_TOP + 1.0);
    let top = world.ray(above, LIFT_AT, &all).unwrap();
    assert!(matches!(top.hit, Hit::Model(_)));
    assert!((top.point.y - LEDGE_TOP).abs() < 1e-4);
    // Through the open doorway at head height nothing is in the way.
    let eye = Vec3::Y * 1.6;
    assert!(
        world
            .ray(eye, eye + Vec3::Z * DOOR_AT.z * 1.2, &all)
            .is_none()
    );
}
