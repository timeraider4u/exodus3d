//! The File menu through the editor's interface: dialogs, the question
//! about changes, and the files written and read.

use std::fs;
use std::path::{Path, PathBuf};

use brush::extras::extras_path;
use brush::map::keys::CAMERA_CLASS;
use edit::Command;
use egui::{Event, Key, Modifiers};

use super::Editor;
use super::tests::{click, frame, press, two_boxes};
use crate::files::read_level;
use crate::mode::Mode;
use crate::view::Camera;

/// A new, empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("editor-menu-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// Types `text` into the dialog's name field and presses Enter.
fn enter_name(editor: &mut Editor, ctx: &egui::Context, text: &str) {
    frame(editor, ctx, Vec::new());
    let events = vec![
        Event::Text(text.to_owned()),
        press(Key::Enter, Modifiers::NONE),
    ];
    frame(editor, ctx, events);
    frame(editor, ctx, Vec::new());
}

fn command(editor: &mut Editor, key: Key, ctx: &egui::Context) {
    frame(editor, ctx, vec![press(key, Modifiers::COMMAND)]);
}

/// Saves `editor`'s level as `path` with Ctrl+S and the dialog.
fn save_as(editor: &mut Editor, ctx: &egui::Context, path: &Path) {
    command(editor, Key::S, ctx);
    assert!(editor.is_asking(), "an untitled level asks for a name");
    enter_name(editor, ctx, &path.display().to_string());
}

#[test]
fn ctrl_s_asks_for_a_name_and_writes_both_files() {
    let ctx = egui::Context::default();
    let dir = folder("save");
    let mut editor = Editor::with_document(two_boxes());
    save_as(&mut editor, &ctx, &dir.join("room"));
    let path = dir.join("room.map");
    assert!(!editor.is_asking());
    assert_eq!(editor.path(), Some(path.as_path()));
    assert_eq!(editor.title(), "room.map - exodus3d editor");
    assert!(!editor.document().is_modified());
    assert!(extras_path(&path).is_file());
    let level = read_level(&path).unwrap();
    let cameras = level.map.entities.iter();
    assert_eq!(cameras.filter(|e| e.classname() == CAMERA_CLASS).count(), 1);
    // Saving again goes to the same file without asking.
    editor
        .document
        .apply(Command::AddBox {
            min: [0.0; 3],
            max: [8.0; 3],
        })
        .unwrap();
    command(&mut editor, Key::S, &ctx);
    assert!(!editor.is_asking() && !editor.document().is_modified());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ctrl_o_opens_a_level_with_its_saved_camera() {
    let ctx = egui::Context::default();
    let dir = folder("open");
    let mut editor = Editor::with_document(two_boxes());
    frame(&mut editor, &ctx, Vec::new());
    editor.camera = Camera {
        position: [1.0, 2.0, 3.0],
        yaw: 1.0,
        pitch: 0.5,
    };
    save_as(&mut editor, &ctx, &dir.join("room.map"));
    command(&mut editor, Key::N, &ctx);
    assert_eq!(editor.path(), None);
    assert_eq!(editor.document().content().brushes().count(), 0);
    command(&mut editor, Key::O, &ctx);
    enter_name(&mut editor, &ctx, "room.map");
    assert!(
        editor.is_asking(),
        "a name alone is looked for in the start folder"
    );
    click(&mut editor, &ctx, "OK");
    command(&mut editor, Key::O, &ctx);
    enter_name(
        &mut editor,
        &ctx,
        &dir.join("room.map").display().to_string(),
    );
    assert_eq!(editor.path(), Some(dir.join("room.map").as_path()));
    assert_eq!(editor.document().content().brushes().count(), 2);
    let camera = editor.camera();
    assert!((camera.yaw - 1.0).abs() < 1e-5 && (camera.pitch - 0.5).abs() < 1e-5);
    assert_eq!(camera.position, [1.0, 2.0, 3.0]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn changes_are_saved_dropped_or_kept_before_new_and_exit() {
    let ctx = egui::Context::default();
    let dir = folder("changes");
    let mut editor = Editor::with_document(two_boxes());
    click(&mut editor, &ctx, "File");
    click(&mut editor, &ctx, "New (Ctrl+N)");
    assert!(editor.is_asking(), "it asks before dropping changes");
    click(&mut editor, &ctx, "Cancel");
    assert!(!editor.is_asking() && editor.document().is_modified());
    command(&mut editor, Key::N, &ctx);
    click(&mut editor, &ctx, "Don't save");
    assert!(!editor.document().is_modified());
    assert_eq!(editor.document().content().brushes().count(), 0);

    let mut editor = Editor::with_document(two_boxes());
    click(&mut editor, &ctx, "File");
    click(&mut editor, &ctx, "Exit");
    click(&mut editor, &ctx, "Save");
    assert!(!editor.wants_exit(), "it first asks for a name");
    enter_name(&mut editor, &ctx, &dir.join("kept").display().to_string());
    assert!(editor.wants_exit());
    assert!(dir.join("kept.map").is_file());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn escape_closes_dialogs_and_the_keys_wait_for_them() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    click(&mut editor, &ctx, "File");
    click(&mut editor, &ctx, "Save As...");
    frame(&mut editor, &ctx, vec![press(Key::A, Modifiers::NONE)]);
    assert_eq!(editor.mode(), Mode::Camera, "keys go to the dialog");
    frame(&mut editor, &ctx, vec![press(Key::Escape, Modifiers::NONE)]);
    assert!(!editor.is_asking());
    let mut editor = Editor::with_document(two_boxes());
    editor.request_exit();
    frame(&mut editor, &ctx, vec![press(Key::Escape, Modifiers::NONE)]);
    assert!(!editor.is_asking() && !editor.wants_exit());
    click(&mut editor, &ctx, "File");
    click(&mut editor, &ctx, "Open... (Ctrl+O)");
    click(&mut editor, &ctx, "Don't save");
    assert!(editor.is_asking(), "the open dialog follows");
    click(&mut editor, &ctx, "Cancel");
    assert!(!editor.is_asking());
}

#[test]
fn a_file_that_cannot_be_read_or_written_is_reported() {
    let ctx = egui::Context::default();
    let dir = folder("fail");
    let mut editor = Editor::open_file(&dir.join("missing.map"));
    assert!(editor.is_asking());
    assert_eq!(editor.path(), None);
    // A new window's first frame only measures it.
    frame(&mut editor, &ctx, Vec::new());
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(texts.iter().any(|(t, _)| t.contains("missing.map")));
    click(&mut editor, &ctx, "OK");
    assert!(!editor.is_asking());
    save_as(&mut editor, &ctx, &dir.join("no").join("room"));
    assert!(editor.is_asking(), "the failed save is reported");
    assert_eq!(editor.path(), None);
    fs::remove_dir_all(dir).unwrap();
}
