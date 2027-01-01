//! The level editor's command layer, with no user interface.
//!
//! A [`Document`] holds a level as `brush` reads and writes it (a Valve
//! 220 `.map` with its side file), the selection, the editing settings,
//! the clipboard and the undo history. It changes only through
//! [`Command`]s, which are plain data that can be written as JSON: the
//! editor's window turns mouse and keys into commands, and tests and other
//! programs send the same commands. Every change can be undone, and a
//! refused command changes nothing.
//!
//! What the commands do follows `EDITOR_WORKFLOWS.md` section 1 (the old
//! level editor) and the level formats of `FORMAT_SPEC.md` section 6.
//! Positions are in the map's axes and units: Z up, one unit is one
//! centimetre in the engine.

mod animate;
mod brushes;
mod change;
mod command;
mod content;
mod definitions;
mod dispatch;
mod document;
mod entities;
mod faces;
mod fragment;
mod groups;
mod history;
mod models;
mod selection;
mod settings;
mod sky;
mod transform;

pub use animate::{SAME_TIME, key_times};
pub use brushes::BrushChange;
pub use change::{Axis, Side};
pub use command::Command;
pub use content::{
    Brush, BrushId, Content, DEFAULT_FACE_LIGHT, DEFAULT_GROUP, Entity, EntityId, EntityMeta, Face,
    LevelInfo, MAX_CHANNEL, NO_NAME, WHOLE_TOLERANCE, new_face_extras,
};
pub use definitions::{
    CAMERA_DEFAULT_ANGLES, Class, ContentName, Definitions, DefinitionsError,
    FORMAT as DEFINITIONS_FORMAT, Field, FieldType, MAX_DEFINITIONS_BYTES, Role,
    VERSION as DEFINITIONS_VERSION, built_in,
};
pub use document::{Document, EditError, Outcome};
pub use entities::parse_point;
pub use faces::FaceChange;
pub use groups::GroupChange;
pub use history::MAX_UNDO_STEPS;
pub use selection::{
    ENTITY_HIDDEN, ENTITY_LOCKED, ENTITY_PICK_RADIUS, FaceRef, Hit, How, Selection,
};
pub use settings::{Adjustment, DEFAULT_TEXTURE, GRID_SIZES, Grid, ROTATION_SNAPS, Settings};
pub use sky::{SIDES, Sky, SkySide};
