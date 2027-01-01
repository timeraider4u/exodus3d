//! What is selected, and the commands that select (`EDITOR_WORKFLOWS.md`
//! 1.4). Selecting is not an undo step, but undo brings back the
//! selection of its time.

use std::collections::BTreeSet;

use brush::extras::brush_flags;
use brush::geometry::{V3, dot};
use brush::map::keys::CAMERA_CLASS;
use serde::{Deserialize, Serialize};

use crate::content::{Brush, BrushId, Entity, EntityId};
use crate::document::{Document, EditError};
use crate::settings::Adjustment;

/// The entity editor flag for an entity hidden in the editor (spec 6.7).
pub const ENTITY_HIDDEN: u32 = 0x4;
/// The entity editor flag for an entity locked in the editor (spec 6.7).
pub const ENTITY_LOCKED: u32 = 0x8;
/// How far from an entity's position a ray still picks it, in units: half
/// the size of the icon it is drawn as.
pub const ENTITY_PICK_RADIUS: f64 = 8.0;

/// One face of a brush.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FaceRef {
    /// The brush.
    pub brush: BrushId,
    /// The face's index in the brush.
    pub face: usize,
}

/// The selected brushes, entities and faces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// Selected brushes (brush adjustment).
    pub brushes: BTreeSet<BrushId>,
    /// Selected point entities.
    pub entities: BTreeSet<EntityId>,
    /// Selected faces (face adjustment).
    pub faces: BTreeSet<FaceRef>,
}

/// How a selecting command combines with what is selected.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Select only these (a click without Ctrl).
    #[default]
    Replace,
    /// Add these (a rectangle with Ctrl).
    Add,
    /// Add these, or remove those already selected (a click with Ctrl).
    Toggle,
}

/// What a ray hit first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// A face of a brush.
    Face(FaceRef),
    /// A point entity.
    Entity(EntityId),
}

impl Selection {
    /// Whether nothing is selected.
    pub fn is_empty(&self) -> bool {
        self.brushes.is_empty() && self.entities.is_empty() && self.faces.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

fn combine<T: Ord + Copy>(set: &mut BTreeSet<T>, items: &[T], how: How) {
    if how == How::Replace {
        set.clear();
    }
    for item in items {
        if how == How::Toggle && set.contains(item) {
            set.remove(item);
        } else {
            set.insert(*item);
        }
    }
}

/// Where a ray from `origin` along `direction` enters a brush, and the
/// face it enters through. A ray that starts inside the brush does not
/// enter it.
fn ray_enters(brush: &Brush, origin: V3, direction: V3) -> Option<(f64, usize)> {
    let solid = brush.solid()?;
    let mut enter: Option<(f64, usize)> = None;
    let mut leave = f64::INFINITY;
    for (plane, index) in &solid.faces {
        let start = plane.side(origin);
        let along = dot(plane.normal, direction);
        if along.abs() < f64::EPSILON {
            // Parallel to the plane: outside it, the ray misses.
            if start > 0.0 {
                return None;
            }
        } else if along < 0.0 {
            let t = -start / along;
            if enter.is_none_or(|(e, _)| t > e) {
                enter = Some((t, *index));
            }
        } else {
            leave = leave.min(-start / along);
        }
    }
    let (t, face) = enter?;
    (t >= 0.0 && t <= leave).then_some((t, face))
}

impl Document {
    /// Whether a brush is drawn and can be selected: not hidden, in a
    /// visible group.
    pub fn brush_visible(&self, brush: &Brush) -> bool {
        brush.flags & brush_flags::HIDDEN == 0 && self.group_visible(brush.group)
    }

    /// Whether an entity can be selected: a point entity, not hidden, in
    /// a visible group, and not the Camera entity, which keeps the 3D
    /// view's camera (`EDITOR_WORKFLOWS.md` 1.3) and moves with it.
    pub fn entity_selectable(&self, entity: &Entity) -> bool {
        entity.brushes.is_empty()
            && entity.classname() != CAMERA_CLASS
            && self
                .content
                .entities
                .first()
                .is_none_or(|w| w.id != entity.id)
            && entity
                .meta
                .is_none_or(|m| m.editor_flags & ENTITY_HIDDEN == 0)
            && self.group_visible(entity.group())
    }

    fn group_visible(&self, id: u32) -> bool {
        self.content
            .groups
            .iter()
            .find(|g| g.id == id)
            .is_none_or(|g| g.visible)
    }

    /// The selectable brushes in level order.
    pub(crate) fn visible_brushes(&self) -> Vec<BrushId> {
        self.content
            .brushes()
            .filter(|(_, b)| self.brush_visible(b))
            .map(|(_, b)| b.id)
            .collect()
    }

    fn selectable_entities(&self) -> Vec<EntityId> {
        self.content
            .entities
            .iter()
            .filter(|e| self.entity_selectable(e))
            .map(|e| e.id)
            .collect()
    }

    pub(crate) fn select(
        &mut self,
        brushes: &[BrushId],
        entities: &[EntityId],
        how: How,
    ) -> Result<(), EditError> {
        let visible = self.visible_brushes();
        if let Some(b) = brushes.iter().find(|b| !visible.contains(b)) {
            return Err(EditError::NotFound(format!("selectable brush {}", b.0)));
        }
        let selectable = self.selectable_entities();
        if let Some(e) = entities.iter().find(|e| !selectable.contains(e)) {
            return Err(EditError::NotFound(format!("selectable entity {}", e.0)));
        }
        if how == How::Replace {
            self.selection.clear();
        }
        combine(&mut self.selection.brushes, brushes, how);
        combine(&mut self.selection.entities, entities, how);
        Ok(())
    }

    pub(crate) fn select_faces(&mut self, faces: &[FaceRef], how: How) -> Result<(), EditError> {
        for f in faces {
            let brush = self
                .content
                .brush(f.brush)
                .filter(|b| self.brush_visible(b) && f.face < b.faces.len());
            if brush.is_none() {
                return Err(EditError::NotFound(format!(
                    "face {} of brush {}",
                    f.face, f.brush.0
                )));
            }
        }
        if how == How::Replace {
            self.selection.clear();
        }
        combine(&mut self.selection.faces, faces, how);
        Ok(())
    }

    pub(crate) fn select_all(&mut self) {
        self.selection.clear();
        match self.settings.adjustment {
            Adjustment::Brushes => {
                self.selection.brushes = self.visible_brushes().into_iter().collect();
                self.selection.entities = self.selectable_entities().into_iter().collect();
            }
            Adjustment::Faces => self.selection.faces = self.all_faces().into_iter().collect(),
        }
    }

    fn all_faces(&self) -> Vec<FaceRef> {
        self.content
            .brushes()
            .filter(|(_, b)| self.brush_visible(b))
            .flat_map(|(_, b)| (0..b.faces.len()).map(|face| FaceRef { brush: b.id, face }))
            .collect()
    }

    /// Selects only the next (or previous) brush, or face in face
    /// adjustment, in level order after the last one selected.
    pub(crate) fn select_step(&mut self, forward: bool) -> Result<(), EditError> {
        match self.settings.adjustment {
            Adjustment::Brushes => {
                let all = self.visible_brushes();
                let picked = &self.selection.brushes;
                let last = all.iter().rev().find(|b| picked.contains(b)).copied();
                let next = step_in(&all, last, forward).ok_or(EditError::NothingSelected)?;
                self.selection.clear();
                self.selection.brushes.insert(next);
            }
            Adjustment::Faces => {
                let all = self.all_faces();
                let picked = &self.selection.faces;
                let last = all.iter().rev().find(|f| picked.contains(f)).copied();
                let next = step_in(&all, last, forward).ok_or(EditError::NothingSelected)?;
                self.selection.clear();
                self.selection.faces.insert(next);
            }
        }
        Ok(())
    }

    /// Selects the brushes and entities that lie wholly inside the box
    /// from `min` to `max`. A flat view's rectangle is such a box, with
    /// infinite bounds along the view's direction.
    pub(crate) fn select_inside(&mut self, min: V3, max: V3, how: How) -> Result<(), EditError> {
        let inside = |p: V3| (0..3).all(|i| min[i] <= p[i] && p[i] <= max[i]);
        let brushes: Vec<BrushId> = self
            .content
            .brushes()
            .filter(|(_, b)| self.brush_visible(b))
            .filter(|(_, b)| b.bounds().is_some_and(|(lo, hi)| inside(lo) && inside(hi)))
            .map(|(_, b)| b.id)
            .collect();
        let entities: Vec<EntityId> = self
            .content
            .entities
            .iter()
            .filter(|e| self.entity_selectable(e))
            .filter(|e| self.origin_of(e).is_some_and(inside))
            .map(|e| e.id)
            .collect();
        self.select(
            &brushes,
            &entities,
            if how == How::Replace {
                How::Replace
            } else {
                How::Add
            },
        )
    }

    /// What a ray from `origin` along `direction` hits first: a face of a
    /// visible brush, or an entity closer than it (1.4).
    pub fn pick(&self, origin: V3, direction: V3) -> Option<Hit> {
        let mut best: Option<(f64, Hit)> = None;
        for (_, brush) in self.content.brushes() {
            if !self.brush_visible(brush) {
                continue;
            }
            if let Some((t, face)) = ray_enters(brush, origin, direction)
                && best.is_none_or(|(d, _)| t < d)
            {
                best = Some((
                    t,
                    Hit::Face(FaceRef {
                        brush: brush.id,
                        face,
                    }),
                ));
            }
        }
        let length2 = dot(direction, direction);
        for entity in &self.content.entities {
            let Some(p) = self
                .origin_of(entity)
                .filter(|_| self.entity_selectable(entity))
            else {
                continue;
            };
            let to: V3 = std::array::from_fn(|i| p[i] - origin[i]);
            let t = dot(to, direction) / length2;
            let off: V3 = std::array::from_fn(|i| to[i] - direction[i] * t);
            let close = dot(off, off) <= ENTITY_PICK_RADIUS * ENTITY_PICK_RADIUS;
            if close && t >= 0.0 && best.is_none_or(|(d, _)| t < d) {
                best = Some((t, Hit::Entity(entity.id)));
            }
        }
        best.map(|(_, hit)| hit)
    }
}

/// The item after (or before) `last` in `all`, wrapping round; the first
/// (or last) when nothing was selected.
fn step_in<T: PartialEq + Copy>(all: &[T], last: Option<T>, forward: bool) -> Option<T> {
    let n = all.len();
    if n == 0 {
        return None;
    }
    let at = last.and_then(|l| all.iter().position(|x| *x == l));
    let index = match (at, forward) {
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    };
    all.get(index).copied()
}
