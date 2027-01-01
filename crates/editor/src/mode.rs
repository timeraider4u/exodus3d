//! The editor's modes and the mode bar (`EDITOR_WORKFLOWS.md` 1.2).

use egui::Key;

/// What a drag in a pane does. Exactly one mode is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Drags move the view.
    Camera,
    /// Drags select and change brushes, faces and entities.
    Selection,
    /// Drags place and shape a new brush or entity.
    Template,
}

impl Mode {
    /// Every mode, in the order the mode bar shows them.
    pub const ALL: [Self; 3] = [Self::Camera, Self::Selection, Self::Template];

    /// The name the designer sees.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::Selection => "Selection",
            Self::Template => "Template",
        }
    }

    /// The key that switches to the mode.
    #[must_use]
    pub fn key(self) -> Key {
        match self {
            Self::Camera => Key::C,
            Self::Selection => Key::A,
            Self::Template => Key::T,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Mode;

    #[test]
    fn each_mode_has_its_own_name_and_key() {
        for (i, a) in Mode::ALL.iter().enumerate() {
            for b in &Mode::ALL[i + 1..] {
                assert_ne!(a.label(), b.label());
                assert_ne!(a.key(), b.key());
            }
        }
    }
}

/// What a drag does to the selection in Selection mode (1.2). Without a
/// tool, a drag selects by rectangle and Shift+drag copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Left drag moves, right drag turns.
    MoveRotate,
    /// A left drag on a side or corner of the selection's box resizes it.
    Scale,
    /// A left drag on an edge of the selection's box slants it.
    Shear,
}

impl Tool {
    /// Every tool, in the order the mode bar shows them.
    pub const ALL: [Self; 3] = [Self::MoveRotate, Self::Scale, Self::Shear];

    /// The name the designer sees.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::MoveRotate => "Move/Rotate",
            Self::Scale => "Scale",
            Self::Shear => "Shear",
        }
    }

    /// The key that chooses the tool, or puts it away again.
    #[must_use]
    pub fn key(self) -> Key {
        match self {
            Self::MoveRotate => Key::M,
            Self::Scale => Key::L,
            Self::Shear => Key::R,
        }
    }
}

#[cfg(test)]
mod tool_tests {
    use super::{Mode, Tool};

    #[test]
    fn each_tool_has_its_own_name_and_a_key_no_mode_uses() {
        for (i, a) in Tool::ALL.iter().enumerate() {
            for b in &Tool::ALL[i + 1..] {
                assert_ne!(a.label(), b.label());
                assert_ne!(a.key(), b.key());
            }
            assert!(Mode::ALL.iter().all(|m| m.key() != a.key()));
        }
    }
}
