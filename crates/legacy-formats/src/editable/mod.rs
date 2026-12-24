//! Editable levels, `.3dt` (spec 6): the text files the level editor saves.
//!
//! Versions 1.27 to 1.34 are read (spec 6.13, 6.14); older files lack face
//! properties this reader relies on and are refused with a clear message.
//! The editor state (spec 6.12) is skipped, except for the two default
//! scales at its end.

mod brushes;
mod parts;
mod tokens;

pub use brushes::{Brush, BrushKind, Face, TexInfo, brush_flags};
pub use parts::{CompileSetting, Entity, Group, Model, Sky};

use crate::error::invalid;
use crate::{DecodeNotes, ParseResult};
use tokens::Tokens;

/// A file version, major and minor: 1.31 is `Version(1, 31)`, and 1.4 is
/// `Version(1, 4)`, older than 1.31 (spec 6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32);

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.0, self.1)
    }
}

/// The oldest and newest versions read.
const OLDEST: Version = Version(1, 27);
const NEWEST: Version = Version(1, 34);

/// An editable level (spec 6).
#[derive(Debug, Clone, PartialEq)]
pub struct EditableLevel {
    /// File version.
    pub version: Version,
    /// Texture library path, relative to the level's folder (spec 6.3).
    pub texture_lib: String,
    /// Folders of the entity definition files, separated by `;`.
    pub headers_dir: String,
    /// Version 1.33 and later: actor folder and settings file (spec 6.14).
    pub variant_paths: Option<(String, String)>,
    /// The top-level brushes, in order (spec 6.4).
    pub brushes: Vec<Brush>,
    /// The entities, in order (spec 6.7).
    pub entities: Vec<Entity>,
    /// The models (spec 6.8).
    pub models: Vec<Model>,
    /// The groups (spec 6.9).
    pub groups: Vec<Group>,
    /// The sky (spec 6.10).
    pub sky: Sky,
    /// The compiler settings, in file order (spec 6.11).
    pub compile: Vec<CompileSetting>,
    /// Default texture scale for new faces (spec 6.12).
    pub draw_scale: f32,
    /// Default lightmap scale for new faces (spec 6.12).
    pub lightmap_scale: f32,
    /// Problems that did not stop the reading.
    pub notes: DecodeNotes,
}

impl EditableLevel {
    /// Reads an editable level.
    ///
    /// # Errors
    ///
    /// Returns an error when the text does not follow spec 6.
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut t = Tokens::new(data);
        let version = version(&mut t)?;
        let texture_lib = t.keyword_quoted("TextureLib")?;
        // Spec 6.3: since 1.31.
        let headers_dir = if version >= Version(1, 31) {
            t.keyword_quoted("HeadersDir")?
        } else {
            String::new()
        };
        let variant_paths = if version >= Version(1, 33) {
            Some((t.keyword_quoted("ActorsDir")?, t.keyword_quoted("PawnIni")?))
        } else {
            None
        };
        let entity_count: usize = t.keyword_number("NumEntities")?;
        let model_count: usize = t.keyword_number("NumModels")?;
        let group_count: usize = t.keyword_number("NumGroups")?;
        let brushes = brushes::brush_list(&mut t, version, 0)?;
        let mut notes = DecodeNotes::default();
        let entities = parts::entities(&mut t, entity_count, &mut notes)?;
        let models = parts::models(&mut t, model_count)?;
        let groups = parts::groups(&mut t, group_count)?;
        let sky = parts::sky(&mut t, version)?;
        let compile = parts::compile_settings(&mut t)?;
        let (draw_scale, lightmap_scale) = parts::editor_state_end(&mut t)?;
        let level = Self {
            version,
            texture_lib,
            headers_dir,
            variant_paths,
            brushes,
            entities,
            models,
            groups,
            sky,
            compile,
            draw_scale,
            lightmap_scale,
            notes,
        };
        let mut level = level;
        let found = level.check();
        level.notes.warnings.extend(found);
        Ok(level)
    }

    /// Every simple brush in the level, in file order, with its chain of
    /// group brushes (outermost first).
    pub fn simple_brushes(&self) -> Vec<(Vec<&Brush>, &Brush)> {
        self.brushes
            .iter()
            .flat_map(Brush::simple_brushes)
            .collect()
    }

    /// Spec 6.17: model and group references.
    fn check(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut brushes = Vec::new();
        for top in &self.brushes {
            collect(top, &mut brushes);
        }
        for brush in brushes {
            if brush.model_id != 0 && !self.models.iter().any(|m| m.id == brush.model_id) {
                found.push(format!(
                    "brush {:?} belongs to model {}, which does not exist",
                    brush.name, brush.model_id
                ));
            }
            if brush.group_id != 0 && !self.groups.iter().any(|g| g.id == brush.group_id) {
                found.push(format!(
                    "brush {:?} belongs to group {}, which does not exist",
                    brush.name, brush.group_id
                ));
            }
        }
        found
    }
}

/// Every brush, groups included, depth first.
fn collect<'a>(brush: &'a Brush, out: &mut Vec<&'a Brush>) {
    let mut stack = vec![brush];
    while let Some(b) = stack.pop() {
        out.push(b);
        if let BrushKind::Group(children) = &b.kind {
            stack.extend(children.iter().rev());
        }
    }
}

/// Spec 6.3: `3dtVersion` major.minor, read as two integers.
fn version(t: &mut Tokens<'_>) -> ParseResult<Version> {
    let at = t.keyword("3dtVersion")?;
    let token = t.next("the version")?;
    let parsed = token
        .text
        .split_once('.')
        .and_then(|(major, minor)| Some(Version(major.parse().ok()?, minor.parse().ok()?)));
    let Some(version) = parsed else {
        return Err(invalid(at, format!("{:?} is not a version", token.text)));
    };
    if !(OLDEST..=NEWEST).contains(&version) {
        return Err(invalid(
            at,
            format!("version {version} is not supported; versions {OLDEST} to {NEWEST} are"),
        ));
    }
    Ok(version)
}
