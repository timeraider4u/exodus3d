//! Sounds held in memory, ready to play.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use assets::{AssetError, AssetPath, AssetSource};
use kira::Frame;
use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};

use crate::wav::{self, WavError};

/// A decoded sound, held in memory. Cloning it is cheap: clones share the
/// samples.
///
/// Sounds are always decoded whole, because browsers cannot stream them
/// (`docs/BRIEF.md`, Web browser support).
#[derive(Clone)]
pub struct Sound {
    pub(crate) data: StaticSoundData,
    channels: u16,
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("sample_rate", &self.sample_rate())
            .field("channels", &self.channels)
            .field("frames", &self.frames())
            .finish()
    }
}

/// Why a sound could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The asset source could not provide the file.
    Asset(AssetError),
    /// The file is not a `.wav` file this crate can read.
    Wav {
        /// The asset that failed.
        path: AssetPath,
        /// What is wrong with it.
        error: WavError,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asset(e) => e.fmt(f),
            Self::Wav { path, error } => write!(f, "cannot read sound {path}: {error}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Asset(e) => Some(e),
            Self::Wav { error, .. } => Some(error),
        }
    }
}

impl Sound {
    /// Decodes a `.wav` file held in memory.
    pub fn from_wav(bytes: &[u8]) -> Result<Self, WavError> {
        let decoded = wav::decode(bytes)?;
        let frames: Arc<[Frame]> = decoded
            .frames
            .iter()
            .map(|&[left, right]| Frame { left, right })
            .collect();
        Ok(Self {
            data: StaticSoundData {
                sample_rate: decoded.sample_rate,
                frames,
                settings: StaticSoundSettings::default(),
                slice: None,
            },
            channels: decoded.channels,
        })
    }

    /// Loads and decodes a `.wav` file from an asset source.
    pub async fn load(source: &impl AssetSource, path: &AssetPath) -> Result<Self, LoadError> {
        let bytes = source.load(path).await.map_err(LoadError::Asset)?;
        Self::from_wav(&bytes).map_err(|error| LoadError::Wav {
            path: path.clone(),
            error,
        })
    }

    /// Samples per second of the file.
    pub fn sample_rate(&self) -> u32 {
        self.data.sample_rate
    }

    /// Channels of the file: 1 (mono) or 2 (stereo). Mono sounds are played
    /// the same on both sides before panning.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Number of frames (one sample per channel).
    pub fn frames(&self) -> usize {
        self.data.frames.len()
    }

    /// Playing time at a rate of 1.
    pub fn duration(&self) -> Duration {
        self.data.duration()
    }
}
