use std::io::ErrorKind;
use std::path::PathBuf;

use crate::{AssetError, AssetPath, AssetSource};

/// Assets in a folder on disk. Native builds only.
///
/// [`AssetPath`] rules keep every load inside the folder, although symbolic
/// links inside it are followed. The read itself is a plain blocking file
/// read: on native platforms that is short and does not stall a browser.
#[derive(Debug, Clone)]
pub struct DiskSource {
    root: PathBuf,
}

impl DiskSource {
    /// Loads assets from below `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The folder assets are loaded from.
    #[must_use]
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    fn file_path(&self, path: &AssetPath) -> PathBuf {
        let mut file = self.root.clone();
        file.extend(path.segments());
        file
    }
}

impl AssetSource for DiskSource {
    async fn load(&self, path: &AssetPath) -> Result<Vec<u8>, AssetError> {
        std::fs::read(self.file_path(path)).map_err(|err| match err.kind() {
            ErrorKind::NotFound => AssetError::NotFound(path.clone()),
            _ => AssetError::Read {
                path: path.clone(),
                message: err.to_string(),
            },
        })
    }
}
