//! Selecting with the mouse and keys, and the Edit menu
//! (`EDITOR_WORKFLOWS.md` 1.4, and Delete, Make Newest, Undo and Redo of
//! 1.5).

use edit::{Adjustment, Command, Hit, How};
use egui::{Color32, InputState, Key, Modifiers, Pos2, Rect, Response, Ui};

use super::Editor;
use crate::mode::Tool;
use crate::pick::{Picked, pick_flat};
use crate::view::Flat;

/// How far from the pointer a click in a flat view still picks an edge
/// or an entity, in points.
const PICK_POINTS: f64 = 6.0;
/// The outline of the rectangle being dragged.
pub(super) const RECTANGLE: Color32 = Color32::from_rgb(255, 255, 120);

/// The rectangle being dragged in a flat view, in points.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rectangle {
    pub(super) pane: usize,
    flat: Flat,
    pub(super) from: Pos2,
    pub(super) to: Pos2,
}

impl Rectangle {
    pub(super) fn rect(self) -> Rect {
        Rect::from_two_pos(self.from, self.to)
    }
}

impl Editor {
    /// Applies `command`. A refusal, such as Delete with nothing
    /// selected, is shown in the status bar until the next command.
    pub(super) fn run(&mut self, command: Command) {
        self.note = self.document.apply(command).err().map(|e| e.to_string());
    }

    /// Acts on a click or a drag in pane `i` in Selection mode.
    pub(super) fn select_in(&mut self, ui: &Ui, i: usize, response: &Response) {
        let modifiers = ui.input(|input| input.modifiers);
        if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
        {
            self.click(i, at, modifiers);
        }
        let brushes = self.document.settings().adjustment == Adjustment::Brushes;
        if response.double_clicked() {
            self.open_attributes(brushes);
        }
        let dragging = self.start_drag(ui, i, response);
        if !dragging
            && let Some(flat) = self.panes[i].flat()
            && brushes
            && self.tool.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some(from) = ui.input(|input| input.pointer.press_origin())
        {
            self.rectangle = Some(Rectangle {
                pane: i,
                flat,
                from,
                to: from,
            });
        }
        self.follow_drag(i, response);
        let Some(rectangle) = self.rectangle.as_mut().filter(|r| r.pane == i) else {
            return;
        };
        rectangle.to = response.interact_pointer_pos().unwrap_or(rectangle.to);
        if response.drag_stopped() {
            let rectangle = *rectangle;
            self.rectangle = None;
            self.select_rectangle(rectangle, modifiers.command);
        }
    }

    /// Selects what a click at `at` in pane `i` hits: with Ctrl, it is
    /// added or taken away; Shift in a 3D view takes a face's texture.
    fn click(&mut self, i: usize, at: Pos2, modifiers: Modifiers) {
        let how = if modifiers.command {
            How::Toggle
        } else {
            How::Replace
        };
        let select = |brushes, entities| Command::Select {
            brushes,
            entities,
            how,
        };
        let rect = self.rects[i];
        let command = if let Some(flat) = self.panes[i].flat() {
            let view = self.flat_views[flat.index()];
            let point = view.to_world(rect, at);
            let reach = PICK_POINTS / view.zoom;
            match pick_flat(&self.document, &self.outlines, flat, point, reach) {
                Some(Picked::Brush(b)) => Some(select(vec![b], Vec::new())),
                Some(Picked::Entity(e)) => Some(select(Vec::new(), vec![e])),
                None => None,
            }
        } else {
            let (origin, direction) = self.camera.ray(rect, at);
            let faces = self.document.settings().adjustment == Adjustment::Faces;
            match self.document.pick(origin, direction) {
                Some(Hit::Face(face)) if modifiers.shift => Some(Command::PickTexture { face }),
                Some(Hit::Face(face)) if faces => Some(Command::SelectFaces {
                    faces: vec![face],
                    how,
                }),
                Some(Hit::Face(face)) => Some(select(vec![face.brush], Vec::new())),
                Some(Hit::Entity(e)) => Some(select(Vec::new(), vec![e])),
                None => None,
            }
        };
        match command {
            Some(command) => self.run(command),
            None if how == How::Replace && !modifiers.shift => self.run(Command::DeselectAll),
            None => {}
        }
    }

    /// Selects what lies wholly inside `rectangle`, at any depth; with
    /// `add`, it is added to the selection.
    fn select_rectangle(&mut self, rectangle: Rectangle, add: bool) {
        let flat = rectangle.flat;
        let rect = self.rects[rectangle.pane];
        let view = self.flat_views[flat.index()];
        let a = view.to_world(rect, rectangle.from);
        let b = view.to_world(rect, rectangle.to);
        let (u, v) = flat.axes();
        let mut min = [f64::NEG_INFINITY; 3];
        let mut max = [f64::INFINITY; 3];
        (min[u], max[u]) = (a[0].min(b[0]), a[0].max(b[0]));
        (min[v], max[v]) = (a[1].min(b[1]), a[1].max(b[1]));
        let how = if add { How::Add } else { How::Replace };
        self.run(Command::SelectInside { min, max, how });
    }

    /// The selection's keys. Those with Ctrl come first, so that the
    /// plain letters after them do not take their presses.
    pub(super) fn selection_keys(&mut self, input: &mut InputState) {
        let ctrl = Modifiers::COMMAND;
        let none = Modifiers::NONE;
        let keys = [
            (ctrl, Key::A, Command::SelectAll),
            (ctrl, Key::D, Command::DeselectAll),
            (ctrl, Key::Z, Command::Undo),
            (ctrl, Key::Y, Command::Redo),
            (ctrl, Key::X, Command::Cut),
            (ctrl, Key::C, Command::Copy),
            (ctrl, Key::V, Command::Paste { offset: [0.0; 3] }),
            (none, Key::ArrowRight, Command::SelectNext),
            (none, Key::ArrowLeft, Command::SelectPrevious),
            (none, Key::N, Command::MakeNewest),
            (none, Key::Delete, Command::Delete),
        ];
        for (modifiers, key, command) in keys {
            if input.consume_key(modifiers, key) {
                self.run(command);
            }
        }
        if input.consume_key(none, Key::PageDown) {
            self.run(Command::SetAdjustment(self.other_adjustment()));
        }
    }

    /// The keys of the tools and of the axis locks (1.2, 1.5).
    pub(super) fn tool_keys(&mut self, input: &mut InputState) {
        let none = Modifiers::NONE;
        for tool in Tool::ALL {
            if input.consume_key(none, tool.key()) {
                self.toggle_tool(tool);
            }
        }
        for (axis, key) in [Key::X, Key::Y, Key::Z].into_iter().enumerate() {
            if input.consume_key(none, key) {
                let mut grid = self.document.settings().grid.clone();
                grid.locked_axes[axis] = !grid.locked_axes[axis];
                self.run(Command::SetGrid(grid));
            }
        }
    }

    /// The adjustment that Page Down switches to.
    fn other_adjustment(&self) -> Adjustment {
        match self.document.settings().adjustment {
            Adjustment::Brushes => Adjustment::Faces,
            Adjustment::Faces => Adjustment::Brushes,
        }
    }

    /// The Edit menu.
    pub(super) fn edit_menu(&mut self, ui: &mut Ui) {
        let undo = self
            .document
            .undo_label()
            .map(|l| format!("Undo {l} (Ctrl+Z)"));
        let redo = self
            .document
            .redo_label()
            .map(|l| format!("Redo {l} (Ctrl+Y)"));
        let mut item = |ui: &mut Ui, enabled: bool, text: &str, command: Command| {
            if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
                self.run(command);
                ui.close();
            }
        };
        let undo_text = undo.as_deref().unwrap_or("Undo (Ctrl+Z)");
        item(ui, undo.is_some(), undo_text, Command::Undo);
        let redo_text = redo.as_deref().unwrap_or("Redo (Ctrl+Y)");
        item(ui, redo.is_some(), redo_text, Command::Redo);
        ui.separator();
        item(ui, true, "Cut (Ctrl+X)", Command::Cut);
        item(ui, true, "Copy (Ctrl+C)", Command::Copy);
        let paste = Command::Paste { offset: [0.0; 3] };
        item(ui, true, "Paste (Ctrl+V)", paste);
        item(ui, true, "Delete (Delete)", Command::Delete);
        item(ui, true, "Select All (Ctrl+A)", Command::SelectAll);
        item(ui, true, "Deselect All (Ctrl+D)", Command::DeselectAll);
        item(ui, true, "Select Next (Right arrow)", Command::SelectNext);
        item(
            ui,
            true,
            "Select Previous (Left arrow)",
            Command::SelectPrevious,
        );
        item(ui, true, "Make Newest (N)", Command::MakeNewest);
        ui.separator();
        let faces = self.document.settings().adjustment == Adjustment::Faces;
        let other = self.other_adjustment();
        let to_brushes = ui.radio(!faces, "Brush Adjustment").clicked() && faces;
        let to_faces = ui.radio(faces, "Face Adjustment (Page Down)").clicked() && !faces;
        if to_brushes || to_faces {
            self.run(Command::SetAdjustment(other));
            ui.close();
        }
    }
}
