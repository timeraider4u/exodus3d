use super::Editor;
use super::file_tests::CLICK_GAP_FRAMES;
use super::tests::{button, click, frame, frame_holding, press, two_boxes};
use crate::mode::Mode;
use crate::view::Flat;
use edit::{Adjustment, BrushId, Command, Document};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};

/// The steps a test drag moves in, one frame each.
const DRAG_STEPS: usize = 4;
/// The Top view's pane in a new window.
pub(super) const TOP: usize = 0;
/// The 3D view's pane in a new window.
const WIREFRAME: usize = 1;

/// A window in Selection mode on `document`, laid out and framed.
pub(super) fn selecting(document: Document) -> (Editor, egui::Context) {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(document);
    frame(&mut editor, &ctx, vec![press(Key::A, Modifiers::NONE)]);
    frame(&mut editor, &ctx, Vec::new());
    assert_eq!(editor.mode(), Mode::Selection);
    (editor, ctx)
}

/// Where `point` is drawn in the Top view.
pub(super) fn in_top(editor: &Editor, point: [f64; 2]) -> Pos2 {
    editor
        .flat_view(Flat::Top)
        .to_screen(editor.pane_rects()[TOP], point)
}

/// Where `point` is drawn in the 3D view.
pub(super) fn in_3d(editor: &Editor, point: [f64; 3]) -> Pos2 {
    let rect = editor.pane_rects()[WIREFRAME];
    let (at, _) = editor
        .camera()
        .project_segment(rect, point, point)
        .expect("in front of the camera");
    at
}

pub(super) fn click_at(editor: &mut Editor, ctx: &egui::Context, at: Pos2, modifiers: Modifiers) {
    let primary = PointerButton::Primary;
    let down = vec![Event::PointerMoved(at), button(at, primary, true)];
    frame_holding(editor, ctx, down, modifiers);
    frame_holding(editor, ctx, vec![button(at, primary, false)], modifiers);
    frame(editor, ctx, Vec::new());
}

fn drag_between(editor: &mut Editor, ctx: &egui::Context, from: Pos2, to: Pos2) {
    let primary = PointerButton::Primary;
    frame(
        editor,
        ctx,
        vec![Event::PointerMoved(from), button(from, primary, true)],
    );
    for step in 1..=DRAG_STEPS {
        let at = from + (to - from) * (step as f32 / DRAG_STEPS as f32);
        frame(editor, ctx, vec![Event::PointerMoved(at)]);
        assert!(editor.rectangle.is_some(), "the rectangle is drawn");
    }
    frame(editor, ctx, vec![button(to, primary, false)]);
    frame(editor, ctx, Vec::new());
    assert!(editor.rectangle.is_none());
}

fn selected(editor: &Editor) -> Vec<BrushId> {
    editor
        .document()
        .selection()
        .brushes
        .iter()
        .copied()
        .collect()
}

fn ids(editor: &Editor) -> [BrushId; 2] {
    let mut brushes = editor.document().content().brushes().map(|(_, b)| b.id);
    [(); 2].map(|()| brushes.next().expect("two boxes"))
}

#[test]
fn a_click_in_a_flat_view_selects_and_ctrl_adds_or_takes_away() {
    let (mut editor, ctx) = selecting(two_boxes());
    let [first, second] = ids(&editor);
    let steps = editor.document().undo_label().map(str::to_owned);
    let first_at = in_top(&editor, [32.0, 32.0]);
    let second_at = in_top(&editor, [232.0, 232.0]);
    click_at(&mut editor, &ctx, first_at, Modifiers::NONE);
    assert_eq!(selected(&editor), [first]);
    click_at(&mut editor, &ctx, second_at, Modifiers::COMMAND);
    assert_eq!(selected(&editor), [first, second]);
    click_at(&mut editor, &ctx, first_at, Modifiers::COMMAND);
    assert_eq!(selected(&editor), [second]);
    let empty = in_top(&editor, [132.0, -100.0]);
    click_at(&mut editor, &ctx, empty, Modifiers::COMMAND);
    assert_eq!(selected(&editor), [second], "Ctrl keeps the selection");
    click_at(&mut editor, &ctx, empty, Modifiers::NONE);
    assert!(selected(&editor).is_empty(), "nothing there: deselected");
    let after = editor.document().undo_label().map(str::to_owned);
    assert_eq!(after, steps, "selecting is no undo step");
}

#[test]
fn a_rectangle_in_a_flat_view_selects_what_lies_inside() {
    let (mut editor, ctx) = selecting(two_boxes());
    let [first, second] = ids(&editor);
    let from = in_top(&editor, [-10.0, -10.0]);
    let to = in_top(&editor, [100.0, 100.0]);
    drag_between(&mut editor, &ctx, from, to);
    assert_eq!(selected(&editor), [first]);
    let to = in_top(&editor, [300.0, 300.0]);
    drag_between(&mut editor, &ctx, from, to);
    assert_eq!(selected(&editor), [first, second]);
}

/// Waits long enough that the next click does not make a double click
/// with the last one.
fn gap(editor: &mut Editor, ctx: &egui::Context) {
    for _ in 0..CLICK_GAP_FRAMES {
        frame(editor, ctx, Vec::new());
    }
}

#[test]
fn a_click_in_the_3d_view_picks_a_brush_a_face_or_a_texture() {
    let mut document = Document::new();
    for (texture, min, max) in [
        ("stone", [0.0; 3], [64.0; 3]),
        ("wood", [200.0; 3], [264.0; 3]),
    ] {
        let name = texture.to_owned();
        document.apply(Command::SetTexture { name }).expect("set");
        document.apply(Command::AddBox { min, max }).expect("added");
    }
    let (mut editor, ctx) = selecting(document);
    let [first, _] = ids(&editor);
    let at = in_3d(&editor, [32.0; 3]);
    click_at(&mut editor, &ctx, at, Modifiers::NONE);
    assert_eq!(selected(&editor), [first]);
    frame(
        &mut editor,
        &ctx,
        vec![press(Key::PageDown, Modifiers::NONE)],
    );
    assert_eq!(editor.document().settings().adjustment, Adjustment::Faces);
    gap(&mut editor, &ctx);
    click_at(&mut editor, &ctx, at, Modifiers::NONE);
    let faces = &editor.document().selection().faces;
    assert!(faces.len() == 1 && faces.iter().all(|f| f.brush == first));
    assert_eq!(editor.document().settings().texture, "wood");
    gap(&mut editor, &ctx);
    click_at(&mut editor, &ctx, at, Modifiers::SHIFT);
    assert_eq!(editor.document().settings().texture, "stone", "eyedropper");
}

#[test]
fn keys_select_delete_and_undo() {
    let (mut editor, ctx) = selecting(two_boxes());
    let [first, second] = ids(&editor);
    let key = |editor: &mut Editor, key, modifiers| {
        frame(editor, &ctx, vec![press(key, modifiers)]);
    };
    key(&mut editor, Key::A, Modifiers::COMMAND);
    assert_eq!(selected(&editor), [first, second]);
    assert_eq!(editor.mode(), Mode::Selection, "Ctrl+A is not A");
    key(&mut editor, Key::D, Modifiers::COMMAND);
    assert!(selected(&editor).is_empty());
    key(&mut editor, Key::ArrowRight, Modifiers::NONE);
    assert_eq!(selected(&editor), [first]);
    key(&mut editor, Key::N, Modifiers::NONE);
    assert_eq!(ids(&editor), [second, first], "made newest");
    key(&mut editor, Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(selected(&editor), [second]);
    key(&mut editor, Key::Delete, Modifiers::NONE);
    assert_eq!(editor.document().content().brushes().count(), 1);
    key(&mut editor, Key::Z, Modifiers::COMMAND);
    assert_eq!(editor.document().content().brushes().count(), 2);
    key(&mut editor, Key::Y, Modifiers::COMMAND);
    assert_eq!(editor.document().content().brushes().count(), 1);
    key(&mut editor, Key::D, Modifiers::COMMAND);
    let texts = frame(&mut editor, &ctx, vec![press(Key::Delete, Modifiers::NONE)]);
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains(", nothing suitable is selected")),
        "the refusal shows in the status bar"
    );
}

#[test]
fn the_edit_menu_selects_undoes_and_switches_adjustment() {
    let (mut editor, ctx) = selecting(two_boxes());
    click(&mut editor, &ctx, "Edit");
    click(&mut editor, &ctx, "Deselect All (Ctrl+D)");
    assert!(selected(&editor).is_empty());
    click(&mut editor, &ctx, "Edit");
    click(&mut editor, &ctx, "Select All (Ctrl+A)");
    assert_eq!(selected(&editor).len(), 2);
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(texts.iter().any(|(t, _)| t.contains(", 2 selected")));
    click(&mut editor, &ctx, "Edit");
    click(&mut editor, &ctx, "Delete (Delete)");
    assert_eq!(editor.document().content().brushes().count(), 0);
    click(&mut editor, &ctx, "Edit");
    let undo = frame(&mut editor, &ctx, Vec::new())
        .into_iter()
        .find(|(t, _)| t.starts_with("Undo ") && t != "Undo (Ctrl+Z)")
        .expect("Undo names the step")
        .0;
    click(&mut editor, &ctx, &undo);
    assert_eq!(editor.document().content().brushes().count(), 2);
    click(&mut editor, &ctx, "Edit");
    click(&mut editor, &ctx, "Face Adjustment (Page Down)");
    assert_eq!(editor.document().settings().adjustment, Adjustment::Faces);
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(texts.iter().any(|(t, _)| t.contains("face adjustment")));
    click(&mut editor, &ctx, "Edit");
    click(&mut editor, &ctx, "Brush Adjustment");
    assert_eq!(editor.document().settings().adjustment, Adjustment::Brushes);
}

#[test]
fn ctrl_r_centres_on_a_selected_entity() {
    let mut document = two_boxes();
    let light = Command::AddEntity {
        class: "light".to_owned(),
        at: [500.0, -40.0, 8.0],
    };
    document.apply(light).expect("placed");
    let (mut editor, ctx) = selecting(document);
    frame(&mut editor, &ctx, vec![press(Key::R, Modifiers::COMMAND)]);
    assert_eq!(editor.flat_view(Flat::Top).centre, [500.0, -40.0]);
}

#[test]
fn a_click_picks_an_entity_in_either_view_and_nothing_deselects() {
    let mut document = two_boxes();
    let light = Command::AddEntity {
        class: "light".to_owned(),
        at: [132.0, 132.0, 132.0],
    };
    document.apply(light).expect("placed");
    let (mut editor, ctx) = selecting(document);
    let entity = *editor
        .document()
        .selection()
        .entities
        .first()
        .expect("the new light is selected");
    frame(&mut editor, &ctx, vec![press(Key::D, Modifiers::COMMAND)]);
    let at = in_top(&editor, [132.0, 132.0]);
    click_at(&mut editor, &ctx, at, Modifiers::NONE);
    assert!(editor.document().selection().entities.contains(&entity));
    frame(&mut editor, &ctx, vec![press(Key::D, Modifiers::COMMAND)]);
    let at = in_3d(&editor, [132.0; 3]);
    click_at(&mut editor, &ctx, at, Modifiers::NONE);
    assert!(editor.document().selection().entities.contains(&entity));
    let sky = editor.pane_rects()[WIREFRAME].left_top() + egui::vec2(2.0, 2.0);
    click_at(&mut editor, &ctx, sky, Modifiers::NONE);
    assert!(editor.document().selection().is_empty(), "nothing hit");
}
