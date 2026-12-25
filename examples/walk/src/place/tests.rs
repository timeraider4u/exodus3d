use std::f32::consts::FRAC_PI_2;

use runtime::scene::{
    Animation, Channel, Interpolation, Keys, Mesh, Node, Primitive, Track, Transform,
};
use serde_json::{Value, json};

use super::*;

/// A closed box from `lo` to `hi`, as 12 triangles.
fn cuboid(lo: Vec3, hi: Vec3) -> Primitive {
    let positions: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            ]
        })
        .collect();
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    Primitive {
        normals: vec![[0.0, 1.0, 0.0]; 8],
        uvs: vec![[0.0; 2]; 8],
        positions,
        indices: quads
            .iter()
            .flat_map(|[a, b, c, d]| [*a, *b, *c, *a, *c, *d])
            .collect(),
        min: lo,
        max: hi,
        ..Primitive::default()
    }
}

/// Adds a root node and returns its index.
fn node(scene: &mut Scene, at: Vec3, parts: Vec<Primitive>, extras: Option<Value>) -> usize {
    let mesh = (!parts.is_empty()).then(|| {
        scene.meshes.push(Mesh {
            name: None,
            primitives: parts,
        });
        scene.meshes.len() - 1
    });
    scene.nodes.push(Node {
        name: None,
        transform: Transform::from_translation(at),
        parent: None,
        children: Vec::new(),
        mesh,
        skin: None,
        light: None,
        extras,
    });
    scene.roots.push(scene.nodes.len() - 1);
    scene.nodes.len() - 1
}

fn entity(class: &str, pairs: &[(&str, &str)]) -> Option<Value> {
    Some(json!({ "classname": class, "pairs": pairs }))
}

#[test]
fn the_start_is_the_first_player_start_in_metres() {
    let mut scene = Scene {
        extras: Some(json!({ "metres_per_unit": 0.5 })),
        ..Scene::default()
    };
    node(
        &mut scene,
        Vec3::ZERO,
        Vec::new(),
        entity("DeathMatchStart", &[("Origin", "8 8 8")]),
    );
    node(
        &mut scene,
        Vec3::ZERO,
        Vec::new(),
        entity("PlayerStart", &[("Origin", "2 4 6")]),
    );
    assert_eq!(
        start_point(&Level::new(scene.clone())),
        Some(Vec3::new(1.0, 2.0, 3.0))
    );

    // Without a player start, a deathmatch start; without an origin, the
    // entity's node.
    scene.nodes.remove(1);
    scene.roots.pop();
    assert_eq!(
        start_point(&Level::new(scene.clone())),
        Some(Vec3::splat(4.0))
    );
    scene.nodes[0].transform = Transform::from_translation(Vec3::new(1.0, 0.0, 0.0));
    scene.nodes[0].extras = entity("DeathMatchStart", &[]);
    assert_eq!(start_point(&Level::new(scene)), Some(Vec3::X));
    assert_eq!(start_point(&Level::new(Scene::default())), None);
}

#[test]
fn lifts_are_the_models_moving_platforms_name() {
    let mut scene = Scene::default();
    let model = |n: u32, name: &str| Some(json!({ "model": n, "entity": [["%name%", name]] }));
    node(&mut scene, Vec3::ZERO, Vec::new(), model(1, "Lift"));
    node(&mut scene, Vec3::ZERO, Vec::new(), model(2, "Gate"));
    node(&mut scene, Vec3::ZERO, Vec::new(), model(3, "Other"));
    node(
        &mut scene,
        Vec3::ZERO,
        Vec::new(),
        entity("MovingPlat", &[("Model", "Lift")]),
    );
    node(
        &mut scene,
        Vec3::ZERO,
        Vec::new(),
        entity("Door", &[("Model", "Gate")]),
    );
    node(
        &mut scene,
        Vec3::ZERO,
        Vec::new(),
        entity("Door", &[("Model", "Missing")]),
    );
    let triggers = model_triggers(&Level::new(scene));
    assert_eq!(
        triggers,
        [(ModelId(1), Trigger::StandOn), (ModelId(2), Trigger::Near)]
    );
}

#[test]
fn a_model_box_covers_all_its_parts_where_it_stands() {
    let mut scene = Scene::default();
    let parts = vec![
        cuboid(Vec3::ZERO, Vec3::ONE),
        cuboid(Vec3::new(-1.0, 2.0, 0.0), Vec3::new(0.0, 3.0, 0.5)),
    ];
    let at = Vec3::new(10.0, 0.0, 0.0);
    let n = node(&mut scene, at, parts, None);
    let bare = node(&mut scene, Vec3::ZERO, Vec::new(), None);
    let matrix = Mat4::from_translation(at);
    assert_eq!(
        model_bounds(&scene, n, &matrix),
        Some((Vec3::new(9.0, 0.0, 0.0), Vec3::new(11.0, 3.0, 1.0)))
    );
    assert_eq!(model_bounds(&scene, bare, &matrix), None);
    assert_eq!(model_bounds(&scene, 99, &matrix), None);
}

#[test]
fn the_peak_is_where_the_model_is_furthest_from_rest() {
    let mut scene = Scene::default();
    let n = node(
        &mut scene,
        Vec3::ZERO,
        vec![cuboid(Vec3::ZERO, Vec3::ONE)],
        None,
    );
    // Up 2 m by 1.5 s, then back down by 2 s.
    scene.animations.push(Animation {
        name: None,
        channels: vec![Channel {
            node: n,
            keys: Keys::Translation(Track {
                times: vec![0.0, 1.5, 2.0],
                values: vec![Vec3::ZERO, Vec3::Y * 2.0, Vec3::ZERO],
                interpolation: Interpolation::Linear,
            }),
        }],
        start: 0.0,
        end: 2.0,
        extras: None,
    });
    let peak = peak_time(&scene, n, 0, Vec3::ZERO, Vec3::ONE);
    assert!((peak - 1.5).abs() < 1.0 / 30.0, "{peak}");
    assert_eq!(peak_time(&scene, n, 7, Vec3::ZERO, Vec3::ONE), 0.0);
}

#[test]
fn the_actor_stands_in_the_most_open_direction() {
    // A floor, walls 1.5 m away ahead (−z), right (+x) and behind (+z),
    // and open to the left (−x).
    let mut scene = Scene::default();
    let walls = vec![
        cuboid(Vec3::new(-20.0, -1.0, -20.0), Vec3::new(20.0, 0.0, 20.0)),
        cuboid(Vec3::new(-5.0, 0.0, -2.0), Vec3::new(5.0, 3.0, -1.5)),
        cuboid(Vec3::new(1.5, 0.0, -5.0), Vec3::new(2.0, 3.0, 5.0)),
        cuboid(Vec3::new(-5.0, 0.0, 1.5), Vec3::new(5.0, 3.0, 2.0)),
    ];
    node(&mut scene, Vec3::ZERO, walls, None);
    let world = World::from_level(&Level::new(scene)).unwrap();
    let (at, yaw) = open_spot(&world, Vec3::ZERO);
    assert!((yaw - FRAC_PI_2).abs() < 1e-6, "{yaw}");
    // Nothing within the 4 m probe, so the full 3 m.
    assert!(at.abs_diff_eq(Vec3::new(-3.0, 0.0, 0.0), 1e-4), "{at}");
}
