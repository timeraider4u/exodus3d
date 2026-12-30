//! The designer's groups (`EDITOR_WORKFLOWS.md` 1.9, spec 6.9), and the
//! locks that keep brushes and entities from changing.

use brush::extras::{Group, brush_flags};
use serde::{Deserialize, Serialize};

use crate::content::{Brush, BrushId, DEFAULT_GROUP, EntityId, EntityMeta, MAX_CHANNEL};
use crate::document::{Document, EditError};

/// A change to a group's settings; `None` keeps a setting.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupChange {
    /// A new name.
    #[serde(default)]
    pub name: Option<String>,
    /// Whether its members are drawn.
    #[serde(default)]
    pub visible: Option<bool>,
    /// Whether its members are locked.
    #[serde(default)]
    pub locked: Option<bool>,
    /// Its colour, 0–255 per channel.
    #[serde(default)]
    pub color: Option<[f64; 3]>,
}

impl Document {
    /// The group with `id`.
    pub(crate) fn group(&self, id: u32) -> Result<&Group, EditError> {
        self.content
            .groups
            .iter()
            .find(|g| g.id == id)
            .ok_or_else(|| EditError::NotFound(format!("group {id}")))
    }

    /// Checks that the members of a group can be changed.
    pub(crate) fn group_changeable(&self, id: u32) -> Result<(), EditError> {
        match self.content.groups.iter().find(|g| g.id == id) {
            Some(g) if g.locked => Err(EditError::Locked(format!("group {:?}", g.name))),
            _ => Ok(()),
        }
    }

    /// Checks that a brush can be changed: it, its group and its model are
    /// not locked.
    pub(crate) fn brush_changeable(&self, brush: &Brush) -> Result<(), EditError> {
        if brush.flags & brush_flags::LOCKED != 0 {
            return Err(EditError::Locked(format!("brush {:?}", brush.name)));
        }
        self.holder_changeable(brush)
    }

    /// Checks that a brush's group and model are not locked. Its own lock
    /// is left out: the brush attributes clear it.
    pub(crate) fn holder_changeable(&self, brush: &Brush) -> Result<(), EditError> {
        self.group_changeable(brush.group)?;
        match self.content.model_of(brush.id) {
            Some(m) if m.locked => Err(EditError::Locked(format!("model {:?}", m.name))),
            _ => Ok(()),
        }
    }

    pub(crate) fn create_group(&mut self, name: &str) -> Result<(), EditError> {
        if name.trim().is_empty() || self.content.groups.iter().any(|g| g.name == name) {
            return Err(EditError::Invalid(format!(
                "{name:?} cannot name a new group"
            )));
        }
        let id = self
            .content
            .groups
            .iter()
            .map(|g| g.id)
            .max()
            .unwrap_or(DEFAULT_GROUP)
            + 1;
        self.content_mut().groups.push(Group {
            name: name.to_owned(),
            id,
            visible: true,
            locked: false,
            color: [MAX_CHANNEL; 3],
        });
        self.settings.current_group = id;
        Ok(())
    }

    /// Deletes a group; its members go to the default group.
    pub(crate) fn delete_group(&mut self, id: u32) -> Result<(), EditError> {
        self.group(id)?;
        if id == DEFAULT_GROUP {
            return Err(EditError::Invalid(
                "the default group cannot be deleted".to_owned(),
            ));
        }
        let brushes = self.group_brushes(id);
        let entities = self.group_entities(id);
        self.move_to_group(&brushes, &entities, DEFAULT_GROUP);
        self.content_mut().groups.retain(|g| g.id != id);
        if self.settings.current_group == id {
            self.settings.current_group = DEFAULT_GROUP;
        }
        Ok(())
    }

    pub(crate) fn edit_group(&mut self, id: u32, change: GroupChange) -> Result<(), EditError> {
        self.group(id)?;
        if let Some(name) = &change.name
            && (name.trim().is_empty() || self.content.groups.iter().any(|g| g.name == *name))
        {
            return Err(EditError::Invalid(format!(
                "{name:?} cannot name the group"
            )));
        }
        if let Some(c) = change.color
            && !c.iter().all(|x| (0.0..=MAX_CHANNEL).contains(x))
        {
            return Err(EditError::Invalid(format!(
                "colour channels lie in 0-{MAX_CHANNEL}"
            )));
        }
        let content = self.content_mut();
        let Some(group) = content.groups.iter_mut().find(|g| g.id == id) else {
            return Ok(());
        };
        if let Some(name) = change.name {
            group.name = name;
        }
        if let Some(visible) = change.visible {
            group.visible = visible;
        }
        if let Some(locked) = change.locked {
            group.locked = locked;
        }
        if let Some(color) = change.color {
            group.color = color;
        }
        if change.visible == Some(false) {
            self.drop_hidden_from_selection();
        }
        Ok(())
    }

    fn drop_hidden_from_selection(&mut self) {
        let visible = self.visible_brushes();
        let content = &self.content;
        self.selection.brushes.retain(|b| visible.contains(b));
        self.selection.faces.retain(|f| visible.contains(&f.brush));
        let shown: Vec<EntityId> = content
            .entities
            .iter()
            .filter(|e| self.entity_selectable(e))
            .map(|e| e.id)
            .collect();
        self.selection.entities.retain(|e| shown.contains(e));
    }

    pub(crate) fn group_brushes(&self, id: u32) -> Vec<BrushId> {
        self.content
            .brushes()
            .filter(|(_, b)| b.group == id)
            .map(|(_, b)| b.id)
            .collect()
    }

    pub(crate) fn group_entities(&self, id: u32) -> Vec<EntityId> {
        self.content
            .entities
            .iter()
            .filter(|e| e.meta.is_some_and(|m| m.group == id))
            .map(|e| e.id)
            .collect()
    }

    pub(crate) fn move_to_group(&mut self, brushes: &[BrushId], entities: &[EntityId], id: u32) {
        let content = self.content_mut();
        for b in brushes {
            if let Some(brush) = content.brush_mut(*b) {
                brush.group = id;
            }
        }
        for e in entities {
            if let Some(entity) = content.entity_mut(*e) {
                let meta = entity.meta.get_or_insert(EntityMeta {
                    style: 0,
                    editor_flags: 0,
                    group: id,
                });
                meta.group = id;
            }
        }
    }

    /// Puts the selected brushes and entities into group `id`
    /// ([`DEFAULT_GROUP`] removes them from their groups).
    pub(crate) fn add_to_group(&mut self, id: u32) -> Result<(), EditError> {
        self.group(id)?;
        let brushes: Vec<BrushId> = self.selection.brushes.iter().copied().collect();
        let entities: Vec<EntityId> = self.selection.entities.iter().copied().collect();
        if brushes.is_empty() && entities.is_empty() {
            return Err(EditError::NothingSelected);
        }
        for b in &brushes {
            if let Some(brush) = self.content.brush(*b) {
                self.group_changeable(brush.group)?;
            }
        }
        for e in &entities {
            if let Some(entity) = self.content.entity(*e) {
                self.group_changeable(entity.group())?;
            }
        }
        self.move_to_group(&brushes, &entities, id);
        Ok(())
    }

    /// Selects or deselects a group's visible members (1.9).
    pub(crate) fn select_group(&mut self, id: u32, select: bool) -> Result<(), EditError> {
        self.group(id)?;
        let visible = self.visible_brushes();
        let brushes: Vec<BrushId> = self
            .group_brushes(id)
            .into_iter()
            .filter(|b| visible.contains(b))
            .collect();
        let entities: Vec<EntityId> = self
            .group_entities(id)
            .into_iter()
            .filter(|e| {
                self.content
                    .entity(*e)
                    .is_some_and(|e| self.entity_selectable(e))
            })
            .collect();
        if select {
            self.select(&brushes, &entities, crate::selection::How::Add)
        } else {
            self.selection.brushes.retain(|b| !brushes.contains(b));
            self.selection.entities.retain(|e| !entities.contains(e));
            Ok(())
        }
    }
}
