//! Editing settings that are not part of the level: the grid and snapping
//! (`EDITOR_WORKFLOWS.md` 1.6), the adjustment mode (1.2), the axis locks
//! (1.5), and the current group (1.9) and texture (1.8).

use serde::{Deserialize, Serialize};

use crate::content::DEFAULT_GROUP;
use crate::document::{Document, EditError};

/// The grid steps the designer can choose, in units (1.6).
pub const GRID_SIZES: [u32; 6] = [1, 2, 4, 8, 16, 32];
/// The rotation snaps offered in degrees (1.6); any other angle above 0
/// can be typed.
pub const ROTATION_SNAPS: [f64; 5] = [15.0, 30.0, 45.0, 60.0, 90.0];
/// The largest rotation snap, a full turn.
const FULL_TURN: f64 = 360.0;
/// The texture of new brushes until the designer picks one.
pub const DEFAULT_TEXTURE: &str = "default";

/// The grid and snapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    /// Snap To Grid: moves and scales snap to the grid.
    pub snap: bool,
    /// The grid step in units, one of [`GRID_SIZES`].
    pub size: u32,
    /// The rotation snap in degrees.
    pub rotation_snap: f64,
    /// Whether rotations snap too.
    pub snap_rotation: bool,
    /// Axis locks X, Y and Z: a locked axis does not change while moving,
    /// scaling or shearing.
    pub locked_axes: [bool; 3],
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            snap: true,
            size: 8,
            rotation_snap: 15.0,
            snap_rotation: true,
            locked_axes: [false; 3],
        }
    }
}

/// What a click selects and what changes work on (1.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adjustment {
    /// Whole brushes.
    #[default]
    Brushes,
    /// Single faces, for texturing.
    Faces,
}

/// The editing settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The grid and snapping.
    pub grid: Grid,
    /// Brush or face adjustment.
    pub adjustment: Adjustment,
    /// The group that receives new brushes and entities.
    pub current_group: u32,
    /// The texture of new brushes and of Apply.
    pub texture: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            grid: Grid::default(),
            adjustment: Adjustment::default(),
            current_group: DEFAULT_GROUP,
            texture: DEFAULT_TEXTURE.to_owned(),
        }
    }
}

impl Grid {
    /// The grid step when snapping, or 1 unit, since positions are kept
    /// whole without it (1.6).
    pub fn step(&self) -> f64 {
        if self.snap { f64::from(self.size) } else { 1.0 }
    }

    /// `degrees` snapped to the rotation snap, when rotations snap.
    pub fn snap_angle(&self, degrees: f64) -> f64 {
        if self.snap_rotation {
            (degrees / self.rotation_snap).round() * self.rotation_snap
        } else {
            degrees
        }
    }

    fn check(&self) -> Result<(), EditError> {
        if !GRID_SIZES.contains(&self.size) {
            return Err(EditError::Invalid(format!(
                "the grid step must be one of {GRID_SIZES:?}, not {}",
                self.size
            )));
        }
        if !(self.rotation_snap > 0.0 && self.rotation_snap <= FULL_TURN) {
            return Err(EditError::Invalid(format!(
                "the rotation snap must lie above 0 and at most {FULL_TURN} degrees"
            )));
        }
        Ok(())
    }
}

impl Document {
    pub(crate) fn set_grid(&mut self, grid: Grid) -> Result<(), EditError> {
        grid.check()?;
        self.settings.grid = grid;
        Ok(())
    }

    pub(crate) fn set_adjustment(&mut self, adjustment: Adjustment) {
        if adjustment != self.settings.adjustment {
            self.settings.adjustment = adjustment;
            self.selection.clear();
        }
    }

    pub(crate) fn set_current_group(&mut self, id: u32) -> Result<(), EditError> {
        self.group(id)?;
        self.settings.current_group = id;
        Ok(())
    }

    pub(crate) fn set_texture(&mut self, name: String) -> Result<(), EditError> {
        if name.trim().is_empty() {
            return Err(EditError::Invalid("a texture needs a name".to_owned()));
        }
        self.settings.texture = name;
        Ok(())
    }
}
