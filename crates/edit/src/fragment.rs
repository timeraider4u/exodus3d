//! Parts of levels: the selection as a level of its own, and adding a
//! level's contents to this one. Copy, cut and paste use them
//! (`EDITOR_WORKFLOWS.md` 1.5), and so do prefab objects and File > Import
//! (1.11): a prefab is saved as a level file and placed by importing it.

use std::collections::BTreeMap;
use std::sync::Arc;

use brush::Level;
use brush::geometry::V3;
use brush::map::keys::{MODEL_ID_KEY, NAME_KEY};

use crate::change::Targets;
use crate::content::{BrushId, Content, EntityId};
use crate::document::{Document, EditError, Outcome};
use crate::selection::How;
use crate::transform::Affine;

impl Document {
    /// The selected brushes and entities as a level of their own, with the
    /// models their brushes belong to; `None` when nothing is selected.
    /// New Lib Object saves this as a prefab (1.11).
    pub fn selection_level(&self) -> Option<Level> {
        let picked = &self.selection;
        if picked.brushes.is_empty() && picked.entities.is_empty() {
            return None;
        }
        let mut part = self.content.clone();
        let mut model_ids = Vec::new();
        for (index, entity) in part.entities.iter_mut().enumerate() {
            let keep_entity = picked.entities.contains(&entity.id);
            let has_picked = entity
                .brushes
                .iter()
                .any(|b| picked.brushes.contains(&b.id));
            if has_picked {
                Arc::make_mut(entity)
                    .brushes
                    .retain(|b| picked.brushes.contains(&b.id));
                model_ids.extend(entity.model_id());
            } else if !keep_entity && index > 0 {
                Arc::make_mut(entity).pairs.clear();
            } else if !keep_entity {
                Arc::make_mut(entity).brushes.clear();
            }
        }
        // Entities emptied above go; the world stays first.
        let world = part.entities[0].id;
        part.entities
            .retain(|e| e.id == world || !e.pairs.is_empty());
        part.models.retain(|m| model_ids.contains(&m.id));
        Some(part.to_level())
    }

    /// Copies the selection to the clipboard. Not an undo step.
    pub(crate) fn copy(&mut self) -> Result<(), EditError> {
        self.clipboard = Some(self.selection_level().ok_or(EditError::NothingSelected)?);
        Ok(())
    }

    /// Adds the clipboard's contents, moved by `offset`.
    pub(crate) fn paste(&mut self, offset: V3) -> Result<Outcome, EditError> {
        let level = self.clipboard.clone().ok_or(EditError::NothingSelected)?;
        self.import(level, offset)
    }

    /// Adds a level's brushes, models and entities, moved by `offset`, in
    /// the current group, and selects them. Its world brushes join the
    /// world; models and entities whose names are taken get new ones.
    pub(crate) fn import(&mut self, level: Level, offset: V3) -> Result<Outcome, EditError> {
        if self.recording.is_some() {
            return Err(EditError::Recording);
        }
        if !offset.iter().all(|x| x.is_finite()) {
            return Err(EditError::Invalid(
                "the offset must be three numbers".to_owned(),
            ));
        }
        let mut part = Content::from_level(level, &mut self.ids);
        let mut notes = self.rename_models(&mut part);
        notes.extend(self.rename_entities(&mut part));
        let group = self.settings.current_group;
        let mut brushes: Vec<BrushId> = Vec::new();
        let mut entities: Vec<EntityId> = Vec::new();
        for (index, entity) in part.entities.iter_mut().enumerate() {
            let entity = Arc::make_mut(entity);
            for b in &mut entity.brushes {
                let b = Arc::make_mut(b);
                b.group = group;
                b.source = None;
                brushes.push(b.id);
            }
            if let Some(meta) = &mut entity.meta {
                meta.group = group;
            }
            if index > 0 && entity.brushes.is_empty() {
                entities.push(entity.id);
            }
        }
        let mut rest = part.entities.into_iter();
        let world_brushes = rest.next().map(|w| w.brushes.clone()).unwrap_or_default();
        let content = self.content_mut();
        content.world_mut().brushes.extend(world_brushes);
        content.entities.extend(rest);
        content.models.extend(part.models);
        self.select(&brushes, &entities, How::Replace)?;
        let t = Targets { brushes, entities };
        self.transform(&t, &Affine::translation(offset));
        Ok(Outcome { notes })
    }

    /// Gives the part's models names and ids this level does not use.
    fn rename_models(&self, part: &mut Content) -> Vec<String> {
        let mut notes = Vec::new();
        let mut next_id = self.content.models.iter().map(|m| m.id).max().unwrap_or(0);
        let mut ids = BTreeMap::new();
        let mut names: Vec<String> = self.content.models.iter().map(|m| m.name.clone()).collect();
        for model in &mut part.models {
            let model = Arc::make_mut(model);
            next_id += 1;
            ids.insert(model.id, next_id);
            model.id = next_id;
            if names.contains(&model.name) {
                let new = (2_u64..)
                    .map(|n| format!("{}_{n}", model.name))
                    .find(|n| !names.contains(n))
                    .unwrap_or_default();
                notes.push(format!("model {:?} was added as {new:?}", model.name));
                model.name = new;
            }
            names.push(model.name.clone());
        }
        for entity in &mut part.entities {
            if let Some(new) = entity.model_id().and_then(|id| ids.get(&id)) {
                let entity = Arc::make_mut(entity);
                entity.set(MODEL_ID_KEY, new.to_string());
                let name = part
                    .models
                    .iter()
                    .find(|m| m.id == *new)
                    .map(|m| m.name.clone());
                if let Some(name) = name {
                    entity.set(NAME_KEY, name);
                }
            }
        }
        notes
    }

    /// Gives the part's entities `%name%`s this level does not use, and
    /// points the part's references to them at the new names.
    fn rename_entities(&self, part: &mut Content) -> Vec<String> {
        let mut renamed: BTreeMap<String, String> = BTreeMap::new();
        let mut taken = self.content.clone();
        for i in 0..part.entities.len() {
            let entity = &part.entities[i];
            let Some(name) = entity.get(NAME_KEY).map(str::to_owned) else {
                continue;
            };
            if entity.model_id().is_some() {
                continue;
            }
            let clash = taken
                .entities
                .iter()
                .any(|e| e.get(NAME_KEY) == Some(name.as_str()));
            if clash {
                let new = taken.unique_name(entity.classname());
                renamed.insert(name, new.clone());
                Arc::make_mut(&mut part.entities[i]).set(NAME_KEY, new);
            }
            taken.entities.push(part.entities[i].clone());
        }
        for entity in &mut part.entities {
            let refers = entity
                .pairs
                .iter()
                .any(|(k, v)| k != NAME_KEY && renamed.contains_key(v));
            if refers {
                for (k, v) in &mut Arc::make_mut(entity).pairs {
                    if let Some(new) = renamed.get(v).filter(|_| k != NAME_KEY) {
                        v.clone_from(new);
                    }
                }
            }
        }
        renamed
            .iter()
            .map(|(old, new)| format!("entity {old:?} was added as {new:?}"))
            .collect()
    }
}
