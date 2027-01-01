use brush::extras::{brush_flags, face_flags};
use edit::{Adjustment, Command, Definitions, Document, FaceRef, How};
use egui::{Event, Key, Modifiers, PointerButton};

use super::Editor;
use super::attributes::{Dialog, Scaling};
use super::drag_tests::{key, last_box};
use super::file::Asking;
use super::file_tests::double_click_at;
use super::select_tests::{TOP, in_3d, in_top, selecting};
use super::tests::{click, frame, press, two_boxes};
use crate::view::Flat;

/// The selected brush's flags.
fn flags(editor: &Editor) -> u32 {
    let selection = editor.document().selection();
    let id = selection
        .brushes
        .iter()
        .next()
        .expect("a brush is selected");
    editor
        .document()
        .content()
        .brush(*id)
        .expect("it exists")
        .flags
}

/// The face flags of the selected brush's face `face`.
fn face_flags_of(editor: &Editor, face: usize) -> u32 {
    let selection = editor.document().selection();
    let id = selection
        .brushes
        .iter()
        .next()
        .expect("a brush is selected");
    let brush = editor.document().content().brush(*id).expect("it exists");
    brush.faces[face].extras.as_ref().map_or(0, |e| e.flags)
}

/// Opens `item` in the Brush menu.
fn brush_menu(editor: &mut Editor, ctx: &egui::Context, item: &str) {
    click(editor, ctx, "Brush");
    click(editor, ctx, item);
}

#[test]
fn brush_attributes_set_the_type_in_one_undo_step() {
    let (mut editor, ctx) = selecting(two_boxes());
    brush_menu(&mut editor, &ctx, "Brush Attributes...");
    assert!(matches!(
        editor.asking,
        Some(Asking::Attributes(Dialog::Brush(_)))
    ));
    click(&mut editor, &ctx, "Clip");
    click(&mut editor, &ctx, "Detail");
    click(&mut editor, &ctx, "OK");
    assert!(editor.asking.is_none());
    assert_eq!(flags(&editor), brush_flags::CLIP | brush_flags::DETAIL);
    key(&mut editor, &ctx, Key::Z, Modifiers::COMMAND);
    assert_eq!(flags(&editor), brush_flags::SOLID);
}

#[test]
fn cancel_escape_and_an_unchanged_ok_change_nothing() {
    let (mut editor, ctx) = selecting(two_boxes());
    let revision = editor.document().revision();
    brush_menu(&mut editor, &ctx, "Brush Attributes...");
    click(&mut editor, &ctx, "Clip");
    click(&mut editor, &ctx, "Cancel");
    brush_menu(&mut editor, &ctx, "Face Attributes...");
    click(&mut editor, &ctx, "Full Bright");
    key(&mut editor, &ctx, Key::Escape, Modifiers::NONE);
    assert!(editor.asking.is_none());
    brush_menu(&mut editor, &ctx, "Brush Attributes...");
    click(&mut editor, &ctx, "OK");
    assert_eq!(editor.document().revision(), revision);
    assert_eq!(flags(&editor), brush_flags::SOLID);
}

#[test]
fn with_nothing_selected_the_dialogs_say_so_in_the_status_bar() {
    let mut document = two_boxes();
    document.apply(Command::DeselectAll).expect("deselected");
    let (mut editor, ctx) = selecting(document);
    brush_menu(&mut editor, &ctx, "Brush Attributes...");
    assert!(editor.asking.is_none());
    assert!(editor.status().contains("select a brush first"));
    brush_menu(&mut editor, &ctx, "Face Attributes...");
    assert!(editor.status().contains("select a brush or face first"));
}

#[test]
fn face_attributes_set_flags_on_the_selected_faces_only() {
    let mut document = two_boxes();
    let (_, last) = document.content().brushes().last().expect("a brush");
    let id = last.id;
    let face = FaceRef { brush: id, face: 0 };
    let adjust = Command::SetAdjustment(Adjustment::Faces);
    document.apply(adjust).expect("faces");
    let pick = Command::SelectFaces {
        faces: vec![face],
        how: How::Replace,
    };
    document.apply(pick).expect("a face");
    let (mut editor, ctx) = selecting(document);
    brush_menu(&mut editor, &ctx, "Face Attributes...");
    click(&mut editor, &ctx, "Full Bright");
    click(&mut editor, &ctx, "OK");
    let brush = editor.document().content().brush(id).expect("a brush");
    let bright = |f: usize| brush.faces[f].extras.as_ref().map_or(0, |e| e.flags);
    assert_eq!(bright(0) & face_flags::FULL_BRIGHT, face_flags::FULL_BRIGHT);
    assert_eq!(bright(1) & face_flags::FULL_BRIGHT, 0);
    click(&mut editor, &ctx, "Brush");
    let shown = frame(&mut editor, &ctx, Vec::new());
    assert!(shown.iter().any(|(text, _)| text == "Reset Face"));
}

#[test]
fn defaults_clear_the_flags_of_every_face() {
    let (mut editor, ctx) = selecting(two_boxes());
    brush_menu(&mut editor, &ctx, "Face Attributes...");
    click(&mut editor, &ctx, "Mirror");
    click(&mut editor, &ctx, "OK");
    assert_ne!(face_flags_of(&editor, 2) & face_flags::MIRROR, 0);
    brush_menu(&mut editor, &ctx, "Face Attributes...");
    click(&mut editor, &ctx, "Flip Horizontal");
    click(&mut editor, &ctx, "Defaults");
    click(&mut editor, &ctx, "OK");
    assert_eq!(face_flags_of(&editor, 2) & face_flags::MIRROR, 0);
}

#[test]
fn texture_scale_and_scale_world_send_their_number() {
    let (mut editor, ctx) = selecting(two_boxes());
    brush_menu(&mut editor, &ctx, "Texture Scale...");
    let Some(Asking::Attributes(Dialog::Scale(Scaling::Texture, scale))) = &mut editor.asking
    else {
        panic!("Texture Scale asks: {:?}", editor.asking);
    };
    *scale *= 2.0;
    let doubled = *scale;
    click(&mut editor, &ctx, "OK");
    let (_, last) = editor
        .document()
        .content()
        .brushes()
        .last()
        .expect("a brush");
    for face in &last.faces {
        assert_eq!(face.map.scale, [doubled; 2]);
    }
    brush_menu(&mut editor, &ctx, "Scale World...");
    let Some(Asking::Attributes(Dialog::Scale(Scaling::World, factor))) = &mut editor.asking else {
        panic!("Scale World asks: {:?}", editor.asking);
    };
    *factor = 2.0;
    click(&mut editor, &ctx, "OK");
    assert_eq!(last_box(&editor), ([400.0; 3], [528.0; 3]));
}

#[test]
fn reset_brush_restores_the_mapping() {
    let (mut editor, ctx) = selecting(two_boxes());
    editor.asking = Some(Asking::Attributes(Dialog::Scale(Scaling::Texture, 3.0)));
    frame(&mut editor, &ctx, Vec::new());
    click(&mut editor, &ctx, "OK");
    brush_menu(&mut editor, &ctx, "Reset Brush");
    let draw_scale = editor.document().content().info.draw_scale;
    let (_, last) = editor
        .document()
        .content()
        .brushes()
        .last()
        .expect("a brush");
    for face in &last.faces {
        assert_eq!(face.map.scale, [draw_scale; 2]);
    }
}

#[test]
fn a_double_click_on_a_brush_opens_its_attributes() {
    let (mut editor, ctx) = selecting(two_boxes());
    let at = in_top(&editor, [32.0, 32.0]);
    double_click_at(&mut editor, &ctx, at, PointerButton::Primary);
    let Some(Asking::Attributes(Dialog::Brush(form))) = &editor.asking else {
        panic!("Brush Attributes opens: {:?}", editor.asking);
    };
    assert_eq!(form.count, 1);
    let document: &Document = editor.document();
    let (_, first) = document.content().brushes().next().expect("a brush");
    assert!(document.selection().brushes.contains(&first.id));
}

/// Sends `events` in a frame of their own, then lets the editor settle.
fn send(editor: &mut Editor, ctx: &egui::Context, events: Vec<Event>) {
    frame(editor, ctx, events);
    frame(editor, ctx, Vec::new());
}

#[test]
fn the_dialogs_work_from_the_keyboard_alone() {
    let (mut editor, ctx) = selecting(two_boxes());
    brush_menu(&mut editor, &ctx, "Brush Attributes...");
    for _ in 0..2 {
        send(&mut editor, &ctx, vec![press(Key::Tab, Modifiers::NONE)]);
    }
    send(&mut editor, &ctx, vec![press(Key::Space, Modifiers::NONE)]);
    send(&mut editor, &ctx, vec![press(Key::Enter, Modifiers::NONE)]);
    assert!(editor.asking.is_none(), "Enter is OK");
    assert_eq!(
        flags(&editor),
        brush_flags::CLIP,
        "the second Tab reaches Clip"
    );
    brush_menu(&mut editor, &ctx, "Face Attributes...");
    send(&mut editor, &ctx, vec![press(Key::A, Modifiers::COMMAND)]);
    send(&mut editor, &ctx, vec![Event::Text("8".to_owned())]);
    send(&mut editor, &ctx, vec![press(Key::Enter, Modifiers::NONE)]);
    assert!(editor.asking.is_none(), "Enter is OK");
    let (_, last) = editor
        .document()
        .content()
        .brushes()
        .last()
        .expect("a brush");
    assert_eq!(last.faces[0].map.shift[0], 8.0, "typed into the offset");
    assert_eq!(
        editor.document().selection().brushes.len(),
        1,
        "Ctrl+A stayed in the field"
    );
    send(&mut editor, &ctx, vec![press(Key::Z, Modifiers::COMMAND)]);
    let (_, last) = editor
        .document()
        .content()
        .brushes()
        .last()
        .expect("a brush");
    assert_eq!(
        last.faces[0].map.shift[0], 0.0,
        "the editor's keys work again"
    );
}

#[test]
fn a_double_click_on_a_face_opens_its_attributes() {
    let (mut editor, ctx) = selecting(two_boxes());
    key(&mut editor, &ctx, Key::PageDown, Modifiers::NONE);
    let at = in_3d(&editor, [232.0; 3]);
    double_click_at(&mut editor, &ctx, at, PointerButton::Primary);
    let Some(Asking::Attributes(Dialog::Face(form))) = &editor.asking else {
        panic!("Face Attributes opens: {:?}", editor.asking);
    };
    assert_eq!(form.count, 1);
}

#[test]
fn a_double_click_on_nothing_opens_nothing() {
    let (mut editor, ctx) = selecting(two_boxes());
    let at = in_top(&editor, [132.0, 132.0]);
    assert!(editor.pane_rects()[TOP].contains(at), "between the boxes");
    double_click_at(&mut editor, &ctx, at, PointerButton::Primary);
    assert!(editor.asking.is_none());
    key(&mut editor, &ctx, Key::PageDown, Modifiers::NONE);
    double_click_at(&mut editor, &ctx, at, PointerButton::Primary);
    assert!(editor.asking.is_none());
}

#[test]
fn brush_attributes_tick_the_content_names() {
    let mut document = two_boxes();
    let text = r#"{"format": "exodus3d entity definitions", "version": 1,
        "contents": [{"name": "Water", "bit": 65536}], "classes": []}"#;
    document.set_definitions(Definitions::read(text).expect("read"));
    let (mut editor, ctx) = selecting(document);
    brush_menu(&mut editor, &ctx, "Brush Attributes...");
    click(&mut editor, &ctx, "Water");
    click(&mut editor, &ctx, "OK");
    assert_eq!(flags(&editor), brush_flags::SOLID | 1 << 16);
}

#[test]
fn show_brush_centres_the_views_on_the_selection() {
    let (mut editor, ctx) = selecting(two_boxes());
    brush_menu(&mut editor, &ctx, "Show Brush");
    assert_eq!(editor.flat_view(Flat::Top).centre, [232.0, 232.0]);
}
