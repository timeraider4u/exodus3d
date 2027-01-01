use std::path::PathBuf;

use edit::Command;
use egui::Modifiers;
use scene::Image;

use super::Editor;
use super::select_tests::{in_3d, selecting};
use super::tests::{click, frame, press, two_boxes};
use crate::preview::TEXTURES_FOLDER;

/// A level folder of its own with a textures folder of `names`.
fn level_folder(test: &str, names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("editor-panels-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let textures = dir.join(TEXTURES_FOLDER);
    std::fs::create_dir_all(&textures).expect("made");
    let image = Image {
        name: None,
        width: 2,
        height: 2,
        rgba: [90, 60, 30, 255].repeat(4),
    };
    let png = image.to_png().expect("encoded");
    for name in names {
        std::fs::write(textures.join(format!("{name}.png")), &png).expect("written");
    }
    dir
}

/// A window in Selection mode on two boxes, as if the level were saved in
/// `dir`, with the Textures tab open.
fn with_textures(dir: &std::path::Path) -> (Editor, egui::Context) {
    let (mut editor, ctx) = selecting(two_boxes());
    editor.preview.restart(Some(&dir.join("level.map")));
    click(&mut editor, &ctx, "Textures");
    (editor, ctx)
}

/// The texture of every face of the selected box.
fn textures(editor: &Editor) -> Vec<String> {
    let (_, last) = editor
        .document()
        .content()
        .brushes()
        .last()
        .expect("a brush");
    last.faces.iter().map(|f| f.map.texture.clone()).collect()
}

/// Whether the last frame drew `text`.
fn shows(editor: &mut Editor, ctx: &egui::Context, text: &str) -> bool {
    frame(editor, ctx, Vec::new())
        .iter()
        .any(|(t, _)| t == text)
}

#[test]
fn a_texture_chosen_in_the_list_is_applied_in_one_undo_step() {
    let dir = level_folder("apply", &["stone", "wood"]);
    let (mut editor, ctx) = with_textures(&dir);
    assert!(shows(&mut editor, &ctx, "stone") && shows(&mut editor, &ctx, "wood"));
    click(&mut editor, &ctx, "wood");
    assert_eq!(editor.document().settings().texture, "wood");
    assert!(shows(&mut editor, &ctx, "Current: wood"));
    let before = textures(&editor);
    click(&mut editor, &ctx, "Apply");
    assert!(textures(&editor).iter().all(|t| t == "wood"));
    editor.run(Command::Undo);
    assert_eq!(textures(&editor), before);
    std::fs::remove_dir_all(dir).expect("removed");
}

#[test]
fn the_filter_hides_names_and_a_typed_name_can_be_used() {
    let dir = level_folder("filter", &["stone", "wood"]);
    let (mut editor, ctx) = with_textures(&dir);
    editor.library.filter = "WO".to_owned();
    assert!(shows(&mut editor, &ctx, "wood"));
    assert!(!shows(&mut editor, &ctx, "stone"));
    editor.library.filter = "metal".to_owned();
    click(&mut editor, &ctx, "Use Name");
    assert_eq!(editor.document().settings().texture, "metal");
    std::fs::write(dir.join(TEXTURES_FOLDER).join("metal.png"), "").expect("written");
    click(&mut editor, &ctx, "Refresh");
    assert!(
        shows(&mut editor, &ctx, "metal"),
        "listed, though it reads as no image"
    );
    std::fs::remove_dir_all(dir).expect("removed");
}

#[test]
fn without_a_textures_folder_the_tab_says_so() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Textures");
    let note = "No textures folder found beside the level: type a name.";
    assert!(shows(&mut editor, &ctx, note));
}

#[test]
fn the_eyedropper_moves_the_choice() {
    let dir = level_folder("eyedropper", &["stone", "wood"]);
    let (mut editor, ctx) = with_textures(&dir);
    click(&mut editor, &ctx, "wood");
    click(&mut editor, &ctx, "Apply");
    click(&mut editor, &ctx, "stone");
    let at = in_3d(&editor, [232.0; 3]);
    super::select_tests::click_at(&mut editor, &ctx, at, Modifiers::SHIFT);
    assert_eq!(editor.document().settings().texture, "wood");
    assert!(shows(&mut editor, &ctx, "Current: wood"));
    std::fs::remove_dir_all(dir).expect("removed");
}

#[test]
fn the_sky_tab_applies_a_side_and_follows_undo() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Sky");
    click(&mut editor, &ctx, "Left");
    let current = editor.document().settings().texture.clone();
    click(&mut editor, &ctx, &format!("Left: use {current}"));
    click(&mut editor, &ctx, "Apply Sky");
    let left = &editor.document().sky().sides[0];
    assert!(left.used && left.texture == current, "{left:?}");
    editor.run(Command::Undo);
    frame(&mut editor, &ctx, Vec::new());
    let (form, _) = editor.sky.as_ref().expect("the tab was shown");
    assert!(!form.sides[0].used, "the tab starts again from the level");
    click(&mut editor, &ctx, "Left");
    click(&mut editor, &ctx, "Revert");
    let (form, base) = editor.sky.as_ref().expect("the tab was shown");
    assert_eq!(form, base);
}

#[test]
fn a_sky_the_level_refuses_is_noted() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Sky");
    if let Some((form, _)) = editor.sky.as_mut() {
        form.scale = 0.0;
    }
    click(&mut editor, &ctx, "Apply Sky");
    assert!(
        editor.status().contains("scale above 0"),
        "{}",
        editor.status()
    );
}

/// Sends `events` in a frame of their own, then lets the editor settle.
fn send(editor: &mut Editor, ctx: &egui::Context, events: Vec<egui::Event>) {
    frame(editor, ctx, events);
    frame(editor, ctx, Vec::new());
}

/// A press of `key` alone.
fn key(key: egui::Key) -> Vec<egui::Event> {
    vec![press(key, Modifiers::NONE)]
}

#[test]
fn the_textures_tab_works_from_the_keyboard() {
    let dir = level_folder("keys", &["stone", "wood"]);
    let (mut editor, ctx) = with_textures(&dir);
    let mode = editor.mode();
    send(&mut editor, &ctx, vec![egui::Event::Text("wa".to_owned())]);
    assert_eq!(editor.library.filter, "wa", "the filter has the focus");
    assert_eq!(editor.mode(), mode, "typed letters are no shortcuts");
    editor.library.filter = "wo".to_owned();
    send(&mut editor, &ctx, key(egui::Key::Enter));
    assert_eq!(editor.document().settings().texture, "wood");
    send(&mut editor, &ctx, key(egui::Key::Tab));
    send(&mut editor, &ctx, key(egui::Key::Space));
    assert!(
        textures(&editor).iter().all(|t| t == "wood"),
        "Tab reaches Apply"
    );
    editor.library.filter = "none".to_owned();
    editor.tab_focus = true;
    send(&mut editor, &ctx, Vec::new());
    send(&mut editor, &ctx, vec![egui::Event::Text("s".to_owned())]);
    // The cursor stays where it was, so the letter may land inside.
    assert_eq!(
        editor.library.filter.len(),
        5,
        "the filter has the focus again"
    );
    send(&mut editor, &ctx, key(egui::Key::Enter));
    assert_eq!(
        editor.document().settings().texture,
        "wood",
        "nothing shown"
    );
    std::fs::remove_dir_all(dir).expect("removed");
}

#[test]
fn the_sky_tab_works_from_the_keyboard() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Sky");
    send(&mut editor, &ctx, key(egui::Key::Space));
    for _ in 0..2 {
        send(&mut editor, &ctx, key(egui::Key::Tab));
    }
    send(&mut editor, &ctx, key(egui::Key::Space));
    send(&mut editor, &ctx, key(egui::Key::Enter));
    let left = &editor.document().sky().sides[0];
    let current = &editor.document().settings().texture;
    assert!(left.used && left.texture == *current, "{left:?}");
    send(&mut editor, &ctx, key(egui::Key::PageDown));
    assert_eq!(
        editor.document().settings().adjustment,
        edit::Adjustment::Faces,
        "the editor's keys still work"
    );
}

#[test]
fn enter_in_a_dialog_does_not_apply_the_sky() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Sky");
    let undo = editor.document().undo_label().map(str::to_owned);
    click(&mut editor, &ctx, "Brush");
    click(&mut editor, &ctx, "Brush Attributes...");
    send(&mut editor, &ctx, key(egui::Key::Enter));
    assert!(editor.asking.is_none(), "Enter closed the dialog");
    let after = editor.document().undo_label().map(str::to_owned);
    assert_eq!(after, undo, "and applied nothing");
}
