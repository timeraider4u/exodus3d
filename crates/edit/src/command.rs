//! Every change to a document is a [`Command`]. Commands are plain data,
//! written as JSON with a `do` field (`{"do": "move", "delta": [16, 0,
//! 0]}`), so that tests, scripts and other programs drive the editor the
//! same way its window does.

use brush::geometry::V3;
use serde::{Deserialize, Serialize};

use crate::brushes::BrushChange;
use crate::change::{Axis, Side};
use crate::content::{BrushId, EntityId};
use crate::faces::FaceChange;
use crate::groups::GroupChange;
use crate::selection::{FaceRef, How};
use crate::settings::{Adjustment, Grid};
use crate::sky::Sky;

/// One command. Section numbers refer to `EDITOR_WORKFLOWS.md`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Command {
    /// Takes back the last step (1.5).
    Undo,
    /// Brings back the last step undone.
    Redo,
    /// Starts a group of commands that undo as one step, such as a drag.
    BeginGroup {
        /// What undo calls the step.
        label: String,
    },
    /// Ends the group.
    EndGroup,

    /// Selects brushes and entities (1.4).
    Select {
        /// Brushes.
        #[serde(default)]
        brushes: Vec<BrushId>,
        /// Point entities.
        #[serde(default)]
        entities: Vec<EntityId>,
        /// How they combine with the selection.
        #[serde(default)]
        how: How,
    },
    /// Selects faces (face adjustment).
    SelectFaces {
        /// The faces.
        faces: Vec<FaceRef>,
        /// How they combine with the selection.
        #[serde(default)]
        how: How,
    },
    /// Selects everything visible (Ctrl+A).
    SelectAll,
    /// Deselects everything (Ctrl+D).
    DeselectAll,
    /// Selects the next brush or face in level order (Right arrow).
    SelectNext,
    /// Selects the previous one (Left arrow).
    SelectPrevious,
    /// Selects what lies wholly inside a box (a rectangle in a flat view).
    SelectInside {
        /// The box's lower corner.
        min: V3,
        /// Its upper corner.
        max: V3,
        /// How it combines with the selection.
        #[serde(default)]
        how: How,
    },
    /// Selects or deselects a group's members (1.9).
    SelectGroup {
        /// The group.
        id: u32,
        /// Select, or deselect.
        select: bool,
    },
    /// Selects or deselects a model's brushes (1.9).
    SelectModel {
        /// The model.
        name: String,
        /// Select, or deselect.
        select: bool,
    },

    /// Sets the grid and snapping (1.6).
    SetGrid(Grid),
    /// Switches between brush and face adjustment (Page Down).
    SetAdjustment(Adjustment),
    /// Chooses the group that receives new items.
    SetCurrentGroup {
        /// The group.
        id: u32,
    },
    /// Chooses the texture of new brushes.
    SetTexture {
        /// The texture.
        name: String,
    },
    /// Takes a face's texture as the current one (Shift+click).
    PickTexture {
        /// The face.
        face: FaceRef,
    },

    /// Adds a box brush with the current texture and group (1.7).
    AddBox {
        /// Lower corner.
        min: V3,
        /// Upper corner.
        max: V3,
    },
    /// Moves the selection, snapping to the grid (1.5, 1.6).
    Move {
        /// How far.
        delta: V3,
    },
    /// Turns the selection (1.5).
    Rotate {
        /// About which axis.
        axis: Axis,
        /// By how much, counter-clockwise looking down the axis.
        degrees: f64,
        /// Through which point; the centre of the selection by default.
        #[serde(default)]
        about: Option<V3>,
    },
    /// Turns the selection a quarter turn about `axis` through the centre
    /// of its box, whatever the rotation snap (Rotate 90, 1.5).
    Rotate90 {
        /// About which axis, counter-clockwise looking down the axis.
        axis: Axis,
    },
    /// Scales the selection to a new box (1.5).
    Scale {
        /// The new lower corner.
        min: V3,
        /// The new upper corner.
        max: V3,
    },
    /// Slants the selection (1.5).
    Shear {
        /// The axis positions move along.
        axis: Axis,
        /// The axis the move grows along.
        along: Axis,
        /// How far the side that is not fixed moves.
        amount: f64,
        /// The side along `along` that stays in place.
        #[serde(default)]
        fixed: Side,
    },
    /// Scales the whole level (1.5).
    ScaleWorld {
        /// The factor.
        factor: f64,
    },
    /// Deletes the selection.
    Delete,
    /// Copies the selection to the clipboard.
    Copy,
    /// Copies the selection to the clipboard and deletes it.
    Cut,
    /// Adds the clipboard's contents.
    Paste {
        /// Where, relative to where they were copied.
        #[serde(default)]
        offset: V3,
    },
    /// Copies the selection in place and moves the copy (Shift+drag, and
    /// Copy Current for entities).
    Duplicate {
        /// How far to move the copy.
        #[serde(default)]
        offset: V3,
    },
    /// Puts the selected brushes last in the brush order (N).
    MakeNewest,
    /// Changes the selected brushes' attributes (1.5).
    SetBrushAttributes(BrushChange),
    /// Changes the selected faces (1.8).
    SetFaceAttributes(FaceChange),
    /// Gives the selected faces a texture (1.8).
    ApplyTexture {
        /// The texture.
        name: String,
    },
    /// Restores the selected faces' default mapping (1.5, 1.8).
    ResetFaces,

    /// Places an entity (1.10).
    AddEntity {
        /// Its class.
        class: String,
        /// Its position.
        at: V3,
    },
    /// Sets a field of the selected entities (1.10).
    SetField {
        /// The key.
        key: String,
        /// The value.
        value: String,
    },
    /// Removes a field from the selected entities.
    RemoveField {
        /// The key.
        key: String,
    },

    /// Adds a group, which becomes the current group (1.9).
    CreateGroup {
        /// Its name.
        name: String,
    },
    /// Deletes a group; its members go to the default group.
    DeleteGroup {
        /// The group.
        id: u32,
    },
    /// Puts the selection into a group (0 is the default group).
    AddToGroup {
        /// The group.
        id: u32,
    },
    /// Changes a group's settings.
    EditGroup {
        /// The group.
        id: u32,
        /// The change.
        change: GroupChange,
    },

    /// Makes a model of the selected brushes (1.9).
    AddModel {
        /// Its unique name.
        name: String,
    },
    /// Deletes a model; its brushes go back to the world.
    DeleteModel {
        /// The model.
        name: String,
    },
    /// Adds the selected brushes to a model.
    AddToModel {
        /// The model.
        name: String,
    },
    /// Takes the selected brushes out of their models.
    RemoveFromModel,
    /// Copies a model under a new name.
    CloneModel {
        /// The model.
        name: String,
        /// The copy's name.
        new_name: String,
    },
    /// Sets the point a model turns about.
    SetModelOrigin {
        /// The model.
        name: String,
        /// The new origin.
        origin: V3,
    },
    /// Locks or unlocks a model or its origin.
    LockModel {
        /// The model.
        name: String,
        /// Lock against changes.
        #[serde(default)]
        locked: Option<bool>,
        /// Lock the origin.
        #[serde(default)]
        origin_locked: Option<bool>,
    },
    /// Shows a model at one of its keys.
    ShowKey {
        /// The model.
        name: String,
        /// The key's time in seconds.
        time: f64,
    },
    /// Deletes a key of a model.
    DeleteKey {
        /// The model.
        name: String,
        /// The key's time in seconds.
        time: f64,
    },
    /// Adds an event to a model's motion.
    AddEvent {
        /// The model.
        name: String,
        /// Its time in seconds.
        time: f64,
        /// Its text.
        text: String,
    },
    /// Deletes an event.
    DeleteEvent {
        /// The model.
        name: String,
        /// Its time in seconds.
        time: f64,
        /// Its text.
        text: String,
    },
    /// Animate: starts recording a key of a model.
    StartAnimating {
        /// The model.
        name: String,
    },
    /// Stop Animating: stores the recorded key.
    StopAnimating {
        /// The key's time in seconds, above 0.
        time: f64,
        /// Replace a key at that time.
        #[serde(default)]
        replace: bool,
    },
    /// Stops recording without a key.
    CancelAnimating,

    /// Sets the sky (1.9).
    SetSky(Sky),
    /// Adds another level's contents (File > Import, prefabs, 1.11).
    Import {
        /// The `.map` text.
        map: String,
        /// The side file's text, if there is one.
        #[serde(default)]
        extras: Option<String>,
        /// How far to move the contents.
        #[serde(default)]
        offset: V3,
    },
}

impl Command {
    /// What undo calls the step this command makes.
    pub fn label(&self) -> &str {
        match self {
            Self::BeginGroup { label } => label,
            Self::Move { .. } => "move",
            Self::Rotate { .. } | Self::Rotate90 { .. } => "rotate",
            Self::Scale { .. } => "scale",
            Self::Shear { .. } => "shear",
            Self::Delete | Self::Cut => "delete",
            Self::Paste { .. } | Self::Duplicate { .. } | Self::Import { .. } => "add",
            Self::StartAnimating { .. } => "animate",
            _ => "change",
        }
    }

    /// Whether the command may run while a model's key is recorded. This
    /// is the one check: the commands themselves do not repeat it.
    pub(crate) fn while_recording(&self) -> bool {
        matches!(
            self,
            Self::Move { .. }
                | Self::Rotate { .. }
                | Self::Rotate90 { .. }
                | Self::StopAnimating { .. }
                | Self::CancelAnimating
                | Self::SetGrid(_)
                | Self::SetTexture { .. }
        )
    }
}
