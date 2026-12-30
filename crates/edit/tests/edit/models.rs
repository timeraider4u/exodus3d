//! Models, their keys and events, and recording a key (1.9).

use edit::{Command, EditError, key_times};

use crate::common::{lift, ok, refused, select};

#[test]
fn a_model_takes_the_selected_brushes_into_its_entity() {
    let (doc, a) = lift();
    let model = doc.content().model("lift").unwrap();
    assert_eq!(model.id, 1);
    assert_eq!(model.transform.translation, [32.0, 32.0, 4.0]);
    assert_eq!(key_times(model), [0.0]);
    let entity = doc
        .content()
        .entities
        .iter()
        .find(|e| e.model_id() == Some(1))
        .unwrap();
    assert_eq!(entity.get("origin"), Some("32 32 4"));
    assert_eq!(entity.brushes[0].id, a);
    assert!(doc.content().entities[0].brushes.is_empty());
}

#[test]
fn moving_brushes_from_another_model_is_noted() {
    let (mut doc, a) = lift();
    select(&mut doc, &[a]);
    let outcome = ok(
        &mut doc,
        Command::AddModel {
            name: "door".to_owned(),
        },
    );
    assert_eq!(outcome.notes, ["brushes were taken from model \"lift\""]);
    assert_eq!(doc.content().model_of(a).unwrap().name, "door");
    assert!(doc.content().model_brushes(1).is_empty());
}

#[test]
fn deleting_a_model_gives_its_brushes_back_to_the_world() {
    let (mut doc, a) = lift();
    ok(
        &mut doc,
        Command::DeleteModel {
            name: "lift".to_owned(),
        },
    );
    assert!(doc.content().model("lift").is_none());
    assert!(doc.content().entities[0].brushes.iter().any(|b| b.id == a));
    assert_eq!(doc.content().entities.len(), 1);
}

#[test]
fn a_clone_copies_brushes_and_motion_under_a_new_name() {
    let (mut doc, a) = lift();
    ok(
        &mut doc,
        Command::CloneModel {
            name: "lift".to_owned(),
            new_name: "lift2".to_owned(),
        },
    );
    let copy = doc.content().model("lift2").unwrap();
    assert_eq!(copy.id, 2);
    let brushes = doc.content().model_brushes(2);
    assert_eq!(brushes.len(), 1);
    assert_ne!(brushes[0], a);
    assert!(doc.selection().brushes.contains(&brushes[0]));
    refused(
        &mut doc,
        Command::CloneModel {
            name: "lift".to_owned(),
            new_name: "lift2".to_owned(),
        },
    );
}

#[test]
fn locks_keep_a_model_and_its_origin_in_place() {
    let (mut doc, a) = lift();
    let name = || "lift".to_owned();
    ok(
        &mut doc,
        Command::LockModel {
            name: name(),
            locked: None,
            origin_locked: Some(true),
        },
    );
    select(&mut doc, &[a]);
    ok(
        &mut doc,
        Command::Move {
            delta: [64.0, 0.0, 0.0],
        },
    );
    assert_eq!(
        doc.content().model("lift").unwrap().transform.translation,
        [32.0, 32.0, 4.0]
    );
    ok(
        &mut doc,
        Command::LockModel {
            name: name(),
            locked: None,
            origin_locked: Some(false),
        },
    );
    ok(
        &mut doc,
        Command::Move {
            delta: [64.0, 0.0, 0.0],
        },
    );
    assert_eq!(
        doc.content().model("lift").unwrap().transform.translation,
        [96.0, 32.0, 4.0]
    );
    ok(
        &mut doc,
        Command::SetModelOrigin {
            name: name(),
            origin: [0.0; 3],
        },
    );
    let entity = doc
        .content()
        .entities
        .iter()
        .find(|e| e.model_id() == Some(1))
        .unwrap();
    assert_eq!(entity.get("origin"), Some("0 0 0"));
    ok(
        &mut doc,
        Command::LockModel {
            name: name(),
            locked: Some(true),
            origin_locked: None,
        },
    );
    assert!(matches!(
        refused(
            &mut doc,
            Command::Move {
                delta: [8.0, 0.0, 0.0]
            }
        ),
        EditError::Locked(_)
    ));
    refused(&mut doc, Command::StartAnimating { name: name() });
}

#[test]
fn brushes_leave_a_model_for_the_world() {
    let (mut doc, a) = lift();
    select(&mut doc, &[a]);
    ok(&mut doc, Command::RemoveFromModel);
    assert!(doc.content().model_of(a).is_none());
    assert_eq!(
        refused(&mut doc, Command::RemoveFromModel),
        EditError::NothingSelected
    );
    ok(
        &mut doc,
        Command::AddToModel {
            name: "lift".to_owned(),
        },
    );
    assert_eq!(doc.content().model_of(a).unwrap().name, "lift");
    ok(
        &mut doc,
        Command::SelectModel {
            name: "lift".to_owned(),
            select: false,
        },
    );
    assert!(doc.selection().brushes.is_empty());
}
