//! Crystals, the pickups: each floats at a "Crystal" entity of the level,
//! turning and bobbing, with a small light of its own. Its collision box
//! is an actor box that is not solid, so the player and the doors pass
//! through it; the player picks it up by overlapping it (requirement 3.3).

use physics::{ActorId, Filter, Hit, Walker, World};
use runtime::glam::{Mat4, Quat, Vec3};
use runtime::render::PointLight;
use runtime::scene::{Level, Material, Mesh, Node, Primitive, Scene, Transform};

use crate::level::{CRYSTAL_CLASS, VALUE_KEY};

/// Half the side of a crystal's pickup box, in metres.
const HALF: f32 = 0.35;
/// Half a crystal's drawn height, and half its width.
const DRAWN: (f32, f32) = (0.3, 0.18);
/// Radians a crystal turns per second.
const SPIN: f32 = 1.5;
/// How far a crystal bobs up and down, in metres, and how fast, in
/// radians of the bob per second.
const BOB: (f32, f32) = (0.08, 2.0);
/// A crystal's colour, and the light it gives: intensity in candela and
/// range in metres.
const COLOR: Vec3 = Vec3::new(0.25, 0.95, 0.85);
const GLOW: (f32, f32) = (120.0, 3.0);

/// One crystal still to be found.
struct Crystal {
    actor: ActorId,
    at: Vec3,
    value: i64,
    /// Where in its bob it starts, so that crystals do not move in step.
    phase: f32,
}

/// The crystals of a level, and what has been found.
pub(crate) struct Crystals {
    left: Vec<Crystal>,
    /// How many the level had.
    pub(crate) total: usize,
    /// The sum of the values found.
    pub(crate) score: i64,
}

impl Crystals {
    /// Places a crystal at every "Crystal" entity, with a pickup box in
    /// `world`.
    pub(crate) fn place(level: &Level, world: &mut World) -> Self {
        let e = &level.entities;
        let half = Vec3::splat(HALF);
        let left: Vec<Crystal> = e
            .of_class(CRYSTAL_CLASS)
            .filter_map(|id| {
                let node = level.scene.nodes.get(e.get(id)?.node?)?;
                let at = node.transform.translation;
                let actor = world.add_actor(at, -half, half);
                world.set_actor_solid(actor, false);
                Some(Crystal {
                    actor,
                    at,
                    value: e.int(id, VALUE_KEY).unwrap_or(1),
                    phase: at.x + at.z,
                })
            })
            .collect();
        Self {
            total: left.len(),
            left,
            score: 0,
        }
    }

    /// How many are still to be found.
    pub(crate) fn left(&self) -> usize {
        self.left.len()
    }

    /// Picks up the crystals the walker's box overlaps and takes their
    /// boxes out of `world`. Returns how many it picked up.
    pub(crate) fn collect(&mut self, world: &mut World, walker: &Walker) -> usize {
        let filter = Filter {
            ignore_models: true,
            skip_actor: walker.actor(),
            ..Filter::default()
        };
        let s = &walker.settings;
        let touched = world.overlaps(walker.position, s.min, s.max, &filter);
        let (before, mut score) = (self.left.len(), 0);
        self.left.retain(|c| {
            let hit = touched.contains(&Hit::Actor(c.actor));
            if hit {
                score += c.value;
                world.remove_actor(c.actor);
            }
            !hit
        });
        self.score += score;
        before - self.left.len()
    }

    /// Each crystal's drawing matrix at `time` seconds.
    pub(crate) fn matrices(&self, time: f32) -> Vec<Mat4> {
        self.left
            .iter()
            .map(|c| {
                let bob = (time * BOB.1 + c.phase).sin() * BOB.0;
                let turn = Quat::from_rotation_y(time * SPIN + c.phase);
                Mat4::from_rotation_translation(turn, c.at + Vec3::Y * bob)
            })
            .collect()
    }

    /// The crystals' own lights.
    pub(crate) fn lights(&self) -> impl Iterator<Item = PointLight> + '_ {
        self.left.iter().map(|c| PointLight {
            position: c.at,
            color: COLOR,
            intensity: GLOW.0,
            range: GLOW.1,
            lights_world: true,
        })
    }
}

/// The crystal model: an eight-sided double pyramid that glows.
pub(crate) fn crystal_scene() -> Scene {
    let (h, w) = DRAWN;
    let tips = [Vec3::Y * h, Vec3::NEG_Y * h];
    let ring = [Vec3::X, Vec3::NEG_Z, Vec3::NEG_X, Vec3::Z].map(|d| d * w);
    let mut primitive = Primitive {
        material: Some(0),
        min: Vec3::new(-w, -h, -w),
        max: Vec3::new(w, h, w),
        ..Primitive::default()
    };
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        // Counter-clockwise from outside: up for the top, down for the bottom.
        for corners in [[tips[0], a, b], [tips[1], b, a]] {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let base = primitive.positions.len() as u32;
            for p in corners {
                primitive.positions.push(p.to_array());
                primitive.normals.push(normal.normalize().to_array());
                primitive.uvs.push([0.0; 2]);
            }
            primitive.indices.extend([base, base + 1, base + 2]);
        }
    }
    Scene {
        nodes: vec![Node {
            name: Some("crystal".to_owned()),
            transform: Transform::default(),
            parent: None,
            children: Vec::new(),
            mesh: Some(0),
            skin: None,
            light: None,
            extras: None,
        }],
        roots: vec![0],
        meshes: vec![Mesh {
            name: Some("crystal".to_owned()),
            primitives: vec![primitive],
        }],
        materials: vec![Material {
            name: Some("crystal".to_owned()),
            base_color: COLOR.extend(1.0),
            emissive: COLOR,
            ..Material::default()
        }],
        ..Scene::default()
    }
}

#[cfg(test)]
mod tests {
    use physics::WalkerSettings;
    use runtime::glam::Vec4;

    use super::*;
    use crate::level::{CRYSTALS, test_level};

    #[test]
    fn walking_into_a_crystal_picks_it_up_once() {
        let level = test_level();
        let mut world = World::from_level(&level).unwrap();
        let mut crystals = Crystals::place(&level, &mut world);
        assert_eq!(crystals.total, CRYSTALS.len());
        let (at, value) = CRYSTALS[0];
        let feet = Vec3::new(at.x, 0.0, at.z);
        let mut walker =
            Walker::in_world(&mut world, WalkerSettings::default(), feet + Vec3::X * 3.0);
        assert_eq!(crystals.collect(&mut world, &walker), 0);
        // Crystals do not block: the walker walks on through one.
        for _ in 0..120 {
            walker.update(&mut world, Vec3::NEG_X * 3.0, 1.0 / 60.0);
            crystals.collect(&mut world, &walker);
        }
        assert!(walker.position.x < at.x - 1.0, "{:?}", walker.position);
        assert_eq!(
            (crystals.left(), crystals.score),
            (CRYSTALS.len() - 1, value)
        );
        assert_eq!(crystals.matrices(0.0).len(), crystals.left());
        assert_eq!(crystals.lights().count(), crystals.left());
    }

    #[test]
    fn the_crystal_model_is_closed_and_faces_outwards() {
        let scene = crystal_scene();
        let p = &scene.meshes[0].primitives[0];
        assert_eq!(p.indices.len(), 8 * 3);
        for t in p.indices.chunks(3) {
            let a = Vec3::from(p.positions[t[0] as usize]);
            let n = Vec3::from(p.normals[t[0] as usize]);
            assert!(a.dot(n) > 0.0);
        }
        assert_eq!(Vec4::from((COLOR, 1.0)), scene.materials[0].base_color);
    }
}
