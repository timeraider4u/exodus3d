//! Box sweeps, rays, models and actors on small built levels.

mod support;

use physics::glam::{Mat4, Quat, Vec3};
use physics::{ActorId, Filter, Hit, World};
use scene::ModelId;
use support::{LevelBuilder, floor, v};

const LO: Vec3 = Vec3::new(-0.5, 0.0, -0.5);
const HI: Vec3 = Vec3::new(0.5, 2.0, 0.5);

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// A floor, and a door (model 1) 0.2 m thick standing across x = 3.
fn door_level() -> World {
    let level = LevelBuilder::default()
        .world(&[floor()])
        .model(1, v(3.0, 0.0, 0.0), v(-0.1, 0.0, -2.0), v(0.1, 3.0, 2.0))
        .build();
    World::from_level(&level).unwrap()
}

#[test]
fn an_empty_world_has_nothing_to_hit() {
    let world = World::default();
    assert!(
        world
            .ray(v(0.0, 1.0, 0.0), v(0.0, -1.0, 0.0), &Filter::default())
            .is_none()
    );
    assert!(
        world
            .sweep_box(Vec3::ZERO, Vec3::X, LO, HI, &Filter::default())
            .is_none()
    );
    assert_eq!(world.models().count(), 0);
    assert!(format!("{world:?}").contains("World"));
}

#[test]
fn rays_report_point_plane_and_fraction() {
    let world = door_level();
    let hit = world
        .ray(v(0.0, 4.0, 0.0), v(0.0, -4.0, 0.0), &Filter::default())
        .unwrap();
    assert!(close(hit.fraction, 0.5));
    assert_eq!(hit.hit, Hit::World);
    assert!(hit.normal.abs_diff_eq(Vec3::Y, 1e-4));
    assert!(close(hit.distance, 0.0) && close(hit.point.y, 0.0));
    assert!(!hit.started_inside);
    // From below, the floor's underside faces down.
    let under = world
        .ray(v(0.0, -4.0, 0.0), v(0.0, -0.5, 0.0), &Filter::default())
        .unwrap();
    assert!(under.normal.abs_diff_eq(Vec3::NEG_Y, 1e-4));
    assert!(close(under.distance, 1.0));
    // Zero length and a free segment.
    assert!(
        world
            .ray(Vec3::ONE, Vec3::ONE, &Filter::default())
            .is_none()
    );
    assert!(
        world
            .ray(v(0.0, 1.0, 0.0), v(1.0, 1.0, 0.0), &Filter::default())
            .is_none()
    );
}

#[test]
fn box_sweeps_stop_at_the_first_contact() {
    let world = door_level();
    let hit = world
        .sweep_box(
            v(0.0, 1.0, 0.0),
            v(0.0, -1.0, 0.0),
            LO,
            HI,
            &Filter::default(),
        )
        .unwrap();
    assert!(close(hit.fraction, 0.5), "{hit:?}");
    assert!(hit.normal.abs_diff_eq(Vec3::Y, 1e-3));
    assert_eq!(hit.hit, Hit::World);
    // Into the door, whose near face is at x = 2.9; the box reaches 0.5.
    let door = world
        .sweep_box(
            v(0.0, 0.5, 0.0),
            v(4.8, 0.5, 0.0),
            LO,
            HI,
            &Filter::default(),
        )
        .unwrap();
    assert_eq!(door.hit, Hit::Model(ModelId(1)));
    assert!(close(door.fraction, 0.5), "{door:?}");
    assert!(door.normal.abs_diff_eq(Vec3::NEG_X, 1e-3));
    assert!(close(door.point.x, 2.9));
    // A zero-size box is a ray.
    let ray = world
        .sweep_box(
            v(0.0, 0.5, 0.0),
            v(4.8, 0.5, 0.0),
            Vec3::ZERO,
            Vec3::ZERO,
            &Filter::default(),
        )
        .unwrap();
    assert!(close(ray.fraction, 2.9 / 4.8));
}

#[test]
fn moved_models_collide_where_they_are() {
    let mut world = door_level();
    let filter = Filter::default();
    let through = (v(0.0, 0.5, 0.0), v(6.0, 0.5, 0.0));
    assert!(
        world
            .sweep_box(through.0, through.1, LO, HI, &filter)
            .is_some()
    );
    // Swing the door open by a quarter turn about its origin.
    let open = Mat4::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        v(3.0, 0.0, 0.0),
    );
    assert!(world.set_model_transform(ModelId(1), open));
    assert!(
        world
            .model_transform(ModelId(1))
            .unwrap()
            .abs_diff_eq(open, 1e-5)
    );
    // Now it lies along x from 1 to 5 at z = 0: a sweep at z = 3 passes.
    assert!(
        world
            .sweep_box(v(0.0, 0.5, 3.0), v(6.0, 0.5, 3.0), LO, HI, &filter)
            .is_none()
    );
    let along = world
        .sweep_box(v(3.0, 0.5, 3.0), v(3.0, 0.5, -3.0), LO, HI, &filter)
        .unwrap();
    assert_eq!(along.hit, Hit::Model(ModelId(1)));
    // Ignoring models passes through it.
    let ignore = Filter {
        ignore_models: true,
        ..Filter::default()
    };
    assert!(
        world
            .sweep_box(v(3.0, 0.5, 3.0), v(3.0, 0.5, -3.0), LO, HI, &ignore)
            .is_none()
    );
    assert!(!world.set_model_transform(ModelId(9), open));
    assert_eq!(world.models().collect::<Vec<_>>(), vec![ModelId(1)]);
}

#[test]
fn points_ride_with_their_model() {
    let mut world = door_level();
    let up = Mat4::from_translation(v(3.0, 1.0, 0.0));
    world.set_model_transform(ModelId(1), up);
    let carried = world.carry(ModelId(1), v(3.0, 3.0, 0.0));
    assert!(carried.abs_diff_eq(v(3.0, 4.0, 0.0), 1e-5));
    assert_eq!(world.carry(ModelId(5), Vec3::ONE), Vec3::ONE);
    // Placing from a pose's world matrices.
    let level = LevelBuilder::default()
        .world(&[floor()])
        .model(1, v(3.0, 0.0, 0.0), v(-0.1, 0.0, -2.0), v(0.1, 3.0, 2.0))
        .build();
    let mut matrices = level.scene.world_matrices();
    matrices[1] = Mat4::from_translation(v(3.0, 2.0, 0.0));
    world.place_models(&level, &matrices);
    assert!(
        world
            .carry(ModelId(1), Vec3::ZERO)
            .abs_diff_eq(v(0.0, 1.0, 0.0), 1e-5)
    );
}

#[test]
fn actors_are_hit_and_filtered() {
    let mut world = door_level();
    let a = world.add_actor(v(1.5, 0.0, 0.0), LO, HI);
    let b = world.add_actor(v(1.5, 0.0, 5.0), LO, HI);
    assert_ne!(a, b);
    let ray = |w: &World, x: f32, f: &Filter<'_>| w.ray(v(x, 3.0, 0.0), v(x, -3.0, 0.0), f);
    assert_eq!(
        ray(&world, 1.5, &Filter::default()).unwrap().hit,
        Hit::Actor(a)
    );
    assert_eq!(
        ray(&world, 1.5, &Filter::skipping(a)).unwrap().hit,
        Hit::World
    );
    let none = Filter {
        ignore_actors: true,
        ..Filter::default()
    };
    assert_eq!(ray(&world, 1.5, &none).unwrap().hit, Hit::World);
    let only_b = |id: ActorId| id == b;
    let test = Filter {
        actor_test: Some(&only_b),
        ..Filter::default()
    };
    assert_eq!(ray(&world, 1.5, &test).unwrap().hit, Hit::World);
    // A ray starting inside an actor's box hits it at once.
    let inside = world
        .ray(v(1.5, 1.0, 0.0), v(1.5, 5.0, 0.0), &Filter::default())
        .unwrap();
    assert!(inside.started_inside && inside.fraction == 0.0);
    // Moving and removing.
    assert!(world.set_actor_position(a, v(-5.0, 0.0, 0.0)));
    assert_eq!(world.actor(a).unwrap().0, v(-5.0, 0.0, 0.0));
    assert_eq!(
        ray(&world, 1.5, &Filter::default()).unwrap().hit,
        Hit::World
    );
    assert_eq!(
        ray(&world, -5.0, &Filter::default()).unwrap().hit,
        Hit::Actor(a)
    );
    assert!(world.remove_actor(a));
    assert!(!world.remove_actor(a));
    assert!(!world.set_actor_position(a, Vec3::ZERO));
    assert!(world.actor(a).is_none());
    assert_eq!(
        ray(&world, -5.0, &Filter::default()).unwrap().hit,
        Hit::World
    );
}

#[test]
fn overlaps_list_what_a_box_touches() {
    let mut world = door_level();
    let a = world.add_actor(v(2.5, 0.0, 0.0), LO, HI);
    let hits = world.overlaps(v(2.6, 0.1, 0.0), LO, HI, &Filter::default());
    assert!(hits.contains(&Hit::Actor(a)) && hits.contains(&Hit::Model(ModelId(1))));
    assert!(
        world
            .overlaps(v(-5.0, 0.5, 0.0), LO, HI, &Filter::default())
            .is_empty()
    );
}

#[test]
fn actors_that_are_not_solid_are_only_overlapped() {
    let mut world = door_level();
    let a = world.add_actor(v(4.0, 0.0, 0.0), LO, HI);
    assert_eq!(world.actor_solid(a), Some(true));
    assert!(world.set_actor_solid(a, false));
    assert_eq!(world.actor_solid(a), Some(false));
    let down = world.ray(v(4.0, 3.0, 0.0), v(4.0, -3.0, 0.0), &Filter::default());
    assert_eq!(down.unwrap().hit, Hit::World);
    let sweep = world.sweep_box(
        v(6.0, 0.5, 0.0),
        v(4.0, 0.5, 0.0),
        LO,
        HI,
        &Filter::default(),
    );
    assert!(sweep.is_none());
    let pushed = Mat4::from_translation(v(4.0, 0.0, 0.0));
    assert!(world.model_blockers(ModelId(1), pushed).is_empty());
    let hits = world.overlaps(v(4.0, 0.5, 0.0), LO, HI, &Filter::default());
    assert_eq!(hits, vec![Hit::Actor(a)]);
    // Solid again, it blocks again.
    assert!(world.set_actor_solid(a, true));
    assert_eq!(world.model_blockers(ModelId(1), pushed), vec![a]);
    assert!(world.remove_actor(a));
    assert!(!world.set_actor_solid(a, false));
    assert_eq!(world.actor_solid(a), None);
}

#[test]
fn models_report_the_actors_they_would_hit() {
    let mut world = door_level();
    let a = world.add_actor(v(4.0, 0.0, 0.0), LO, HI);
    let shut = Mat4::from_translation(v(3.0, 0.0, 0.0));
    assert!(world.model_blockers(ModelId(1), shut).is_empty());
    let pushed = Mat4::from_translation(v(4.0, 0.0, 0.0));
    assert_eq!(world.model_blockers(ModelId(1), pushed), vec![a]);
    assert!(world.model_blockers(ModelId(7), pushed).is_empty());
}

#[test]
fn levels_sort_meshes_into_world_and_models() {
    let level = LevelBuilder::default()
        .world(&[floor()])
        .model(2, v(0.0, 0.0, 5.0), v(-1.0, 0.0, -0.1), v(1.0, 2.0, 0.1))
        .child(v(0.0, 2.0, 0.0), v(-1.0, 0.0, -0.1), v(1.0, 1.0, 0.1))
        .hidden(v(-1.0, 0.0, -1.0), v(1.0, 5.0, 1.0))
        .build();
    let mut world = World::from_level(&level).unwrap();
    // The hidden box at the origin does not block.
    assert!(
        world
            .sweep_box(
                v(0.0, 0.5, -3.0),
                v(0.0, 0.5, 8.0),
                LO,
                HI,
                &Filter::default()
            )
            .is_some_and(|c| c.hit == Hit::Model(ModelId(2)))
    );
    // The child's box moves with model 2.
    let high = world
        .ray(v(0.0, 2.5, 0.0), v(0.0, 2.5, 10.0), &Filter::default())
        .unwrap();
    assert_eq!(high.hit, Hit::Model(ModelId(2)));
    world.set_model_transform(ModelId(2), Mat4::from_translation(v(5.0, 0.0, 5.0)));
    assert!(
        world
            .ray(v(0.0, 2.5, 0.0), v(0.0, 2.5, 10.0), &Filter::default())
            .is_none()
    );
    assert!(
        world
            .ray(v(5.0, 2.5, 0.0), v(5.0, 2.5, 10.0), &Filter::default())
            .is_some()
    );
}

#[test]
fn models_without_triangles_can_still_be_placed_and_ridden() {
    let level = LevelBuilder::default()
        .world(&[floor()])
        .bare_model(3, v(1.0, 0.0, 0.0))
        .build();
    let mut world = World::from_level(&level).unwrap();
    assert_eq!(world.models().collect::<Vec<_>>(), vec![ModelId(3)]);
    assert!(world.set_model_transform(ModelId(3), Mat4::from_translation(v(1.0, 1.0, 0.0))));
    assert!(
        world
            .carry(ModelId(3), Vec3::ZERO)
            .abs_diff_eq(v(0.0, 1.0, 0.0), 1e-5)
    );
    assert!(world.model_blockers(ModelId(3), Mat4::IDENTITY).is_empty());
}
