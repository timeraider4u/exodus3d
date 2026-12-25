//! Where things are in a level: the start, the actor's spot, which models
//! are lifts, a model's box and the peak of its motion.

use physics::{Filter, World};
use runtime::glam::{Mat4, Quat, Vec3};
use runtime::scene::{self, Level, ModelId, Pose, Scene};

use crate::doors::Trigger;

/// Which models are lifts: those a "MovingPlat" entity names. Doors and
/// models no entity names open when the player comes near.
pub(crate) fn model_triggers(level: &Level) -> Vec<(ModelId, Trigger)> {
    let e = &level.entities;
    e.of_class("MovingPlat")
        .filter_map(|id| Some((e.model(id, "Model")?, Trigger::StandOn)))
        .chain(
            e.of_class("Door")
                .filter_map(|id| Some((e.model(id, "Model")?, Trigger::Near))),
        )
        .collect()
}

/// The motion time at which a model is furthest from its rest place,
/// sampled 30 times a second: a door fully open, a lift at the top.
pub(crate) fn peak_time(scene: &Scene, node: usize, animation: usize, lo: Vec3, hi: Vec3) -> f32 {
    let Some(a) = scene.animations.get(animation) else {
        return 0.0;
    };
    let at = |t: f32| {
        let mut pose = Pose::rest(scene);
        pose.apply(a, t, 1.0);
        pose.world_matrices(scene, Mat4::IDENTITY)
            .get(node)
            .copied()
            .unwrap_or(Mat4::IDENTITY)
    };
    let rest = at(a.start).inverse();
    let samples = ((a.end - a.start) * 30.0).ceil().max(1.0) as usize;
    (0..=samples)
        .map(|i| (a.start + i as f32 / 30.0).min(a.end))
        .map(|t| {
            // How far the box corners have moved from rest.
            let m = at(t) * rest;
            let moved = m.transform_point3(lo).distance(lo) + m.transform_point3(hi).distance(hi);
            (t, moved)
        })
        .fold(
            (a.start, f32::MIN),
            |best, s| if s.1 > best.1 { s } else { best },
        )
        .0
}

/// A place for the actor: up to 3 m from the start, in whichever of four
/// directions is most open, and the yaw that looks at it from the start.
pub(crate) fn open_spot(world: &World, start: Vec3) -> (Vec3, f32) {
    let eye = start + Vec3::Y * 1.0;
    let probe = Filter {
        ignore_actors: true,
        ..Filter::default()
    };
    let (yaw, free) = (0..4)
        .map(|i| {
            let yaw = i as f32 * std::f32::consts::FRAC_PI_2;
            let dir = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            let free = world
                .ray(eye, eye + dir * 4.0, &probe)
                .map_or(4.0, |hit| hit.fraction * 4.0);
            (yaw, free)
        })
        .fold(
            (0.0, f32::MIN),
            |best, d| if d.1 > best.1 { d } else { best },
        );
    let distance = (free - 1.0).clamp(0.5, 3.0);
    (
        start + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * distance,
        yaw,
    )
}

/// A model's box in the world at its rest place.
pub(crate) fn model_bounds(scene: &Scene, node: usize, matrix: &Mat4) -> Option<(Vec3, Vec3)> {
    let mesh = scene.meshes.get(scene.nodes.get(node)?.mesh?)?;
    mesh.primitives
        .iter()
        .map(|p| scene::transformed_box(matrix, p.min, p.max))
        .reduce(|(lo, hi), (a, b)| (lo.min(a), hi.max(b)))
}

/// The first player start, or else the first deathmatch start.
pub(crate) fn start_point(level: &Level) -> Option<Vec3> {
    let e = &level.entities;
    let id = e
        .of_class("PlayerStart")
        .chain(e.of_class("DeathMatchStart"))
        .next()?;
    e.position(id, "Origin").or_else(|| {
        level
            .scene
            .nodes
            .get(e.get(id)?.node?)
            .map(|n| n.transform.translation)
    })
}

#[cfg(test)]
mod tests;
