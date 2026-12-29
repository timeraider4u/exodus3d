//! A level as the editor keeps it on disk: a `.map` and its side file.

use std::fmt;

use crate::extras::{Extras, ExtrasError, fingerprint_text};
use crate::map::{MapError, MapFile};

/// A `.map` with its side file, checked to belong together.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// The brushes and entities.
    pub map: MapFile,
    /// What the `.map` cannot hold. `None` for a `.map` made by another
    /// editor without one.
    pub extras: Option<Extras>,
}

/// Why a level could not be read.
#[derive(Debug)]
pub enum LevelError {
    /// The `.map` is not valid.
    Map(MapError),
    /// The side file is not valid.
    Extras(ExtrasError),
    /// The side file describes a different `.map`, for example after
    /// brushes were added or removed in another editor.
    Mismatch(String),
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Map(e) => write!(f, "the .map file: {e}"),
            Self::Extras(e) => e.fmt(f),
            Self::Mismatch(why) => write!(f, "the side file does not fit the .map: {why}"),
        }
    }
}

impl std::error::Error for LevelError {}

impl Level {
    /// Reads a `.map` and, if there is one, its side file.
    pub fn read(map: &str, extras: Option<&str>) -> Result<Self, LevelError> {
        let map = MapFile::read(map).map_err(LevelError::Map)?;
        let extras = extras
            .map(Extras::read)
            .transpose()
            .map_err(LevelError::Extras)?;
        if let Some(extras) = &extras {
            check(&map, extras).map_err(LevelError::Mismatch)?;
        }
        Ok(Self { map, extras })
    }

    /// The `.map` text and the side file's text.
    pub fn write(&self) -> (String, Option<String>) {
        (self.map.write(), self.extras.as_ref().map(Extras::write))
    }

    /// The brushes, counted across the whole `.map`, whose face lines no
    /// longer match the fingerprint in the side file: they were edited in
    /// another editor.
    pub fn changed_brushes(&self) -> Vec<usize> {
        let Some(extras) = &self.extras else {
            return Vec::new();
        };
        let brushes = self.map.entities.iter().flat_map(|e| &e.brushes);
        brushes
            .zip(&extras.brushes)
            .enumerate()
            .filter(|(_, (brush, side))| fingerprint_text(brush.fingerprint()) != side.fingerprint)
            .map(|(i, _)| i)
            .collect()
    }
}

/// Whether the side file's brushes and entities fit the `.map`.
fn check(map: &MapFile, extras: &Extras) -> Result<(), String> {
    let brushes: Vec<(usize, usize)> = map
        .entities
        .iter()
        .enumerate()
        .flat_map(|(i, e)| e.brushes.iter().map(move |b| (i, b.faces.len())))
        .collect();
    if brushes.len() != extras.brushes.len() {
        return Err(format!(
            "the .map has {} brushes, the side file {}",
            brushes.len(),
            extras.brushes.len()
        ));
    }
    for (index, ((entity, faces), side)) in brushes.iter().zip(&extras.brushes).enumerate() {
        if *entity != side.entity {
            return Err(format!(
                "brush {index} is in entity {entity}, the side file says {}",
                side.entity
            ));
        }
        if *faces != side.faces.len() {
            return Err(format!(
                "brush {index} has {faces} faces, the side file {}",
                side.faces.len()
            ));
        }
    }
    let count = map.entities.len();
    if let Some(e) = extras.entities.iter().find(|e| e.entity >= count) {
        return Err(format!(
            "entity {} is not in the .map ({count} entities)",
            e.entity
        ));
    }
    Ok(())
}
