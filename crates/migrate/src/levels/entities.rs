//! Entities, lights and class definitions (spec 4.17).

use std::collections::HashMap;

use gltf_json as json;
use json::validation::Checked::Valid;
use legacy_formats::bsp::{Entity, Level};
use serde_json::json as value;

use super::LevelWriter;
use crate::glb::{empty_node, raw};
use crate::math::Vec3;

/// Candela per square metre of light range. Spec 4.17 says only that the
/// "light" value is an intensity used by the compiler; the engine rebuilds
/// lighting, so this only sets how bright the lights look in other tools.
/// The original value is kept in the light's `extras`.
const CANDELA_PER_SQUARE_METRE: f32 = 300.0;
/// The "light" value used when a light entity has no valid one. Spec 7.2
/// lists 150 as the editor's default; see `docs/SPEC_QUESTIONS.md` Q-005.
const DEFAULT_LIGHT: f32 = 300.0;

impl LevelWriter<'_> {
    /// Entity nodes and lights (spec 4.17). Returns the nodes and the
    /// number of lights.
    pub(super) fn entities(&mut self) -> Result<(Vec<json::Index<json::Node>>, usize), String> {
        let mut nodes = Vec::new();
        let mut lights = Vec::new();
        let mut no_origin = 0usize;
        for entity in self.level.entities.iter().skip(1) {
            let class = entity.class().unwrap_or_default();
            if class == "%Model%" || class == "%typedef%" {
                continue; // on the model nodes and in the scene extras
            }
            // Some classes have no place, such as controllers.
            let origin_text = entity.get("origin");
            let origin = origin_text.and_then(parse_vec3);
            if origin_text.is_some() && origin.is_none() {
                no_origin = no_origin.saturating_add(1);
            }
            let name = entity
                .get("%name%")
                .filter(|n| !n.is_empty())
                .unwrap_or(class)
                .to_owned();
            let mut extensions = None;
            if class.eq_ignore_ascii_case("light") || class.eq_ignore_ascii_case("spotlight") {
                let strength = entity
                    .get("light")
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(DEFAULT_LIGHT);
                let color = entity
                    .get("color")
                    .and_then(parse_vec3)
                    .map_or([1.0; 3], |c| c.map(|v| (v / 255.0).clamp(0.0, 1.0)));
                let range = strength * self.scale;
                let light = json::extensions::scene::khr_lights_punctual::Light {
                    color,
                    extensions: None,
                    extras: raw(&value!({ "light": strength, "style": entity.get("style") }))?,
                    intensity: CANDELA_PER_SQUARE_METRE * range * range,
                    name: Some(name.clone()),
                    range: Some(range),
                    spot: None,
                    type_: Valid(json::extensions::scene::khr_lights_punctual::Type::Point),
                };
                let index =
                    json::Index::new(u32::try_from(lights.len()).map_err(|_| "too many lights")?);
                lights.push(light);
                extensions = Some(json::extensions::scene::Node {
                    khr_lights_punctual: Some(
                        json::extensions::scene::khr_lights_punctual::KhrLightsPunctual {
                            light: index,
                        },
                    ),
                });
            }
            let extras = value!({ "classname": class, "pairs": pairs(entity) });
            nodes.push(self.glb.root.push(json::Node {
                name: Some(name),
                translation: origin.map(|o| self.scaled(o)),
                extensions,
                extras: raw(&extras)?,
                ..empty_node()
            }));
        }
        if no_origin > 0 {
            self.notes.warnings.push(format!(
                "{no_origin} entities have an origin that cannot be read; they sit at the level's origin"
            ));
        }
        let count = lights.len();
        if !lights.is_empty() {
            self.glb
                .root
                .extensions_used
                .push("KHR_lights_punctual".to_owned());
            self.glb.root.extensions = Some(json::extensions::Root {
                khr_lights_punctual: Some(json::extensions::root::KhrLightsPunctual { lights }),
            });
        }
        Ok((nodes, count))
    }
}

/// The entity's pairs as `[key, value]` lists, in stored order: keys may
/// repeat, so an object would lose some.
pub(super) fn pairs(entity: &Entity) -> serde_json::Value {
    entity.pairs.iter().map(|(k, v)| value!([k, v])).collect()
}

/// The `%Model%` entity of each model number (spec 4.17).
pub(super) fn model_entities(level: &Level) -> HashMap<u32, &Entity> {
    level
        .entities
        .iter()
        .filter(|e| e.class() == Some("%Model%"))
        .filter_map(|e| Some((e.get("Model")?.trim().parse().ok()?, e)))
        .collect()
}

/// Class definitions (spec 4.17): each `%typedef%` entity's fields with
/// their types and defaults.
pub(super) fn classes(level: &Level) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for e in level
        .entities
        .iter()
        .filter(|e| e.class() == Some("%typedef%"))
    {
        let Some(name) = e.get("%typename%") else {
            continue;
        };
        let mut fields = Vec::new();
        let mut pairs = e.pairs.iter().peekable();
        while let Some((key, kind)) = pairs.next() {
            if key.starts_with('%') || key.eq_ignore_ascii_case("classname") {
                continue;
            }
            let default = pairs
                .next_if(|(k, _)| k == "%defaultvalue%")
                .map(|(_, v)| v.clone());
            fields.push(value!({ "name": key, "type": kind, "default": default }));
        }
        out.insert(name.to_owned(), value!(fields));
    }
    serde_json::Value::Object(out)
}

/// Three numbers separated by spaces (spec 4.17, types "point" and
/// "color").
pub(super) fn parse_vec3(text: &str) -> Option<Vec3> {
    let mut parts = text
        .split_whitespace()
        .map(|w| w.parse::<f32>().ok().filter(|v| v.is_finite()));
    let v = [parts.next()??, parts.next()??, parts.next()??];
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_need_three_numbers() {
        assert_eq!(parse_vec3("1 2 3"), Some([1.0, 2.0, 3.0]));
        assert_eq!(parse_vec3("1 2"), None);
        assert_eq!(parse_vec3("1 nan 2"), None);
    }
}
