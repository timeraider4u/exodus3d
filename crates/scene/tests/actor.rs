//! A small skinned actor laid out as `migrate actors` writes one.

mod support;

use glam::{Mat4, Vec3};
use scene::{Pose, Scene};
use serde_json::json;
use support::Glb;

fn actor_glb() -> Vec<u8> {
    let mut glb = Glb::default();
    let positions = glb.floats("VEC3", &[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0]);
    let joints = glb.shorts("VEC4", &[0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
    let weights = glb.floats(
        "VEC4",
        &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
    );
    #[rustfmt::skip]
    let inverse = glb.floats("MAT4", &[
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 1.0,
    ]);
    let times = glb.floats("SCALAR", &[0.0, 1.0]);
    // The upper bone turns a quarter turn about Z.
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let turns = glb.floats("VEC4", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, s, s]);
    glb.finish(json!({
        "meshes": [{ "name": "body", "primitives": [{
            "attributes": { "POSITION": positions, "JOINTS_0": joints, "WEIGHTS_0": weights },
        }] }],
        "skins": [{ "joints": [0, 1], "inverseBindMatrices": inverse, "skeleton": 0 }],
        "animations": [{
            "name": "Run", "extras": { "looped": true, "motion": 0, "events": [] },
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "rotation" } }],
            "samplers": [{ "input": times, "output": turns, "interpolation": "LINEAR" }],
        }],
        "nodes": [
            { "name": "hip", "children": [1] },
            { "name": "chest", "translation": [0.0, 1.0, 0.0] },
            { "name": "body", "mesh": 0, "skin": 0 }
        ],
        "scenes": [{ "nodes": [2, 0] }]
    }))
}

#[test]
fn skin_and_motion() {
    let scene = Scene::from_glb(&actor_glb()).unwrap();
    let primitive = &scene.meshes[0].primitives[0];
    assert!(primitive.is_skinned());
    assert_eq!(primitive.indices, [0, 1, 2]); // made up for an unindexed mesh
    assert_eq!(primitive.normals[0], [0.0, 1.0, 0.0]); // a line: no face normal
    assert_eq!(scene.nodes[2].skin, Some(0));

    let run = scene.animation_by_name("run").unwrap(); // case ignored
    let animation = &scene.animations[run];
    assert!(animation.looped());
    assert_eq!(scene.animation_by_name("Walk"), None);

    let mut pose = Pose::rest(&scene);
    let time = animation.wrap_time(3.0, true); // three whole loops: back to the start
    pose.apply(animation, time, 1.0);
    let root = Mat4::from_translation(Vec3::X * 10.0);
    let world = pose.world_matrices(&scene, root);
    assert_eq!(
        world[1].transform_point3(Vec3::ZERO),
        Vec3::new(10.0, 1.0, 0.0)
    );

    // Half way: the top vertex (bound to the chest, 1 m above it) turns 45°.
    pose.apply(animation, 0.5, 1.0);
    let world = pose.world_matrices(&scene, Mat4::IDENTITY);
    let joints = Pose::joint_matrices(&scene, 0, &world);
    let top = joints[1].transform_point3(Vec3::new(0.0, 2.0, 0.0));
    let s = std::f32::consts::FRAC_1_SQRT_2;
    assert!(top.abs_diff_eq(Vec3::new(-s, 1.0 + s, 0.0), 1e-5), "{top}");
    // A vertex bound to the hip does not move.
    let low = joints[0].transform_point3(Vec3::Y);
    assert!(low.abs_diff_eq(Vec3::Y, 1e-6));
}
