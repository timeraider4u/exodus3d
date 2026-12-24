//! The parts after the brush list: entities, models, groups, sky, compiler
//! settings and the end of the editor state (spec 6.7–6.12).

use crate::actor::Transform;
use crate::error::invalid;
use crate::motion::{Motion, parse_motion_prefix};
use crate::{DecodeNotes, ParseResult};

use super::Version;
use super::tokens::Tokens;

/// An entity (spec 6.7).
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// 0 for a point entity, 1 for a brush-related one.
    pub style: u32,
    /// Position in world coordinates.
    pub origin: [f32; 3],
    /// Editor state: selected, active, hidden, locked.
    pub editor_flags: u32,
    /// The group it belongs to.
    pub group_id: u32,
    /// Keys and values in file order.
    pub pairs: Vec<(String, String)>,
}

impl Entity {
    /// The value of `key`, if present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The entity's class.
    pub fn classname(&self) -> &str {
        self.get("classname").unwrap_or_default()
    }
}

/// A model: brushes that move together (spec 6.8).
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// Unique name.
    pub name: String,
    /// The id brushes refer to.
    pub id: u32,
    /// The motion time the editor shows.
    pub current_key_time: f32,
    /// The current placement; its translation is the model's origin.
    pub transform: Transform,
    /// The motion, if any.
    pub motion: Option<Motion>,
}

/// A group of brushes and entities in the editor (spec 6.9).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The group's name.
    pub name: String,
    /// The id brushes and entities refer to.
    pub id: u32,
    /// Shown in the editor.
    pub visible: bool,
    /// Locked in the editor.
    pub locked: bool,
    /// Drawing colour, R G B 0–255.
    pub color: [f32; 3],
}

/// The sky (spec 6.10).
#[derive(Debug, Clone, PartialEq)]
pub struct Sky {
    /// Use flag and texture name: left, right, top, bottom, front, back.
    pub faces: [(bool, String); 6],
    /// Rotation axis.
    pub axis: [f32; 3],
    /// Rotation speed in degrees per minute.
    pub speed: f32,
    /// Texture scale; 1 before version 1.28.
    pub scale: f32,
}

/// One compiler setting: its keyword and its values as written.
pub type CompileSetting = (String, String);

/// Spec 6.7.
pub(super) fn entities(
    t: &mut Tokens<'_>,
    expected: usize,
    notes: &mut DecodeNotes,
) -> ParseResult<Vec<Entity>> {
    t.keyword("Class")?;
    t.keyword("CEntList")?;
    // An entity takes well over 60 bytes.
    let n = t.keyword_count("EntCount", 60)?;
    if n != expected {
        notes.warnings.push(format!(
            "the header says {expected} entities, the list holds {n}"
        ));
    }
    let _current: i64 = t.keyword_number("CurEnt")?;
    let mut entities = Vec::with_capacity(n);
    for _ in 0..n {
        t.keyword("CEntity")?;
        let style = t.keyword_number("eStyle")?;
        let origin = {
            t.keyword("eOrigin")?;
            let origin = t.vec3("eOrigin")?;
            let _ignored: i64 = t.number("eOrigin")?;
            origin
        };
        let editor_flags = t.keyword_number("eFlags")?;
        let group_id = t.keyword_number("eGroup")?;
        // A pair takes at least "Key k Value """.
        let count = t.keyword_count("ePairCount", 14)?;
        let mut pairs = Vec::with_capacity(count);
        for _ in 0..count {
            t.keyword("Key")?;
            let key = t.next("an entity key")?.text;
            let value = t.keyword_quoted("Value")?;
            pairs.push((key, value));
        }
        t.keyword("End")?;
        t.keyword("CEntity")?;
        entities.push(Entity {
            style,
            origin,
            editor_flags,
            group_id,
            pairs,
        });
    }
    Ok(entities)
}

/// Twelve floats: rotation rows, then translation (spec 5.8).
fn transform(t: &mut Tokens<'_>, what: &str) -> ParseResult<Transform> {
    let mut rotation = [[0f32; 3]; 3];
    for row in &mut rotation {
        *row = t.vec3(what)?;
    }
    Ok(Transform {
        rotation,
        translation: t.vec3(what)?,
    })
}

/// Spec 6.8: `expected` models, each with an embedded text motion.
pub(super) fn models(t: &mut Tokens<'_>, expected: usize) -> ParseResult<Vec<Model>> {
    let mut models = Vec::with_capacity(expected.min(t.rest().len()));
    for _ in 0..expected {
        let name = t.keyword_quoted("Model")?;
        let id = t.keyword_number("ModelId")?;
        let at = t.position();
        if id == 0 {
            return Err(invalid(at, format!("model {name:?} has id 0")));
        }
        let current_key_time = t.keyword_float("CurrentKeyTime")?;
        t.keyword("Transform")?;
        let transform = transform(t, "Transform")?;
        let at = t.position();
        let motion = match t.keyword_number::<u32>("Motion")? {
            0 => None,
            1 => {
                let start = t.position();
                let (motion, used) = parse_motion_prefix(t.rest()).map_err(|e| match e {
                    crate::ParseError::Invalid { offset, reason } => invalid(
                        start.saturating_add(offset),
                        format!("motion of model {name:?}: {reason}"),
                    ),
                    other => other,
                })?;
                t.advance(used);
                Some(motion)
            }
            other => return Err(invalid(at, format!("Motion {other}, expected 0 or 1"))),
        };
        models.push(Model {
            name,
            id,
            current_key_time,
            transform,
            motion,
        });
    }
    Ok(models)
}

/// Spec 6.9.
pub(super) fn groups(t: &mut Tokens<'_>, expected: usize) -> ParseResult<Vec<Group>> {
    let mut groups = Vec::with_capacity(expected.min(t.rest().len()));
    for _ in 0..expected {
        let name = t.keyword_quoted("Group")?;
        let id = t.keyword_number("GroupId")?;
        let visible = t.keyword_number::<u32>("Visible")? != 0;
        let locked = t.keyword_number::<u32>("Locked")? != 0;
        t.keyword("Color")?;
        let color = t.vec3("Color")?;
        groups.push(Group {
            name,
            id,
            visible,
            locked,
            color,
        });
    }
    Ok(groups)
}

/// Spec 6.10.
pub(super) fn sky(t: &mut Tokens<'_>, version: Version) -> ParseResult<Sky> {
    t.keyword("Sky")?;
    let mut faces: [(bool, String); 6] = Default::default();
    for face in &mut faces {
        let used = t.number::<u32>("a sky flag")? != 0;
        *face = (used, t.quoted("a sky texture")?);
    }
    let axis = {
        t.keyword("Axis")?;
        t.vec3("Axis")?
    };
    let speed = t.keyword_float("Speed")?;
    let scale = if version >= Version(1, 28) {
        t.keyword_float("Scale")?
    } else {
        1.0
    };
    Ok(Sky {
        faces,
        axis,
        speed,
        scale,
    })
}

/// Spec 6.11: the keywords in their fixed order and how many values each
/// has (`MinLight` occurs twice).
const COMPILE: [(&str, usize); 23] = [
    ("Filename", 1),
    ("Vis", 1),
    ("Light", 1),
    ("Bsp", 1),
    ("Preview", 1),
    ("MinLight", 1),
    ("SuppressHidden", 1),
    ("EntitiesOnly", 1),
    ("VisDetail", 1),
    ("Verbose", 1),
    ("ExtraSamples", 1),
    ("LightScale", 1),
    ("Radiosity", 1),
    ("NumBounce", 1),
    ("PatchSize", 1),
    ("FastPatch", 1),
    ("ReflectScale", 1),
    ("MinLight", 3),
    ("VisVerbose", 1),
    ("FullVis", 1),
    ("SortPortals", 1),
    ("BspVerbose", 1),
    ("EntityVerbose", 1),
];

/// Spec 6.11.
pub(super) fn compile_settings(t: &mut Tokens<'_>) -> ParseResult<Vec<CompileSetting>> {
    t.keyword("CompileInfo")?;
    let mut settings = Vec::with_capacity(COMPILE.len());
    for (keyword, count) in COMPILE {
        t.keyword(keyword)?;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            let token = t.next(keyword)?;
            if keyword != "Filename" && token.quoted {
                return Err(invalid(token.at, format!("{keyword}: expected a number")));
            }
            values.push(token.text);
        }
        settings.push((keyword.to_owned(), values.join(" ")));
    }
    Ok(settings)
}

/// Spec 6.12: skips the editor state up to its last two values,
/// `DrawScale` and `LightmapScale`, which must end the file (spec 6.2).
pub(super) fn editor_state_end(t: &mut Tokens<'_>) -> ParseResult<(f32, f32)> {
    t.keyword("ShowGroups")?;
    loop {
        if t.at_end() {
            return Err(invalid(t.position(), "the file ends before DrawScale"));
        }
        if t.peek_is("DrawScale") {
            break;
        }
        t.next("the editor state")?;
    }
    let draw_scale = t.keyword_float("DrawScale")?;
    let lightmap_scale = t.keyword_float("LightmapScale")?;
    if !t.at_end() {
        return Err(invalid(t.position(), "text follows LightmapScale"));
    }
    Ok((draw_scale, lightmap_scale))
}
