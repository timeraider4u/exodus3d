use super::Editor;
use super::drag_tests::{drag, key, last_box};
use super::select_tests::{TOP, in_top, selecting};
use super::tests::{click, two_boxes};
use crate::gesture::Preview;
use crate::mode::Tool;
use egui::{CursorIcon, Key, Modifiers, PointerButton, Pos2};

/// A left drag in the Top view from `from` to `to`, in units.
fn drag_top(
    editor: &mut Editor,
    ctx: &egui::Context,
    from: [f64; 2],
    to: [f64; 2],
) -> Option<Preview> {
    let ends: (Pos2, Pos2) = (in_top(editor, from), in_top(editor, to));
    drag(editor, ctx, ends, PointerButton::Primary, Modifiers::NONE)
}

#[test]
fn l_and_r_take_up_the_scale_and_shear_tools() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::L, Modifiers::NONE);
    assert_eq!(editor.tool(), Some(Tool::Scale));
    key(&mut editor, &ctx, Key::R, Modifiers::NONE);
    assert_eq!(editor.tool(), Some(Tool::Shear));
    key(&mut editor, &ctx, Key::R, Modifiers::NONE);
    assert_eq!(editor.tool(), None);
    click(&mut editor, &ctx, "Scale (L)");
    assert_eq!(editor.tool(), Some(Tool::Scale));
    click(&mut editor, &ctx, "Shear (R)");
    assert_eq!(editor.tool(), Some(Tool::Shear));
}

#[test]
fn a_drag_on_a_side_scales_it_onto_the_grid_in_one_undo_step() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::L, Modifiers::NONE);
    let preview = drag_top(&mut editor, &ctx, [264.0, 232.0], [285.0, 240.0]);
    let Some(Preview::Scale { to, .. }) = preview else {
        panic!("a scale is drawn: {preview:?}");
    };
    assert_eq!(to, ([200.0; 3], [288.0, 264.0, 264.0]), "snapped already");
    assert_eq!(last_box(&editor), ([200.0; 3], [288.0, 264.0, 264.0]));
    key(&mut editor, &ctx, Key::Z, Modifiers::COMMAND);
    assert_eq!(last_box(&editor), ([200.0; 3], [264.0; 3]));
}

#[test]
fn a_drag_on_a_corner_scales_two_sides() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::L, Modifiers::NONE);
    drag_top(&mut editor, &ctx, [200.0, 200.0], [178.0, 225.0]);
    assert_eq!(last_box(&editor), ([176.0, 224.0, 200.0], [264.0; 3]));
}

#[test]
fn a_drag_away_from_the_handles_changes_nothing() {
    let (mut editor, ctx) = selecting(two_boxes());
    let last = editor.document().undo_label().map(str::to_owned);
    for tool in [Key::L, Key::R] {
        key(&mut editor, &ctx, tool, Modifiers::NONE);
        let preview = drag_top(&mut editor, &ctx, [232.0, 232.0], [280.0, 280.0]);
        assert_eq!(preview, None);
        assert_eq!(last_box(&editor), ([200.0; 3], [264.0; 3]));
        assert_eq!(editor.document().undo_label().map(str::to_owned), last);
    }
}

#[test]
fn a_drag_on_an_edge_shears_and_a_corner_does_nothing() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::R, Modifiers::NONE);
    drag_top(&mut editor, &ctx, [264.0, 264.0], [300.0, 300.0]);
    assert_eq!(last_box(&editor), ([200.0; 3], [264.0; 3]), "a corner");
    let preview = drag_top(&mut editor, &ctx, [232.0, 264.0], [245.0, 270.0]);
    assert!(
        matches!(preview, Some(Preview::Shear { .. })),
        "{preview:?}"
    );
    assert_eq!(editor.document().undo_label(), Some("shear"));
    assert_eq!(last_box(&editor), ([200.0; 3], [280.0, 264.0, 264.0]));
}

#[test]
fn the_pointer_shows_what_a_handle_moves() {
    let (mut editor, ctx) = selecting(two_boxes());
    let right_edge = in_top(&editor, [264.0, 232.0]);
    let corner = in_top(&editor, [264.0, 264.0]);
    assert_eq!(editor.handle_icon(TOP, right_edge), None, "no tool");
    key(&mut editor, &ctx, Key::L, Modifiers::NONE);
    assert_eq!(
        editor.handle_icon(TOP, right_edge),
        Some(CursorIcon::ResizeHorizontal)
    );
    assert_eq!(
        editor.handle_icon(TOP, corner),
        Some(CursorIcon::ResizeNeSw)
    );
    key(&mut editor, &ctx, Key::R, Modifiers::NONE);
    assert_eq!(
        editor.handle_icon(TOP, right_edge),
        Some(CursorIcon::ResizeVertical)
    );
    assert_eq!(editor.handle_icon(TOP, corner), None);
    let middle = in_top(&editor, [232.0, 232.0]);
    assert_eq!(editor.handle_icon(TOP, middle), None);
}

#[test]
fn the_options_menu_switches_snapping_and_sets_the_grid() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Options");
    click(&mut editor, &ctx, "Snap To Grid");
    assert!(!editor.document().settings().grid.snap);
    click(&mut editor, &ctx, "Options");
    click(&mut editor, &ctx, "Grid Settings...");
    assert!(editor.is_asking());
    click(&mut editor, &ctx, "16");
    click(&mut editor, &ctx, "45");
    click(&mut editor, &ctx, "Cancel");
    assert!(!editor.is_asking());
    assert_eq!(editor.document().settings().grid.size, 8, "cancelled");
    click(&mut editor, &ctx, "Options");
    click(&mut editor, &ctx, "Grid Settings...");
    click(&mut editor, &ctx, "16");
    click(&mut editor, &ctx, "45");
    click(&mut editor, &ctx, "Snap rotations");
    click(&mut editor, &ctx, "OK");
    let grid = &editor.document().settings().grid;
    assert_eq!((grid.size, grid.rotation_snap), (16, 45.0));
    assert!(!grid.snap_rotation && !grid.snap);
}
