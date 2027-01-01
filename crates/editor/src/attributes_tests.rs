use brush::extras::{brush_flags, face_flags};
use edit::{
    Adjustment, BrushChange, BrushId, Command, Definitions, Document, FaceChange, FaceRef, How,
};

use super::{BrushForm, FaceForm, Flags, texture_targets};

/// A level with two boxes, both selected, the second named "crate" and
/// of type Clip.
fn two_different() -> (Document, [BrushId; 2]) {
    let mut doc = Document::new();
    let mut ids = Vec::new();
    for (min, max) in [([0.0; 3], [16.0; 3]), ([32.0; 3], [48.0; 3])] {
        doc.apply(Command::AddBox { min, max }).expect("added");
        ids.push(*doc.selection().brushes.iter().next().expect("selected"));
    }
    let clip = BrushChange {
        name: Some("crate".to_owned()),
        flags: Some(brush_flags::CLIP),
        ..BrushChange::default()
    };
    doc.apply(Command::SetBrushAttributes(clip))
        .expect("changed");
    let both = Command::Select {
        brushes: ids.clone(),
        entities: Vec::new(),
        how: How::Replace,
    };
    doc.apply(both).expect("selected");
    (doc, [ids[0], ids[1]])
}

#[test]
fn flags_that_differ_show_as_mixed_until_set() {
    let mut flags = Flags::of([brush_flags::SOLID, brush_flags::CLIP | brush_flags::WAVY]);
    assert!(flags.is_mixed(brush_flags::TYPES));
    assert!(flags.is_mixed(brush_flags::WAVY));
    assert!(!flags.is_mixed(brush_flags::DETAIL));
    assert_eq!(flags.kind(), None);
    flags.set_type(brush_flags::WINDOW);
    assert_eq!(flags.kind(), Some(brush_flags::WINDOW));
    flags.set(brush_flags::WAVY, true);
    assert!(!flags.is_mixed(brush_flags::WAVY) && flags.has(brush_flags::WAVY));
    assert_eq!(
        flags.change(),
        (
            Some(brush_flags::WINDOW | brush_flags::WAVY),
            Some(brush_flags::TYPES | brush_flags::WAVY)
        )
    );
    assert_eq!(Flags::of([]).change(), (None, None));
}

#[test]
fn a_brush_form_sends_only_what_changed() {
    let (doc, _) = two_different();
    let mut form = BrushForm::of(&doc).expect("brushes are selected");
    assert_eq!((form.count, form.name.as_str()), (2, ""), "names differ");
    assert_eq!(form.change(), None);
    form.flags.set(brush_flags::DETAIL, true);
    form.hull_size = 4.0;
    let change = form.change().expect("a change");
    assert_eq!(change.name, None);
    assert_eq!(change.flags_mask, Some(brush_flags::DETAIL));
    assert_eq!(change.hull_size, Some(4.0));
    form.name = "box".to_owned();
    assert_eq!(form.change().and_then(|c| c.name).as_deref(), Some("box"));
}

#[test]
fn a_brush_form_lists_the_content_names() {
    let (mut doc, _) = two_different();
    let text = r#"{"format": "exodus3d entity definitions", "version": 1,
        "contents": [{"name": "Water", "bit": 65536}], "classes": []}"#;
    doc.set_definitions(Definitions::read(text).expect("read"));
    let form = BrushForm::of(&doc).expect("brushes are selected");
    assert_eq!(form.contents, [("Water".to_owned(), 1 << 16)]);
    doc.apply(Command::DeselectAll).expect("deselected");
    assert_eq!(BrushForm::of(&doc), None);
}

#[test]
fn a_face_form_starts_from_the_first_face_and_sends_only_changes() {
    let (mut doc, [a, _]) = two_different();
    let shift = FaceChange {
        shift: Some([8.0, 0.0]),
        flags: Some(face_flags::VISIBLE | face_flags::SKY),
        ..FaceChange::default()
    };
    doc.apply(Command::SetFaceAttributes(shift))
        .expect("changed");
    let mut form = FaceForm::of(&doc).expect("faces are targeted");
    assert_eq!(form.count, 12, "every face of both boxes");
    assert_eq!(form.values.shift, [8.0, 0.0]);
    assert!(form.flags.has(face_flags::SKY));
    assert_eq!(form.change(), None);
    form.values.scale[1] = 2.0;
    form.values.rotate = 90.0;
    let change = form.change().expect("a change");
    assert_eq!(change.scale.map(|s| s[1]), Some(2.0));
    assert_eq!((change.rotate, change.shift), (Some(90.0), None));
    form.set_defaults();
    let change = form.change().expect("defaults change it");
    assert_eq!(change.shift, Some([0.0; 2]));
    assert_eq!(change.flags.map(|f| f & face_flags::SKY), Some(0));
    doc.apply(Command::SetAdjustment(Adjustment::Faces))
        .expect("faces");
    let one = Command::SelectFaces {
        faces: vec![FaceRef { brush: a, face: 1 }],
        how: How::Replace,
    };
    doc.apply(one).expect("a face");
    assert_eq!(texture_targets(&doc), [FaceRef { brush: a, face: 1 }]);
    doc.apply(Command::DeselectAll).expect("deselected");
    assert_eq!(FaceForm::of(&doc), None);
}
