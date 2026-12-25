//! The test level, made by code: geometry, textures, lights, a door, a
//! lift, the player start and the crystals. It is built as the same
//! [`Scene`] data a converted level loads into, with its entities in node
//! `extras` as the level converter writes them, so that the game reads it
//! through the engine's [`Level`] like any other level.

mod layout;
mod mesh;
mod textures;

use runtime::glam::Vec3;
use runtime::scene::{
    Animation, Channel, Interpolation, Keys, Level, Light, LightKind, Material, Mesh, Node, Scene,
    TextureRef, Track, Transform,
};
use serde_json::{Value, json};

#[cfg(test)]
pub(crate) use layout::LEDGE_TOP;
pub(crate) use layout::{
    CRYSTALS, DOOR_AT, DOOR_RISE, DOOR_SECONDS, LIFT_AT, LIFT_RISE, LIFT_SECONDS, START,
};
use layout::{DOOR_SLAB, LIFT_PLATFORM, LIGHTS};
use mesh::{Block, primitives};

/// The name of the door model; the game finds doors by it.
pub(crate) const DOOR_NAME: &str = "door";
/// The name of the lift model.
pub(crate) const LIFT_NAME: &str = "lift";
/// The entity class of crystals, and the key of their score.
pub(crate) const CRYSTAL_CLASS: &str = "Crystal";
pub(crate) const VALUE_KEY: &str = "value";
/// Candela per square metre of a light's range: how bright the lights are.
const CANDELA_PER_SQUARE_METRE: f32 = 150.0;

/// Builds a scene node by node.
#[derive(Default)]
struct Builder {
    scene: Scene,
}

impl Builder {
    fn node(&mut self, name: &str, at: Vec3, extras: Option<Value>) -> usize {
        self.scene.nodes.push(Node {
            name: Some(name.to_owned()),
            transform: Transform::from_translation(at),
            parent: None,
            children: Vec::new(),
            mesh: None,
            skin: None,
            light: None,
            extras,
        });
        let index = self.scene.nodes.len() - 1;
        self.scene.roots.push(index);
        index
    }

    /// A node drawing `blocks`; model 0 is the static world.
    fn model(&mut self, name: &str, at: Vec3, model: u32, blocks: &[Block]) -> usize {
        self.scene.meshes.push(Mesh {
            name: Some(name.to_owned()),
            primitives: primitives(blocks, at),
        });
        let node = self.node(name, at, Some(json!({ "model": model })));
        self.scene.nodes[node].mesh = Some(self.scene.meshes.len() - 1);
        node
    }

    /// A motion of model `model` (node `node`): a straight slide by `by`
    /// over `seconds`, from rest at time 0.
    fn slide(&mut self, name: &str, model: u32, node: usize, by: Vec3, seconds: f32) {
        let rest = self.scene.nodes[node].transform.translation;
        self.scene.animations.push(Animation {
            name: Some(name.to_owned()),
            channels: vec![Channel {
                node,
                keys: Keys::Translation(Track {
                    times: vec![0.0, seconds],
                    values: vec![rest, rest + by],
                    interpolation: Interpolation::Linear,
                }),
            }],
            start: 0.0,
            end: seconds,
            extras: Some(json!({ "model": model })),
        });
    }

    /// An entity of `class` with key/value `pairs`, placed at `at`.
    fn entity(&mut self, class: &str, at: Vec3, pairs: &[(&str, String)]) {
        let pairs: Vec<[&str; 2]> = pairs.iter().map(|(k, v)| [*k, v.as_str()]).collect();
        self.node(
            class,
            at,
            Some(json!({ "classname": class, "pairs": pairs })),
        );
    }

    fn light(&mut self, at: Vec3, color: Vec3, range: f32) {
        self.scene.lights.push(Light {
            name: None,
            color,
            intensity: CANDELA_PER_SQUARE_METRE * range * range,
            range: Some(range),
            kind: LightKind::Point,
            extras: None,
        });
        let node = self.node("light", at, None);
        self.scene.nodes[node].light = Some(self.scene.lights.len() - 1);
    }
}

/// The test level.
pub(crate) fn test_level() -> Level {
    let mut b = Builder::default();
    let images = [
        textures::floor(),
        textures::wall(),
        textures::ceiling(),
        textures::door(),
        textures::metal(),
    ];
    for (index, image) in images.into_iter().enumerate() {
        b.scene.materials.push(Material {
            name: image.name.clone(),
            texture: Some(TextureRef {
                image: index,
                sampler: runtime::scene::Sampler::default(),
                tex_coord: 0,
            }),
            ..Material::default()
        });
        b.scene.images.push(image);
    }
    b.model("world", Vec3::ZERO, 0, &layout::world_blocks());
    let door = b.model(DOOR_NAME, DOOR_AT, 1, &[DOOR_SLAB]);
    b.slide(DOOR_NAME, 1, door, Vec3::Y * DOOR_RISE, DOOR_SECONDS);
    let lift = b.model(LIFT_NAME, LIFT_AT, 2, &[LIFT_PLATFORM]);
    b.slide(LIFT_NAME, 2, lift, Vec3::Y * LIFT_RISE, LIFT_SECONDS);
    for spot in &LIGHTS {
        b.light(spot.at, spot.color, spot.range);
    }
    b.entity("PlayerStart", START, &[]);
    for (at, value) in CRYSTALS {
        b.entity(CRYSTAL_CLASS, at, &[(VALUE_KEY, value.to_string())]);
    }
    Level::new(b.scene)
}

#[cfg(test)]
mod tests;
