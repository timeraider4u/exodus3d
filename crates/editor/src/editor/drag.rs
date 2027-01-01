//! Dragging the selection in a flat view: moving, turning and copying it,
//! scaling and shearing it by its box's handles, and setting a single
//! entity's angle, arc or radius (`EDITOR_WORKFLOWS.md` 1.2, 1.5).
//!
//! While the mouse button is held the change is only drawn; on release it
//! becomes one command, and so one undo step, which snaps as 1.6 says.

use brush::geometry::V3;
use edit::{Command, EntityId, Field, Role, parse_point};
use egui::{CursorIcon, Modifiers, PointerButton, Pos2, Response, Ui};

use super::Editor;
use crate::gesture::{Preview, plane_delta, swept, turn_in_view};
use crate::handles::{BAND_POINTS, Grip, Slant, grip, scaled, slant};
use crate::mode::Tool;
use crate::view::Flat;

/// The widest an entity's arc opens, in degrees.
const FULL_TURN: f64 = 360.0;

/// What a drag does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Moves the selection (left drag with Move/Rotate).
    Move,
    /// Copies the selection and moves the copy (Shift+left drag, no tool).
    Copy,
    /// Turns the selection about its centre (right drag with Move/Rotate).
    Turn { centre: V3 },
    /// Sets a field of one entity (right drag with Move/Rotate, with
    /// Shift for the arc, Ctrl for the radius).
    Entity { id: EntityId, setting: Setting },
    /// Moves the sides of the selection's box `of` that `grip` holds
    /// (left drag with Scale).
    Scale { grip: Grip, of: (V3, V3) },
    /// Slides the edge of the box `of` that `grip` holds along itself
    /// (left drag with Shear).
    Shear { grip: Grip, of: (V3, V3) },
}

/// Which field of an entity a right drag sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    Angle,
    Arc,
    Radius,
}

impl Setting {
    /// The role of the class's field that it sets.
    fn role(self) -> Role {
        match self {
            Self::Angle => Role::Angles,
            Self::Arc => Role::Arc,
            Self::Radius => Role::Radius,
        }
    }

    /// What the designer calls it.
    fn name(self) -> &'static str {
        match self {
            Self::Angle => "angle",
            Self::Arc => "arc",
            Self::Radius => "radius",
        }
    }
}

/// A drag of the selection, in the view's plane, in units.
#[derive(Debug, Clone, Copy)]
pub(super) struct Drag {
    pane: usize,
    flat: Flat,
    kind: Kind,
    from: [f64; 2],
    to: [f64; 2],
}

impl Editor {
    /// Starts a drag of the selection when pane `i`'s press begins one.
    /// Returns whether it did.
    pub(super) fn start_drag(&mut self, ui: &Ui, i: usize, response: &Response) -> bool {
        let Some(flat) = self.panes[i].flat() else {
            return false;
        };
        let Some(from) = ui.input(|input| input.pointer.press_origin()) else {
            return false;
        };
        let from = self.flat_views[flat.index()].to_world(self.rects[i], from);
        let modifiers = ui.input(|input| input.modifiers);
        let kind = if response.drag_started_by(PointerButton::Primary) {
            match self.tool {
                Some(Tool::MoveRotate) => Some(Kind::Move),
                Some(Tool::Scale) => self
                    .grip_at(flat, from)
                    .map(|(grip, of)| Kind::Scale { grip, of }),
                Some(Tool::Shear) => self
                    .grip_at(flat, from)
                    .filter(|(grip, _)| !grip.is_corner())
                    .map(|(grip, of)| Kind::Shear { grip, of }),
                None if modifiers.shift => Some(Kind::Copy),
                None => None,
            }
        } else if response.drag_started_by(PointerButton::Secondary)
            && self.tool == Some(Tool::MoveRotate)
        {
            self.turn_kind(modifiers)
        } else {
            None
        };
        let Some(kind) = kind else {
            return false;
        };
        self.drag = Some(Drag {
            pane: i,
            flat,
            kind,
            from,
            to: from,
        });
        true
    }

    /// What a right drag does: sets a field of the one entity selected,
    /// or turns the selection.
    fn turn_kind(&mut self, modifiers: Modifiers) -> Option<Kind> {
        let selection = self.document.selection();
        let single = (selection.brushes.is_empty() && selection.entities.len() == 1)
            .then(|| selection.entities.first().copied())
            .flatten();
        if let Some(id) = single {
            let setting = if modifiers.shift {
                Setting::Arc
            } else if modifiers.command {
                Setting::Radius
            } else {
                Setting::Angle
            };
            if self.entity_field(id, setting).is_some() {
                return Some(Kind::Entity { id, setting });
            }
            self.note = Some(format!("this entity has no {}", setting.name()));
            return None;
        }
        let (lo, hi) = self.selection_box(false)?;
        let centre = std::array::from_fn(|a| (lo[a] + hi[a]) * 0.5);
        Some(Kind::Turn { centre })
    }

    /// Follows the pointer in pane `i`, and on release applies the drag.
    pub(super) fn follow_drag(&mut self, i: usize, response: &Response) {
        let Some(flat) = self.panes[i].flat() else {
            return;
        };
        let rect = self.rects[i];
        let view = self.flat_views[flat.index()];
        let Some(drag) = self.drag.as_mut().filter(|d| d.pane == i) else {
            return;
        };
        let at = response.interact_pointer_pos();
        drag.to = at.map_or(drag.to, |at| view.to_world(rect, at));
        if response.drag_stopped() {
            let drag = *drag;
            self.drag = None;
            if let Some(command) = self.drag_command(&drag) {
                self.run(command);
            }
        }
    }

    /// The command a finished drag stands for.
    fn drag_command(&self, drag: &Drag) -> Option<Command> {
        let locked = self.document.settings().grid.locked_axes;
        let delta = plane_delta(drag.flat, drag.from, drag.to, locked);
        match drag.kind {
            Kind::Move => Some(Command::Move { delta }),
            Kind::Copy => Some(Command::Duplicate { offset: delta }),
            Kind::Turn { centre } => {
                let (axis, degrees) = self.turn_of(drag, centre);
                Some(Command::Rotate {
                    axis,
                    degrees,
                    about: Some(centre),
                })
            }
            Kind::Entity { id, setting } => {
                let (key, value) = self.entity_value(drag, id, setting)?;
                Some(Command::SetField { key, value })
            }
            Kind::Scale { grip, of } => {
                let (min, max) = self.scaled_box(drag, grip, of);
                Some(Command::Scale { min, max })
            }
            Kind::Shear { grip, .. } => {
                let slant = self.slant_of(drag, grip)?;
                Some(Command::Shear {
                    axis: slant.axis,
                    along: slant.along,
                    amount: slant.amount,
                    fixed: slant.fixed,
                })
            }
        }
    }

    /// The turn a drag stands for about `centre`, before snapping.
    fn turn_of(&self, drag: &Drag, centre: V3) -> (edit::Axis, f64) {
        let centre = drag.flat.project(centre);
        turn_in_view(drag.flat, swept(centre, drag.from, drag.to))
    }

    /// How the selection is drawn while it is dragged.
    pub(super) fn drag_preview(&self) -> Option<Preview> {
        self.preview_of(self.drag.as_ref()?)
    }

    /// How the selection is drawn while `drag` goes on.
    fn preview_of(&self, drag: &Drag) -> Option<Preview> {
        let grid = &self.document.settings().grid;
        match drag.kind {
            Kind::Move | Kind::Copy => Some(Preview::Shift(plane_delta(
                drag.flat,
                drag.from,
                drag.to,
                grid.locked_axes,
            ))),
            Kind::Turn { centre } => {
                let (axis, degrees) = self.turn_of(drag, centre);
                Some(Preview::Turn {
                    axis,
                    degrees: grid.snap_angle(degrees),
                    centre,
                })
            }
            Kind::Entity { .. } => None,
            Kind::Scale { grip, of } => Some(Preview::Scale {
                from: of,
                to: self.scaled_box(drag, grip, of),
            }),
            Kind::Shear { grip, of } => Some(Preview::Shear {
                slant: self.slant_of(drag, grip)?,
                of,
            }),
        }
    }

    /// The box a Scale drag holding `grip` of the box `of` gives, snapped.
    fn scaled_box(&self, drag: &Drag, grip: Grip, of: (V3, V3)) -> (V3, V3) {
        let grid = &self.document.settings().grid;
        let delta = [drag.to[0] - drag.from[0], drag.to[1] - drag.from[1]];
        scaled(drag.flat, of, grip, delta, grid.step(), grid.locked_axes)
    }

    /// The shear a Shear drag holding `grip` gives, snapped; none when
    /// the edge would slide along a locked axis.
    fn slant_of(&self, drag: &Drag, grip: Grip) -> Option<Slant> {
        let grid = &self.document.settings().grid;
        let delta = [drag.to[0] - drag.from[0], drag.to[1] - drag.from[1]];
        slant(drag.flat, grip, delta, grid.step(), grid.locked_axes)
    }

    /// The status bar's text while an entity's field is dragged: the
    /// field and the value it will get.
    pub(super) fn drag_note(&self) -> Option<String> {
        let drag = self.drag.as_ref()?;
        let Kind::Entity { id, setting } = drag.kind else {
            return None;
        };
        let (key, value) = self.entity_value(drag, id, setting)?;
        Some(format!("{key} {value}"))
    }

    /// The field of entity `id` that `setting` sets, from its class.
    fn entity_field(&self, id: EntityId, setting: Setting) -> Option<&Field> {
        let entity = self.document.content().entity(id)?;
        let class = self.document.definitions().class(entity.classname())?;
        class.fields.iter().find(|f| f.role == Some(setting.role()))
    }

    /// The key and new value that a drag gives entity `id`'s field: the
    /// angle about the view's axis turns by the angle swept about the
    /// entity, the arc opens by it, and the radius reaches the pointer.
    fn entity_value(
        &self,
        drag: &Drag,
        id: EntityId,
        setting: Setting,
    ) -> Option<(String, String)> {
        let field = self.entity_field(id, setting)?;
        let entity = self.document.content().entity(id)?;
        let at = drag.flat.project(self.document.origin_of(entity)?);
        let current = entity.get(&field.name).or(field.default.as_deref());
        let sweep = swept(at, drag.from, drag.to);
        let value = match setting {
            Setting::Angle => {
                let mut angles = current.and_then(parse_point).unwrap_or([0.0; 3]);
                let (axis, degrees) = turn_in_view(drag.flat, sweep);
                let degrees = self.document.settings().grid.snap_angle(degrees);
                let a = &mut angles[axis.index()];
                *a = (*a + degrees).rem_euclid(FULL_TURN);
                angles.map(number).join(" ")
            }
            Setting::Arc => {
                let arc = current.and_then(|c| c.trim().parse::<f64>().ok());
                number((arc.unwrap_or(0.0) + sweep).clamp(0.0, FULL_TURN).round())
            }
            Setting::Radius => {
                let reach = (drag.to[0] - at[0]).hypot(drag.to[1] - at[1]);
                number(reach.round())
            }
        };
        Some((field.name.clone(), value))
    }

    /// What a Scale or Shear drag from `at` holds of the selection's box
    /// in `flat`'s view, and the box.
    fn grip_at(&self, flat: Flat, at: [f64; 2]) -> Option<(Grip, (V3, V3))> {
        let (lo, hi) = self.selection_box(false)?;
        let band = BAND_POINTS / self.flat_views[flat.index()].zoom;
        let grip = grip(flat.project(lo), flat.project(hi), at, band)?;
        Some((grip, (lo, hi)))
    }

    /// The pointer over pane `i` at `at` with the Scale or Shear tool:
    /// which way the side it holds, or would hold, moves (1.2).
    pub(super) fn handle_icon(&self, i: usize, at: Pos2) -> Option<CursorIcon> {
        let flat = self.panes[i].flat()?;
        let (tool, grip) = match self.drag.as_ref().filter(|d| d.pane == i) {
            Some(Drag {
                kind: Kind::Scale { grip, .. },
                ..
            }) => (Tool::Scale, *grip),
            Some(Drag {
                kind: Kind::Shear { grip, .. },
                ..
            }) => (Tool::Shear, *grip),
            Some(_) => return None,
            None => {
                let at = self.flat_views[flat.index()].to_world(self.rects[i], at);
                (self.tool?, self.grip_at(flat, at)?.0)
            }
        };
        match tool {
            Tool::Scale => Some(grip.scale_icon()),
            Tool::Shear => grip.shear_icon(),
            Tool::MoveRotate => None,
        }
    }

    /// The box around the selected brushes and entities, and with
    /// `faces` the brushes of selected faces.
    pub(super) fn selection_box(&self, faces: bool) -> Option<(V3, V3)> {
        let content = self.document.content();
        let selection = self.document.selection();
        let face_brushes = selection.faces.iter().map(|f| f.brush).filter(|_| faces);
        let brushes = selection
            .brushes
            .iter()
            .copied()
            .chain(face_brushes)
            .filter_map(|id| content.brush(id)?.bounds());
        let entities = selection
            .entities
            .iter()
            .filter_map(|&id| content.entity(id))
            .filter_map(|e| self.document.origin_of(e))
            .map(|p| (p, p));
        super::views::union(brushes.chain(entities))
    }
}

/// `x` as a field value: whole numbers without a decimal point.
fn number(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    if x.fract() == 0.0 {
        format!("{x:.0}")
    } else {
        format!("{x}")
    }
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn whole_values_are_written_without_a_point() {
        assert_eq!(number(45.0), "45");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(12.5), "12.5");
    }
}
