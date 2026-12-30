//! Texturing (1.8) and how textures follow brushes.

use brush::extras::face_flags;
use edit::{Adjustment, Axis, Command, Document, FaceChange, FaceRef, How};

use crate::common::{add_box, ok, refused};

/// The texture coordinates of `p` on a face: s = dot(P, U) ÷ a + h.
fn st(face: &edit::Face, p: [f64; 3]) -> [f64; 2] {
    let m = &face.map;
    let dot = |a: [f64; 3]| a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
    [
        dot(m.u) / m.scale[0] + m.shift[0],
        dot(m.v) / m.scale[1] + m.shift[1],
    ]
}

fn top_face(doc: &Document, id: edit::BrushId) -> edit::Face {
    let b = doc.content().brush(id).unwrap();
    b.faces
        .iter()
        .find(|f| f.map.points.iter().all(|p| (p[2] - 16.0).abs() < 1e-9))
        .unwrap()
        .clone()
}

#[test]
fn a_locked_texture_stays_on_the_same_spot_of_the_brush() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [32.0, 32.0, 16.0]);
    let lock = FaceChange {
        flags: Some(face_flags::VISIBLE | face_flags::TEXTURE_LOCK),
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(lock));
    let corner = [32.0, 0.0, 16.0];
    let before = st(&top_face(&doc, a), corner);
    ok(
        &mut doc,
        Command::Move {
            delta: [8.0, 16.0, 0.0],
        },
    );
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 90.0,
            about: Some([0.0; 3]),
        },
    );
    // (32, 0) moved to (40, 16), then turned about the origin to (−16, 40).
    let after = st(&top_face(&doc, a), [-16.0, 40.0, 16.0]);
    assert!((before[0] - after[0]).abs() < 1e-9 && (before[1] - after[1]).abs() < 1e-9);
}

#[test]
fn an_unlocked_texture_stays_in_the_world_on_a_move() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [32.0, 32.0, 16.0]);
    let p = [16.0, 16.0, 16.0];
    let before = st(&top_face(&doc, a), p);
    ok(
        &mut doc,
        Command::Move {
            delta: [8.0, 0.0, 0.0],
        },
    );
    assert_eq!(st(&top_face(&doc, a), p), before);
    // A turn takes the old projection again: the top still faces up.
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 90.0,
            about: None,
        },
    );
    let face = top_face(&doc, a);
    assert_eq!(
        (face.map.u, face.map.v),
        brush::texture::map_axes_for_map_normal([0.0, 0.0, 1.0], 0.0)
    );
}

#[test]
fn face_attributes_apply_to_the_selected_faces_only() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(&mut doc, Command::SetAdjustment(Adjustment::Faces));
    ok(
        &mut doc,
        Command::SelectFaces {
            faces: vec![FaceRef { brush: a, face: 2 }],
            how: How::Replace,
        },
    );
    let change = FaceChange {
        scale: Some([2.0, 0.5]),
        shift: Some([4.0, 8.0]),
        light: Some(500),
        flip_x: true,
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(change));
    ok(
        &mut doc,
        Command::ApplyTexture {
            name: "base/metal".to_owned(),
        },
    );
    let b = doc.content().brush(a).unwrap();
    assert_eq!(b.faces[2].map.scale, [-2.0, 0.5]);
    assert_eq!(b.faces[2].map.shift, [4.0, 8.0]);
    assert_eq!(b.faces[2].extras.as_ref().unwrap().light, 500);
    assert_eq!(b.faces[2].map.texture, "base/metal");
    assert_eq!(b.faces[1].map.texture, "default");
    assert_eq!(doc.settings().texture, "base/metal");
    ok(&mut doc, Command::ResetFaces);
    let b = doc.content().brush(a).unwrap();
    assert_eq!(
        (b.faces[2].map.scale, b.faces[2].map.shift),
        ([1.0, 1.0], [0.0, 0.0])
    );
}

#[test]
fn a_rotation_changes_the_projection_of_an_unlocked_face() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let change = FaceChange {
        rotate: Some(90.0),
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(change));
    let face = top_face(&doc, a);
    assert_eq!(face.map.rotate, 90.0);
    let (u, _) = brush::texture::map_axes_for_map_normal([0.0, 0.0, 1.0], 90.0);
    // As the file holds it: cos 90° is 0, not 6e-17.
    assert_eq!(face.map.u, u.map(brush::map::stored));
    // Spec 6.6a, Y row at 90°: U₀ = (0, 0, −1), in map axes (0, 1, 0).
    assert_eq!(face.map.u, [0.0, 1.0, 0.0]);
}

#[test]
fn bad_face_values_are_refused() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    refused(
        &mut doc,
        Command::SetFaceAttributes(FaceChange {
            scale: Some([0.0, 1.0]),
            ..FaceChange::default()
        }),
    );
    let t = FaceChange {
        translucency: Some(300.0),
        ..FaceChange::default()
    };
    refused(&mut doc, Command::SetFaceAttributes(t));
    refused(
        &mut doc,
        Command::ApplyTexture {
            name: " ".to_owned(),
        },
    );
}

#[test]
fn the_eyedropper_takes_a_faces_texture() {
    let mut doc = Document::new();
    ok(
        &mut doc,
        Command::SetTexture {
            name: "base/rock".to_owned(),
        },
    );
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::SetTexture {
            name: "other".to_owned(),
        },
    );
    ok(
        &mut doc,
        Command::PickTexture {
            face: FaceRef { brush: a, face: 0 },
        },
    );
    assert_eq!(doc.settings().texture, "base/rock");
}
