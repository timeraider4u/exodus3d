//! A level written by `migrate levels`: models, motions, sky and entities.

use glam::Vec3;
use serde_json::Value as Json;

use crate::entity::MODEL_CLASS;
use crate::{Entities, EntityId, Scene};

/// A level model by number: 0 is the static world, 1 and up are the moving
/// models such as doors and lifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModelId(pub usize);

/// One model of a level: a group of brushes moved as a whole.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The model's number.
    pub id: ModelId,
    /// Its name (the owning entity's `%name%`), if it has one.
    pub name: Option<String>,
    /// The node that places it. The node's origin is the rotation origin
    /// (requirement 4.3).
    pub node: usize,
    /// Its motion (requirement 4.2), as an index into
    /// [`Scene::animations`].
    pub animation: Option<usize>,
    /// The "%Model%" entity that owns it.
    pub entity: Option<EntityId>,
}

/// The sky box settings (`FORMAT_SPEC.md` 4.18).
#[derive(Debug, Clone, PartialEq)]
pub struct Sky {
    /// Axis the sky box turns about.
    pub axis: Vec3,
    /// Turning speed in degrees per minute.
    pub degrees_per_minute: f32,
    /// Draw scale of the sky textures.
    pub scale: f32,
    /// Texture names by side: top, bottom, left, right, front, back.
    pub textures: [Option<String>; 6],
}

/// A level: its scene, models, sky and entities.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// Geometry, materials, lights and motions.
    pub scene: Scene,
    /// Entities by class, with typed fields.
    pub entities: Entities,
    /// Models by number, world first.
    pub models: Vec<Model>,
    /// The sky, if the level has one.
    pub sky: Option<Sky>,
}

impl Level {
    /// Reads the level data out of a scene's `extras`. A scene without them
    /// becomes a level with no entities, whose root nodes count as world.
    #[must_use]
    pub fn new(scene: Scene) -> Self {
        let entities = Entities::from_scene(&scene);
        let mut models: Vec<Model> = scene
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(node, n)| {
                let id = n.extras.as_ref()?.get("model")?.as_u64()?;
                Some(Model {
                    id: ModelId(usize::try_from(id).ok()?),
                    name: n.name.clone(),
                    node,
                    animation: None,
                    entity: None,
                })
            })
            .collect();
        models.sort_by_key(|m| m.id);
        models.dedup_by_key(|m| m.id);
        for (index, animation) in scene.animations.iter().enumerate() {
            let model = animation
                .extras
                .as_ref()
                .and_then(|e| e.get("model"))
                .and_then(Json::as_u64);
            if let Some(m) = models.iter_mut().find(|m| Some(m.id.0 as u64) == model) {
                m.animation.get_or_insert(index);
            }
        }
        for (id, entity) in entities.iter().filter(|(_, e)| e.class == MODEL_CLASS) {
            if let Some(m) = models.iter_mut().find(|m| Some(m.id) == entity.model) {
                m.entity = Some(id);
                m.name = entity.name.clone().or(m.name.take());
            }
        }
        let sky = scene
            .extras
            .as_ref()
            .and_then(|e| e.get("sky"))
            .and_then(read_sky);
        Self {
            scene,
            entities,
            models,
            sky,
        }
    }

    /// A model by number.
    #[must_use]
    pub fn model(&self, id: ModelId) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }

    /// A model by name.
    #[must_use]
    pub fn model_by_name(&self, name: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.name.as_deref() == Some(name))
    }

    /// The level's moving models (all but the world).
    pub fn moving_models(&self) -> impl Iterator<Item = &Model> {
        self.models.iter().filter(|m| m.id.0 != 0)
    }
}

fn read_sky(sky: &Json) -> Option<Sky> {
    let number = |key| sky.get(key).and_then(Json::as_f64).map(|v| v as f32);
    let axis = sky.get("axis")?.as_array()?;
    let axis = match axis.as_slice() {
        [x, y, z] => Vec3::new(x.as_f64()? as f32, y.as_f64()? as f32, z.as_f64()? as f32),
        _ => return None,
    };
    let textures = sky.get("textures");
    let side = |name: &str| textures?.get(name)?.as_str().map(str::to_owned);
    Some(Sky {
        axis,
        degrees_per_minute: number("degrees_per_minute").unwrap_or(0.0),
        scale: number("scale").unwrap_or(1.0),
        textures: ["top", "bottom", "left", "right", "front", "back"].map(side),
    })
}
