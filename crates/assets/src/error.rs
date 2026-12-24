use std::fmt;

use crate::AssetPath;

/// Why an asset could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetError {
    /// The text is not a valid asset path.
    InvalidPath {
        /// The text that was given.
        path: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// No asset exists at this path.
    NotFound(AssetPath),
    /// The asset exists but could not be read.
    Read {
        /// The asset that failed.
        path: AssetPath,
        /// The reason from the operating system or the browser.
        message: String,
    },
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath { path, reason } => {
                write!(f, "invalid asset path {path:?}: {reason}")
            }
            Self::NotFound(path) => write!(f, "asset not found: {path}"),
            Self::Read { path, message } => write!(f, "cannot read asset {path}: {message}"),
        }
    }
}

impl std::error::Error for AssetError {}
