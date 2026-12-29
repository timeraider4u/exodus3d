//! The level's brushes in one list, each with what the build needs: its
//! owner, its flags and its faces' properties.

use crate::Level;
use crate::extras::{FaceExtras, brush_flags};
use crate::map::{MapBrush, MapEntity};

use super::faces::Owner;

/// The class of the entities whose brushes form a moving model.
pub(crate) const MODEL_CLASS: &str = "func_model";

/// The key of a `func_group` that gives its brushes' flags when there is
/// no side file, as `migrate maps` writes it.
const GROUP_FLAGS_KEY: &str = "brush_flags";

/// One brush of the level.
pub(crate) struct BrushInput<'a> {
    pub(crate) brush: &'a MapBrush,
    pub(crate) owner: Owner,
    /// Brush flags (spec 6.5).
    pub(crate) flags: u32,
    /// Properties of each face, when the side file has them.
    pub(crate) faces: &'a [Option<FaceExtras>],
}

/// The level, read for building.
pub(crate) struct Input<'a> {
    pub(crate) level: &'a Level,
    /// Every brush, counted across the whole `.map`.
    pub(crate) brushes: Vec<BrushInput<'a>>,
}

fn owner(index: usize, entity: &MapEntity) -> Owner {
    if entity.classname() == MODEL_CLASS {
        Owner::Model(index)
    } else {
        Owner::World
    }
}

impl<'a> Input<'a> {
    pub(crate) fn new(level: &'a Level) -> Self {
        let side = level.extras.as_ref().map(|e| e.brushes.as_slice());
        let mut brushes = Vec::new();
        for (index, entity) in level.map.entities.iter().enumerate() {
            let group_flags = entity
                .get(GROUP_FLAGS_KEY)
                .and_then(|v| v.trim().parse::<u32>().ok());
            for brush in &entity.brushes {
                let extras = side.and_then(|s| s.get(brushes.len()));
                brushes.push(BrushInput {
                    brush,
                    owner: owner(index, entity),
                    flags: extras
                        .map(|b| b.flags)
                        .or(group_flags)
                        .unwrap_or(brush_flags::SOLID),
                    faces: extras.map_or(&[], |b| b.faces.as_slice()),
                });
            }
        }
        Self { level, brushes }
    }
}
