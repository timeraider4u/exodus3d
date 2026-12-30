//! Entities and their definitions (1.10, spec 7.2).

use edit::{Command, Definitions, Document, EditError, FieldType, Role};

use crate::common::{add_box, add_entity, field, ok, refused};

const DEFINITIONS: &str = r#"{
  "format": "exodus3d entity definitions", "version": 1,
  "contents": [ { "name": "Water", "bit": 65536 }, { "name": "Lava", "bit": 131072 } ],
  "classes": [
    { "name": "Trigger", "fields": [ { "name": "pos", "type": "point", "role": "origin" } ] },
    { "name": "Door", "icon": "door.png", "fields": [
      { "name": "Model", "type": "model" },
      { "name": "Target", "type": "entity", "class": "Trigger" },
      { "name": "Speed", "type": "float", "default": "1.5" },
      { "name": "Tint", "type": "color", "default": "255 128 0" },
      { "name": "State", "type": "int", "published": false },
      { "name": "origin", "type": "point", "role": "origin" } ] },
    { "name": "light", "fields": [ { "name": "light", "type": "int", "default": "77" } ] }
  ]
}"#;

fn doc() -> Document {
    let mut doc = Document::new();
    doc.set_definitions(Definitions::read(DEFINITIONS).expect("definitions"));
    doc
}

#[test]
fn definitions_read_with_the_built_in_classes_after_their_own() {
    let d = Definitions::read(DEFINITIONS).unwrap();
    let names: Vec<&str> = d.classes.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Trigger",
            "Door",
            "light",
            "spotlight",
            "ModelOrigin",
            "Camera"
        ]
    );
    assert_eq!(d.origin_key("Trigger"), "pos");
    assert_eq!(d.origin_key("unknown"), "origin");
    let door = d.class("Door").unwrap();
    assert_eq!(door.fields[1].kind, FieldType::Entity);
    assert!(!door.fields[4].published);
    let spot = Definitions::default();
    let arc = spot
        .class("spotlight")
        .unwrap()
        .fields
        .iter()
        .find(|f| f.name == "arc")
        .unwrap();
    assert_eq!(
        (arc.role, arc.default.as_deref()),
        (Some(Role::Arc), Some("45"))
    );
}

#[test]
fn bad_definitions_are_refused() {
    assert!(Definitions::read("{}").is_err());
    let other = DEFINITIONS.replace("\"version\": 1", "\"version\": 2");
    assert!(
        Definitions::read(&other)
            .unwrap_err()
            .to_string()
            .contains("version 2")
    );
    let low_bit = DEFINITIONS.replace("65536", "4");
    assert!(Definitions::read(&low_bit).is_err());
}

#[test]
fn a_new_entity_gets_a_unique_name_its_defaults_and_whole_position() {
    let mut doc = doc();
    let first = add_entity(&mut doc, "Door", [1.4, 2.6, 3.0]);
    let second = add_entity(&mut doc, "Door", [0.0; 3]);
    assert_eq!(field(&doc, first, "%name%"), "Door1");
    assert_eq!(field(&doc, second, "%name%"), "Door2");
    assert_eq!(field(&doc, first, "Speed"), "1.5");
    assert_eq!(field(&doc, first, "origin"), "1 3 3");
    let trigger = add_entity(&mut doc, "Trigger", [8.0; 3]);
    assert_eq!(field(&doc, trigger, "pos"), "8 8 8");
    assert!(
        doc.content()
            .entity(trigger)
            .unwrap()
            .get("origin")
            .is_none()
    );
    assert_eq!(doc.content().entity(trigger).unwrap().group(), 0);
    refused(
        &mut doc,
        Command::AddEntity {
            class: String::new(),
            at: [0.0; 3],
        },
    );
}

#[test]
fn fields_are_checked_against_their_types() {
    let mut doc = doc();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "gate".to_owned(),
        },
    );
    add_entity(&mut doc, "Trigger", [0.0; 3]);
    let door = add_entity(&mut doc, "Door", [0.0; 3]);
    let set = |key: &str, value: &str| Command::SetField {
        key: key.to_owned(),
        value: value.to_owned(),
    };
    for (key, good, bad) in [
        ("Speed", "2", "fast"),
        ("Tint", "0 0 255", "0 0 256"),
        ("Model", "gate", "wall"),
        ("Target", "Trigger1", "Door1"),
        ("State", "3", "3.5"),
    ] {
        ok(&mut doc, set(key, good));
        assert_eq!(field(&doc, door, key), good);
        assert!(
            matches!(refused(&mut doc, set(key, bad)), EditError::Invalid(_)),
            "{key} = {bad}"
        );
    }
    ok(&mut doc, set("anything", "goes"));
    refused(&mut doc, set("classname", "light"));
    refused(&mut doc, set("%name%", "Trigger1"));
    ok(&mut doc, set("%name%", "MainDoor"));
    ok(
        &mut doc,
        Command::RemoveField {
            key: "anything".to_owned(),
        },
    );
    assert_eq!(field(&doc, door, "anything"), "");
    refused(
        &mut doc,
        Command::RemoveField {
            key: "%name%".to_owned(),
        },
    );
}

#[test]
fn a_locked_entity_cannot_change() {
    let mut doc = doc();
    add_entity(&mut doc, "light", [0.0; 3]);
    let change = edit::GroupChange {
        locked: Some(true),
        ..edit::GroupChange::default()
    };
    ok(&mut doc, Command::EditGroup { id: 0, change });
    let e = refused(
        &mut doc,
        Command::SetField {
            key: "light".to_owned(),
            value: "9".to_owned(),
        },
    );
    assert!(matches!(e, EditError::Locked(_)));
}
