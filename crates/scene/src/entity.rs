//! Level entities with typed fields (`FORMAT_SPEC.md` 4.17, requirements
//! 2.1–2.4), as `migrate levels` stores them in `extras`.

use std::collections::{BTreeMap, HashMap};

use glam::Vec3;
use serde_json::Value as Json;

use crate::{ModelId, Scene};

/// The class name the level compiler gives the entity owning a model.
pub(crate) const MODEL_CLASS: &str = "%Model%";

/// Refers to one entity of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId(pub usize);

/// One entity: a class name and its key/value text pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// The class, such as "Door"; empty for the world entity.
    pub class: String,
    /// The unique name (the `%name%` key), if it has one.
    pub name: Option<String>,
    /// The node that places the entity, if any.
    pub node: Option<usize>,
    /// The model the entity owns, for the "%Model%" entities.
    pub model: Option<ModelId>,
    /// The key/value pairs as stored.
    pub pairs: Vec<(String, String)>,
}

/// The declared type of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldType {
    /// A whole number (also used for yes/no values).
    Int,
    /// A number.
    Float,
    /// Three numbers: a position or a vector, in file units.
    Point,
    /// Three numbers, red, green and blue, 0–255.
    Color,
    /// Text.
    String,
    /// The name of a "%Model%" entity: a moving model.
    Model,
    /// Room for the game's own data at run time; the stored text is ignored.
    Pointer,
    /// The name of another entity of this class.
    Entity(String),
}

/// One field of a class definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDef {
    /// The field name.
    pub name: String,
    /// Its type.
    pub kind: FieldType,
    /// The default value text (often empty).
    pub default: String,
}

/// A field value converted by its declared type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    /// A whole number.
    Int(i64),
    /// A number.
    Float(f32),
    /// A position or vector, in file units as stored.
    Point(Vec3),
    /// A colour, 0–1 per channel (the stored 0–255 ÷ 255).
    Color(Vec3),
    /// Text.
    String(&'a str),
    /// A model, or `None` for an empty reference.
    Model(Option<ModelId>),
    /// An entity, or `None` for an empty reference.
    Entity(Option<EntityId>),
    /// Game data space, always empty in a file.
    Pointer,
}

/// All entities of a level, with their class definitions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entities {
    entities: Vec<Entity>,
    world: Option<EntityId>,
    by_class: BTreeMap<String, Vec<EntityId>>,
    by_name: HashMap<String, EntityId>,
    classes: BTreeMap<String, Vec<FieldDef>>,
    metres_per_unit: f32,
}

impl Entities {
    /// Reads the entities from the node and scene `extras`.
    #[must_use]
    pub fn from_scene(scene: &Scene) -> Self {
        let extras = scene.extras.as_ref();
        let mut out = Self {
            metres_per_unit: extras
                .and_then(|e| e.get("metres_per_unit"))
                .and_then(Json::as_f64)
                .map_or(1.0, |m| m as f32),
            classes: extras
                .and_then(|e| e.get("classes"))
                .map(read_classes)
                .unwrap_or_default(),
            ..Self::default()
        };
        if let Some(world) = extras.and_then(|e| e.get("world")).map(read_pairs) {
            out.world = Some(out.push(String::new(), None, None, world));
        }
        for (index, node) in scene.nodes.iter().enumerate() {
            let Some(extras) = &node.extras else { continue };
            if let (Some(class), Some(pairs)) = (extras.get("classname"), extras.get("pairs")) {
                let class = class.as_str().unwrap_or_default().to_owned();
                out.push(class, Some(index), None, read_pairs(pairs));
            } else if let (Some(pairs), Some(model)) = (extras.get("entity"), extras.get("model")) {
                let model = model
                    .as_u64()
                    .and_then(|m| usize::try_from(m).ok())
                    .map(ModelId);
                if !pairs.is_null() {
                    out.push(
                        MODEL_CLASS.to_owned(),
                        Some(index),
                        model,
                        read_pairs(pairs),
                    );
                }
            }
        }
        out
    }

    fn push(
        &mut self,
        class: String,
        node: Option<usize>,
        model: Option<ModelId>,
        pairs: Vec<(String, String)>,
    ) -> EntityId {
        let id = EntityId(self.entities.len());
        let name = find(&pairs, "%name%").map(str::to_owned);
        if let Some(name) = &name {
            self.by_name.entry(name.clone()).or_insert(id);
        }
        self.by_class.entry(class.clone()).or_default().push(id);
        self.entities.push(Entity {
            class,
            name,
            node,
            model,
            pairs,
        });
        id
    }

    /// Number of entities, the world entity included.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    /// Whether the level has no entities.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// One entity.
    #[must_use]
    pub fn get(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(id.0)
    }

    /// All entities with their ids.
    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &Entity)> {
        self.entities
            .iter()
            .enumerate()
            .map(|(i, e)| (EntityId(i), e))
    }

    /// The world entity, holding level-wide settings.
    #[must_use]
    pub fn world(&self) -> Option<EntityId> {
        self.world
    }

    /// The class names that have at least one entity.
    pub fn class_names(&self) -> impl Iterator<Item = &str> {
        self.by_class.keys().map(String::as_str)
    }

    /// Every entity of one class, in file order (requirement 2.1).
    pub fn of_class(&self, class: &str) -> impl Iterator<Item = EntityId> + '_ {
        self.by_class.get(class).into_iter().flatten().copied()
    }

    /// The entity with this `%name%`.
    #[must_use]
    pub fn by_name(&self, name: &str) -> Option<EntityId> {
        self.by_name.get(name).copied()
    }

    /// The fields a class declares, if the level defines it.
    #[must_use]
    pub fn class_fields(&self, class: &str) -> Option<&[FieldDef]> {
        self.classes.get(class).map(Vec::as_slice)
    }

    /// Metres per file unit, to turn [`Value::Point`] positions into metres.
    #[must_use]
    pub fn metres_per_unit(&self) -> f32 {
        self.metres_per_unit
    }

    /// The stored text of a key, compared without regard to letter case.
    #[must_use]
    pub fn raw(&self, id: EntityId, key: &str) -> Option<&str> {
        find(&self.get(id)?.pairs, key)
    }

    /// A field converted by its declared type (requirement 2.2). A key the
    /// entity lacks takes the class's default text. Keys of classes without
    /// a definition, and undeclared keys, come back as [`Value::String`].
    /// `None` if there is no text at all, or it does not parse as the type.
    #[must_use]
    pub fn field(&self, id: EntityId, key: &str) -> Option<Value<'_>> {
        let entity = self.get(id)?;
        let def = self
            .classes
            .get(&entity.class)
            .and_then(|f| f.iter().find(|d| d.name.eq_ignore_ascii_case(key)));
        let text = find(&entity.pairs, key).or(def.map(|d| d.default.as_str()));
        let Some(def) = def else {
            return text.map(Value::String);
        };
        let text = text.unwrap_or_default().trim();
        let empty = text.is_empty() || text == "<null>";
        Some(match &def.kind {
            FieldType::Int => Value::Int(parse_int(text)?),
            FieldType::Float => Value::Float(text.parse().ok()?),
            FieldType::Point => Value::Point(parse_vec3(text)?),
            FieldType::Color => Value::Color(parse_vec3(text)? / 255.0),
            FieldType::String => Value::String(text),
            FieldType::Pointer => Value::Pointer,
            FieldType::Model if empty => Value::Model(None),
            FieldType::Model => Value::Model(self.model_named(text)),
            FieldType::Entity(_) if empty => Value::Entity(None),
            FieldType::Entity(_) => Value::Entity(self.by_name(text)),
        })
    }

    /// An int field; also reads yes/no fields (non-zero is yes).
    #[must_use]
    pub fn int(&self, id: EntityId, key: &str) -> Option<i64> {
        match self.field(id, key)? {
            Value::Int(v) => Some(v),
            Value::String(s) => parse_int(s.trim()),
            _ => None,
        }
    }

    /// A float field (an int field is converted).
    #[must_use]
    pub fn float(&self, id: EntityId, key: &str) -> Option<f32> {
        match self.field(id, key)? {
            Value::Float(v) => Some(v),
            Value::Int(v) => Some(v as f32),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    /// A text field, or any field's stored text.
    #[must_use]
    pub fn string(&self, id: EntityId, key: &str) -> Option<&str> {
        match self.field(id, key)? {
            Value::String(s) => Some(s),
            _ => self.raw(id, key),
        }
    }

    /// A colour field, 0–1 per channel.
    #[must_use]
    pub fn color(&self, id: EntityId, key: &str) -> Option<Vec3> {
        match self.field(id, key)? {
            Value::Color(c) => Some(c),
            Value::String(s) => parse_vec3(s).map(|c| c / 255.0),
            _ => None,
        }
    }

    /// A point field in file units, as stored: use it for vectors such as
    /// angles.
    #[must_use]
    pub fn point(&self, id: EntityId, key: &str) -> Option<Vec3> {
        match self.field(id, key)? {
            Value::Point(p) => Some(p),
            Value::String(s) => parse_vec3(s),
            _ => None,
        }
    }

    /// A point field as a world position in metres.
    #[must_use]
    pub fn position(&self, id: EntityId, key: &str) -> Option<Vec3> {
        self.point(id, key).map(|p| p * self.metres_per_unit)
    }

    /// A model reference; `None` for none or an unknown name.
    #[must_use]
    pub fn model(&self, id: EntityId, key: &str) -> Option<ModelId> {
        match self.field(id, key)? {
            Value::Model(m) => m,
            Value::String(s) => self.model_named(s.trim()),
            _ => None,
        }
    }

    /// An entity reference; `None` for none or an unknown name.
    #[must_use]
    pub fn entity(&self, id: EntityId, key: &str) -> Option<EntityId> {
        match self.field(id, key)? {
            Value::Entity(e) => e,
            Value::String(s) => self.by_name(s.trim()),
            _ => None,
        }
    }

    /// The model owned by the "%Model%" entity of this name.
    fn model_named(&self, name: &str) -> Option<ModelId> {
        let entity = self.get(self.by_name(name)?)?;
        entity.model.filter(|_| entity.class == MODEL_CLASS)
    }
}

fn find<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

fn parse_int(text: &str) -> Option<i64> {
    text.parse().ok().or_else(|| {
        let f: f64 = text.parse().ok()?;
        f.is_finite().then_some(f.trunc() as i64)
    })
}

fn parse_vec3(text: &str) -> Option<Vec3> {
    let mut numbers = text.split_whitespace().map(str::parse::<f32>);
    let v = Vec3::new(
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
    );
    numbers.next().is_none().then_some(v)
}

fn read_pairs(pairs: &Json) -> Vec<(String, String)> {
    let Some(pairs) = pairs.as_array() else {
        return Vec::new();
    };
    pairs
        .iter()
        .filter_map(|pair| {
            let [k, v] = pair.as_array()?.as_slice() else {
                return None;
            };
            Some((k.as_str()?.to_owned(), v.as_str()?.to_owned()))
        })
        .collect()
}

fn read_classes(classes: &Json) -> BTreeMap<String, Vec<FieldDef>> {
    let Some(classes) = classes.as_object() else {
        return BTreeMap::new();
    };
    classes
        .iter()
        .map(|(class, fields)| {
            let fields = fields.as_array().map_or(&[][..], Vec::as_slice);
            let defs = fields
                .iter()
                .filter_map(|f| {
                    let text = |key| f.get(key).and_then(Json::as_str);
                    Some(FieldDef {
                        name: text("name")?.to_owned(),
                        kind: field_type(text("type")?),
                        default: text("default").unwrap_or_default().to_owned(),
                    })
                })
                .collect();
            (class.clone(), defs)
        })
        .collect()
}

fn field_type(name: &str) -> FieldType {
    match name {
        "int" => FieldType::Int,
        "float" => FieldType::Float,
        "point" => FieldType::Point,
        "color" => FieldType::Color,
        "string" => FieldType::String,
        "model" => FieldType::Model,
        "ptr" => FieldType::Pointer,
        class => FieldType::Entity(class.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsers() {
        assert_eq!(parse_int("12"), Some(12));
        assert_eq!(parse_int("-3.7"), Some(-3));
        assert_eq!(parse_int("x"), None);
        assert_eq!(parse_vec3("1 2.5 -3"), Some(Vec3::new(1.0, 2.5, -3.0)));
        assert_eq!(parse_vec3("1 2"), None);
        assert_eq!(parse_vec3("1 2 3 4"), None);
        assert_eq!(
            field_type("PathPoint"),
            FieldType::Entity("PathPoint".into())
        );
    }
}
