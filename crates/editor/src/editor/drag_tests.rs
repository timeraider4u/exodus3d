use super::Editor;
use super::select_tests::{in_top, selecting};
use super::tests::{button, click, frame, frame_holding, press, two_boxes};
use crate::gesture::Preview;
use crate::mode::Tool;
use edit::{Command, Document};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};

/// The steps a test drag moves in, one frame each.
const DRAG_STEPS: usize = 4;

/// Drags from `from` to `to` with `pressed` held and `modifiers` down,
/// checking the preview on the way, and returns it as it was last drawn.
pub(super) fn drag(
    editor: &mut Editor,
    ctx: &egui::Context,
    (from, to): (Pos2, Pos2),
    pressed: PointerButton,
    modifiers: Modifiers,
) -> Option<Preview> {
    let down = vec![Event::PointerMoved(from), button(from, pressed, true)];
    frame_holding(editor, ctx, down, modifiers);
    for step in 1..=DRAG_STEPS {
        let at = from + (to - from) * (step as f32 / DRAG_STEPS as f32);
        frame_holding(editor, ctx, vec![Event::PointerMoved(at)], modifiers);
    }
    let preview = editor.drag_preview();
    frame_holding(editor, ctx, vec![button(to, pressed, false)], modifiers);
    frame(editor, ctx, Vec::new());
    assert!(editor.drag.is_none(), "the drag ended");
    preview
}

pub(super) fn key(editor: &mut Editor, ctx: &egui::Context, key: Key, modifiers: Modifiers) {
    frame(editor, ctx, vec![press(key, modifiers)]);
}

/// The box of the last brush, the one [`two_boxes`] selects.
pub(super) fn last_box(editor: &Editor) -> ([f64; 3], [f64; 3]) {
    let (_, brush) = editor.document().content().brushes().last().expect("a box");
    brush.bounds().expect("a solid")
}

fn brush_count(editor: &Editor) -> usize {
    editor.document().content().brushes().count()
}

#[test]
fn m_takes_up_and_puts_away_the_move_rotate_tool() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    assert_eq!(editor.tool(), Some(Tool::MoveRotate));
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(texts.iter().any(|(t, _)| t.contains(", Move/Rotate,")));
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    assert_eq!(editor.tool(), None);
    click(&mut editor, &ctx, "Move/Rotate (M)");
    assert_eq!(editor.tool(), Some(Tool::MoveRotate));
}

#[test]
fn a_left_drag_moves_the_selection_in_one_undo_step() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    let from = in_top(&editor, [232.0, 232.0]);
    let to = in_top(&editor, [272.0, 222.0]);
    let preview = drag(
        &mut editor,
        &ctx,
        (from, to),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    let Some(Preview::Shift(shift)) = preview else {
        panic!("a move is drawn: {preview:?}");
    };
    assert!((shift[0] - 40.0).abs() < 1.0 && shift[2] == 0.0);
    // Snapped to the 8-unit grid on release.
    assert_eq!(
        last_box(&editor),
        ([240.0, 192.0, 200.0], [304.0, 256.0, 264.0])
    );
    key(&mut editor, &ctx, Key::Z, Modifiers::COMMAND);
    assert_eq!(last_box(&editor), ([200.0; 3], [264.0; 3]));
}

#[test]
fn a_locked_axis_does_not_move_and_the_status_bar_says_so() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    key(&mut editor, &ctx, Key::Y, Modifiers::NONE);
    assert_eq!(
        editor.document().settings().grid.locked_axes,
        [false, true, false]
    );
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(texts.iter().any(|(t, _)| t.contains(", Y locked,")));
    let from = in_top(&editor, [232.0, 232.0]);
    let to = in_top(&editor, [272.0, 300.0]);
    drag(
        &mut editor,
        &ctx,
        (from, to),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert_eq!(
        last_box(&editor),
        ([240.0, 200.0, 200.0], [304.0, 264.0, 264.0])
    );
    key(&mut editor, &ctx, Key::Y, Modifiers::NONE);
    assert_eq!(editor.document().settings().grid.locked_axes, [false; 3]);
}

#[test]
fn a_right_drag_turns_the_selection_about_its_centre() {
    let mut document = Document::new();
    let add = Command::AddBox {
        min: [0.0; 3],
        max: [64.0, 32.0, 16.0],
    };
    document.apply(add).expect("added");
    let (mut editor, ctx) = selecting(document);
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    // From right of the centre to above it: a quarter turn
    // counter-clockwise, seen from above.
    let from = in_top(&editor, [64.0, 16.0]);
    let to = in_top(&editor, [32.0, 48.0]);
    let preview = drag(
        &mut editor,
        &ctx,
        (from, to),
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    let Some(Preview::Turn { degrees, .. }) = preview else {
        panic!("a turn is drawn: {preview:?}");
    };
    assert!((degrees - 90.0).abs() < 1e-9, "snapped to 15 degrees");
    assert_eq!(last_box(&editor), ([16.0, -16.0, 0.0], [48.0, 48.0, 16.0]));
}

#[test]
fn shift_drag_without_a_tool_copies_the_selection() {
    let (mut editor, ctx) = selecting(two_boxes());
    let from = in_top(&editor, [232.0, 232.0]);
    let to = in_top(&editor, [232.0, 312.0]);
    drag(
        &mut editor,
        &ctx,
        (from, to),
        PointerButton::Primary,
        Modifiers::SHIFT,
    );
    assert_eq!(brush_count(&editor), 3, "the original stays");
    let copy = editor.document().selection().brushes.first().copied();
    let (_, moved) = editor
        .document()
        .content()
        .brushes()
        .find(|(_, b)| Some(b.id) == copy)
        .expect("the copy is selected");
    assert_eq!(
        moved.bounds(),
        Some(([200.0, 280.0, 200.0], [264.0, 344.0, 264.0]))
    );
}

#[test]
fn cut_copy_paste_and_rotate_90_work_from_keys_and_menus() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::C, Modifiers::COMMAND);
    key(&mut editor, &ctx, Key::V, Modifiers::COMMAND);
    assert_eq!(brush_count(&editor), 3);
    key(&mut editor, &ctx, Key::X, Modifiers::COMMAND);
    assert_eq!(brush_count(&editor), 2);
    assert_eq!(
        editor.document().settings().grid.locked_axes,
        [false; 3],
        "Ctrl+X is not X"
    );
    click(&mut editor, &ctx, "Edit");
    click(&mut editor, &ctx, "Paste (Ctrl+V)");
    assert_eq!(brush_count(&editor), 3);
    let mut document = Document::new();
    let add = Command::AddBox {
        min: [0.0; 3],
        max: [64.0, 32.0, 16.0],
    };
    document.apply(add).expect("added");
    let (mut editor, ctx) = selecting(document);
    click(&mut editor, &ctx, "Brush");
    click(&mut editor, &ctx, "Rotate 90");
    assert_eq!(last_box(&editor), ([16.0, -16.0, 0.0], [48.0, 48.0, 16.0]));
}

/// A level with a spotlight at the origin, selected alone.
fn spotlight() -> (Editor, egui::Context) {
    let mut document = two_boxes();
    let light = Command::AddEntity {
        class: "spotlight".to_owned(),
        at: [0.0, 0.0, 300.0],
    };
    document.apply(light).expect("placed");
    let (mut editor, ctx) = selecting(document);
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    (editor, ctx)
}

fn field(editor: &Editor, key: &str) -> String {
    let entity = editor
        .document()
        .content()
        .entities
        .last()
        .expect("the light");
    entity.get(key).unwrap_or_default().to_owned()
}

#[test]
fn right_drags_set_one_entitys_angle_arc_and_radius() {
    let (mut editor, ctx) = spotlight();
    let right = in_top(&editor, [100.0, 0.0]);
    let up = in_top(&editor, [0.0, 100.0]);
    let preview = drag(
        &mut editor,
        &ctx,
        (right, up),
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    assert_eq!(preview, None, "the entity stays where it is");
    assert_eq!(field(&editor, "angles"), "0 0 90");
    drag(
        &mut editor,
        &ctx,
        (up, right),
        PointerButton::Secondary,
        Modifiers::SHIFT,
    );
    assert_eq!(field(&editor, "arc"), "0", "45 closed by 90 stops at 0");
    let far = in_top(&editor, [120.0, 160.0]);
    drag(
        &mut editor,
        &ctx,
        (right, far),
        PointerButton::Secondary,
        Modifiers::COMMAND,
    );
    assert_eq!(field(&editor, "DummyRadius"), "200");
}

#[test]
fn the_status_bar_shows_the_value_being_dragged_and_a_missing_field() {
    let (mut editor, ctx) = spotlight();
    let from = in_top(&editor, [100.0, 0.0]);
    let to = in_top(&editor, [0.0, 60.0]);
    let down = vec![
        Event::PointerMoved(from),
        button(from, PointerButton::Secondary, true),
    ];
    frame_holding(&mut editor, &ctx, down, Modifiers::COMMAND);
    for _ in 0..DRAG_STEPS {
        frame_holding(
            &mut editor,
            &ctx,
            vec![Event::PointerMoved(to)],
            Modifiers::COMMAND,
        );
    }
    let texts = frame_holding(&mut editor, &ctx, Vec::new(), Modifiers::COMMAND);
    assert!(
        texts.iter().any(|(t, _)| t.contains(", DummyRadius 60,")),
        "{texts:?}"
    );
    frame(
        &mut editor,
        &ctx,
        vec![button(to, PointerButton::Secondary, false)],
    );
    let mut document = two_boxes();
    let light = Command::AddEntity {
        class: "light".to_owned(),
        at: [0.0; 3],
    };
    document.apply(light).expect("placed");
    let (mut editor, ctx) = selecting(document);
    key(&mut editor, &ctx, Key::M, Modifiers::NONE);
    let at = in_top(&editor, [0.0; 2]);
    let to = in_top(&editor, [50.0, 50.0]);
    drag(
        &mut editor,
        &ctx,
        (at, to),
        PointerButton::Secondary,
        Modifiers::SHIFT,
    );
    let texts = frame(&mut editor, &ctx, Vec::new());
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains(", this entity has no arc"))
    );
    for (modifiers, name) in [(Modifiers::NONE, "angle"), (Modifiers::COMMAND, "radius")] {
        drag(
            &mut editor,
            &ctx,
            (at, to),
            PointerButton::Secondary,
            modifiers,
        );
        let texts = frame(&mut editor, &ctx, Vec::new());
        let note = format!(", this entity has no {name}");
        assert!(texts.iter().any(|(t, _)| t.contains(&note)), "{name}");
    }
}
