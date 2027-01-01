use super::{ENTITY, PREVIEW, SELECTED, Scene, flat, wireframe};
use crate::gesture::Preview;
use crate::outlines::{Outlines, outline};
use crate::view::{Camera, Flat, FlatView};
use edit::{Brush, BrushId, Command, Document, FaceRef, How};
use egui::{Color32, Rect, Shape, pos2};

/// What a pane draws, as each line's colour.
fn lines(draw: impl Fn(&egui::Painter)) -> Vec<Color32> {
    let ctx = egui::Context::default();
    let input = egui::RawInput::default();
    let mut output = ctx.run_ui(input, |ui| {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 200.0));
        draw(&ui.painter_at(rect));
    });
    let colors = std::mem::take(&mut output.shapes)
        .into_iter()
        .filter_map(|clipped| match clipped.shape {
            Shape::LineSegment { stroke, .. } => Some(stroke.color),
            _ => None,
        })
        .collect();
    output.drop_without_applying_deltas();
    colors
}

fn count(colors: &[Color32], color: Color32) -> usize {
    colors.iter().filter(|&&c| c == color).count()
}

/// Two boxes, the first selected, and an entity between them that is
/// not.
fn level() -> (Document, Outlines) {
    let mut document = Document::new();
    let add = |d: &mut Document, min, max| d.apply(Command::AddBox { min, max }).map(|_| ());
    add(&mut document, [0.0; 3], [64.0; 3]).expect("added");
    add(&mut document, [128.0; 3], [192.0; 3]).expect("added");
    let entity = Command::AddEntity {
        class: "light".to_owned(),
        at: [96.0; 3],
    };
    document.apply(entity).expect("placed");
    let (_, first) = document.content().brushes().next().expect("a brush");
    let select = Command::Select {
        brushes: vec![first.id],
        entities: Vec::new(),
        how: How::Replace,
    };
    document.apply(select).expect("selected");
    let mut outlines = Outlines::default();
    outlines.update(document.content());
    (document, outlines)
}

fn top() -> FlatView {
    FlatView {
        centre: [96.0, 96.0],
        zoom: 1.0,
    }
}

#[test]
fn a_flat_view_draws_a_grid_each_brush_in_its_colour_and_entities() {
    let (document, outlines) = level();
    let scene = Scene {
        document: &document,
        outlines: &outlines,
        preview: None,
    };
    let colors = lines(|p| flat(p, Flat::Top, &top(), 16, &scene));
    assert_eq!(count(&colors, SELECTED), 12, "12 edges per box");
    assert_eq!(count(&colors, Color32::WHITE), 12);
    assert_eq!(count(&colors, ENTITY), 4, "a square");
    assert!(colors.len() > 28, "and grid lines");
}

#[test]
fn selected_faces_are_drawn_over_their_brush() {
    let (mut document, _) = level();
    let (_, first) = document.content().brushes().next().expect("a brush");
    let face = FaceRef {
        brush: first.id,
        face: 0,
    };
    let select = Command::SelectFaces {
        faces: vec![face],
        how: How::Replace,
    };
    document.apply(select).expect("selected");
    let mut outlines = Outlines::default();
    outlines.update(document.content());
    let scene = Scene {
        document: &document,
        outlines: &outlines,
        preview: None,
    };
    let colors = lines(|p| flat(p, Flat::Front, &top(), 16, &scene));
    assert_eq!(count(&colors, SELECTED), 4, "one square face");
    assert_eq!(count(&colors, Color32::WHITE), 24, "both boxes");
}

#[test]
fn a_brush_in_a_missing_group_is_white_and_one_without_faces_has_no_edges() {
    let document = Document::new();
    let outlines = Outlines::default();
    let scene = Scene {
        document: &document,
        outlines: &outlines,
        preview: None,
    };
    let brush = Brush {
        id: BrushId(1),
        faces: Vec::new(),
        name: String::new(),
        flags: 0,
        group: 99,
        hull_size: 1.0,
        source: None,
    };
    assert_eq!(scene.group_color(&brush), Color32::WHITE);
    assert!(outline(&brush).edges.is_empty());
}

#[test]
fn the_wireframe_draws_what_lies_in_front_of_the_camera() {
    let (document, outlines) = level();
    let scene = Scene {
        document: &document,
        outlines: &outlines,
        preview: None,
    };
    let mut camera = Camera::default();
    camera.frame([0.0; 3], [192.0; 3]);
    let colors = lines(|p| wireframe(p, &camera, &scene, false));
    assert_eq!(colors.len(), 27, "two boxes and a cross");
    assert_eq!(count(&colors, ENTITY), 3);
    let selected = lines(|p| wireframe(p, &camera, &scene, true));
    assert_eq!(selected, vec![SELECTED; 12], "only the selection");
    camera.yaw += std::f64::consts::PI;
    assert!(lines(|p| wireframe(p, &camera, &scene, false)).is_empty());
}

#[test]
fn a_dragged_selection_is_drawn_where_it_will_go_as_well() {
    let (mut document, _) = level();
    let light = document.content().entities.last().expect("the light").id;
    let both = Command::Select {
        brushes: Vec::new(),
        entities: vec![light],
        how: How::Add,
    };
    document.apply(both).expect("selected");
    let mut outlines = Outlines::default();
    outlines.update(document.content());
    let scene = Scene {
        document: &document,
        outlines: &outlines,
        preview: Some(Preview::Shift([8.0, 0.0, 0.0])),
    };
    let colors = lines(|p| flat(p, Flat::Top, &top(), 16, &scene));
    assert_eq!(
        count(&colors, PREVIEW),
        12 + 4,
        "the box and the light's square"
    );
    assert_eq!(count(&colors, SELECTED), 12 + 4, "and where they are now");
}
