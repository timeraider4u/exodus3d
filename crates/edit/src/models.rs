//! Models: sets of brushes that move together in the game, such as doors
//! and lifts (`EDITOR_WORKFLOWS.md` 1.9, spec 6.8). A model's brushes sit
//! in its `func_model` entity, at their place at motion time 0 (FN-006).

use std::sync::Arc;

use brush::extras::{Model, Transform};
use brush::geometry::V3;
use brush::map::keys::{CLASS_KEY, MODEL_CLASS, MODEL_ID_KEY, NAME_KEY, ORIGIN_KEY, WORLD_CLASS};
use brush::map::vector;

use crate::animate::first_motion;
use crate::content::{BrushId, Entity, EntityId};
use crate::document::{Document, EditError, Outcome};
use crate::selection::How;
use crate::transform::Affine;

/// A rotation matrix that does not turn.
const NO_TURN: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A key being recorded: the model, and where its brushes are now
/// compared with motion time 0.
#[derive(Debug, Clone)]
pub(crate) struct Recording {
    pub(crate) model: String,
    pub(crate) pose: Affine,
}

impl Document {
    pub(crate) fn model_named(&self, name: &str) -> Result<&Model, EditError> {
        self.content
            .model(name)
            .ok_or_else(|| EditError::NotFound(format!("model {name:?}")))
    }

    fn changeable_model(&self, name: &str) -> Result<&Model, EditError> {
        let model = self.model_named(name)?;
        if model.locked {
            return Err(EditError::Locked(format!("model {name:?}")));
        }
        Ok(model)
    }

    fn check_new_name(&self, name: &str) -> Result<(), EditError> {
        if name.trim().is_empty() || self.content.model(name).is_some() {
            return Err(EditError::Invalid(format!(
                "{name:?} cannot name a new model"
            )));
        }
        Ok(())
    }

    /// The selected brushes, each changeable.
    fn selected_brushes(&self) -> Result<Vec<BrushId>, EditError> {
        let t = self.targets()?;
        if t.brushes.is_empty() {
            return Err(EditError::NothingSelected);
        }
        Ok(t.brushes)
    }

    /// Moves brushes, in level order, to the end of the entity `to`.
    /// Brush entities other than the world and models that this empties
    /// are removed. Notes the models brushes were taken from.
    pub(crate) fn move_brushes(&mut self, ids: &[BrushId], to: EntityId) -> Vec<String> {
        let mut notes = Vec::new();
        for model in &self.content.models {
            let from = self
                .content
                .model_entity(model.id)
                .and_then(|i| self.content.entities.get(i));
            if from.is_some_and(|e| e.id != to && e.brushes.iter().any(|b| ids.contains(&b.id))) {
                notes.push(format!("brushes were taken from model {:?}", model.name));
            }
        }
        let content = self.content_mut();
        let mut moved = Vec::new();
        let mut emptied = Vec::new();
        for entity in content.entities.iter_mut().filter(|e| e.id != to) {
            if entity.brushes.iter().any(|b| ids.contains(&b.id)) {
                let entity = Arc::make_mut(entity);
                let (picked, kept) = entity.brushes.drain(..).partition(|b| ids.contains(&b.id));
                entity.brushes = kept;
                moved.extend::<Vec<_>>(picked);
                if entity.brushes.is_empty()
                    && !matches!(entity.classname(), WORLD_CLASS | MODEL_CLASS)
                {
                    emptied.push(entity.id);
                }
            }
        }
        content.entities.retain(|e| !emptied.contains(&e.id));
        if let Some(target) = content.entity_mut(to) {
            target.brushes.extend(moved);
        }
        notes
    }

    /// Makes a model of the selected brushes, named `name`, with its
    /// origin at the centre of their box and a motion of one key at time 0.
    pub(crate) fn add_model(&mut self, name: &str) -> Result<Outcome, EditError> {
        self.check_new_name(name)?;
        let brushes = self.selected_brushes()?;
        let t = self.targets()?;
        let (lo, hi) = self.bounds_of(&t).ok_or(EditError::NothingSelected)?;
        let origin: V3 = std::array::from_fn(|i| ((lo[i] + hi[i]) * 0.5).round());
        let id = self.content.models.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        let entity = self.ids.entity();
        let content = self.content_mut();
        content.models.push(Arc::new(Model {
            name: name.to_owned(),
            id,
            current_key_time: 0.0,
            transform: Transform {
                rotation: NO_TURN,
                translation: origin,
            },
            motion: Some(first_motion()),
            locked: false,
            origin_locked: false,
        }));
        content.entities.push(Arc::new(Entity {
            id: entity,
            pairs: vec![
                (CLASS_KEY.to_owned(), MODEL_CLASS.to_owned()),
                (NAME_KEY.to_owned(), name.to_owned()),
                (ORIGIN_KEY.to_owned(), vector(origin)),
                (MODEL_ID_KEY.to_owned(), id.to_string()),
            ],
            brushes: Vec::new(),
            meta: None,
        }));
        Ok(Outcome {
            notes: self.move_brushes(&brushes, entity),
        })
    }

    fn model_entity_id(&self, name: &str) -> Result<EntityId, EditError> {
        let id = self.model_named(name)?.id;
        self.content
            .model_entity(id)
            .and_then(|i| self.content.entities.get(i))
            .map(|e| e.id)
            .ok_or_else(|| EditError::NotFound(format!("the entity of model {name:?}")))
    }

    /// Deletes a model; its brushes go back to the world.
    pub(crate) fn delete_model(&mut self, name: &str) -> Result<(), EditError> {
        self.changeable_model(name)?;
        let entity = self.model_entity_id(name)?;
        let brushes: Vec<BrushId> = self
            .content
            .entity(entity)
            .map(|e| e.brushes.iter().map(|b| b.id).collect())
            .unwrap_or_default();
        let world = self.content.entities[0].id;
        self.move_brushes(&brushes, world);
        let content = self.content_mut();
        content.entities.retain(|e| e.id != entity);
        content.models.retain(|m| m.name != name);
        Ok(())
    }

    /// Adds the selected brushes to a model.
    pub(crate) fn add_to_model(&mut self, name: &str) -> Result<Outcome, EditError> {
        self.changeable_model(name)?;
        let entity = self.model_entity_id(name)?;
        let brushes = self.selected_brushes()?;
        Ok(Outcome {
            notes: self.move_brushes(&brushes, entity),
        })
    }

    /// Takes the selected brushes out of their models, back to the world.
    pub(crate) fn remove_from_model(&mut self) -> Result<(), EditError> {
        let brushes: Vec<BrushId> = self
            .selected_brushes()?
            .into_iter()
            .filter(|b| self.content.model_of(*b).is_some())
            .collect();
        if brushes.is_empty() {
            return Err(EditError::NothingSelected);
        }
        let world = self.content.entities[0].id;
        self.move_brushes(&brushes, world);
        Ok(())
    }

    /// Selects or deselects a model's brushes.
    pub(crate) fn select_model(&mut self, name: &str, select: bool) -> Result<(), EditError> {
        let brushes = self.content.model_brushes(self.model_named(name)?.id);
        if select {
            self.select(&brushes, &[], How::Add)
        } else {
            self.selection.brushes.retain(|b| !brushes.contains(b));
            Ok(())
        }
    }

    /// Copies a model with its brushes and motion under a new name, and
    /// selects the copy's brushes.
    pub(crate) fn clone_model(&mut self, name: &str, new_name: &str) -> Result<(), EditError> {
        self.check_new_name(new_name)?;
        let mut model = self.model_named(name)?.clone();
        let entity = self.model_entity_id(name)?;
        let mut copy = self
            .content
            .entity(entity)
            .cloned()
            .ok_or(EditError::NothingSelected)?;
        model.name = new_name.to_owned();
        model.id = self.content.models.iter().map(|m| m.id).max().unwrap_or(0) + 1;
        model.locked = false;
        copy.id = self.ids.entity();
        copy.set(NAME_KEY, new_name.to_owned());
        copy.set(MODEL_ID_KEY, model.id.to_string());
        let mut brushes = Vec::new();
        for b in &mut copy.brushes {
            let b = Arc::make_mut(b);
            b.id = self.ids.brush();
            b.source = None;
            brushes.push(b.id);
        }
        let content = self.content_mut();
        content.models.push(Arc::new(model));
        content.entities.push(Arc::new(copy));
        self.select(&brushes, &[], How::Replace)
    }

    /// Puts a model's origin, the point it turns about, at `origin`.
    pub(crate) fn set_model_origin(&mut self, name: &str, origin: V3) -> Result<(), EditError> {
        let at = self.changeable_model(name)?.transform.translation;
        if !origin.iter().all(|x| x.is_finite()) {
            return Err(EditError::Invalid(
                "the origin must be three numbers".to_owned(),
            ));
        }
        let d = std::array::from_fn(|i| origin[i] - at[i]);
        self.move_model_origin(name, &Affine::translation(d));
        Ok(())
    }

    /// Locks or unlocks a model, or its origin.
    pub(crate) fn lock_model(
        &mut self,
        name: &str,
        locked: Option<bool>,
        origin_locked: Option<bool>,
    ) -> Result<(), EditError> {
        self.model_named(name)?;
        if let Some(model) = self.content_mut().model_mut(name) {
            model.locked = locked.unwrap_or(model.locked);
            model.origin_locked = origin_locked.unwrap_or(model.origin_locked);
        }
        Ok(())
    }
}
