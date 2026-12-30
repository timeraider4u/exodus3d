//! What a level holds while it is edited, and its way to and from a
//! [`Level`]: a `.map` with its side file.
//!
//! The content mirrors the files: entities hold their brushes in file
//! order, and models, groups and the level's settings sit beside them, so
//! a level opened and saved again is unchanged. Brushes and entities sit
//! behind [`Arc`]s, so that a copy of the content, which every undo step
//! keeps, shares everything that did not change.

use std::sync::Arc;

use brush::extras::{FaceExtras, Group, MAX_TRANSLUCENCY, Model, Source, brush_flags, face_flags};
use brush::geometry::{Plane, Solid, V3};
use brush::map::keys::{CLASS_KEY, MAP_VERSION, MODEL_CLASS, MODEL_ID_KEY, WORLD_CLASS};
use brush::map::{MapBrush, MapFace};
use serde::{Deserialize, Serialize};

/// The id of the group that always exists (spec 6.9).
pub const DEFAULT_GROUP: u32 = 0;
/// A brush's name when nothing else names it (spec 6.5).
pub const NO_NAME: &str = "NoName";
/// The light a face gives off by default when it is a light (spec 6.6a).
pub const DEFAULT_FACE_LIGHT: i32 = 300;
/// The wall thickness of a brush that has none (spec 6.5: at least 1).
pub(crate) const MIN_HULL_SIZE: f64 = 1.0;
/// How close to a whole unit a brush corner counts as whole, in units.
pub const WHOLE_TOLERANCE: f64 = 1e-6;
/// The largest colour channel value, of group and entity colours.
pub const MAX_CHANNEL: f64 = 255.0;
/// The `.map` header of a new level: TrenchBroom reads the game and the
/// format from its first two lines.
const NEW_HEADER: [&str; 2] = ["Game: Exodus3D", "Format: Valve"];
/// The side file's note on the axes, for a level made in the editor.
const NEW_AXES_NOTE: &str = "map axes: Z up, 1 unit = 1 cm";

/// A brush, the same for as long as the document is open: selections and
/// commands name brushes by it. It is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BrushId(pub u64);

/// An entity, the same for as long as the document is open. It is not
/// saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

/// Hands out ids that are never used twice in one document.
#[derive(Debug, Default)]
pub(crate) struct Ids {
    next: u64,
}

impl Ids {
    fn take(&mut self) -> u64 {
        self.next = self.next.wrapping_add(1);
        self.next
    }
    pub(crate) fn brush(&mut self) -> BrushId {
        BrushId(self.take())
    }
    pub(crate) fn entity(&mut self) -> EntityId {
        EntityId(self.take())
    }
}

/// One face: its `.map` line and its side-file properties.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// The plane and texture mapping.
    pub map: MapFace,
    /// Flags, light and so on; `None` when the file had none.
    pub extras: Option<FaceExtras>,
}

/// One brush with its side-file properties.
#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
    /// Its id.
    pub id: BrushId,
    /// The faces in file order.
    pub faces: Vec<Face>,
    /// The name the designer sees.
    pub name: String,
    /// Brush flags (spec 6.5).
    pub flags: u32,
    /// The id of its group (spec 6.9).
    pub group: u32,
    /// The wall thickness of a hollow brush.
    pub hull_size: f64,
    /// The side file's source index, kept as read; `None` for a brush made
    /// in the editor, which is saved as its own index.
    pub source: Option<usize>,
}

/// Editor data of an entity (spec 6.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityMeta {
    /// The entity's style value.
    pub style: u32,
    /// Editor flags.
    pub editor_flags: u32,
    /// The id of its group.
    pub group: u32,
}

/// One entity: its keys, its brushes and its editor data.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// Its id.
    pub id: EntityId,
    /// Key/value pairs in file order.
    pub pairs: Vec<(String, String)>,
    /// Its brushes in file order.
    pub brushes: Vec<Arc<Brush>>,
    /// Its editor data, when it has any.
    pub meta: Option<EntityMeta>,
}

/// The level's settings from the side file.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelInfo {
    /// The side file's note on the axes.
    pub axes: String,
    /// Where the level came from.
    pub source: Source,
    /// Which of the six sky sides are switched on.
    pub sky_used: Vec<bool>,
    /// The compiler settings.
    pub compile: Vec<(String, String)>,
    /// The default texture draw scale.
    pub draw_scale: f64,
    /// The default lightmap scale.
    pub lightmap_scale: f64,
}

/// Everything a level holds; what undo and redo bring back.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// The `.map` comment lines before the first entity.
    pub header: Vec<String>,
    /// The entities in file order; the first is the world.
    pub entities: Vec<Arc<Entity>>,
    /// The moving models.
    pub models: Vec<Arc<Model>>,
    /// The designer's groups; group [`DEFAULT_GROUP`] always exists.
    pub groups: Vec<Group>,
    /// The level's settings.
    pub info: Arc<LevelInfo>,
}

impl Default for LevelInfo {
    fn default() -> Self {
        Self {
            axes: NEW_AXES_NOTE.to_owned(),
            source: Source {
                version: String::new(),
                texture_lib: String::new(),
                headers_dir: String::new(),
                variant_paths: None,
            },
            sky_used: vec![false; crate::sky::SIDES.len()],
            compile: Vec::new(),
            draw_scale: 1.0,
            lightmap_scale: 1.0,
        }
    }
}

/// The group that always exists (spec 6.9), white.
pub(crate) fn default_group() -> Group {
    Group {
        name: "Default".to_owned(),
        id: DEFAULT_GROUP,
        visible: true,
        locked: false,
        color: [MAX_CHANNEL; 3],
    }
}

/// The properties of a new face: visible, opaque, at the level's
/// lightmap scale.
pub(crate) fn new_face_extras(lightmap_scale: f64) -> FaceExtras {
    FaceExtras {
        flags: face_flags::VISIBLE,
        light: DEFAULT_FACE_LIGHT,
        mipmap_bias: 1.0,
        translucency: MAX_TRANSLUCENCY,
        reflectivity: 1.0,
        light_scale: [lightmap_scale; 2],
        cut_by: None,
    }
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

impl Entity {
    /// The value of the first pair with `key`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The entity's class, or an empty string.
    pub fn classname(&self) -> &str {
        self.get(CLASS_KEY).unwrap_or_default()
    }

    /// Sets the first pair with `key`, or adds one at the end.
    pub fn set(&mut self, key: &str, value: String) {
        match self.pairs.iter_mut().find(|(k, _)| k == key) {
            Some(pair) => pair.1 = value,
            None => self.pairs.push((key.to_owned(), value)),
        }
    }

    /// The model id of a `func_model`.
    pub fn model_id(&self) -> Option<u32> {
        if self.classname() != MODEL_CLASS {
            return None;
        }
        self.get(MODEL_ID_KEY)?.trim().parse().ok()
    }

    /// The group of the entity: its own, or for a brush entity none.
    pub fn group(&self) -> u32 {
        self.meta.map_or(DEFAULT_GROUP, |m| m.group)
    }
}

impl Brush {
    /// A brush made in the editor from `brush`'s faces.
    pub(crate) fn new(id: BrushId, brush: MapBrush, group: u32, lightmap_scale: f64) -> Self {
        let name = brush
            .faces
            .first()
            .map_or_else(|| NO_NAME.to_owned(), |f| f.texture.clone());
        Self {
            id,
            faces: brush
                .faces
                .into_iter()
                .map(|mut map| {
                    map.round_to_file();
                    Face {
                        map,
                        extras: Some(new_face_extras(lightmap_scale)),
                    }
                })
                .collect(),
            name,
            flags: brush_flags::SOLID,
            group,
            hull_size: MIN_HULL_SIZE,
            source: None,
        }
    }

    /// The brush as a `.map` brush.
    pub fn map_brush(&self) -> MapBrush {
        MapBrush {
            faces: self.faces.iter().map(|f| f.map.clone()).collect(),
        }
    }

    /// The brush as a convex solid whose faces carry their index; `None`
    /// when its planes do not close a solid.
    pub fn solid(&self) -> Option<Solid<usize>> {
        let faces = self
            .faces
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let [p1, p2, p3] = f.map.points;
                Some((Plane::from_points(p1, p2, p3)?, i))
            })
            .collect();
        Solid { faces }.trimmed()
    }

    /// The smallest box around the brush. Corners come from clipping
    /// planes and carry rounding errors; a value within
    /// [`WHOLE_TOLERANCE`] of a whole unit is that unit.
    pub fn bounds(&self) -> Option<(V3, V3)> {
        let whole = |x: f64| {
            if (x - x.round()).abs() < WHOLE_TOLERANCE {
                x.round() + 0.0
            } else {
                x
            }
        };
        let (lo, hi) = self.solid()?.bounds()?;
        Some((lo.map(whole), hi.map(whole)))
    }
}

impl Content {
    /// An empty level: a world entity and the default group.
    pub(crate) fn new(ids: &mut Ids) -> Self {
        Self {
            header: NEW_HEADER.iter().map(|&s| s.to_owned()).collect(),
            entities: vec![Arc::new(Entity {
                id: ids.entity(),
                pairs: pairs(&[(CLASS_KEY, WORLD_CLASS), MAP_VERSION]),
                brushes: Vec::new(),
                meta: None,
            })],
            models: Vec::new(),
            groups: vec![default_group()],
            info: Arc::new(LevelInfo::default()),
        }
    }
}

mod files;
mod lookup;
