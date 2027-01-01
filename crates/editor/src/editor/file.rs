//! The File menu's work: New, Open, Save and Save As, the question
//! whether to save changes first, and messages when a file fails
//! (`EDITOR_WORKFLOWS.md` 1.13).

use std::path::{Path, PathBuf};

use edit::{Command, Document};
use egui::{Context, Id, Key, Modifiers};

use super::{Editor, attributes};
use crate::dialog::{Choice, FileDialog, Purpose};
use crate::files::{self, FileError};
use crate::outlines::Outlines;
use crate::view::saved;

/// What waits for the level's changes to be saved or dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    /// Start an empty level.
    New,
    /// Choose a level to open.
    Open,
    /// Close the editor.
    Exit,
}

/// Which window the editor shows over its panes, if any.
#[derive(Debug, Clone)]
pub(super) enum Asking {
    /// Whether to save the changes before `Action`.
    Changes(Action),
    /// A file to open, or to save under before the action, if any.
    File(FileDialog, Option<Action>),
    /// A message the designer closes.
    Message(String),
    /// The Grid Settings dialog, with the settings as changed so far.
    Grid(edit::Grid),
    /// A dialog of the Brush menu.
    Attributes(attributes::Dialog),
}

impl Editor {
    /// A window on the level at `path`; when it cannot be read, a window
    /// on an empty level that says why.
    #[must_use]
    pub fn open_file(path: &Path) -> Self {
        let mut editor = Self::new();
        editor.load(path);
        editor
    }

    /// The `.map` the level was opened from or last saved to.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether a dialog or message is open over the panes.
    #[must_use]
    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    /// Closes the editor, asking first whether to save changes, as when
    /// the window's close button is pressed.
    pub fn request_exit(&mut self) {
        self.ask(Action::Exit);
    }

    /// Carries out `action`, asking first whether to save changes.
    pub(super) fn ask(&mut self, action: Action) {
        if self.document.is_modified() {
            self.asking = Some(Asking::Changes(action));
        } else {
            self.carry_out(action);
        }
    }

    fn carry_out(&mut self, action: Action) {
        match action {
            Action::New => self.replace(Document::new(), None, None),
            Action::Open => {
                let dialog = FileDialog::new(Purpose::Open, &self.folder(), "");
                self.asking = Some(Asking::File(dialog, None));
            }
            Action::Exit => self.exit = true,
        }
    }

    /// Saves to the level's file, asking for one when it has none, then
    /// carries out `then`.
    pub(super) fn save(&mut self, then: Option<Action>) {
        match self.path.clone() {
            Some(path) => self.save_to(path, then),
            None => self.save_as(then),
        }
    }

    /// Asks for a file to save to, then carries out `then`.
    pub(super) fn save_as(&mut self, then: Option<Action>) {
        let name = self
            .path
            .as_deref()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dialog = FileDialog::new(Purpose::Save, &self.folder(), &name);
        self.asking = Some(Asking::File(dialog, then));
    }

    fn save_to(&mut self, path: PathBuf, then: Option<Action>) {
        let mut level = self.document.level();
        saved::write(&mut level.map, &self.camera);
        match files::write_level(&path, &level) {
            Ok(()) => {
                self.document.mark_saved();
                if self.path.as_deref() != Some(path.as_path()) {
                    self.preview.restart(Some(&path));
                }
                self.path = Some(path);
                if let Some(action) = then {
                    self.carry_out(action);
                }
            }
            Err(e) => self.tell(&e),
        }
    }

    /// Opens the level at `path`, or says why it cannot.
    fn load(&mut self, path: &Path) {
        match files::read_level(path) {
            Ok(level) => {
                let camera = saved::read(&level.map);
                self.replace(Document::open(level), Some(path.to_owned()), camera);
            }
            Err(e) => self.tell(&e),
        }
    }

    /// Edits `document` from now on, from the file `path`; the views take
    /// in the whole level, the 3D views from `camera` if there is one.
    fn replace(
        &mut self,
        document: Document,
        path: Option<PathBuf>,
        camera: Option<crate::Camera>,
    ) {
        self.document = document;
        self.path = path;
        self.outlines = Outlines::default();
        self.framed = false;
        self.saved_camera = camera;
        self.preview.restart(self.path.as_deref());
    }

    fn tell(&mut self, error: &FileError) {
        self.asking = Some(Asking::Message(error.to_string()));
    }

    /// Where the file dialog starts: the level's folder, or the working
    /// folder.
    fn folder(&self) -> PathBuf {
        let parent = self.path.as_deref().and_then(Path::parent);
        match parent {
            Some(p) if !p.as_os_str().is_empty() => p.to_owned(),
            _ => std::env::current_dir().unwrap_or_default(),
        }
    }

    /// Draws the open dialog or message, and acts on its answer.
    pub(super) fn show_asking(&mut self, ctx: &Context) {
        let Some(asking) = &mut self.asking else {
            return;
        };
        match asking {
            Asking::Changes(action) => {
                let action = *action;
                let name = self.name();
                let answer = egui::Modal::new(Id::unique("save changes")).show(ctx, |ui| {
                    ui.label(format!("Save the changes to {name}?"));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            Some(Some(true))
                        } else if ui.button("Don't save").clicked() {
                            Some(Some(false))
                        } else if ui.button("Cancel").clicked() {
                            Some(None)
                        } else {
                            None
                        }
                    })
                    .inner
                });
                let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                match (answer.inner, escape) {
                    (Some(Some(true)), _) => {
                        self.asking = None;
                        self.save(Some(action));
                    }
                    (Some(Some(false)), _) => {
                        self.asking = None;
                        self.carry_out(action);
                    }
                    (Some(None), _) | (None, true) => self.asking = None,
                    (None, false) => {}
                }
            }
            Asking::File(dialog, then) => {
                let purpose = dialog.purpose();
                let then = *then;
                match dialog.show(ctx) {
                    Some(Choice::File(path)) => {
                        self.asking = None;
                        match purpose {
                            Purpose::Open => self.load(&path),
                            Purpose::Save => self.save_to(path, then),
                        }
                    }
                    Some(Choice::Cancel) => self.asking = None,
                    None => {}
                }
            }
            Asking::Grid(grid) => match super::grid::settings_dialog(ctx, grid) {
                Some(true) => {
                    let grid = grid.clone();
                    self.asking = None;
                    self.run(Command::SetGrid(grid));
                }
                Some(false) => self.asking = None,
                None => {}
            },
            Asking::Attributes(dialog) => {
                if let Some(command) = attributes::show(ctx, dialog) {
                    self.asking = None;
                    if let Some(command) = command {
                        self.run(command);
                    }
                }
            }
            Asking::Message(text) => {
                let text = text.clone();
                let modal = egui::Modal::new(Id::unique("message")).show(ctx, |ui| {
                    ui.label(text);
                    ui.button("OK").clicked()
                });
                if modal.inner || modal.should_close() {
                    self.asking = None;
                }
            }
        }
    }
}
