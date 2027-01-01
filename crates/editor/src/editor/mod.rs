//! The level window's interface: menu, mode bar, panes and status bar.

mod attributes;
#[cfg(test)]
mod attributes_tests;
mod bars;
mod drag;
#[cfg(test)]
mod drag_tests;
mod file;
#[cfg(test)]
mod file_tests;
mod grid;
#[cfg(test)]
mod handles_tests;
mod panels;
#[cfg(test)]
mod panels_tests;
#[cfg(test)]
mod preview_tests;
mod select;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
mod tests;
mod views;

use std::path::PathBuf;

use edit::Document;
use egui::{Key, Modifiers, Rect, Ui};

use self::drag::Drag;
use self::file::{Action, Asking};
use self::select::Rectangle;
use crate::library::Library;
use crate::mode::{Mode, Tool};
use crate::outlines::Outlines;
use crate::panes::{DEFAULT_PANES, PANE_COUNT, Pane, step};
use crate::preview::{Build, Preview};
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
    /// What a drag does to the selection; `None` selects by rectangle.
    tool: Option<Tool>,
    /// The selection being dragged.
    drag: Option<Drag>,
    /// The textures the Textures tab lists.
    library: Library,
    /// The Sky tab's copy of the sky, and the level's sky it started from.
    sky: Option<(edit::Sky, edit::Sky)>,
    /// Whether the open tab's first field still has to take the focus.
    tab_focus: bool,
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
            tool: None,
            drag: None,
            library: Library::default(),
            sky: None,
            tab_focus: false,
            exit: false,
        }
    }

    /// The level.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The tool that drags use, if any.
    #[must_use]
    pub fn tool(&self) -> Option<Tool> {
        self.tool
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

    /// The names of the textures the last quick build read from the
    /// level's textures folder.
    #[must_use]
    pub fn built_textures(&self) -> Vec<&str> {
        let images = self.preview.build().map(|b| b.scene.images.as_slice());
        images
            .unwrap_or_default()
            .iter()
            .filter_map(|i| i.name.as_deref())
            .collect()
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
        // A dialog or a text field takes the keys, such as letters typed
        // into a name.
        if self.asking.is_none() && !ui.ctx().text_edit_focused() {
            self.keys(ui);
        }
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.menu(ui));
        });
        egui::Panel::top("modes").show(ui, |ui| {
            ui.horizontal(|ui| self.mode_bar(ui));
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.label(self.status());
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
            self.tool_keys(input);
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
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
