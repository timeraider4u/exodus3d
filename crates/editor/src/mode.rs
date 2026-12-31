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
