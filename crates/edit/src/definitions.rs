//! Entity classes: their fields, field types, defaults and icons, from a
//! JSON file per game, plus the four classes the old editor always defined
//! (spec 7.2). The file takes the place of the old C headers; its fields
//! mean what the header pragmas meant there.
//!
//! ```json
//! { "format": "exodus3d entity definitions", "version": 1,
//!   "contents": [ { "name": "Water", "bit": 65536 } ],
//!   "classes": [ { "name": "Door", "icon": "door.png", "fields": [
//!     { "name": "origin", "type": "point", "role": "origin" },
//!     { "name": "Model", "type": "model" },
//!     { "name": "Target", "type": "entity", "class": "Trigger" },
//!     { "name": "Speed", "type": "float", "default": "1", "doc": "seconds" },
//!     { "name": "State", "type": "int", "published": false } ] } ] }
//! ```

use std::fmt;

use brush::map::keys::{ANGLES_KEY, CAMERA_CLASS, ORIGIN_KEY};
use serde::{Deserialize, Serialize};

/// The `format` value of every definitions file.
pub const FORMAT: &str = "exodus3d entity definitions";
/// The definitions version this crate reads.
pub const VERSION: u32 = 1;
/// The Camera entity's `angles` when nothing set them (spec 7.2).
pub const CAMERA_DEFAULT_ANGLES: &str = "180 0 0";
/// The largest definitions file read, in bytes.
pub const MAX_DEFINITIONS_BYTES: usize = 4 << 20;

/// A field's type (spec 7.2's type names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    /// A whole number; also yes/no switches as 0 and 1.
    Int,
    /// A number.
    Float,
    /// A colour, three numbers 0–255.
    Color,
    /// A point, three numbers.
    Point,
    /// Free text.
    String,
    /// The name of a model.
    Model,
    /// The `%name%` of an entity of the field's `class`.
    Entity,
}

/// What the editor does with a field besides showing it (spec 7.2's
/// field pragmas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The entity's position: moved when the entity is moved.
    Origin,
    /// Its rotation in degrees about x, y and z.
    Angles,
    /// A cone angle, drawn for spot lights.
    Arc,
    /// A radius, drawn around the entity.
    Radius,
}

fn yes() -> bool {
    true
}

/// One field of a class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// The key it is stored under.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub kind: FieldType,
    /// For [`FieldType::Entity`]: the class the entity must have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The value of a new entity's field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Whether the entity editor shows it.
    #[serde(default = "yes")]
    pub published: bool,
    /// What the editor does with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Help text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
}

/// One entity class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Class {
    /// Its name, the entities' `classname`.
    pub name: String,
    /// The icon file it is drawn with.
    #[serde(default)]
    pub icon: String,
    /// Its fields in order.
    pub fields: Vec<Field>,
}

/// A name for one of the user content bits of the brush flags (spec 6.5,
/// 7.2), offered as a brush option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentName {
    /// The name, such as "Water".
    pub name: String,
    /// The flag's value, one of bits 16–31.
    pub bit: u32,
}

/// A definitions file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    #[serde(default)]
    contents: Vec<ContentName>,
    classes: Vec<Class>,
}

/// The entity classes the editor knows.
#[derive(Debug, Clone, PartialEq)]
pub struct Definitions {
    /// The classes: those of the file, then the built-in ones it does not
    /// define itself.
    pub classes: Vec<Class>,
    /// The names of the user content bits.
    pub contents: Vec<ContentName>,
}

/// Why a definitions file could not be read.
#[derive(Debug)]
pub enum DefinitionsError {
    /// Larger than [`MAX_DEFINITIONS_BYTES`].
    TooLarge,
    /// Not JSON of the right shape.
    Json(serde_json::Error),
    /// Another format or version.
    Format(String, u32),
    /// A value the file cannot have, such as a content bit below bit 16.
    Invalid(String),
}

impl fmt::Display for DefinitionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "larger than {MAX_DEFINITIONS_BYTES} bytes"),
            Self::Json(e) => write!(f, "not a definitions file: {e}"),
            Self::Format(format, version) => write!(
                f,
                "{format:?} version {version}; only {FORMAT:?} version {VERSION} is read"
            ),
            Self::Invalid(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for DefinitionsError {}

fn field(name: &str, kind: FieldType, default: Option<&str>, role: Option<Role>) -> Field {
    Field {
        name: name.to_owned(),
        kind,
        class: None,
        default: default.map(str::to_owned),
        published: true,
        role,
        doc: String::new(),
    }
}

/// The four classes the old editor always defined, with spec 7.2's
/// fields and defaults.
pub fn built_in() -> Vec<Class> {
    use FieldType::{Color, Int, Point};
    let origin = || field(ORIGIN_KEY, Point, None, Some(Role::Origin));
    let class = |name: &str, fields: Vec<Field>| Class {
        name: name.to_owned(),
        icon: String::new(),
        fields,
    };
    vec![
        class(
            "light",
            vec![
                field("light", Int, Some("150"), None),
                field("color", Color, None, None),
                field("style", Int, None, None),
                origin(),
            ],
        ),
        class(
            "spotlight",
            vec![
                field("DummyRadius", Int, Some("150"), Some(Role::Radius)),
                field("light", Int, Some("150"), None),
                field("color", Color, None, None),
                field("style", Int, None, None),
                origin(),
                field(ANGLES_KEY, Point, Some("0 0 0"), Some(Role::Angles)),
                field("arc", Int, Some("45"), Some(Role::Arc)),
            ],
        ),
        class("ModelOrigin", vec![origin()]),
        class(
            CAMERA_CLASS,
            vec![
                origin(),
                field(
                    ANGLES_KEY,
                    Point,
                    Some(CAMERA_DEFAULT_ANGLES),
                    Some(Role::Angles),
                ),
            ],
        ),
    ]
}

impl Default for Definitions {
    fn default() -> Self {
        Self {
            classes: built_in(),
            contents: Vec::new(),
        }
    }
}

/// Checks names and content bits: every class and field has a name, no
/// two classes and no two fields of a class share one, and each content
/// is one of the user bits.
fn check(file: &File) -> Result<(), String> {
    let user = brush::extras::brush_flags::USER;
    if let Some(c) = file
        .contents
        .iter()
        .find(|c| c.bit & !user != 0 || c.bit == 0)
    {
        return Err(format!(
            "content {:?} is not one of the user bits 16-31",
            c.name
        ));
    }
    for (i, class) in file.classes.iter().enumerate() {
        if class.name.trim().is_empty() {
            return Err("a class has no name".to_owned());
        }
        if file.classes[..i].iter().any(|c| c.name == class.name) {
            return Err(format!("class {:?} is defined twice", class.name));
        }
        for (j, field) in class.fields.iter().enumerate() {
            if field.name.trim().is_empty()
                || class.fields[..j].iter().any(|f| f.name == field.name)
            {
                return Err(format!(
                    "class {:?} has a field with no name or one named twice",
                    class.name
                ));
            }
        }
    }
    Ok(())
}

impl Definitions {
    /// Reads a definitions file; the built-in classes it does not define
    /// are added after its own.
    pub fn read(text: &str) -> Result<Self, DefinitionsError> {
        if text.len() > MAX_DEFINITIONS_BYTES {
            return Err(DefinitionsError::TooLarge);
        }
        let file: File = serde_json::from_str(text).map_err(DefinitionsError::Json)?;
        if file.format != FORMAT || file.version != VERSION {
            return Err(DefinitionsError::Format(file.format, file.version));
        }
        check(&file).map_err(DefinitionsError::Invalid)?;
        let mut classes = file.classes;
        for class in built_in() {
            if !classes.iter().any(|c| c.name == class.name) {
                classes.push(class);
            }
        }
        Ok(Self {
            classes,
            contents: file.contents,
        })
    }

    /// The class named `name`.
    pub fn class(&self, name: &str) -> Option<&Class> {
        self.classes.iter().find(|c| c.name == name)
    }

    /// The field a class keeps its position in.
    pub fn origin_key(&self, class: &str) -> &str {
        self.class(class)
            .and_then(|c| c.fields.iter().find(|f| f.role == Some(Role::Origin)))
            .map_or(ORIGIN_KEY, |f| f.name.as_str())
    }
}
