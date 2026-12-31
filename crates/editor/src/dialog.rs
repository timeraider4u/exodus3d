//! The file dialog of File > Open and Save As, drawn in egui: a folder's
//! levels and subfolders, and a name field that also takes a whole path.

use std::fs;
use std::path::{Path, PathBuf};

use egui::{Context, Id, Key, Modifiers, ScrollArea, TextEdit};

use crate::files::{MAP_EXTENSION, with_map_extension};

/// The height of the list of folders and files, in points.
const LIST_HEIGHT: f32 = 240.0;
/// The width of the name field, in points.
const NAME_WIDTH: f32 = 360.0;
/// What the list shows in front of a folder.
const FOLDER_MARK: &str = "\u{1f4c1} ";

/// What the dialog chooses a file for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// A level to open.
    Open,
    /// The name to save the level under.
    Save,
}

/// How the dialog ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The file chosen, with `.map` added for saving.
    File(PathBuf),
    /// The designer cancelled.
    Cancel,
}

/// An open file dialog.
#[derive(Debug, Clone)]
pub(crate) struct FileDialog {
    purpose: Purpose,
    folder: PathBuf,
    /// What the name field holds: a file name in the folder, or a path.
    name: String,
    folders: Vec<String>,
    files: Vec<String>,
    /// Why the folder could not be listed.
    error: Option<String>,
    focused: bool,
}

impl FileDialog {
    /// A dialog for `purpose` showing `folder`, with `name` in the name
    /// field.
    #[must_use]
    pub(crate) fn new(purpose: Purpose, folder: &Path, name: &str) -> Self {
        let mut dialog = Self {
            purpose,
            folder: PathBuf::new(),
            name: name.to_owned(),
            folders: Vec::new(),
            files: Vec::new(),
            error: None,
            focused: false,
        };
        dialog.enter(folder.to_owned());
        dialog
    }

    /// What the dialog is for.
    #[must_use]
    pub(crate) fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// Shows the folder `folder`.
    pub(crate) fn enter(&mut self, folder: PathBuf) {
        self.folders.clear();
        self.files.clear();
        self.error = None;
        match fs::read_dir(&folder) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let path = entry.path();
                    if name.starts_with('.') {
                        continue;
                    }
                    if path.is_dir() {
                        self.folders.push(name);
                    } else if path.extension().is_some_and(|e| e == MAP_EXTENSION) {
                        self.files.push(name);
                    }
                }
            }
            Err(e) => self.error = Some(format!("{}: {e}", folder.display())),
        }
        self.folders.sort();
        self.files.sort();
        self.folder = folder;
    }

    /// What pressing Open or Save does: a folder is entered, a file is
    /// chosen. `None` while the dialog stays open.
    pub(crate) fn confirm(&mut self) -> Option<Choice> {
        let name = self.name.trim();
        if name.is_empty() {
            return None;
        }
        let path = self.folder.join(name);
        if path.is_dir() {
            self.name.clear();
            self.enter(path);
            return None;
        }
        Some(Choice::File(match self.purpose {
            Purpose::Open => path,
            Purpose::Save => with_map_extension(&path),
        }))
    }

    /// Draws the dialog for one frame; `Some` once it ends.
    pub(crate) fn show(&mut self, ctx: &Context) -> Option<Choice> {
        let (title, act) = match self.purpose {
            Purpose::Open => ("Open level", "Open"),
            Purpose::Save => ("Save level as", "Save"),
        };
        let modal = egui::Modal::new(Id::unique("file dialog")).show(ctx, |ui| {
            ui.heading(title);
            ui.horizontal(|ui| {
                let up = self.folder.parent().map(Path::to_owned);
                if ui
                    .add_enabled(up.is_some(), egui::Button::new("Up"))
                    .clicked()
                    && let Some(up) = up
                {
                    self.enter(up);
                }
                ui.label(self.folder.display().to_string());
            });
            let mut enter = None;
            let mut chosen = None;
            ScrollArea::vertical()
                .max_height(LIST_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for folder in &self.folders {
                        if ui.button(format!("{FOLDER_MARK}{folder}")).clicked() {
                            enter = Some(self.folder.join(folder));
                        }
                    }
                    for file in &self.files {
                        let response = ui.selectable_label(self.name == *file, file);
                        if response.clicked() {
                            self.name.clone_from(file);
                        }
                        if response.double_clicked() {
                            chosen = Some(file.clone());
                        }
                    }
                });
            if let Some(folder) = enter {
                self.enter(folder);
            }
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            let field = ui.add(
                TextEdit::singleline(&mut self.name)
                    .hint_text("File name")
                    .desired_width(NAME_WIDTH),
            );
            if !self.focused {
                field.request_focus();
                self.focused = true;
            }
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let mut ended = None;
            ui.horizontal(|ui| {
                if ui.button(act).clicked() || entered || chosen.is_some() {
                    if let Some(file) = chosen {
                        self.name = file;
                    }
                    ended = self.confirm();
                    if ended.is_none() {
                        self.focused = false;
                    }
                }
                if ui.button("Cancel").clicked() {
                    ended = Some(Choice::Cancel);
                }
            });
            ended
        });
        let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escape {
            return Some(Choice::Cancel);
        }
        modal.inner
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{Choice, FileDialog, Purpose};

    fn folder(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("editor-dialog-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("sub")).unwrap();
        fs::create_dir_all(path.join(".hidden")).unwrap();
        for file in ["b.map", "a.map", "a.extras.json", "notes.txt"] {
            fs::write(path.join(file), "").unwrap();
        }
        path
    }

    #[test]
    fn it_lists_subfolders_and_levels_only() {
        let dir = folder("list");
        let dialog = FileDialog::new(Purpose::Open, &dir, "");
        assert_eq!(dialog.folders, ["sub"]);
        assert_eq!(dialog.files, ["a.map", "b.map"]);
        assert_eq!(dialog.folder, dir);
        assert_eq!(dialog.purpose(), Purpose::Open);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn confirming_a_folder_enters_it_and_a_file_chooses_it() {
        let dir = folder("confirm");
        let mut dialog = FileDialog::new(Purpose::Open, &dir, "sub");
        assert_eq!(dialog.confirm(), None);
        assert_eq!(dialog.folder, dir.join("sub"));
        assert_eq!(dialog.confirm(), None, "an empty name does nothing");
        let mut dialog = FileDialog::new(Purpose::Open, &dir, " a.map ");
        assert_eq!(dialog.confirm(), Some(Choice::File(dir.join("a.map"))));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_adds_the_extension_and_takes_whole_paths() {
        let dir = folder("save");
        let elsewhere = dir.join("sub").join("room");
        let name = elsewhere.display().to_string();
        let mut dialog = FileDialog::new(Purpose::Save, &dir, &name);
        let chosen = dir.join("sub").join("room.map");
        assert_eq!(dialog.confirm(), Some(Choice::File(chosen)));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_be_listed_says_why() {
        let dir = folder("gone").join("missing");
        let dialog = FileDialog::new(Purpose::Open, &dir, "");
        assert!(
            dialog
                .error
                .as_deref()
                .is_some_and(|e| e.contains("missing"))
        );
        assert!(dialog.files.is_empty());
    }
}
