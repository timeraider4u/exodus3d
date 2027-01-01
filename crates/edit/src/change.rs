//! Moving, turning, scaling and shearing the selection, and scaling the
//! whole level (`EDITOR_WORKFLOWS.md` 1.5), with the grid snapping of 1.6.

use brush::geometry::V3;
use brush::map::keys::ORIGIN_KEY;
use brush::map::vector;
use glam::DMat3;
use serde::{Deserialize, Serialize};

use crate::content::{BrushId, EntityId};
use crate::document::{Document, EditError};
use crate::entities::{origin_in, position_text};
use crate::transform::{Affine, cleaned, transform_brush, turn};

/// An axis of the map: X, Y or Z (up).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z, up.
    Z,
}

impl Axis {
    /// 0, 1 or 2.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// One of the two sides of the selection's box along an axis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The side with the smaller coordinate.
    #[default]
    Lower,
    /// The side with the larger coordinate.
    Upper,
}

/// What a change works on.
pub(crate) struct Targets {
    pub(crate) brushes: Vec<BrushId>,
    pub(crate) entities: Vec<EntityId>,
}

/// A quarter turn, in degrees: what Rotate 90 turns by.
pub(crate) const QUARTER_TURN: f64 = 90.0;

/// Whether `x` is too small to count as a change.
fn none(x: f64) -> bool {
    x.abs() < f64::EPSILON
}

/// The nearest multiple of `step`.
fn snap(x: f64, step: f64) -> f64 {
    (x / step).round() * step
}

impl Document {
    /// The selected brushes and entities, or while a key is recorded the
    /// model's brushes. Every one must be changeable.
    pub(crate) fn targets(&self) -> Result<Targets, EditError> {
        if let Some(rec) = &self.recording {
            let id = self
                .content
                .model(&rec.model)
                .map(|m| m.id)
                .ok_or_else(|| EditError::NotFound(format!("model {:?}", rec.model)))?;
            return Ok(Targets {
                brushes: self.content.model_brushes(id),
                entities: Vec::new(),
            });
        }
        let t = Targets {
            brushes: self.selection.brushes.iter().copied().collect(),
            entities: self.selection.entities.iter().copied().collect(),
        };
        if t.brushes.is_empty() && t.entities.is_empty() {
            return Err(EditError::NothingSelected);
        }
        for b in &t.brushes {
            if let Some(brush) = self.content.brush(*b) {
                self.brush_changeable(brush)?;
            }
        }
        for e in &t.entities {
            if let Some(entity) = self.content.entity(*e) {
                self.entity_changeable(entity)?;
            }
        }
        Ok(t)
    }

    /// The smallest box around the targets' brushes and entity positions.
    pub(crate) fn bounds_of(&self, t: &Targets) -> Option<(V3, V3)> {
        let mut points = Vec::new();
        for b in &t.brushes {
            if let Some((lo, hi)) = self.content.brush(*b).and_then(|b| b.bounds()) {
                points.extend([lo, hi]);
            }
        }
        for e in &t.entities {
            points.extend(self.content.entity(*e).and_then(|e| self.origin_of(e)));
        }
        let first = *points.first()?;
        Some(points.iter().fold((first, first), |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        }))
    }

    /// Maps the targets by `a`. A model whose brushes are all among them
    /// takes its origin along, unless the origin is locked or a key is
    /// being recorded.
    pub(crate) fn transform(&mut self, t: &Targets, a: &Affine) {
        let definitions = self.definitions.clone();
        let recording = self.recording.is_some();
        let content = self.content_mut();
        for b in &t.brushes {
            if let Some(brush) = content.brush_mut(*b) {
                transform_brush(brush, a);
            }
        }
        for e in &t.entities {
            let Some(entity) = content.entity_mut(*e) else {
                continue;
            };
            if let Some(p) = origin_in(&definitions, entity) {
                let key = definitions.origin_key(entity.classname()).to_owned();
                entity.set(&key, position_text(a.apply(p)));
            }
        }
        let models: Vec<String> = content
            .models
            .iter()
            .filter(|m| !m.origin_locked && !recording)
            .filter(|m| {
                let brushes = content.model_brushes(m.id);
                !brushes.is_empty() && brushes.iter().all(|b| t.brushes.contains(b))
            })
            .map(|m| m.name.clone())
            .collect();
        for name in models {
            self.move_model_origin(&name, a);
        }
        if let Some(rec) = &mut self.recording {
            rec.pose = rec.pose.then(a);
        }
    }

    /// Maps a model's origin by `a`, in its transform and its entity.
    pub(crate) fn move_model_origin(&mut self, name: &str, a: &Affine) {
        let content = self.content_mut();
        let Some(model) = content.model_mut(name) else {
            return;
        };
        let origin = a.apply(model.transform.translation);
        model.transform.translation = origin;
        let id = model.id;
        if let Some(i) = content.model_entity(id)
            && let Some(entity) = content.entities.get_mut(i)
        {
            std::sync::Arc::make_mut(entity).set(ORIGIN_KEY, vector(origin));
        }
    }

    /// Moves the selection by `delta`. Along each axis it moved, the
    /// selection's box then snaps: its lower or upper side, whichever is
    /// nearer, onto the grid, or without snapping onto a whole unit (1.6).
    /// Locked axes do not move.
    pub(crate) fn move_by(&mut self, delta: V3) -> Result<(), EditError> {
        let t = self.targets()?;
        let Some((lo, hi)) = self.bounds_of(&t) else {
            return Err(EditError::NothingSelected);
        };
        let grid = &self.settings.grid;
        let step = grid.step();
        let mut d = delta;
        for i in 0..3 {
            if grid.locked_axes[i] {
                d[i] = 0.0;
            }
            if none(d[i]) {
                continue;
            }
            let (a, b) = (lo[i] + d[i], hi[i] + d[i]);
            let (fa, fb) = (snap(a, step) - a, snap(b, step) - b);
            d[i] += if fa.abs() <= fb.abs() { fa } else { fb };
        }
        if d.iter().all(|x| none(*x)) {
            return Ok(());
        }
        self.transform(&t, &Affine::translation(d));
        Ok(())
    }

    /// Turns the selection by `degrees` about `axis` through `about`, or
    /// through the centre of its box. The angle snaps when rotations snap.
    pub(crate) fn rotate(
        &mut self,
        axis: Axis,
        degrees: f64,
        about: Option<V3>,
    ) -> Result<(), EditError> {
        let degrees = self.settings.grid.snap_angle(degrees);
        self.rotate_exactly(axis, degrees, about)
    }

    /// Turns the selection as [`Self::rotate`] does, without snapping the
    /// angle.
    pub(crate) fn rotate_exactly(
        &mut self,
        axis: Axis,
        degrees: f64,
        about: Option<V3>,
    ) -> Result<(), EditError> {
        let t = self.targets()?;
        let (lo, hi) = self.bounds_of(&t).ok_or(EditError::NothingSelected)?;
        if !degrees.is_finite() {
            return Err(EditError::Invalid("the angle must be a number".to_owned()));
        }
        if none(degrees) {
            return Ok(());
        }
        let centre = about.unwrap_or_else(|| std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5));
        let m = cleaned(turn(axis.index(), degrees));
        self.transform(&t, &Affine::about(m, centre));
        Ok(())
    }

    /// Scales the selection so that its box becomes `min`–`max`. Sides
    /// that moved snap to the grid; locked axes keep their size.
    pub(crate) fn scale_to(&mut self, min: V3, max: V3) -> Result<(), EditError> {
        let t = self.targets()?;
        let (lo, hi) = self.bounds_of(&t).ok_or(EditError::NothingSelected)?;
        let grid = &self.settings.grid;
        let step = grid.step();
        let mut m = DMat3::IDENTITY;
        let mut shift = [0.0; 3];
        for i in 0..3 {
            let size = hi[i] - lo[i];
            let (mut a, mut b) = (min[i], max[i]);
            if grid.locked_axes[i] || none(size) {
                (a, b) = (lo[i], hi[i]);
            }
            if !none(a - lo[i]) {
                a = snap(a, step);
            }
            if !none(b - hi[i]) {
                b = snap(b, step);
            }
            let factor = if none(size) { 1.0 } else { (b - a) / size };
            if !(factor > 0.0 && factor.is_finite()) {
                return Err(EditError::Invalid(
                    "a scale cannot flatten or flip the selection".to_owned(),
                ));
            }
            m.col_mut(i)[i] = factor;
            shift[i] = a - factor * lo[i];
        }
        let a = Affine {
            m,
            t: glam::DVec3::from_array(shift),
        };
        self.transform(&t, &a);
        Ok(())
    }

    /// Slants the selection: the box's `fixed` side along `along` stays
    /// in place and the other side moves by `amount` along `axis`, with
    /// the positions between in proportion. A locked `axis` does not
    /// change.
    pub(crate) fn shear(
        &mut self,
        axis: Axis,
        along: Axis,
        amount: f64,
        fixed: Side,
    ) -> Result<(), EditError> {
        if axis == along || !amount.is_finite() {
            return Err(EditError::Invalid(
                "a shear needs two different axes and a number".to_owned(),
            ));
        }
        let t = self.targets()?;
        let (lo, hi) = self.bounds_of(&t).ok_or(EditError::NothingSelected)?;
        let size = hi[along.index()] - lo[along.index()];
        if self.settings.grid.locked_axes[axis.index()] || none(size) || none(amount) {
            return Ok(());
        }
        // Distances up `along` from the upper side are negative, so its
        // slope turns round to move the lower side by `amount`.
        let (pivot, slope) = match fixed {
            Side::Lower => (lo, amount / size),
            Side::Upper => (hi, -amount / size),
        };
        let mut m = DMat3::IDENTITY;
        m.col_mut(along.index())[axis.index()] = slope;
        self.transform(&t, &Affine::about(m, pivot));
        Ok(())
    }
}
