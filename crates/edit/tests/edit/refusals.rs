//! Settings, error messages, and commands refused for want of a fitting
//! selection or value.

use brush::extras::face_flags;
use edit::{Adjustment, Command, Document, EditError, FaceChange, Grid};

use crate::common::{add_box, lift, ok, refused};

#[test]
fn grid_settings_are_checked() {
    let mut doc = Document::default();
    let grid = |size, rotation_snap| {
        Command::SetGrid(Grid {
            size,
            rotation_snap,
            ..Grid::default()
        })
    };
    refused(&mut doc, grid(3, 15.0));
    refused(&mut doc, grid(8, 0.0));
    refused(&mut doc, grid(8, 400.0));
    ok(&mut doc, grid(32, 22.5));
    assert_eq!(doc.settings().grid.size, 32);
    assert!((doc.settings().grid.snap_angle(30.0) - 22.5).abs() < 1e-12);
    refused(
        &mut doc,
        Command::SetTexture {
            name: String::new(),
        },
    );
}

#[test]
fn errors_say_what_went_wrong() {
    let cases = [
        (EditError::NothingSelected, "nothing suitable is selected"),
        (
            EditError::Locked("group \"a\"".to_owned()),
            "group \"a\" is locked",
        ),
        (
            EditError::NotFound("model \"x\"".to_owned()),
            "there is no model \"x\"",
        ),
        (EditError::Recording, "a model's key is being recorded"),
        (EditError::NotRecording, "no model's key is being recorded"),
        (EditError::KeyExists(2.0), "a key at 2 s exists"),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}

#[test]
fn a_locked_texture_turns_about_its_face() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let lock = FaceChange {
        flags: Some(face_flags::VISIBLE | face_flags::TEXTURE_LOCK),
        ..FaceChange::default()
    };
    ok(&mut doc, Command::SetFaceAttributes(lock));
    let before = doc.content().brushes().next().unwrap().1.faces[5]
        .map
        .clone();
    ok(
        &mut doc,
        Command::SetFaceAttributes(FaceChange {
            rotate: Some(90.0),
            ..FaceChange::default()
        }),
    );
    let after = &doc.content().brushes().next().unwrap().1.faces[5].map;
    // A quarter turn: the new U is perpendicular to the old one and as long.
    let dot: f64 = before.u.iter().zip(&after.u).map(|(a, b)| a * b).sum();
    let len: f64 = after.u.iter().map(|x| x * x).sum();
    assert!(dot.abs() < 1e-9 && (len - 1.0).abs() < 1e-9);
    assert_eq!(after.rotate, 90.0);
}

#[test]
fn texturing_needs_faces_and_no_recording() {
    let mut doc = Document::new();
    ok(&mut doc, Command::SetAdjustment(Adjustment::Faces));
    assert_eq!(
        refused(&mut doc, Command::ResetFaces),
        EditError::NothingSelected
    );
    let (mut doc, _) = lift();
    ok(
        &mut doc,
        Command::StartAnimating {
            name: "lift".to_owned(),
        },
    );
    assert_eq!(refused(&mut doc, Command::ResetFaces), EditError::Recording);
    let e = refused(
        &mut doc,
        Command::Scale {
            min: [0.0; 3],
            max: [8.0; 3],
        },
    );
    assert_eq!(e, EditError::Recording);
}

#[test]
fn brush_commands_need_brushes() {
    let mut doc = Document::new();
    for command in [
        Command::MakeNewest,
        Command::Delete,
        Command::Duplicate { offset: [0.0; 3] },
    ] {
        assert_eq!(refused(&mut doc, command), EditError::NothingSelected);
    }
    assert_eq!(
        refused(&mut doc, Command::Paste { offset: [0.0; 3] }),
        EditError::NothingSelected
    );
    assert_eq!(refused(&mut doc, Command::Copy), EditError::NothingSelected);
    assert_eq!(
        refused(&mut doc, Command::SelectNext),
        EditError::NothingSelected
    );
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let nan = edit::BrushChange {
        hull_size: Some(f64::NAN),
        ..edit::BrushChange::default()
    };
    refused(&mut doc, Command::SetBrushAttributes(nan));
    refused(
        &mut doc,
        Command::AddBox {
            min: [0.0; 3],
            max: [0.0, 8.0, 8.0],
        },
    );
    refused(
        &mut doc,
        Command::AddModel {
            name: " ".to_owned(),
        },
    );
    let unknown = || "nothing".to_owned();
    for command in [
        Command::DeleteModel { name: unknown() },
        Command::AddToModel { name: unknown() },
        Command::SelectModel {
            name: unknown(),
            select: true,
        },
        Command::StartAnimating { name: unknown() },
        Command::SetModelOrigin {
            name: unknown(),
            origin: [0.0; 3],
        },
    ] {
        assert!(matches!(refused(&mut doc, command), EditError::NotFound(_)));
    }
    assert_eq!(
        refused(
            &mut doc,
            Command::StopAnimating {
                time: 1.0,
                replace: false
            }
        ),
        EditError::NotRecording
    );
}

#[test]
fn saving_marks_the_document_unmodified() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    assert!(doc.is_modified());
    let saved = doc.save();
    assert!(!doc.is_modified());
    ok(&mut doc, Command::Undo);
    assert!(doc.is_modified());
    ok(&mut doc, Command::Redo);
    assert!(!doc.is_modified());
    assert_eq!(doc.level(), saved);
}
