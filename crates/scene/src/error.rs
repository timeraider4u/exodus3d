use std::fmt;

use assets::AssetError;

/// Why a scene could not be loaded.
#[derive(Debug)]
#[non_exhaustive]
pub enum SceneError {
    /// The asset source could not deliver the file.
    Asset(AssetError),
    /// The file is not valid glTF, as reported by the glTF reader.
    Gltf(String),
    /// The file is valid glTF but uses something this crate does not read,
    /// or its data is inconsistent.
    Unsupported(String),
    /// An embedded image could not be decoded.
    Image {
        /// The image's index in the file.
        index: usize,
        /// What went wrong.
        reason: String,
    },
    /// The scene could not be written as `.glb`.
    Write(String),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asset(error) => write!(f, "{error}"),
            Self::Gltf(reason) => write!(f, "not a valid glTF file: {reason}"),
            Self::Unsupported(reason) => write!(f, "unsupported glTF content: {reason}"),
            Self::Image { index, reason } => write!(f, "image {index}: {reason}"),
            Self::Write(reason) => write!(f, "cannot write the scene: {reason}"),
        }
    }
}

impl std::error::Error for SceneError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Asset(error) => Some(error),
            _ => None,
        }
    }
}

impl From<AssetError> for SceneError {
    fn from(error: AssetError) -> Self {
        Self::Asset(error)
    }
}

pub(crate) fn unsupported(reason: impl Into<String>) -> SceneError {
    SceneError::Unsupported(reason.into())
}
