//! The Brush menu and its dialogs: Brush Attributes, Face Attributes,
//! Reset, Texture Scale, Scale World and Show Brush
//! (`EDITOR_WORKFLOWS.md` 1.5, 1.8).

use brush::extras::{MAX_TRANSLUCENCY, brush_flags};
use edit::{Adjustment, Axis, Command, FaceChange};
use egui::{Context, DragValue, Id, Key, Modifiers, Response, Ui};

use super::Editor;
use super::file::Asking;
use crate::attributes::{
    BRUSH_OPTIONS, BRUSH_TYPES, BrushForm, FACE_OPTIONS, FaceForm, Flags, texture_targets,
};
use crate::gesture::view_axis;

/// What the status bar says when Brush Attributes has no brush to show.
const NO_BRUSH: &str = "select a brush first";
/// What the status bar says when Face Attributes has no face to show.
const NO_FACE: &str = "select a brush or face first";
/// How fast a dragged number changes, per point.
const DRAG_SPEED: f64 = 0.1;

/// A number the Brush menu asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scaling {
    /// Texture Scale: the draw scale of the target faces.
    Texture,
    /// Scale World: the factor the whole level grows by.
    World,
}

impl Editor {
    /// The Brush menu.
    pub(super) fn brush_menu(&mut self, ui: &mut Ui) {
        let faces = self.document.settings().adjustment == Adjustment::Faces;
        if ui.button("Brush Attributes...").clicked() {
            self.open_brush_attributes();
            ui.close();
        }
        if ui.button("Face Attributes...").clicked() {
            self.open_face_attributes();
            ui.close();
        }
        let reset = if faces { "Reset Face" } else { "Reset Brush" };
        if ui.button(reset).clicked() {
            self.run(Command::ResetFaces);
            ui.close();
        }
        if ui.button("Texture Scale...").clicked() {
            let scale = self.first_scale();
            self.asking = Some(Asking::Scale(Scaling::Texture, scale));
            ui.close();
        }
        if ui.button("Scale World...").clicked() {
            self.asking = Some(Asking::Scale(Scaling::World, 1.0));
            ui.close();
        }
        ui.separator();
        if ui.button("Rotate 90").clicked() {
            let axis = self.panes[self.current]
                .flat()
                .map_or(Axis::Z, |flat| view_axis(flat).0);
            self.run(Command::Rotate90 { axis });
            ui.close();
        }
        if ui.button("Show Brush").clicked() {
            self.centre_on_selection();
            ui.close();
        }
    }

    /// What a double click on the selection opens: Brush Attributes in
    /// brush adjustment (1.5), Face Attributes in face adjustment (our
    /// own choice; the spec names no way in besides the Brush menu).
    pub(super) fn open_attributes(&mut self, brushes: bool) {
        let selection = self.document.selection();
        if brushes && !selection.brushes.is_empty() {
            self.open_brush_attributes();
        } else if !brushes && !selection.faces.is_empty() {
            self.open_face_attributes();
        }
    }

    /// Opens Brush Attributes on the selected brushes.
    pub(super) fn open_brush_attributes(&mut self) {
        match BrushForm::of(&self.document) {
            Some(form) => self.asking = Some(Asking::Brush(form)),
            None => self.note = Some(NO_BRUSH.to_owned()),
        }
    }

    /// Opens Face Attributes on the target faces.
    pub(super) fn open_face_attributes(&mut self) {
        match FaceForm::of(&self.document) {
            Some(form) => self.asking = Some(Asking::Face(form)),
            None => self.note = Some(NO_FACE.to_owned()),
        }
    }

    /// The draw scale Texture Scale starts from: the first target face's,
    /// or the level's.
    fn first_scale(&self) -> f64 {
        let content = self.document.content();
        texture_targets(&self.document)
            .first()
            .and_then(|f| content.brush(f.brush)?.faces.get(f.face))
            .map_or(content.info.draw_scale, |f| f.map.scale[0].abs())
    }

    /// Draws the open attribute or scale dialog, and acts on its answer.
    pub(super) fn show_attributes(&mut self, ctx: &Context) {
        match &mut self.asking {
            Some(Asking::Brush(form)) => {
                let answer = brush_dialog(ctx, form);
                let change = form.change();
                self.ended(answer, || change.map(Command::SetBrushAttributes));
            }
            Some(Asking::Face(form)) => {
                let answer = face_dialog(ctx, form);
                let change = form.change();
                self.ended(answer, || change.map(Command::SetFaceAttributes));
            }
            Some(Asking::Scale(scaling, value)) => {
                let scaling = *scaling;
                let answer = scale_dialog(ctx, scaling, value);
                let value = *value;
                self.ended(answer, || Some(scale_command(scaling, value)));
            }
            _ => {}
        }
    }

    /// Sends what a dialog ended with: `command` after OK, nothing after
    /// Cancel; `None` while it stays open.
    fn ended(&mut self, answer: Option<bool>, command: impl FnOnce() -> Option<Command>) {
        match answer {
            Some(true) => {
                let command = command();
                self.asking = None;
                if let Some(command) = command {
                    self.run(command);
                }
            }
            Some(false) => self.asking = None,
            None => {}
        }
    }
}

/// "For 1 brush", "for 3 brushes": what a dialog changes.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("For {count} {}", if count == 1 { one } else { many })
}

/// OK and Cancel; `Some(true)` for OK.
fn buttons(ui: &mut Ui) -> Option<bool> {
    ui.horizontal(|ui| {
        if ui.button("OK").clicked() {
            Some(true)
        } else if ui.button("Cancel").clicked() {
            Some(false)
        } else {
            None
        }
    })
    .inner
}

/// A check box for `bits` of `flags`, shown as mixed while they differ.
fn flag_box(ui: &mut Ui, flags: &mut Flags, bits: u32, label: &str) {
    let mut on = flags.has(bits);
    let check = egui::Checkbox::new(&mut on, label).indeterminate(flags.is_mixed(bits));
    if ui.add(check).changed() {
        flags.set(bits, on);
    }
}

/// Draws `ui` as a modal named `name`; Enter counts as OK and Escape as
/// Cancel, so that a dialog can be used from the keyboard alone.
fn modal(ctx: &Context, name: &str, ui: impl FnOnce(&mut Ui) -> Option<bool>) -> Option<bool> {
    let shown = egui::Modal::new(Id::unique(name)).show(ctx, ui);
    let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    shown
        .inner
        .or(escape.then_some(false))
        .or(enter.then_some(true))
}

/// Gives `field` the keyboard focus once, when its dialog opens.
fn focus_once(field: &Response, focus: &mut bool) {
    if *focus {
        field.request_focus();
        *focus = false;
    }
}

/// The Brush Attributes dialog.
fn brush_dialog(ctx: &Context, form: &mut BrushForm) -> Option<bool> {
    modal(ctx, "brush attributes", |ui| {
        ui.heading("Brush Attributes");
        ui.label(counted(form.count, "brush", "brushes"));
        ui.horizontal(|ui| {
            ui.label("Name");
            let field = ui.text_edit_singleline(&mut form.name);
            focus_once(&field, &mut form.focus);
        });
        ui.label("Type");
        ui.horizontal_wrapped(|ui| {
            for (label, kind) in BRUSH_TYPES {
                if ui.radio(form.flags.kind() == Some(kind), label).clicked() {
                    form.flags.set_type(kind);
                }
            }
        });
        ui.label("Options");
        ui.horizontal(|ui| {
            flag_box(ui, &mut form.flags, brush_flags::HOLLOW, "Hollow");
            ui.label("thickness");
            ui.add(DragValue::new(&mut form.hull_size).speed(DRAG_SPEED));
        });
        ui.horizontal_wrapped(|ui| {
            for (label, bit) in BRUSH_OPTIONS {
                flag_box(ui, &mut form.flags, bit, label);
            }
        });
        if !form.contents.is_empty() {
            ui.label("Contents");
            ui.horizontal_wrapped(|ui| {
                for (label, bit) in &form.contents {
                    flag_box(ui, &mut form.flags, *bit, label);
                }
            });
        }
        buttons(ui)
    })
}

/// Two numbers side by side, labelled X and Y; returns the X field.
fn pair(ui: &mut Ui, label: &str, values: &mut [f64; 2]) -> Response {
    ui.horizontal(|ui| {
        ui.label(label);
        let [x, y] = values;
        ui.label("X");
        let first = ui.add(DragValue::new(x).speed(DRAG_SPEED));
        ui.label("Y");
        ui.add(DragValue::new(y).speed(DRAG_SPEED));
        first
    })
    .inner
}

/// One number with a label.
fn number(ui: &mut Ui, label: &str, value: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(DragValue::new(value).speed(DRAG_SPEED));
    });
}

/// The Face Attributes dialog.
fn face_dialog(ctx: &Context, form: &mut FaceForm) -> Option<bool> {
    modal(ctx, "face attributes", |ui| {
        ui.heading("Face Attributes");
        ui.label(counted(form.count, "face", "faces"));
        ui.horizontal_wrapped(|ui| {
            for (label, bit) in FACE_OPTIONS {
                flag_box(ui, &mut form.flags, bit, label);
            }
        });
        let v = &mut form.values;
        ui.horizontal(|ui| {
            ui.label("Light");
            ui.add(DragValue::new(&mut v.light));
            ui.label("Transparency");
            ui.add(DragValue::new(&mut v.translucency).range(0.0..=MAX_TRANSLUCENCY));
        });
        let offset = pair(ui, "Offset", &mut v.shift);
        focus_once(&offset, &mut form.focus);
        pair(ui, "Draw scale", &mut v.scale);
        pair(ui, "Lightmap scale", &mut v.light_scale);
        number(ui, "Angle", &mut v.rotate);
        number(ui, "Mip-map bias", &mut v.mipmap_bias);
        number(ui, "Reflectivity", &mut v.reflectivity);
        ui.horizontal(|ui| {
            ui.checkbox(&mut form.flip_x, "Flip Horizontal");
            ui.checkbox(&mut form.flip_y, "Flip Vertical");
            if ui.button("Defaults").clicked() {
                form.set_defaults();
            }
        });
        buttons(ui)
    })
}

/// The Texture Scale or Scale World dialog over `value`.
fn scale_dialog(ctx: &Context, scaling: Scaling, value: &mut f64) -> Option<bool> {
    let (title, label) = match scaling {
        Scaling::Texture => ("Texture Scale", "Draw scale"),
        Scaling::World => ("Scale World", "Factor"),
    };
    modal(ctx, title, |ui| {
        ui.heading(title);
        number(ui, label, value);
        buttons(ui)
    })
}

/// The command a Texture Scale or Scale World dialog sends for `value`.
fn scale_command(scaling: Scaling, value: f64) -> Command {
    match scaling {
        Scaling::Texture => Command::SetFaceAttributes(FaceChange {
            scale: Some([value; 2]),
            ..FaceChange::default()
        }),
        Scaling::World => Command::ScaleWorld { factor: value },
    }
}
