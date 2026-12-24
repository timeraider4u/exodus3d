use std::collections::HashMap;

use crate::{AssetError, AssetPath, AssetSource};

/// Assets held in memory: for tests, and for assets built into a program.
#[derive(Debug, Clone, Default)]
pub struct MemorySource {
    files: HashMap<AssetPath, Vec<u8>>,
}

impl MemorySource {
    /// An empty source.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces the asset at `path`.
    pub fn insert(&mut self, path: AssetPath, bytes: impl Into<Vec<u8>>) {
        self.files.insert(path, bytes.into());
    }

    /// Adds or replaces an asset, builder style.
    #[must_use]
    pub fn with(mut self, path: AssetPath, bytes: impl Into<Vec<u8>>) -> Self {
        self.insert(path, bytes);
        self
    }
}

impl AssetSource for MemorySource {
    async fn load(&self, path: &AssetPath) -> Result<Vec<u8>, AssetError> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| AssetError::NotFound(path.clone()))
    }
}
