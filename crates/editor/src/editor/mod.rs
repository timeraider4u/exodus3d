//! The level window's interface: menu, mode bar, panes and status bar.

mod file;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod preview_tests;
mod select;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
mod tests;
mod views;

use std::path::PathBuf;

use edit::{Adjustment, Document};
use egui::{Key, Modifiers, Rect, Ui};

use self::file::{Action, Asking};
use self::select::Rectangle;
use crate::mode::Mode;
use crate::outlines::Outlines;
use crate::panes::{DEFAULT_PANES, PANE_COUNT, Pane, step};
use crate::preview::{Build, Preview, TEXTURES_FOLDER};
use crate::tabs::{TAB_COUNT, Tab};
use crate::view::{Camera, Flat, FlatView, ZOOM_STEP};

/// The window title before the level's name.
const TITLE: &str = "exodus3d editor";
/// The name of a level that has not been saved yet.
const UNTITLED: &str = "Untitled";
/// The mode of a new window.
const START_MODE: Mode = Mode::Camera;
/// The command panel's width when the window opens, in points.
const PANEL_WIDTH: f32 = 220.0;

/// One level being edited, and how its window shows it.
pub struct Editor {
    document: Document,
    /// The `.map` the level was opened from or last saved to.
    path: Option<PathBuf>,
    /// The dialog or message over the panes.
    asking: Option<Asking>,
    mode: Mode,
    panes: [Pane; PANE_COUNT],
    current: usize,
    rects: [Rect; PANE_COUNT],
    /// The command panel's open tab.
    tab: Tab,
    /// Where each tab's name was drawn in the last frame.
    tab_rects: [Rect; TAB_COUNT],
    /// The view of each kind of flat pane, in [`Flat::ALL`] order.
    flat_views: [FlatView; Flat::ALL.len()],
    camera: Camera,
    /// Whether the views have been aimed at the level since it opened.
    framed: bool,
    /// The camera the level kept, for the 3D views once they are aimed.
    saved_camera: Option<Camera>,
    outlines: Outlines,
    /// The quick build the Texture View draws.
    preview: Preview,
    /// Where the pointer is in a flat view, for the status bar.
    pointer: Option<String>,
    /// Why the last command was refused, for the status bar.
    note: Option<String>,
    /// The rectangle being dragged to select.
    rectangle: Option<Rectangle>,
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
            path: None,
            asking: None,
            mode: START_MODE,
            panes: DEFAULT_PANES,
            current: 0,
            rects: [Rect::NOTHING; PANE_COUNT],
            tab: Tab::ALL[0],
            tab_rects: [Rect::NOTHING; TAB_COUNT],
            flat_views: [FlatView::default(); Flat::ALL.len()],
            camera: Camera::default(),
            framed: false,
            saved_camera: None,
            outlines: Outlines::default(),
            preview: Preview::new(),
            pointer: None,
            note: None,
            rectangle: None,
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

    /// Shows `kind` in pane `pane`, as the View menu does for the
    /// current pane.
    pub fn set_pane(&mut self, pane: usize, kind: Pane) {
        if let Some(slot) = self.panes.get_mut(pane) {
            *slot = kind;
        }
    }

    /// The command panel's open tab.
    #[must_use]
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// Where each tab's name was drawn in the last frame, in points from
    /// the window's top left, in [`Tab::ALL`] order.
    #[must_use]
    pub fn tab_rects(&self) -> [Rect; TAB_COUNT] {
        self.tab_rects
    }

    /// How many quick builds the Texture View has made since the editor
    /// started.
    #[must_use]
    pub fn builds(&self) -> u64 {
        self.preview.builds()
    }

    /// The quick build the Texture View draws, if there is one.
    pub(crate) fn preview_build(&self) -> Option<&Build> {
        self.preview.build()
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
        let name = self.name();
        let mark = if self.document.is_modified() { "*" } else { "" };
        format!("{name}{mark} - {TITLE}")
    }

    /// The level's file name, or [`UNTITLED`].
    fn name(&self) -> String {
        self.path
            .as_deref()
            .and_then(|p| p.file_name())
            .map_or_else(|| UNTITLED.to_owned(), |n| n.to_string_lossy().into_owned())
    }

    /// Whether the designer asked to quit.
    #[must_use]
    pub fn wants_exit(&self) -> bool {
        self.exit
    }

    /// Draws the window's interface for one frame and acts on its input.
    pub fn ui(&mut self, ui: &mut Ui) {
        // A dialog takes the keys, such as letters typed into a name.
        if self.asking.is_none() {
            self.keys(ui);
        }
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.menu(ui));
        });
        egui::Panel::top("modes").show(ui, |ui| {
            ui.horizontal(|ui| self.mode_bar(ui));
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            let pane = self.panes[self.current].label();
            let mut status = format!("{pane} view, {} mode", self.mode.label());
            if self.document.settings().adjustment == Adjustment::Faces {
                status = format!("{status}, face adjustment");
            }
            let selection = self.document.selection();
            let selected =
                selection.brushes.len() + selection.entities.len() + selection.faces.len();
            if selected > 0 {
                status = format!("{status}, {selected} selected");
            }
            if let Some(note) = &self.note {
                status = format!("{status}, {note}");
            }
            if let Some(pointer) = &self.pointer {
                status = format!("{status}, {pointer}");
            }
            if self.panes[self.current] == Pane::Textured {
                status = match self.preview.folder() {
                    Some(folder) => format!("{status}, textures from {}", folder.display()),
                    None => format!("{status}, no {TEXTURES_FOLDER} folder found"),
                };
            }
            ui.label(status);
        });
        egui::Panel::right("command")
            .resizable(true)
            .default_size(PANEL_WIDTH)
            .show(ui, |ui| self.command_panel(ui));
        let shown = self.panes.contains(&Pane::Textured);
        let busy = ui.input(|i| i.pointer.any_down());
        self.preview.update(&self.document, shown, busy);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.draw_panes(ui));
        self.show_asking(&ui.ctx().clone());
    }

    fn keys(&mut self, ui: &Ui) {
        let none = Modifiers::NONE;
        ui.input_mut(|input| {
            self.selection_keys(input);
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
            if input.consume_key(Modifiers::COMMAND, Key::N) {
                self.ask(Action::New);
            }
            if input.consume_key(Modifiers::COMMAND, Key::O) {
                self.ask(Action::Open);
            }
            if input.consume_key(Modifiers::COMMAND, Key::S) {
                self.save(None);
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
            if ui.button("New (Ctrl+N)").clicked() {
                self.ask(Action::New);
                ui.close();
            }
            if ui.button("Open... (Ctrl+O)").clicked() {
                self.ask(Action::Open);
                ui.close();
            }
            if ui.button("Save (Ctrl+S)").clicked() {
                self.save(None);
                ui.close();
            }
            if ui.button("Save As...").clicked() {
                self.save_as(None);
                ui.close();
            }
            ui.separator();
            if ui.button("Exit").clicked() {
                self.ask(Action::Exit);
                ui.close();
            }
        });
        ui.menu_button("Edit", |ui| self.edit_menu(ui));
        ui.menu_button("View", |ui| {
            for pane in Pane::ALL {
                let shown = self.panes[self.current] == pane;
                if ui.radio(shown, pane.label()).clicked() {
                    self.panes[self.current] = pane;
                    ui.close();
                }
            }
            ui.separator();
            ui.checkbox(&mut self.preview.auto, "Auto Rebuild BSP");
            if ui.button("Build Quick BSP").clicked() {
                self.preview.rebuild(&self.document);
                ui.close();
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

    /// The command panel: its tabs, each still empty.
    fn command_panel(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for tab in Tab::ALL {
                let response = ui.selectable_label(self.tab == tab, tab.label());
                if response.clicked() {
                    self.tab = tab;
                }
                self.tab_rects[tab.index()] = response.rect;
            }
        });
        ui.separator();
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
