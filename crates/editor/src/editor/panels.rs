//! The Textures and Sky tabs of the command panel (`EDITOR_WORKFLOWS.md`
//! 1.8, 1.9, spec 6.10).

use edit::Command;
use egui::{DragValue, ScrollArea, TextEdit, Ui, vec2};

use super::Editor;
use crate::tabs::Tab;

/// The side of the chosen texture's large preview, in points.
const PREVIEW_POINTS: f32 = 96.0;
/// The side of a list row's preview, and so the row's height, in points.
const ROW_POINTS: f32 = 24.0;
/// The height of the texture list, in points.
const LIST_POINTS: f32 = 320.0;
/// How fast a dragged sky number changes, per point.
const DRAG_SPEED: f64 = 0.1;
/// The sky's sides as the tab names them, in the order of
/// [`edit::SIDES`] (spec 6.10).
const SIDE_NAMES: [&str; 6] = ["Left", "Right", "Top", "Bottom", "Front", "Back"];
/// The names of the rotation axis's numbers.
const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];
/// What the Sky tab calls the rotation speed. FORMAT_SPEC 6.10 stores it
/// in degrees per minute, EDITOR_WORKFLOWS 1.9 says per second: Q-012 in
/// `docs/SPEC_QUESTIONS.md`; until answered the tab follows 6.10.
const SPEED_LABEL: &str = "Speed (degrees per minute)";

impl Editor {
    /// What the open tab shows below the tab names.
    pub(super) fn tab_contents(&mut self, ui: &mut Ui) {
        match self.tab {
            Tab::Textures => self.textures_tab(ui),
            Tab::Sky => self.sky_tab(ui),
            Tab::Template | Tab::Groups | Tab::Console | Tab::Models => {}
        }
    }

    /// The Textures tab: the level's textures, the current one with a
    /// large preview, and Apply.
    fn textures_tab(&mut self, ui: &mut Ui) {
        self.library.follow(self.preview.folder());
        if self.library.folder().is_none() {
            ui.label("No textures folder found beside the level: type a name.");
        }
        let filter =
            ui.add(TextEdit::singleline(&mut self.library.filter).hint_text("Filter or name"));
        self.focus_once(&filter);
        // Enter chooses the first name shown, and the field keeps the
        // focus for the next one.
        let entered = filter.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if entered {
            filter.request_focus();
            if let Some(name) = self.library.shown().first().map(|n| (*n).to_owned()) {
                self.run(Command::SetTexture { name });
            }
        }
        let current = self.document.settings().texture.clone();
        ui.horizontal(|ui| {
            if ui.button("Apply").clicked() {
                let name = current.clone();
                self.run(Command::ApplyTexture { name });
            }
            let typed = self.library.filter.trim().to_owned();
            let use_typed = egui::Button::new("Use Name");
            if ui.add_enabled(!typed.is_empty(), use_typed).clicked() {
                self.run(Command::SetTexture { name: typed });
            }
            if ui.button("Refresh").clicked() {
                self.library.refresh();
            }
        });
        let ctx = ui.ctx().clone();
        if let Some(preview) = self.library.preview(&ctx, &current) {
            ui.image((preview.id(), vec2(PREVIEW_POINTS, PREVIEW_POINTS)));
        }
        ui.label(format!("Current: {current}"));
        let names: Vec<String> = self
            .library
            .shown()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let mut chosen = None;
        ScrollArea::vertical()
            .max_height(LIST_POINTS)
            .auto_shrink([false, true])
            .show_rows(ui, ROW_POINTS, names.len(), |ui, rows| {
                for name in &names[rows] {
                    ui.horizontal(|ui| {
                        match self.library.preview(&ctx, name) {
                            Some(p) => ui.image((p.id(), vec2(ROW_POINTS, ROW_POINTS))),
                            None => ui.allocate_response(
                                vec2(ROW_POINTS, ROW_POINTS),
                                egui::Sense::hover(),
                            ),
                        };
                        if ui.selectable_label(*name == current, name).clicked() {
                            chosen = Some(name.clone());
                        }
                    });
                }
            });
        if let Some(name) = chosen {
            self.run(Command::SetTexture { name });
        }
    }

    /// The Sky tab: it edits a copy of the level's sky, which Apply sends
    /// as one undo step. When the level's sky changes, by Undo or another
    /// level, the copy starts again from it.
    fn sky_tab(&mut self, ui: &mut Ui) {
        let sky = self.document.sky();
        if self.sky.as_ref().is_none_or(|(_, base)| *base != sky) {
            self.sky = Some((sky.clone(), sky));
        }
        let current = self.document.settings().texture.clone();
        let focus = std::mem::take(&mut self.tab_focus);
        let Some((form, base)) = &mut self.sky else {
            return;
        };
        // The tab's fields, so that Enter applies only while one of them
        // has the focus, and not, say, when it closes a dialog.
        let mut fields = Vec::new();
        for (i, (side, name)) in form.sides.iter_mut().zip(SIDE_NAMES).enumerate() {
            ui.horizontal(|ui| {
                let used = ui.checkbox(&mut side.used, name);
                if focus && i == 0 {
                    used.request_focus();
                }
                fields.push(used.id);
                let text = TextEdit::singleline(&mut side.texture).desired_width(f32::INFINITY);
                fields.push(ui.add(text).id);
            });
            let pick = ui.small_button(format!("{name}: use {current}"));
            if pick.clicked() {
                side.texture.clone_from(&current);
            }
            fields.push(pick.id);
        }
        ui.horizontal(|ui| {
            ui.label("Axis");
            for (value, axis) in form.axis.iter_mut().zip(AXIS_NAMES) {
                ui.label(axis);
                fields.push(ui.add(DragValue::new(value).speed(DRAG_SPEED)).id);
            }
        });
        fields.push(number(ui, SPEED_LABEL, &mut form.speed).id);
        fields.push(number(ui, "Texture scale", &mut form.scale).id);
        let focused = ui.memory(|m| m.focused());
        let enter = focused.is_some_and(|f| fields.contains(&f))
            && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut apply = enter.then(|| form.clone());
        ui.horizontal(|ui| {
            if ui.button("Apply Sky").clicked() {
                apply = Some(form.clone());
            }
            if ui.button("Revert").clicked() {
                *form = base.clone();
            }
        });
        if let Some(sky) = apply {
            self.run(Command::SetSky(sky));
        }
    }
}

impl Editor {
    /// Gives `field` the focus once, when its tab opens.
    fn focus_once(&mut self, field: &egui::Response) {
        if std::mem::take(&mut self.tab_focus) {
            field.request_focus();
        }
    }
}

/// One number with a label; returns the number's field.
fn number(ui: &mut Ui, label: &str, value: &mut f64) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(DragValue::new(value).speed(DRAG_SPEED))
    })
    .inner
}
