//! Finding brushes, entities and models in the content, and changing them
//! in place: only what is changed is copied, the rest stays shared with
//! the undo steps.

use std::sync::Arc;

use brush::extras::Model;

use super::{Brush, BrushId, Content, Entity, EntityId};

impl Content {
    /// Every brush in level order, with the index of its entity.
    pub fn brushes(&self) -> impl Iterator<Item = (usize, &Brush)> {
        self.entities
            .iter()
            .enumerate()
            .flat_map(|(i, e)| e.brushes.iter().map(move |b| (i, &**b)))
    }

    /// The brush with `id`.
    pub fn brush(&self, id: BrushId) -> Option<&Brush> {
        self.brushes().find(|(_, b)| b.id == id).map(|(_, b)| b)
    }

    /// The index of the brush's entity and of the brush in it.
    pub(crate) fn locate(&self, id: BrushId) -> Option<(usize, usize)> {
        self.entities
            .iter()
            .enumerate()
            .find_map(|(i, e)| e.brushes.iter().position(|b| b.id == id).map(|j| (i, j)))
    }

    /// The brush with `id`, for changing.
    pub(crate) fn brush_mut(&mut self, id: BrushId) -> Option<&mut Brush> {
        let (e, b) = self.locate(id)?;
        let entity = Arc::make_mut(self.entities.get_mut(e)?);
        Some(Arc::make_mut(entity.brushes.get_mut(b)?))
    }

    /// The entity with `id`.
    pub fn entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id == id).map(|e| &**e)
    }

    /// The index of the entity with `id`.
    pub(crate) fn entity_index(&self, id: EntityId) -> Option<usize> {
        self.entities.iter().position(|e| e.id == id)
    }

    /// The entity with `id`, for changing.
    pub(crate) fn entity_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        let i = self.entity_index(id)?;
        self.entities.get_mut(i).map(Arc::make_mut)
    }

    /// The world entity, which holds the world's brushes.
    pub(crate) fn world_mut(&mut self) -> &mut Entity {
        // `Content` always starts with the world entity.
        Arc::make_mut(&mut self.entities[0])
    }

    /// The model named `name`.
    pub fn model(&self, name: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.name == name).map(|m| &**m)
    }

    /// The model named `name`, for changing.
    pub(crate) fn model_mut(&mut self, name: &str) -> Option<&mut Model> {
        self.models
            .iter_mut()
            .find(|m| m.name == name)
            .map(Arc::make_mut)
    }

    /// The index of the `func_model` entity of the model with `id`.
    pub(crate) fn model_entity(&self, id: u32) -> Option<usize> {
        self.entities.iter().position(|e| e.model_id() == Some(id))
    }

    /// The model a brush belongs to.
    pub fn model_of(&self, brush: BrushId) -> Option<&Model> {
        let (e, _) = self.locate(brush)?;
        let id = self.entities.get(e)?.model_id()?;
        self.models.iter().find(|m| m.id == id).map(|m| &**m)
    }

    /// The brushes of the model with `id`.
    pub fn model_brushes(&self, id: u32) -> Vec<BrushId> {
        self.model_entity(id)
            .and_then(|i| self.entities.get(i))
            .map(|e| e.brushes.iter().map(|b| b.id).collect())
            .unwrap_or_default()
    }
}
