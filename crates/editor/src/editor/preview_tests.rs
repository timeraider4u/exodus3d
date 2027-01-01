//! The Texture View's quick build through the View menu, and what the
//! pane and the status bar show of it.

use super::Editor;
use super::tests::{click, frame, two_boxes};
use super::views::NOT_BUILT;
use crate::panes::Pane;
use crate::preview::TEXTURES_FOLDER;

#[test]
fn with_auto_rebuild_a_texture_view_builds_the_level_once_it_is_shown() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    frame(&mut editor, &ctx, Vec::new());
    assert_eq!(editor.builds(), 0, "no Texture View yet");
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, "Texture View");
    assert_eq!(editor.panes()[0], Pane::Textured);
    assert_eq!(editor.builds(), 1);
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert_eq!(editor.builds(), 1, "nothing changed, no new build");
    assert!(!texts.iter().any(|(t, _)| t == NOT_BUILT));
    let status = format!("no {TEXTURES_FOLDER} folder found");
    assert!(texts.iter().any(|(t, _)| t.ends_with(&status)), "{texts:?}");
}

#[test]
fn without_auto_rebuild_the_view_menu_builds_on_request() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, "Auto Rebuild BSP");
    editor.set_pane(0, Pane::Textured);
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert_eq!(editor.builds(), 0);
    assert!(
        texts.iter().any(|(t, _)| t == NOT_BUILT),
        "says how to build"
    );
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, "Build Quick BSP");
    assert_eq!(editor.builds(), 1);
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(!texts.iter().any(|(t, _)| t == NOT_BUILT));
}
