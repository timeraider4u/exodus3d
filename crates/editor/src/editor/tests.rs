use super::Editor;
use crate::mode::Mode;
use crate::panes::{PANE_COUNT, Pane};
use crate::tabs::Tab;
use crate::view::Flat;
use edit::{Command, Document, How};
use egui::epaint::Shape;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2, pos2, vec2};

/// Frames a menu may take to open or close after a click.
const SETTLE: usize = 3;
/// The steps a test drag moves in, one frame each.
const DRAG_STEPS: usize = 4;

/// Runs one frame of the editor's interface with `events`, and returns
/// each text it drew with where it stands.
pub(super) fn frame(
    editor: &mut Editor,
    ctx: &egui::Context,
    events: Vec<Event>,
) -> Vec<(String, Rect)> {
    frame_holding(editor, ctx, events, Modifiers::NONE)
}

/// [`frame`] with `modifiers` held.
pub(super) fn frame_holding(
    editor: &mut Editor,
    ctx: &egui::Context,
    events: Vec<Event>,
    modifiers: Modifiers,
) -> Vec<(String, Rect)> {
    let mut events = events;
    events.insert(0, Event::ModifiersChanged(modifiers));
    let input = RawInput {
        screen_rect: Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0))),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| editor.ui(ui));
    let mut texts = Vec::new();
    for clipped in std::mem::take(&mut output.shapes) {
        texts_in(&clipped.shape, &mut texts);
    }
    output.drop_without_applying_deltas();
    texts
}

fn texts_in(shape: &Shape, texts: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Text(text) => {
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            texts.push((text.galley.text().to_owned(), rect));
        }
        Shape::Vec(shapes) => shapes.iter().for_each(|s| texts_in(s, texts)),
        _ => {}
    }
}

pub(super) fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Clicks the text `label` where the editor last drew it.
pub(super) fn click(editor: &mut Editor, ctx: &egui::Context, label: &str) {
    let texts = frame(editor, ctx, Vec::new());
    let (_, rect) = texts
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("'{label}' is shown"));
    let at = rect.center();
    let primary = PointerButton::Primary;
    frame(
        editor,
        ctx,
        vec![Event::PointerMoved(at), button(at, primary, true)],
    );
    frame(editor, ctx, vec![button(at, primary, false)]);
    for _ in 0..SETTLE {
        frame(editor, ctx, Vec::new());
    }
}

/// Drags from the centre of `pane` by `by` points with `buttons` held.
fn drag(
    editor: &mut Editor,
    ctx: &egui::Context,
    pane: usize,
    by: Vec2,
    buttons: &[PointerButton],
) {
    frame(editor, ctx, Vec::new());
    let mut at = editor.pane_rects()[pane].center();
    let mut events = vec![Event::PointerMoved(at)];
    events.extend(buttons.iter().map(|&b| button(at, b, true)));
    frame(editor, ctx, events);
    for _ in 0..DRAG_STEPS {
        at += by / DRAG_STEPS as f32;
        frame(editor, ctx, vec![Event::PointerMoved(at)]);
    }
    let release = buttons.iter().map(|&b| button(at, b, false)).collect();
    frame(editor, ctx, release);
}

fn key(key: Key, modifiers: Modifiers, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

pub(super) fn press(key_: Key, modifiers: Modifiers) -> Event {
    key(key_, modifiers, true)
}

/// A level with one box from 0 to 64 and one from 200 to 264, the second
/// selected.
pub(super) fn two_boxes() -> Document {
    let mut document = Document::new();
    for (min, max) in [([0.0; 3], [64.0; 3]), ([200.0; 3], [264.0; 3])] {
        document.apply(Command::AddBox { min, max }).expect("added");
    }
    let (_, last) = document.content().brushes().last().expect("a brush");
    let select = Command::Select {
        brushes: vec![last.id],
        entities: Vec::new(),
        how: How::Replace,
    };
    document.apply(select).expect("selected");
    document
}

#[test]
fn a_new_window_shows_an_untitled_level_in_four_panes() {
    let editor = Editor::new();
    assert_eq!(editor.title(), "Untitled - exodus3d editor");
    assert_eq!(editor.current(), 0);
    assert_eq!(editor.mode(), Mode::Camera);
    let panes = editor.panes();
    assert_eq!(panes.len(), PANE_COUNT);
    assert!(panes.contains(&Pane::Wireframe));
}

#[test]
fn f6_and_shift_f6_move_between_panes() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    frame(&mut editor, &ctx, vec![press(Key::F6, Modifiers::NONE)]);
    assert_eq!(editor.current(), 1);
    let back = press(Key::F6, Modifiers::SHIFT);
    frame(&mut editor, &ctx, vec![back.clone(), back]);
    assert_eq!(editor.current(), PANE_COUNT - 1);
}

#[test]
fn the_panes_fill_the_space_under_the_bars() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    frame(&mut editor, &ctx, Vec::new());
    let rects = editor.pane_rects();
    assert!(rects.iter().all(|r| r.width() > 0.0 && r.height() > 0.0));
    assert!(rects[0].min.y > 0.0, "the menu is above the panes");
    let tabs = editor.tab_rects();
    assert!(
        tabs.iter()
            .all(|t| t.min.x > rects[1].max.x && t.max.x <= 800.0)
    );
}

#[test]
fn the_command_panel_opens_the_tab_clicked() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    let texts = frame(&mut editor, &ctx, Vec::new());
    for tab in Tab::ALL {
        assert!(
            texts.iter().any(|(t, _)| t == tab.label()),
            "{tab:?} is shown"
        );
    }
    assert_eq!(editor.tab(), Tab::Template);
    click(&mut editor, &ctx, Tab::Console.label());
    assert_eq!(editor.tab(), Tab::Console);
    assert!(!editor.document().is_modified(), "only the panel changed");
}

#[test]
fn the_view_menu_sets_the_current_pane_and_moves_between_panes() {
    let ctx = egui::Context::default();
    let mut editor = Editor::default();
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, Pane::Textured.label());
    assert_eq!(editor.panes()[0], Pane::Textured);
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, "Next pane (F6)");
    assert_eq!(editor.current(), 1);
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, "Previous pane (Shift+F6)");
    assert_eq!(editor.current(), 0);
    assert!(!editor.document().is_modified(), "only the view changed");
}

#[test]
fn file_exit_closes_the_editor() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    click(&mut editor, &ctx, "File");
    assert!(!editor.wants_exit());
    click(&mut editor, &ctx, "Exit");
    assert!(editor.wants_exit());
}

#[test]
fn keys_and_the_mode_bar_switch_modes() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    frame(&mut editor, &ctx, vec![press(Key::A, Modifiers::NONE)]);
    assert_eq!(editor.mode(), Mode::Selection);
    frame(&mut editor, &ctx, vec![press(Key::T, Modifiers::NONE)]);
    assert_eq!(editor.mode(), Mode::Template);
    click(&mut editor, &ctx, "Camera (C)");
    assert_eq!(editor.mode(), Mode::Camera);
}

#[test]
fn the_views_open_on_the_whole_level() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    frame(&mut editor, &ctx, Vec::new());
    assert_eq!(editor.flat_view(Flat::Top).centre, [132.0, 132.0]);
    assert_eq!(editor.flat_view(Flat::Side).centre, [132.0, 132.0]);
    let camera = editor.camera();
    let ahead = brush::geometry::sub([132.0; 3], camera.position);
    let along = brush::geometry::dot(ahead, camera.forward());
    assert!((along - brush::geometry::length(ahead)).abs() < 1e-6);
}

#[test]
fn a_left_drag_scrolls_a_flat_view_and_a_right_drag_zooms_it() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    drag(
        &mut editor,
        &ctx,
        0,
        vec2(40.0, 0.0),
        &[PointerButton::Primary],
    );
    let view = editor.flat_view(Flat::Top);
    assert!(view.centre[0] < 132.0 && (view.centre[1] - 132.0).abs() < 1e-9);
    drag(
        &mut editor,
        &ctx,
        0,
        vec2(0.0, -40.0),
        &[PointerButton::Secondary],
    );
    assert!(editor.flat_view(Flat::Top).zoom > view.zoom, "up zooms in");
}

#[test]
fn drags_move_the_camera_in_the_3d_view() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    let wireframe = 1;
    frame(&mut editor, &ctx, Vec::new());
    let start = editor.camera();
    drag(
        &mut editor,
        &ctx,
        wireframe,
        vec2(0.0, -40.0),
        &[PointerButton::Primary],
    );
    let walked = editor.camera();
    assert!(
        brush::geometry::dot(
            brush::geometry::sub(walked.position, start.position),
            start.forward()
        ) > 0.0
    );
    drag(
        &mut editor,
        &ctx,
        wireframe,
        vec2(40.0, 0.0),
        &[PointerButton::Secondary],
    );
    assert!((editor.camera().yaw - walked.yaw).abs() > 0.01, "it turned");
    let both = [PointerButton::Primary, PointerButton::Secondary];
    let turned = editor.camera();
    drag(&mut editor, &ctx, wireframe, vec2(0.0, -40.0), &both);
    assert!(
        editor.camera().position[2] > turned.position[2],
        "it slid up"
    );
    assert!((editor.camera().yaw - turned.yaw).abs() < 1e-12);
}

#[test]
fn outside_camera_mode_only_a_drag_with_space_held_moves_the_view() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    frame(&mut editor, &ctx, vec![press(Key::A, Modifiers::NONE)]);
    let start = editor.flat_view(Flat::Top);
    drag(
        &mut editor,
        &ctx,
        0,
        vec2(40.0, 0.0),
        &[PointerButton::Primary],
    );
    assert_eq!(editor.flat_view(Flat::Top), start);
    frame(&mut editor, &ctx, vec![press(Key::Space, Modifiers::NONE)]);
    drag(
        &mut editor,
        &ctx,
        0,
        vec2(40.0, 0.0),
        &[PointerButton::Primary],
    );
    frame(
        &mut editor,
        &ctx,
        vec![key(Key::Space, Modifiers::NONE, false)],
    );
    assert_ne!(editor.flat_view(Flat::Top), start);
}

#[test]
fn number_pad_keys_zoom_the_current_flat_view() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    frame(&mut editor, &ctx, Vec::new());
    let zoom = editor.flat_view(Flat::Top).zoom;
    frame(&mut editor, &ctx, vec![press(Key::Plus, Modifiers::NONE)]);
    assert!(editor.flat_view(Flat::Top).zoom > zoom);
    let minus = press(Key::Minus, Modifiers::NONE);
    frame(&mut editor, &ctx, vec![minus.clone(), minus]);
    assert!(editor.flat_view(Flat::Top).zoom < zoom);
}

#[test]
fn ctrl_r_centres_the_views_on_the_selection() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    assert_eq!(editor.title(), "Untitled* - exodus3d editor");
    frame(&mut editor, &ctx, Vec::new());
    let zoom = editor.flat_view(Flat::Front).zoom;
    frame(&mut editor, &ctx, vec![press(Key::R, Modifiers::COMMAND)]);
    let front = editor.flat_view(Flat::Front);
    assert_eq!((front.centre, front.zoom), ([232.0, 232.0], zoom));
    let camera = editor.camera();
    let ahead = brush::geometry::sub([232.0; 3], camera.position);
    let along = brush::geometry::dot(ahead, camera.forward());
    assert!((along - brush::geometry::length(ahead)).abs() < 1e-6);
}

#[test]
fn the_status_bar_shows_where_the_pointer_is_in_a_flat_view() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    // The bars take their height in the first frames.
    for _ in 0..SETTLE {
        frame(&mut editor, &ctx, Vec::new());
    }
    let at = editor.pane_rects()[0].center();
    frame(&mut editor, &ctx, vec![Event::PointerMoved(at)]);
    let texts = frame(&mut editor, &ctx, Vec::new());
    let status = "Top view, Camera mode, 1 selected, x 132, y 132";
    assert!(texts.iter().any(|(t, _)| t == status), "{texts:?}");
}

#[test]
fn the_view_menu_centres_on_the_selection_and_nothing_selected_moves_nothing() {
    let ctx = egui::Context::default();
    let mut editor = Editor::with_document(two_boxes());
    click(&mut editor, &ctx, "View");
    click(&mut editor, &ctx, "Centre on selection (Ctrl+R)");
    assert_eq!(editor.flat_view(Flat::Top).centre, [232.0, 232.0]);
    let mut empty = Editor::new();
    frame(&mut empty, &ctx, Vec::new());
    let (top, camera) = (empty.flat_view(Flat::Top), empty.camera());
    frame(&mut empty, &ctx, vec![press(Key::R, Modifiers::COMMAND)]);
    assert_eq!((empty.flat_view(Flat::Top), empty.camera()), (top, camera));
}
