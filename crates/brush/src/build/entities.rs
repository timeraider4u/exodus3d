//! Nodes for the world, the moving models and the entities, with lights
//! and the scene's `extras`, laid out as `migrate levels` writes them so
//! that `scene::Level` reads a built level like a converted one.

use std::collections::BTreeMap;

use glam::Vec3;
use scene::{
    DEFAULT_LIGHT_VALUE, LIGHT_CANDELA_PER_SQUARE_METRE, Light, LightKind, Node, Scene, Transform,
};
use serde_json::{Value, json};

use crate::geometry::V3;
use crate::map::{MapEntity, vector};

use super::faces::Owner;
use super::input::{Input, MODEL_CLASS};
use super::{to_gltf, to_gltf_direction};

/// The class name the engine gives the entity that owns a model.
const ENGINE_MODEL_CLASS: &str = "%Model%";
/// The class of the entity holding the world's brushes and keys.
pub(crate) const WORLD_CLASS: &str = "worldspawn";
/// Entities whose brushes are part of the world and which have no place.
const WORLD_CLASSES: [&str; 2] = [WORLD_CLASS, "func_group"];
/// Classes that give off light.
const LIGHT_CLASSES: [&str; 2] = ["light", "spotlight"];
/// The key naming an entity.
pub(crate) const NAME_KEY: &str = "%name%";
/// The key a `func_model` keeps its model number in.
const MODEL_ID_KEY: &str = "model_id";
/// The worldspawn keys of the six sky sides, in the order of the side
/// file's `sky_used`, with the side names of the engine's sky.
const SKY_SIDES: [(&str, &str); 6] = [
    ("SkyLeft", "left"),
    ("SkyRight", "right"),
    ("SkyTop", "top"),
    ("SkyBottom", "bottom"),
    ("SkyFront", "front"),
    ("SkyBack", "back"),
];

/// Three numbers from a key's text.
pub(crate) fn parse_v3(text: &str) -> Option<V3> {
    let mut parts = text.split_whitespace().map(str::parse::<f64>);
    let v = [
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ];
    (parts.next().is_none() && v.iter().all(|c| c.is_finite())).then_some(v)
}

/// The key of an entity's place in map axes and units. Only this
/// spelling: a converted level also keeps the old games' "Origin" field,
/// which is in the engine's axes and stays as it is.
const ORIGIN_KEY: &str = "origin";

/// The entity's `origin`, in map units.
pub(crate) fn origin(entity: &MapEntity) -> Option<V3> {
    entity.get(ORIGIN_KEY).and_then(parse_v3)
}

/// A position in the engine's axes, still in map units, as entity keys
/// hold positions in a level file.
fn engine_axes_text(p: V3) -> String {
    vector([p[0], p[2], -p[1]])
}

/// The pairs as `[key, value]` lists, with `origin` in the engine's axes.
fn pairs(entity: &MapEntity) -> Value {
    entity
        .pairs
        .iter()
        .map(|(k, v)| {
            let value = if k == ORIGIN_KEY {
                parse_v3(v).map_or_else(|| v.clone(), engine_axes_text)
            } else {
                v.clone()
            };
            json!([k, value])
        })
        .collect()
}

fn node(scene: &mut Scene, name: String, translation: Vec3, extras: Value) -> usize {
    scene.nodes.push(Node {
        name: Some(name),
        transform: Transform::from_translation(translation),
        parent: None,
        children: Vec::new(),
        mesh: None,
        skin: None,
        light: None,
        extras: Some(extras),
    });
    let index = scene.nodes.len() - 1;
    scene.roots.push(index);
    index
}

/// The model numbers of the `func_model` entities, by entity index: the
/// `model_id` key where it is a unique number from 1, else the next free.
pub(crate) fn model_numbers(input: &Input<'_>) -> BTreeMap<usize, usize> {
    let models: Vec<(usize, Option<usize>)> = input
        .level
        .map
        .entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.classname() == MODEL_CLASS)
        .map(|(i, e)| (i, e.get(MODEL_ID_KEY).and_then(|v| v.trim().parse().ok())))
        .collect();
    let mut out = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    for &(i, id) in &models {
        if let Some(id) = id.filter(|&id| id > 0 && used.insert(id)) {
            out.insert(i, id);
        }
    }
    let mut next = 1;
    for &(i, _) in &models {
        out.entry(i).or_insert_with(|| {
            while used.contains(&next) {
                next += 1;
            }
            used.insert(next);
            next
        });
    }
    out
}

/// Writes the nodes. `meshes` gives each owner's mesh; returns the node of
/// each model, by entity index.
pub(crate) fn write_nodes(
    scene: &mut Scene,
    input: &Input<'_>,
    meshes: &BTreeMap<Owner, usize>,
    numbers: &BTreeMap<usize, usize>,
    metres_per_unit: f32,
) -> BTreeMap<usize, usize> {
    let world = node(
        scene,
        "world".to_owned(),
        Vec3::ZERO,
        json!({ "entity": null, "model": 0 }),
    );
    scene.nodes[world].mesh = meshes.get(&Owner::World).copied();
    let mut model_nodes = BTreeMap::new();
    for (index, entity) in input.level.map.entities.iter().enumerate() {
        let class = entity.classname();
        if WORLD_CLASSES.contains(&class) {
            continue;
        }
        let name = entity
            .get(NAME_KEY)
            .filter(|n| !n.is_empty())
            .unwrap_or(class)
            .to_owned();
        let at = origin(entity).unwrap_or_default();
        let translation = to_gltf(at, metres_per_unit);
        if let Some(&number) = numbers.get(&index) {
            let extras = json!({
                "entity": [
                    ["Model", number.to_string()],
                    ["classname", ENGINE_MODEL_CLASS],
                    [NAME_KEY, name],
                    [ORIGIN_KEY, engine_axes_text(at)],
                ],
                "model": number,
            });
            let n = node(scene, name, translation, extras);
            scene.nodes[n].mesh = meshes.get(&Owner::Model(index)).copied();
            model_nodes.insert(index, n);
            continue;
        }
        let extras = json!({ "classname": class, "pairs": pairs(entity) });
        let n = node(scene, name.clone(), translation, extras);
        if LIGHT_CLASSES.iter().any(|c| class.eq_ignore_ascii_case(c)) {
            scene.lights.push(light(entity, name, metres_per_unit));
            scene.nodes[n].light = Some(scene.lights.len() - 1);
        }
    }
    model_nodes
}

/// A light entity's light, as `migrate levels` makes it.
fn light(entity: &MapEntity, name: String, metres_per_unit: f32) -> Light {
    let strength = entity
        .get("light")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(DEFAULT_LIGHT_VALUE);
    let color = entity
        .get("color")
        .and_then(parse_v3)
        .map_or(Vec3::ONE, |c| {
            Vec3::from_array(c.map(|v| (v / f64::from(u8::MAX)).clamp(0.0, 1.0) as f32))
        });
    let range = strength * metres_per_unit;
    Light {
        name: Some(name),
        color,
        intensity: LIGHT_CANDELA_PER_SQUARE_METRE * range * range,
        range: Some(range),
        kind: LightKind::Point,
        extras: Some(json!({ "light": strength, "style": entity.get("style") })),
    }
}

/// The scene's `extras`: units, the world's keys and the sky.
pub(crate) fn scene_extras(input: &Input<'_>, metres_per_unit: f32) -> Value {
    let world = input
        .level
        .map
        .entities
        .iter()
        .find(|e| e.classname() == WORLD_CLASS);
    let mut extras = json!({
        "metres_per_unit": metres_per_unit,
        "source": "editable level",
    });
    let Some(world) = world else {
        return extras;
    };
    let world_pairs: Value = world
        .pairs
        .iter()
        .filter(|(k, _)| k != "classname")
        .map(|(k, v)| json!([k, v]))
        .collect();
    extras["world"] = world_pairs;
    let used = input.level.extras.as_ref().map(|e| e.sky_used.as_slice());
    let mut textures = serde_json::Map::new();
    for (i, (key, side)) in SKY_SIDES.iter().enumerate() {
        let on = used.is_none_or(|u| u.get(i).copied().unwrap_or(true));
        if let Some(name) = world.get(key).filter(|n| on && !n.is_empty()) {
            textures.insert((*side).to_owned(), json!(name));
        }
    }
    if !textures.is_empty() {
        let number = |key: &str, default: f64| {
            world
                .get(key)
                .and_then(|v| v.trim().parse::<f64>().ok())
                .unwrap_or(default)
        };
        let axis = world
            .get("SkyAxis")
            .and_then(parse_v3)
            .map_or(Vec3::Y, to_gltf_direction);
        extras["sky"] = json!({
            "axis": axis.to_array(),
            "degrees_per_minute": number("SkyRotation", 0.0),
            "scale": number("SkyDrawScale", 1.0),
            "textures": textures,
        });
    }
    extras
}
