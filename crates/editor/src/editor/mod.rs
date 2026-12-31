//! The level window's interface: menu, mode bar, panes and status bar.

#[cfg(test)]
mod tests;
mod views;

use edit::Document;
use egui::{Key, Modifiers, Rect, Ui};

use crate::mode::Mode;
use crate::outlines::Outlines;
use crate::panes::{DEFAULT_PANES, PANE_COUNT, Pane, step};
use crate::view::{Camera, Flat, FlatView, ZOOM_STEP};

/// The window title before the level's name.
const TITLE: &str = "exodus3d editor";
/// The name of a level that has not been saved yet.
const UNTITLED: &str = "Untitled";
/// The mode of a new window.
const START_MODE: Mode = Mode::Camera;

/// One level being edited, and how its window shows it.
pub struct Editor {
    document: Document,
    name: Option<String>,
    mode: Mode,
    panes: [Pane; PANE_COUNT],
    current: usize,
    rects: [Rect; PANE_COUNT],
    /// The view of each kind of flat pane, in [`Flat::ALL`] order.
    flat_views: [FlatView; Flat::ALL.len()],
    camera: Camera,
    /// Whether the views have been aimed at the level since it opened.
    framed: bool,
    outlines: Outlines,
    /// Where the pointer is in a flat view, for the status bar.
    pointer: Option<String>,
    exit: bool,
}

impl Editor {
    /// A window on an empty level.
    #[must_use]
    pub fn new() -> Self {
        Self::with_document(Document::new())
    }

    /// A window on `document`. Its views take in the whole level when
    /// they are first drawn.
    #[must_use]
    pub fn with_document(document: Document) -> Self {
        Self {
            document,
            name: None,
            mode: START_MODE,
            panes: DEFAULT_PANES,
            current: 0,
            rects: [Rect::NOTHING; PANE_COUNT],
            flat_views: [FlatView::default(); Flat::ALL.len()],
            camera: Camera::default(),
            framed: false,
            outlines: Outlines::default(),
            pointer: None,
            exit: false,
        }
    }

    /// The level.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The active mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// What each pane shows, top left to bottom right.
    #[must_use]
    pub fn panes(&self) -> [Pane; PANE_COUNT] {
        self.panes
    }

    /// The pane that keys and the View menu act on.
    #[must_use]
    pub fn current(&self) -> usize {
        self.current
    }

    /// Where each pane was drawn in the last frame, in points from the
    /// window's top left.
    #[must_use]
    pub fn pane_rects(&self) -> [Rect; PANE_COUNT] {
        self.rects
    }

    /// What the panes showing `flat` look at.
    #[must_use]
    pub fn flat_view(&self, flat: Flat) -> FlatView {
        self.flat_views[flat.index()]
    }

    /// The camera of the 3D views.
    #[must_use]
    pub fn camera(&self) -> Camera {
        self.camera
    }

    /// The window title: the level's name, marked when it has changes.
    #[must_use]
    pub fn title(&self) -> String {
        let name = self.name.as_deref().unwrap_or(UNTITLED);
        let mark = if self.document.is_modified() { "*" } else { "" };
        format!("{name}{mark} - {TITLE}")
    }

    /// Whether the designer asked to quit.
    #[must_use]
    pub fn wants_exit(&self) -> bool {
        self.exit
    }

    /// Draws the window's interface for one frame and acts on its input.
    pub fn ui(&mut self, ui: &mut Ui) {
        self.keys(ui);
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.menu(ui));
        });
        egui::Panel::top("modes").show(ui, |ui| {
            ui.horizontal(|ui| self.mode_bar(ui));
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            let pane = self.panes[self.current].label();
            let mut status = format!("{pane} view, {} mode", self.mode.label());
            if let Some(pointer) = &self.pointer {
                status = format!("{status}, {pointer}");
            }
            ui.label(status);
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.draw_panes(ui));
    }

    fn keys(&mut self, ui: &Ui) {
        let none = Modifiers::NONE;
        ui.input_mut(|input| {
            // Shift+F6 first: matching F6 alone ignores Shift.
            for _ in 0..input.count_and_consume_key(Modifiers::SHIFT, Key::F6) {
                self.current = step(self.current, true);
            }
            for _ in 0..input.count_and_consume_key(none, Key::F6) {
                self.current = step(self.current, false);
            }
            for mode in Mode::ALL {
                if input.consume_key(none, mode.key()) {
                    self.mode = mode;
                }
            }
            if input.consume_key(Modifiers::COMMAND, Key::R) {
                self.centre_on_selection();
            }
            let zoom_in = input.count_and_consume_key(none, Key::Plus);
            let zoom_out = input.count_and_consume_key(none, Key::Minus);
            if let Some(flat) = self.panes[self.current].flat() {
                let view = &mut self.flat_views[flat.index()];
                let steps = i32::try_from(zoom_in).unwrap_or(i32::MAX)
                    - i32::try_from(zoom_out).unwrap_or(i32::MAX);
                view.zoom_by(ZOOM_STEP.powi(steps));
            }
        });
    }

    fn menu(&mut self, ui: &mut Ui) {
        ui.menu_button("File", |ui| {
            if ui.button("Exit").clicked() {
                self.exit = true;
            }
        });
        ui.menu_button("View", |ui| {
            for pane in Pane::ALL {
                let shown = self.panes[self.current] == pane;
                if ui.radio(shown, pane.label()).clicked() {
                    self.panes[self.current] = pane;
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Next pane (F6)").clicked() {
                self.current = step(self.current, false);
            }
            if ui.button("Previous pane (Shift+F6)").clicked() {
                self.current = step(self.current, true);
            }
            ui.separator();
            if ui.button("Centre on selection (Ctrl+R)").clicked() {
                self.centre_on_selection();
                ui.close();
            }
        });
    }

    fn mode_bar(&mut self, ui: &mut Ui) {
        for mode in Mode::ALL {
            let text = format!("{} ({})", mode.label(), mode.key().name());
            if ui.selectable_label(self.mode == mode, text).clicked() {
                self.mode = mode;
            }
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
