//! Dragging the selection in a flat view: moving, turning and copying it,
//! and setting a single entity's angle, arc or radius
//! (`EDITOR_WORKFLOWS.md` 1.2, 1.5).
//!
//! While the mouse button is held the change is only drawn; on release it
//! becomes one command, and so one undo step, which snaps as 1.6 says.

use brush::geometry::V3;
use edit::{Command, EntityId, Field, Role, parse_point};
use egui::{Modifiers, PointerButton, Response, Ui};

use super::Editor;
use crate::gesture::{Preview, plane_delta, swept, turn_in_view};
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
    /// Sets the field of one entity that has this role (right drag with
    /// Move/Rotate, with Shift for the arc, Ctrl for the radius).
    Entity { id: EntityId, role: Role },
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
        let modifiers = ui.input(|input| input.modifiers);
        let kind = if response.drag_started_by(PointerButton::Primary) {
            match self.tool {
                Some(Tool::MoveRotate) => Some(Kind::Move),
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
        let rect = self.rects[i];
        let view = self.flat_views[flat.index()];
        let Some(from) = ui.input(|input| input.pointer.press_origin()) else {
            return false;
        };
        let from = view.to_world(rect, from);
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
            let role = if modifiers.shift {
                Role::Arc
            } else if modifiers.command {
                Role::Radius
            } else {
                Role::Angles
            };
            if self.entity_field(id, role).is_some() {
                return Some(Kind::Entity { id, role });
            }
            self.note = Some(format!("this entity has no {}", role_name(role)));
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
        if let Some(at) = response.interact_pointer_pos() {
            drag.to = view.to_world(rect, at);
        }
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
            Kind::Entity { id, role } => {
                let (key, value) = self.entity_value(drag, id, role)?;
                Some(Command::SetField { key, value })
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
        let drag = self.drag.as_ref()?;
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
        }
    }

    /// The status bar's text while an entity's field is dragged: the
    /// field and the value it will get.
    pub(super) fn drag_note(&self) -> Option<String> {
        let drag = self.drag.as_ref()?;
        let Kind::Entity { id, role } = drag.kind else {
            return None;
        };
        let (key, value) = self.entity_value(drag, id, role)?;
        Some(format!("{key} {value}"))
    }

    /// The field of entity `id` that has `role`, from its class.
    fn entity_field(&self, id: EntityId, role: Role) -> Option<&Field> {
        let entity = self.document.content().entity(id)?;
        let class = self.document.definitions().class(entity.classname())?;
        class.fields.iter().find(|f| f.role == Some(role))
    }

    /// The key and new value that a drag gives entity `id`'s field: the
    /// angle about the view's axis turns by the angle swept about the
    /// entity, the arc opens by it, and the radius reaches the pointer.
    fn entity_value(&self, drag: &Drag, id: EntityId, role: Role) -> Option<(String, String)> {
        let field = self.entity_field(id, role)?;
        let entity = self.document.content().entity(id)?;
        let at = drag.flat.project(self.document.origin_of(entity)?);
        let current = entity.get(&field.name).or(field.default.as_deref());
        let sweep = swept(at, drag.from, drag.to);
        let value = match role {
            Role::Angles => {
                let mut angles = current.and_then(parse_point).unwrap_or([0.0; 3]);
                let (axis, degrees) = turn_in_view(drag.flat, sweep);
                let degrees = self.document.settings().grid.snap_angle(degrees);
                let a = &mut angles[axis.index()];
                *a = (*a + degrees).rem_euclid(FULL_TURN);
                angles.map(number).join(" ")
            }
            Role::Arc => {
                let arc = current.and_then(|c| c.trim().parse::<f64>().ok());
                number((arc.unwrap_or(0.0) + sweep).clamp(0.0, FULL_TURN).round())
            }
            Role::Radius => {
                let reach = (drag.to[0] - at[0]).hypot(drag.to[1] - at[1]);
                number(reach.round())
            }
            Role::Origin => return None,
        };
        Some((field.name.clone(), value))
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

/// What the designer calls a field with `role`.
fn role_name(role: Role) -> &'static str {
    match role {
        Role::Origin => "position",
        Role::Angles => "angle",
        Role::Arc => "arc",
        Role::Radius => "radius",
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
