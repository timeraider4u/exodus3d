//! Adding, deleting, copying and reordering brushes and entities, brush
//! attributes, and scaling the whole level (`EDITOR_WORKFLOWS.md` 1.4,
//! 1.5, 1.7).

use std::sync::Arc;

use brush::extras::brush_flags;
use brush::geometry::V3;
use brush::shapes::cuboid;
use glam::DMat3;
use serde::{Deserialize, Serialize};

use crate::change::Targets;
use brush::map::keys::{MODEL_CLASS, NAME_KEY, WORLD_CLASS};

use crate::content::{Brush, BrushId, EntityId, MIN_HULL_SIZE};
use crate::document::{Document, EditError};
use crate::selection::How;
use crate::transform::Affine;

/// A change to the selected brushes' attributes (1.5); `None` keeps one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BrushChange {
    /// A new name.
    #[serde(default)]
    pub name: Option<String>,
    /// New brush flags (spec 6.5), with exactly one type among Solid,
    /// Window, Empty, Cut, Clip and Hint.
    #[serde(default)]
    pub flags: Option<u32>,
    /// A new wall thickness for hollow brushes; values below 1 become 1.
    #[serde(default)]
    pub hull_size: Option<f64>,
}

impl Document {
    /// Adds a box from `min` to `max` to the world, in the current group
    /// with the current texture, and selects it.
    pub(crate) fn add_box(&mut self, min: V3, max: V3) -> Result<(), EditError> {
        let draw_scale = self.content.info.draw_scale;
        let map = cuboid(min, max, &self.settings.texture, draw_scale).ok_or_else(|| {
            EditError::Invalid("a box needs max above min on every axis".to_owned())
        })?;
        let id = self.ids.brush();
        let brush = Brush::new(
            id,
            map,
            self.settings.current_group,
            self.content.info.lightmap_scale,
        );
        self.content_mut().world_mut().brushes.push(Arc::new(brush));
        self.select(&[id], &[], How::Replace)
    }

    /// The selected brushes and entities, each changeable; not while a key
    /// is recorded.
    fn selected_targets(&self) -> Result<Targets, EditError> {
        if self.recording.is_some() {
            return Err(EditError::Recording);
        }
        self.targets()
    }

    /// Deletes the selection. Brush entities, other than the world and
    /// models, that this leaves without brushes go too.
    pub(crate) fn delete(&mut self) -> Result<(), EditError> {
        let t = self.selected_targets()?;
        let content = self.content_mut();
        let mut emptied = Vec::new();
        for entity in &mut content.entities {
            if entity.brushes.iter().any(|b| t.brushes.contains(&b.id)) {
                let entity = Arc::make_mut(entity);
                entity.brushes.retain(|b| !t.brushes.contains(&b.id));
                let kept = matches!(entity.classname(), WORLD_CLASS | MODEL_CLASS);
                if entity.brushes.is_empty() && !kept {
                    emptied.push(entity.id);
                }
            }
        }
        content
            .entities
            .retain(|e| !t.entities.contains(&e.id) && !emptied.contains(&e.id));
        self.selection.clear();
        Ok(())
    }

    /// Copies the selection in place, each brush into its own entity just
    /// after it, selects the copies and moves them by `offset` (1.5).
    pub(crate) fn duplicate(&mut self, offset: V3) -> Result<(), EditError> {
        let t = self.selected_targets()?;
        let mut new_brushes = Vec::new();
        let mut new_entities = Vec::new();
        for i in 0..self.content.entities.len() {
            let originals: Vec<Arc<Brush>> = self.content.entities[i]
                .brushes
                .iter()
                .filter(|b| t.brushes.contains(&b.id))
                .cloned()
                .collect();
            for original in originals {
                let mut copy = (*original).clone();
                copy.id = self.ids.brush();
                copy.source = None;
                new_brushes.push(copy.id);
                let entity = Arc::make_mut(&mut self.content_mut().entities[i]);
                let at = entity
                    .brushes
                    .iter()
                    .position(|b| b.id == original.id)
                    .unwrap_or(0);
                entity.brushes.insert(at + 1, Arc::new(copy));
            }
        }
        for e in &t.entities {
            let Some(original) = self.content.entity(*e) else {
                continue;
            };
            let mut copy = original.clone();
            copy.id = self.ids.entity();
            let name = self.content.unique_name(original.classname());
            copy.set(NAME_KEY, name);
            new_entities.push(copy.id);
            self.content_mut().entities.push(Arc::new(copy));
        }
        self.select(&new_brushes, &new_entities, How::Replace)?;
        self.move_by(offset)
    }

    /// Puts the selected brushes last in their entities, in their order:
    /// a cut brush only cuts the brushes before it (1.4, spec 6.6).
    pub(crate) fn make_newest(&mut self) -> Result<(), EditError> {
        let t = self.selected_targets()?;
        if t.brushes.is_empty() {
            return Err(EditError::NothingSelected);
        }
        for entity in &mut self.content_mut().entities {
            if entity.brushes.iter().any(|b| t.brushes.contains(&b.id)) {
                let brushes = &mut Arc::make_mut(entity).brushes;
                let (picked, rest): (Vec<_>, Vec<_>) =
                    brushes.drain(..).partition(|b| t.brushes.contains(&b.id));
                brushes.extend(rest);
                brushes.extend(picked);
            }
        }
        Ok(())
    }

    /// Sets the selected brushes' name, flags or wall thickness.
    pub(crate) fn set_brush_attributes(&mut self, change: BrushChange) -> Result<(), EditError> {
        let t = self.selected_targets()?;
        if t.brushes.is_empty() {
            return Err(EditError::NothingSelected);
        }
        if let Some(flags) = change.flags
            && (flags & brush_flags::TYPES).count_ones() != 1
        {
            return Err(EditError::Invalid(format!(
                "brush flags {flags:#x} must have exactly one type"
            )));
        }
        if change.hull_size.is_some_and(|h| !h.is_finite()) {
            return Err(EditError::Invalid(
                "the wall thickness must be a number".to_owned(),
            ));
        }
        let content = self.content_mut();
        for id in &t.brushes {
            let Some(brush) = content.brush_mut(*id) else {
                continue;
            };
            if let Some(name) = &change.name {
                brush.name.clone_from(name);
            }
            if let Some(flags) = change.flags {
                brush.flags = flags;
            }
            if let Some(hull) = change.hull_size {
                brush.hull_size = hull.max(MIN_HULL_SIZE);
            }
        }
        let visible = self.visible_brushes();
        self.selection.brushes.retain(|b| visible.contains(b));
        Ok(())
    }

    /// Scales the whole level about the map's origin by `factor` (1.5):
    /// brushes, entities, model origins and model motions.
    pub(crate) fn scale_world(&mut self, factor: f64) -> Result<(), EditError> {
        if self.recording.is_some() {
            return Err(EditError::Recording);
        }
        if !(factor > 0.0 && factor.is_finite()) {
            return Err(EditError::Invalid(
                "the factor must be a number above 0".to_owned(),
            ));
        }
        let a = Affine::about(DMat3::from_diagonal(glam::DVec3::splat(factor)), [0.0; 3]);
        let t = Targets {
            brushes: self
                .content
                .brushes()
                .map(|(_, b)| b.id)
                .collect::<Vec<BrushId>>(),
            entities: self
                .content
                .entities
                .iter()
                .map(|e| e.id)
                .collect::<Vec<EntityId>>(),
        };
        self.transform(&t, &a);
        let names: Vec<String> = self
            .content
            .models
            .iter()
            .filter(|m| m.origin_locked || self.content.model_brushes(m.id).is_empty())
            .map(|m| m.name.clone())
            .collect();
        for name in names {
            self.move_model_origin(&name, &a);
        }
        for model in &mut self.content_mut().models {
            let model = Arc::make_mut(model);
            let paths = model.motion.iter_mut().flat_map(|m| m.paths.iter_mut());
            for keys in paths.filter_map(|p| p.translation.as_mut()) {
                for key in &mut keys.keys {
                    // Each key is [time, x, y, z]: the offsets scale.
                    key.iter_mut().skip(1).for_each(|x| *x *= factor);
                }
            }
        }
        Ok(())
    }
}
