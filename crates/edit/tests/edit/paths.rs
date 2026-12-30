//! Less common paths: partial attribute changes, commands refused while a
//! key is recorded, numbers that are not numbers, picks that miss, turns
//! about X and Y, and the undo limit.

use edit::{
    Adjustment, Axis, BrushChange, Command, Definitions, Document, EditError, FaceChange, FaceRef,
    Hit, How, MAX_DEFINITIONS_BYTES, MAX_UNDO_STEPS,
};

use crate::common::{add_box, add_entity, bounds, field, lift, ok, refused};

#[test]
fn brush_attributes_change_only_what_is_given() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let named = BrushChange {
        name: Some("crate".to_owned()),
        ..BrushChange::default()
    };
    ok(&mut doc, Command::SetBrushAttributes(named));
    let hull = BrushChange {
        hull_size: Some(0.25),
        ..BrushChange::default()
    };
    ok(&mut doc, Command::SetBrushAttributes(hull));
    let brush = doc.content().brush(a).unwrap();
    assert_eq!((brush.name.as_str(), brush.hull_size), ("crate", 1.0));
    // Brush commands need a brush, not only an entity.
    let light = add_entity(&mut doc, "light", [64.0, 0.0, 0.0]);
    ok(
        &mut doc,
        Command::Select {
            brushes: Vec::new(),
            entities: vec![light],
            how: How::Replace,
        },
    );
    assert_eq!(
        refused(&mut doc, Command::MakeNewest),
        EditError::NothingSelected
    );
    let none = Command::SetBrushAttributes(BrushChange::default());
    assert_eq!(refused(&mut doc, none), EditError::NothingSelected);
}

#[test]
fn face_extras_change_only_what_is_given() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let change = FaceChange {
        light_scale: Some([2.0, 3.0]),
        mipmap_bias: Some(0.5),
        reflectivity: Some(2.0),
        translucency: Some(128.0),
        flip_y: true,
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(change));
    let face = &doc.content().brush(a).unwrap().faces[0];
    let e = face.extras.as_ref().unwrap();
    assert_eq!(
        (e.light_scale, e.mipmap_bias, e.reflectivity, e.translucency),
        ([2.0, 3.0], 0.5, 2.0, 128.0)
    );
    assert!(face.map.scale[1] < 0.0, "flipped along V");
    let nan = FaceChange {
        shift: Some([f64::NAN, 0.0]),
        ..FaceChange::default()
    };
    assert!(matches!(
        refused(&mut doc, Command::SetFaceAttributes(nan)),
        EditError::Invalid(_)
    ));
    let missing = FaceRef { brush: a, face: 99 };
    assert!(matches!(
        refused(&mut doc, Command::PickTexture { face: missing }),
        EditError::NotFound(_)
    ));
}

#[test]
fn faces_without_a_side_file_get_extras_when_changed() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let (map, _) = doc.level().write();
    let mut doc = Document::open(brush::Level::read(&map, None).unwrap());
    ok(&mut doc, Command::SelectAll);
    let change = FaceChange {
        light: Some(20),
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(change));
    let (_, brush) = doc.content().brushes().next().unwrap();
    assert!(
        brush
            .faces
            .iter()
            .all(|f| f.extras.as_ref().is_some_and(|e| e.light == 20))
    );
}

#[test]
fn a_recording_refuses_what_it_cannot_record() {
    let (mut doc, _) = lift();
    ok(&mut doc, Command::Copy);
    ok(
        &mut doc,
        Command::StartAnimating {
            name: "lift".to_owned(),
        },
    );
    for command in [
        Command::AddBox {
            min: [0.0; 3],
            max: [8.0; 3],
        },
        Command::ScaleWorld { factor: 2.0 },
        Command::Shear {
            axis: Axis::X,
            along: Axis::Z,
            amount: 8.0,
        },
        Command::Paste { offset: [0.0; 3] },
        Command::ApplyTexture {
            name: "stone".to_owned(),
        },
    ] {
        assert_eq!(refused(&mut doc, command), EditError::Recording);
    }
    ok(&mut doc, Command::CancelAnimating);
}

#[test]
fn numbers_must_be_numbers() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let invalid = |e: EditError| assert!(matches!(e, EditError::Invalid(_)), "{e:?}");
    invalid(refused(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: f64::NAN,
            about: None,
        },
    ));
    ok(&mut doc, Command::Copy);
    invalid(refused(
        &mut doc,
        Command::Paste {
            offset: [f64::INFINITY, 0.0, 0.0],
        },
    ));
    // Nothing to do is not an error, and not an undo step.
    let steps = doc.undo_label().map(str::to_owned);
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 0.0,
            about: None,
        },
    );
    ok(
        &mut doc,
        Command::Shear {
            axis: Axis::X,
            along: Axis::Z,
            amount: 0.0,
        },
    );
    assert_eq!(doc.undo_label().map(str::to_owned), steps);
}

#[test]
fn quarter_turns_about_x_and_y() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [32.0, 16.0, 8.0]);
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::X,
            degrees: 90.0,
            about: Some([0.0; 3]),
        },
    );
    assert_eq!(bounds(&doc, a), ([0.0, -8.0, 0.0], [32.0, 0.0, 16.0]));
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Y,
            degrees: 90.0,
            about: Some([0.0; 3]),
        },
    );
    assert_eq!(bounds(&doc, a), ([0.0, -8.0, -32.0], [16.0, 0.0, 0.0]));
}

#[test]
fn a_scale_keeps_sides_that_did_not_move() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::Scale {
            min: [0.0; 3],
            max: [32.0, 16.0, 16.0],
        },
    );
    assert_eq!(bounds(&doc, a), ([0.0; 3], [32.0, 16.0, 16.0]));
}

#[test]
fn scaling_the_world_moves_locked_model_origins() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "door".to_owned(),
        },
    );
    ok(
        &mut doc,
        Command::SetModelOrigin {
            name: "door".to_owned(),
            origin: [8.0, 8.0, 8.0],
        },
    );
    let lock = Command::LockModel {
        name: "door".to_owned(),
        locked: None,
        origin_locked: Some(true),
    };
    ok(&mut doc, lock);
    ok(&mut doc, Command::ScaleWorld { factor: 2.0 });
    let model = doc.content().model("door").unwrap();
    assert_eq!(model.transform.translation, [16.0, 16.0, 16.0]);
}

#[test]
fn selection_variants() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let b = add_box(&mut doc, [32.0; 3], [48.0; 3]);
    ok(&mut doc, Command::DeselectAll);
    ok(&mut doc, Command::SelectNext);
    assert_eq!(
        doc.selection().brushes.iter().copied().collect::<Vec<_>>(),
        [a]
    );
    ok(&mut doc, Command::DeselectAll);
    ok(&mut doc, Command::SelectPrevious);
    assert_eq!(
        doc.selection().brushes.iter().copied().collect::<Vec<_>>(),
        [b]
    );
    ok(
        &mut doc,
        Command::SelectInside {
            min: [-1.0; 3],
            max: [17.0; 3],
            how: How::Add,
        },
    );
    assert_eq!(doc.selection().brushes.len(), 2);
    ok(&mut doc, Command::SetAdjustment(Adjustment::Faces));
    ok(&mut doc, Command::SetAdjustment(Adjustment::Faces));
    let face = |face| FaceRef { brush: a, face };
    ok(
        &mut doc,
        Command::SelectFaces {
            faces: vec![face(0)],
            how: How::Replace,
        },
    );
    ok(
        &mut doc,
        Command::SelectFaces {
            faces: vec![face(1)],
            how: How::Add,
        },
    );
    assert_eq!(doc.selection().faces.len(), 2);
    ok(&mut doc, Command::SetAdjustment(Adjustment::Brushes));
}

#[test]
fn picks_miss_hidden_brushes_and_parallel_rays() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    // A diagonal ray enters through the face it crosses last.
    let hit = doc.pick([-8.0, 4.0, -16.0], [1.0, 0.0, 1.0]);
    assert!(matches!(hit, Some(Hit::Face(f)) if f.brush == a));
    assert_eq!(
        doc.pick([-8.0, 32.0, 8.0], [1.0, 0.0, 0.0]),
        None,
        "beside the box"
    );
    let hide = BrushChange {
        flags: Some(brush::extras::brush_flags::SOLID | brush::extras::brush_flags::HIDDEN),
        ..BrushChange::default()
    };
    ok(&mut doc, Command::SetBrushAttributes(hide));
    assert_eq!(doc.pick([-8.0, 8.0, 8.0], [1.0, 0.0, 0.0]), None, "hidden");
}

#[test]
fn entity_fields_take_points_and_text() {
    let mut doc = Document::new();
    let spot = add_entity(&mut doc, "spotlight", [0.0; 3]);
    let set = |key: &str, value: &str| Command::SetField {
        key: key.to_owned(),
        value: value.to_owned(),
    };
    ok(&mut doc, set("angles", "0 90 0"));
    refused(&mut doc, set("angles", "up"));
    ok(&mut doc, set("note", "any text"));
    assert_eq!(field(&doc, spot, "note"), "any text");
    ok(&mut doc, Command::DeselectAll);
    assert_eq!(
        refused(&mut doc, set("note", "x")),
        EditError::NothingSelected
    );
}

#[test]
fn definitions_errors_say_why() {
    let big = " ".repeat(MAX_DEFINITIONS_BYTES + 1);
    let e = Definitions::read(&big).unwrap_err();
    assert!(e.to_string().starts_with("larger than"));
    assert!(
        Definitions::read("{")
            .unwrap_err()
            .to_string()
            .starts_with("not a definitions file")
    );
    let wrong = r#"{"format": "exodus3d entity definitions", "version": 1, "classes": [{"name": "", "fields": []}]}"#;
    assert_eq!(
        Definitions::read(wrong).unwrap_err().to_string(),
        "a class has no name"
    );
    let twice = wrong.replace(
        r#"{"name": "", "fields": []}"#,
        r#"{"name": "a", "fields": []}, {"name": "a", "fields": []}"#,
    );
    assert!(
        Definitions::read(&twice)
            .unwrap_err()
            .to_string()
            .contains("twice")
    );
}

#[test]
fn the_oldest_steps_go_past_the_limit() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    for _ in 0..MAX_UNDO_STEPS {
        ok(
            &mut doc,
            Command::Move {
                delta: [8.0, 0.0, 0.0],
            },
        );
    }
    let mut undone = 0;
    while doc.apply(Command::Undo).is_ok() {
        undone += 1;
    }
    assert_eq!(undone, MAX_UNDO_STEPS);
    assert_eq!(
        doc.content().brushes().count(),
        1,
        "the box's own step was dropped"
    );
}

#[test]
fn fields_are_checked_by_their_type() {
    let text = r#"{"format": "exodus3d entity definitions", "version": 1, "classes": [
        {"name": "sign", "fields": [
            {"name": "origin", "type": "point", "role": "origin"},
            {"name": "text", "type": "string"},
            {"name": "speed", "type": "float"}]}]}"#;
    let definitions = Definitions::read(text).unwrap();
    let twice = text.replace(r#""name": "speed""#, r#""name": "text""#);
    assert!(
        Definitions::read(&twice)
            .unwrap_err()
            .to_string()
            .contains("named twice")
    );
    let mut doc = Document::new();
    doc.set_definitions(definitions);
    assert!(doc.definitions().class("sign").is_some());
    let sign = add_entity(&mut doc, "sign", [0.0; 3]);
    let set = |key: &str, value: &str| Command::SetField {
        key: key.to_owned(),
        value: value.to_owned(),
    };
    ok(&mut doc, set("text", "1 2 three"));
    ok(&mut doc, set("speed", "2.5"));
    refused(&mut doc, set("speed", "fast"));
    assert_eq!(field(&doc, sign, "text"), "1 2 three");
}
