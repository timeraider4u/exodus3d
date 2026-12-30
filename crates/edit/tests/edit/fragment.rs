//! Copy, cut and paste (1.5), prefabs and import (1.11).

use brush::Level;
use edit::{Command, Document};

use crate::common::{add_box, add_entity, bounds, field, ok, refused, select};

#[test]
fn paste_adds_a_moved_copy_and_selects_it() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(&mut doc, Command::Copy);
    assert!(doc.undo_label() == Some("change"), "copying is no step");
    ok(
        &mut doc,
        Command::Paste {
            offset: [32.0, 0.0, 0.0],
        },
    );
    let copy = *doc.selection().brushes.iter().next().unwrap();
    assert_ne!(copy, a);
    assert_eq!(bounds(&doc, copy).0, [32.0, 0.0, 0.0]);
    assert_eq!(doc.content().brushes().count(), 2);
}

#[test]
fn cut_removes_and_paste_brings_back() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    add_entity(&mut doc, "light", [8.0; 3]);
    ok(&mut doc, Command::SelectAll);
    ok(&mut doc, Command::Cut);
    assert_eq!(doc.content().brushes().count(), 0);
    assert_eq!(doc.content().entities.len(), 1);
    ok(&mut doc, Command::Paste { offset: [0.0; 3] });
    assert_eq!(doc.content().brushes().count(), 1);
    let light = *doc.selection().entities.iter().next().unwrap();
    assert_eq!(field(&doc, light, "%name%"), "light1");
    assert_eq!(field(&doc, light, "origin"), "8 8 8");
}

#[test]
fn pasted_names_are_made_unique_and_references_follow() {
    let mut doc = Document::new();
    let a = add_entity(&mut doc, "Trigger", [0.0; 3]);
    let b = add_entity(&mut doc, "Door", [0.0; 3]);
    ok(
        &mut doc,
        Command::SetField {
            key: "Target".to_owned(),
            value: "Trigger1".to_owned(),
        },
    );
    let all = Command::Select {
        brushes: Vec::new(),
        entities: vec![a, b],
        how: edit::How::Replace,
    };
    ok(&mut doc, all);
    ok(&mut doc, Command::Copy);
    let outcome = ok(
        &mut doc,
        Command::Paste {
            offset: [64.0, 0.0, 0.0],
        },
    );
    assert_eq!(outcome.notes.len(), 2);
    let door = doc
        .content()
        .entities
        .iter()
        .find(|e| e.get("%name%") == Some("Door2"))
        .unwrap();
    assert_eq!(door.get("Target"), Some("Trigger2"));
}

#[test]
fn a_pasted_model_gets_a_new_name_and_id() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "door".to_owned(),
        },
    );
    ok(&mut doc, Command::Copy);
    let outcome = ok(
        &mut doc,
        Command::Paste {
            offset: [32.0, 0.0, 0.0],
        },
    );
    assert_eq!(outcome.notes, ["model \"door\" was added as \"door_2\""]);
    let copy = doc.content().model("door_2").unwrap();
    assert_eq!(copy.id, 2);
    assert_eq!(copy.transform.translation, [40.0, 8.0, 8.0]);
    assert_eq!(doc.content().model_brushes(2).len(), 1);
    let entity = doc
        .content()
        .entities
        .iter()
        .find(|e| e.model_id() == Some(2))
        .unwrap();
    assert_eq!(entity.get("%name%"), Some("door_2"));
}

#[test]
fn a_prefab_is_the_selection_saved_as_a_level_and_imported_again() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    add_box(&mut doc, [64.0; 3], [80.0; 3]);
    select(&mut doc, &[a]);
    let prefab = doc.selection_level().expect("a selection");
    let (map, extras) = prefab.write();
    let back = Level::read(&map, extras.as_deref()).unwrap();
    assert_eq!(back.map.entities.len(), 1);
    assert_eq!(back.map.entities[0].brushes.len(), 1);
    let mut other = Document::new();
    ok(
        &mut other,
        Command::CreateGroup {
            name: "props".to_owned(),
        },
    );
    ok(
        &mut other,
        Command::Import {
            map,
            extras,
            offset: [0.0, 0.0, 32.0],
        },
    );
    let id = *other.selection().brushes.iter().next().unwrap();
    assert_eq!(bounds(&other, id).0, [0.0, 0.0, 32.0]);
    assert_eq!(
        other.content().brush(id).unwrap().group,
        1,
        "imported into the current group"
    );
    let bad = Command::Import {
        map: "{".to_owned(),
        extras: None,
        offset: [0.0; 3],
    };
    refused(&mut other, bad);
    ok(&mut other, Command::DeselectAll);
    assert!(other.selection_level().is_none());
}

#[test]
fn duplicate_copies_in_place_and_moves_the_copy() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    add_box(&mut doc, [64.0; 3], [80.0; 3]);
    select(&mut doc, &[a]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "m".to_owned(),
        },
    );
    let light = add_entity(&mut doc, "light", [0.0; 3]);
    select(&mut doc, &[a]);
    ok(
        &mut doc,
        Command::Duplicate {
            offset: [16.0, 0.0, 0.0],
        },
    );
    let copy = *doc.selection().brushes.iter().next().unwrap();
    assert_eq!(bounds(&doc, copy).0, [16.0, 0.0, 0.0]);
    assert_eq!(
        doc.content().model_of(copy).unwrap().name,
        "m",
        "the copy stays in the model"
    );
    let only_light = Command::Select {
        brushes: Vec::new(),
        entities: vec![light],
        how: edit::How::Replace,
    };
    ok(&mut doc, only_light);
    ok(&mut doc, Command::Duplicate { offset: [0.0; 3] });
    let copy = *doc.selection().entities.iter().next().unwrap();
    assert_eq!(field(&doc, copy, "%name%"), "light2");
}
