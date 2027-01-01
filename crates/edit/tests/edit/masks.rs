//! Flag changes limited to some bits, as the attribute dialogs send them
//! for a selection whose brushes or faces differ.

use brush::extras::{brush_flags, face_flags};
use edit::{BrushChange, Command, Document, EditError, FaceChange};

use crate::common::{add_box, ok, refused, select};

#[test]
fn a_masked_brush_change_keeps_each_brushs_other_flags() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let b = add_box(&mut doc, [32.0; 3], [48.0; 3]);
    select(&mut doc, &[b]);
    let clip = BrushChange {
        flags: Some(brush_flags::CLIP | brush_flags::WAVY),
        ..BrushChange::default()
    };
    ok(&mut doc, Command::SetBrushAttributes(clip));
    select(&mut doc, &[a, b]);
    let detail = BrushChange {
        flags: Some(brush_flags::DETAIL),
        flags_mask: Some(brush_flags::DETAIL),
        ..BrushChange::default()
    };
    ok(&mut doc, Command::SetBrushAttributes(detail));
    let flags = |id| doc.content().brush(id).unwrap().flags;
    assert_eq!(flags(a), brush_flags::SOLID | brush_flags::DETAIL);
    assert_eq!(
        flags(b),
        brush_flags::CLIP | brush_flags::WAVY | brush_flags::DETAIL
    );
}

#[test]
fn a_masked_change_that_leaves_a_brush_without_a_type_is_refused() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let none = BrushChange {
        flags: Some(0),
        flags_mask: Some(brush_flags::SOLID),
        ..BrushChange::default()
    };
    let refusal = refused(&mut doc, Command::SetBrushAttributes(none));
    assert!(matches!(refusal, EditError::Invalid(_)), "{refusal:?}");
    assert_eq!(doc.content().brush(a).unwrap().flags, brush_flags::SOLID);
}

#[test]
fn a_masked_face_change_keeps_each_faces_other_flags() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let sky = FaceChange {
        flags: Some(face_flags::SKY | face_flags::VISIBLE),
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(sky));
    let mirror = FaceChange {
        flags: Some(face_flags::MIRROR),
        flags_mask: Some(face_flags::MIRROR | face_flags::SKY),
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(mirror));
    let brush = doc.content().brush(a).unwrap();
    for face in &brush.faces {
        let flags = face.extras.as_ref().unwrap().flags;
        assert_eq!(flags, face_flags::MIRROR | face_flags::VISIBLE);
    }
}
