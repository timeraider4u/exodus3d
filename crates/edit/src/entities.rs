//! Entities (`EDITOR_WORKFLOWS.md` 1.10): placing them, their positions,
//! their unique names, and fields checked against the definitions.

use std::sync::Arc;

use brush::geometry::V3;
use brush::map::keys::{CLASS_KEY, NAME_KEY};
use brush::map::vector;

use crate::content::{Content, Entity, EntityId, EntityMeta, MAX_CHANNEL};
use crate::definitions::{Definitions, FieldType};
use crate::document::{Document, EditError};
use crate::selection::How;

/// Three numbers separated by spaces.
pub fn parse_point(text: &str) -> Option<V3> {
    let mut numbers = text.split_whitespace().map(|n| n.parse::<f64>().ok());
    let point = [numbers.next()??, numbers.next()??, numbers.next()??];
    (numbers.next().is_none() && point.iter().all(|x| x.is_finite())).then_some(point)
}

/// A position as the old editor wrote it: whole numbers (spec 6.7).
pub(crate) fn position_text(p: V3) -> String {
    vector(p.map(f64::round))
}

/// The entity's position.
pub(crate) fn origin_in(definitions: &Definitions, entity: &Entity) -> Option<V3> {
    parse_point(entity.get(definitions.origin_key(entity.classname()))?)
}

/// Whether `value` suits a field of type `kind`, given the level's models
/// and entities.
fn check_value(
    content: &Content,
    kind: FieldType,
    class: Option<&str>,
    value: &str,
) -> Result<(), String> {
    let ok = match kind {
        FieldType::Int => value.trim().parse::<i64>().is_ok(),
        FieldType::Float => value.trim().parse::<f64>().is_ok_and(f64::is_finite),
        FieldType::Point => parse_point(value).is_some(),
        FieldType::Color => {
            parse_point(value).is_some_and(|c| c.iter().all(|x| (0.0..=MAX_CHANNEL).contains(x)))
        }
        FieldType::String => true,
        FieldType::Model => value.is_empty() || content.model(value).is_some(),
        FieldType::Entity => {
            value.is_empty()
                || content.entities.iter().any(|e| {
                    e.get(NAME_KEY) == Some(value) && class.is_none_or(|c| e.classname() == c)
                })
        }
    };
    if ok {
        Ok(())
    } else {
        Err(format!("{value:?} is not a valid {kind:?} value"))
    }
}

impl Content {
    /// A `%name%` no entity has: the class name and the lowest running
    /// number from 1 (spec 6.7).
    pub(crate) fn unique_name(&self, class: &str) -> String {
        (1_u64..)
            .map(|n| format!("{class}{n}"))
            .find(|name| !self.entities.iter().any(|e| e.get(NAME_KEY) == Some(name)))
            .unwrap_or_default()
    }
}

impl Document {
    /// The entity's position, from its class's origin field.
    pub fn origin_of(&self, entity: &Entity) -> Option<V3> {
        origin_in(&self.definitions, entity)
    }

    /// Checks that an entity can be changed.
    pub(crate) fn entity_changeable(&self, entity: &Entity) -> Result<(), EditError> {
        if entity
            .meta
            .is_some_and(|m| m.editor_flags & crate::selection::ENTITY_LOCKED != 0)
        {
            return Err(EditError::Locked(format!("entity {}", entity.classname())));
        }
        self.group_changeable(entity.group())
    }

    /// Places an entity of `class` at `at`, in the current group, with
    /// its class's defaults, and selects it.
    pub(crate) fn add_entity(&mut self, class: &str, at: V3) -> Result<(), EditError> {
        if class.trim().is_empty() {
            return Err(EditError::Invalid("an entity needs a class".to_owned()));
        }
        let mut pairs = vec![
            (CLASS_KEY.to_owned(), class.to_owned()),
            (NAME_KEY.to_owned(), self.content.unique_name(class)),
        ];
        let origin_key = self.definitions.origin_key(class).to_owned();
        if let Some(def) = self.definitions.class(class) {
            for f in &def.fields {
                if let Some(default) = &f.default
                    && f.name != origin_key
                {
                    pairs.push((f.name.clone(), default.clone()));
                }
            }
        }
        pairs.push((origin_key, position_text(at)));
        let id = self.ids.entity();
        let group = self.settings.current_group;
        self.content_mut().entities.push(Arc::new(Entity {
            id,
            pairs,
            brushes: Vec::new(),
            meta: Some(EntityMeta {
                style: 0,
                editor_flags: 0,
                group,
            }),
        }));
        // The Camera entity cannot be selected; the selection stays.
        let added = self.content.entities.last();
        if added.is_some_and(|e| self.entity_selectable(e)) {
            self.select(&[], &[id], How::Replace)
        } else {
            Ok(())
        }
    }

    fn selected_entities(&self) -> Result<Vec<EntityId>, EditError> {
        let ids: Vec<EntityId> = self.selection.entities.iter().copied().collect();
        if ids.is_empty() {
            return Err(EditError::NothingSelected);
        }
        Ok(ids)
    }

    /// Sets a field of every selected entity, checked against its class.
    pub(crate) fn set_field(&mut self, key: &str, value: &str) -> Result<(), EditError> {
        if key == CLASS_KEY || key.trim().is_empty() {
            return Err(EditError::Invalid(format!(
                "the field {key:?} cannot be set"
            )));
        }
        let ids = self.selected_entities()?;
        if key == NAME_KEY {
            let taken = self
                .content
                .entities
                .iter()
                .any(|e| e.get(NAME_KEY) == Some(value));
            if ids.len() != 1 || value.is_empty() || taken {
                return Err(EditError::Invalid(format!(
                    "{value:?} cannot be the unique name of the selection"
                )));
            }
        }
        for id in ids {
            let entity = self
                .content
                .entity(id)
                .ok_or_else(|| EditError::NotFound(format!("entity {}", id.0)))?;
            self.entity_changeable(entity)?;
            let class = self.definitions.class(entity.classname());
            if let Some(field) = class.and_then(|c| c.fields.iter().find(|f| f.name == key)) {
                check_value(&self.content, field.kind, field.class.as_deref(), value)
                    .map_err(EditError::Invalid)?;
            }
            if let Some(e) = self.content_mut().entity_mut(id) {
                e.set(key, value.to_owned());
            }
        }
        Ok(())
    }

    /// Removes a field from every selected entity.
    pub(crate) fn remove_field(&mut self, key: &str) -> Result<(), EditError> {
        if key == CLASS_KEY || key == NAME_KEY {
            return Err(EditError::Invalid(format!(
                "the field {key:?} cannot be removed"
            )));
        }
        for id in self.selected_entities()? {
            if let Some(entity) = self.content.entity(id) {
                self.entity_changeable(entity)?;
            }
            if let Some(e) = self.content_mut().entity_mut(id) {
                e.pairs.retain(|(k, _)| k != key);
            }
        }
        Ok(())
    }
}
