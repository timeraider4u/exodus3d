//! Selecting and picking (1.4).

use edit::{Adjustment, Command, Document, FaceRef, GroupChange, Hit, How};

use crate::common::{add_box, add_entity, ok, refused, select};

#[test]
fn clicks_replace_toggle_and_add() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let b = add_box(&mut doc, [32.0; 3], [48.0; 3]);
    select(&mut doc, &[a]);
    let toggle = |brushes| Command::Select {
        brushes,
        entities: Vec::new(),
        how: How::Toggle,
    };
    ok(&mut doc, toggle(vec![b]));
    assert_eq!(doc.selection().brushes.len(), 2);
    ok(&mut doc, toggle(vec![a]));
    assert_eq!(
        doc.selection().brushes.iter().copied().collect::<Vec<_>>(),
        [b]
    );
    ok(&mut doc, Command::DeselectAll);
    assert!(doc.selection().is_empty());
}

#[test]
fn next_and_previous_follow_the_level_order_and_wrap() {
    let mut doc = Document::new();
    let ids: Vec<_> = (0..3)
        .map(|i| {
            let x = f64::from(i) * 32.0;
            add_box(&mut doc, [x, 0.0, 0.0], [x + 16.0, 16.0, 16.0])
        })
        .collect();
    // Make the first brush the newest: the order is now 1, 2, 0.
    select(&mut doc, &[ids[0]]);
    ok(&mut doc, Command::MakeNewest);
    ok(&mut doc, Command::SelectNext);
    assert!(doc.selection().brushes.contains(&ids[1]));
    ok(&mut doc, Command::SelectPrevious);
    ok(&mut doc, Command::SelectPrevious);
    assert!(doc.selection().brushes.contains(&ids[2]));
}

#[test]
fn a_box_selects_what_lies_wholly_inside() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let b = add_box(&mut doc, [24.0, 0.0, 0.0], [64.0, 16.0, 16.0]);
    let light = add_entity(&mut doc, "light", [8.0, 8.0, 100.0]);
    let inf = f64::INFINITY;
    let inside = Command::SelectInside {
        min: [-1.0, -1.0, -inf],
        max: [40.0, 40.0, inf],
        how: How::Replace,
    };
    ok(&mut doc, inside);
    assert!(doc.selection().brushes.contains(&a) && !doc.selection().brushes.contains(&b));
    assert!(doc.selection().entities.contains(&light));
}

#[test]
fn hidden_groups_cannot_be_selected() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let hide = GroupChange {
        visible: Some(false),
        ..GroupChange::default()
    };
    ok(
        &mut doc,
        Command::EditGroup {
            id: 0,
            change: hide,
        },
    );
    assert!(
        doc.selection().is_empty(),
        "hiding a group drops it from the selection"
    );
    refused(
        &mut doc,
        Command::Select {
            brushes: vec![a],
            entities: Vec::new(),
            how: How::Replace,
        },
    );
    ok(&mut doc, Command::SelectAll);
    assert!(doc.selection().is_empty());
}

#[test]
fn a_ray_picks_the_face_it_enters_or_a_nearer_entity() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0, 0.0, 0.0], [64.0, 64.0, 16.0]);
    let down = [0.0, 0.0, -1.0];
    let Some(Hit::Face(face)) = doc.pick([32.0, 32.0, 100.0], down) else {
        panic!("the ray from above hits the box");
    };
    assert_eq!(face.brush, a);
    let normal = edit_normal(&doc, face);
    assert_eq!(normal, [0.0, 0.0, 1.0]);
    let light = add_entity(&mut doc, "light", [32.0, 32.0, 50.0]);
    assert_eq!(
        doc.pick([32.0, 32.0, 100.0], down),
        Some(Hit::Entity(light))
    );
    assert_eq!(doc.pick([32.0, 32.0, 100.0], [0.0, 0.0, 1.0]), None);
    // From inside the box the ray does not enter it.
    assert_eq!(doc.pick([10.0, 10.0, 8.0], [1.0, 0.0, 0.0]), None);
}

fn edit_normal(doc: &Document, face: FaceRef) -> [f64; 3] {
    let f = &doc.content().brush(face.brush).unwrap().faces[face.face];
    let [p1, p2, p3] = f.map.points;
    let d = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (u, v) = (d(p3, p1), d(p2, p1));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    n.map(|x| x / len + 0.0)
}

#[test]
fn face_adjustment_selects_faces_and_steps_through_them() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(&mut doc, Command::SetAdjustment(Adjustment::Faces));
    assert!(doc.selection().is_empty(), "switching clears the selection");
    ok(&mut doc, Command::SelectAll);
    assert_eq!(doc.selection().faces.len(), 6);
    ok(
        &mut doc,
        Command::SelectFaces {
            faces: vec![FaceRef { brush: a, face: 5 }],
            how: How::Replace,
        },
    );
    ok(&mut doc, Command::SelectNext);
    assert_eq!(
        doc.selection().faces.iter().next(),
        Some(&FaceRef { brush: a, face: 0 })
    );
    refused(
        &mut doc,
        Command::SelectFaces {
            faces: vec![FaceRef { brush: a, face: 6 }],
            how: How::Add,
        },
    );
}

#[test]
fn the_camera_entity_is_not_selected_or_picked() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0; 3]);
    let camera = Command::AddEntity {
        class: "Camera".to_owned(),
        at: [32.0, 32.0, 100.0],
    };
    ok(&mut doc, camera);
    assert_eq!(doc.content().entities.len(), 2, "the world and the camera");
    let selection = doc.selection();
    assert!(selection.entities.is_empty() && selection.brushes.contains(&a));
    ok(&mut doc, Command::SelectAll);
    assert!(doc.selection().entities.is_empty());
    let picked = doc.pick([32.0, 32.0, 110.0], [0.0, 0.0, -1.0]);
    assert!(
        matches!(picked, Some(Hit::Face(_))),
        "the box, not the camera"
    );
    let id = doc.content().entities[1].id;
    let select = Command::Select {
        brushes: Vec::new(),
        entities: vec![id],
        how: How::Replace,
    };
    refused(&mut doc, select);
}
