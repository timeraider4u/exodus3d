//! The tabs of the command panel, docked at the side of a level window
//! (`EDITOR_WORKFLOWS.md` 1.1).

/// Tabs in the command panel.
pub const TAB_COUNT: usize = 6;

/// A tab of the command panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// New brushes, entities and prefab objects.
    Template,
    /// The texture browser.
    Textures,
    /// Brush groups.
    Groups,
    /// Messages from the compiler and the editor.
    Console,
    /// Moving brush models and their animation.
    Models,
    /// The sky around the level.
    Sky,
}

impl Tab {
    /// Every tab, in the order the panel shows them.
    pub const ALL: [Self; TAB_COUNT] = [
        Self::Template,
        Self::Textures,
        Self::Groups,
        Self::Console,
        Self::Models,
        Self::Sky,
    ];

    /// The name the designer sees.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Template => "Template",
            Self::Textures => "Textures",
            Self::Groups => "Groups",
            Self::Console => "Console",
            Self::Models => "Models",
            Self::Sky => "Sky",
        }
    }

    /// Where the tab stands in [`Tab::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }
}

#[cfg(test)]
mod tests {
    use super::Tab;

    #[test]
    fn each_tab_stands_at_its_index() {
        for (i, tab) in Tab::ALL.into_iter().enumerate() {
            assert_eq!(tab.index(), i);
        }
    }
}
