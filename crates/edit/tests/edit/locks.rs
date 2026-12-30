//! Locked brushes, groups, models and entities refuse changes (1.4, 1.7,
//! 1.9), and so does a point entity's editor lock from the side file.

use brush::extras::brush_flags;
use edit::{Axis, BrushChange, Command, Document, EditError, FaceChange, GroupChange, How};

use crate::common::{add_box, add_entity, ok, refused};

fn lock_brush() -> BrushChange {
    BrushChange {
        flags: Some(brush_flags::SOLID | brush_flags::LOCKED),
        ..BrushChange::default()
    }
}

#[test]
fn a_locked_brush_refuses_every_change() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(&mut doc, Command::SetBrushAttributes(lock_brush()));
    let locked = |e: EditError| assert!(matches!(e, EditError::Locked(_)), "{e:?}");
    locked(refused(
        &mut doc,
        Command::Move {
            delta: [8.0, 0.0, 0.0],
        },
    ));
    locked(refused(
        &mut doc,
        Command::SetFaceAttributes(FaceChange {
            light: Some(10),
            ..FaceChange::default()
        }),
    ));
    // Unlocking is the one change a locked brush takes.
    let unlock = BrushChange {
        flags: Some(brush_flags::SOLID),
        ..BrushChange::default()
    };
    ok(&mut doc, Command::SetBrushAttributes(unlock));
    ok(
        &mut doc,
        Command::Move {
            delta: [8.0, 0.0, 0.0],
        },
    );
}

#[test]
fn a_locked_group_keeps_its_members() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let light = add_entity(&mut doc, "light", [64.0, 0.0, 0.0]);
    ok(
        &mut doc,
        Command::CreateGroup {
            name: "g".to_owned(),
        },
    );
    ok(
        &mut doc,
        Command::Select {
            brushes: vec![a],
            entities: vec![light],
            how: How::Replace,
        },
    );
    ok(&mut doc, Command::AddToGroup { id: 1 });
    let lock = GroupChange {
        locked: Some(true),
        ..GroupChange::default()
    };
    ok(
        &mut doc,
        Command::EditGroup {
            id: 1,
            change: lock,
        },
    );
    ok(
        &mut doc,
        Command::Select {
            brushes: vec![a],
            entities: vec![light],
            how: How::Replace,
        },
    );
    assert!(matches!(
        refused(&mut doc, Command::AddToGroup { id: 0 }),
        EditError::Locked(_)
    ));
    ok(
        &mut doc,
        Command::Select {
            brushes: Vec::new(),
            entities: vec![light],
            how: How::Replace,
        },
    );
    assert!(matches!(
        refused(&mut doc, Command::AddToGroup { id: 0 }),
        EditError::Locked(_)
    ));
}

#[test]
fn groups_need_members_and_good_names() {
    let mut doc = Document::new();
    assert_eq!(
        refused(&mut doc, Command::AddToGroup { id: 0 }),
        EditError::NothingSelected
    );
    ok(
        &mut doc,
        Command::CreateGroup {
            name: "g".to_owned(),
        },
    );
    ok(
        &mut doc,
        Command::CreateGroup {
            name: "h".to_owned(),
        },
    );
    let rename = |name: &str| Command::EditGroup {
        id: 1,
        change: GroupChange {
            name: Some(name.to_owned()),
            ..GroupChange::default()
        },
    };
    refused(&mut doc, rename(" "));
    refused(&mut doc, rename("h"));
    ok(&mut doc, rename("first"));
    ok(&mut doc, Command::SetCurrentGroup { id: 2 });
    assert_eq!(doc.settings().current_group, 2);
    refused(&mut doc, Command::SetCurrentGroup { id: 9 });
    ok(&mut doc, Command::DeleteGroup { id: 2 });
    assert_eq!(
        doc.settings().current_group,
        0,
        "deleting the current group"
    );
}

#[test]
fn hiding_a_group_keeps_other_entities_selectable() {
    let mut doc = Document::new();
    let light = add_entity(&mut doc, "light", [64.0, 0.0, 0.0]);
    let start = add_entity(&mut doc, "light", [0.0, 64.0, 0.0]);
    ok(
        &mut doc,
        Command::CreateGroup {
            name: "g".to_owned(),
        },
    );
    ok(
        &mut doc,
        Command::Select {
            brushes: Vec::new(),
            entities: vec![light],
            how: How::Replace,
        },
    );
    ok(&mut doc, Command::AddToGroup { id: 1 });
    ok(&mut doc, Command::SelectAll);
    let hide = GroupChange {
        visible: Some(false),
        ..GroupChange::default()
    };
    ok(
        &mut doc,
        Command::EditGroup {
            id: 1,
            change: hide,
        },
    );
    let selected: Vec<_> = doc.selection().entities.iter().copied().collect();
    assert_eq!(selected, [start]);
    let e = refused(
        &mut doc,
        Command::Select {
            brushes: Vec::new(),
            entities: vec![light],
            how: How::Add,
        },
    );
    assert!(matches!(e, EditError::NotFound(_)));
}

#[test]
fn a_locked_model_refuses_changes() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "door".to_owned(),
        },
    );
    let lock = |locked| Command::LockModel {
        name: "door".to_owned(),
        locked: Some(locked),
        origin_locked: None,
    };
    ok(&mut doc, lock(true));
    add_box(&mut doc, [32.0; 3], [48.0; 3]);
    let e = refused(
        &mut doc,
        Command::AddToModel {
            name: "door".to_owned(),
        },
    );
    assert!(matches!(e, EditError::Locked(_)));
    ok(&mut doc, lock(false));
    ok(&mut doc, Command::DeselectAll);
    let e = refused(
        &mut doc,
        Command::AddToModel {
            name: "door".to_owned(),
        },
    );
    assert_eq!(e, EditError::NothingSelected);
    let nan = Command::SetModelOrigin {
        name: "door".to_owned(),
        origin: [f64::NAN, 0.0, 0.0],
    };
    assert!(matches!(refused(&mut doc, nan), EditError::Invalid(_)));
}

#[test]
fn an_editor_locked_entity_refuses_changes() {
    let mut doc = Document::new();
    add_entity(&mut doc, "light", [64.0, 0.0, 0.0]);
    let (map, extras) = doc.level().write();
    let mut side: serde_json::Value = serde_json::from_str(&extras.expect("a side file")).unwrap();
    for e in side["entities"].as_array_mut().unwrap() {
        if e["entity"] == 1 {
            e["editor_flags"] = edit::ENTITY_LOCKED.into();
        }
    }
    let level = brush::Level::read(&map, Some(&side.to_string())).unwrap();
    let mut doc = Document::open(level);
    ok(&mut doc, Command::SelectAll);
    let locked = |e: EditError| assert!(matches!(e, EditError::Locked(_)), "{e:?}");
    locked(refused(
        &mut doc,
        Command::Move {
            delta: [8.0, 0.0, 0.0],
        },
    ));
    locked(refused(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 90.0,
            about: None,
        },
    ));
    locked(refused(
        &mut doc,
        Command::RemoveField {
            key: "light".to_owned(),
        },
    ));
}
