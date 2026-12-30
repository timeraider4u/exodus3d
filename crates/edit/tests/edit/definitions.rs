//! Entity definitions files and the field checks they drive (spec 7.2).

use edit::{Command, Definitions, Document, EditError, MAX_DEFINITIONS_BYTES};

use crate::common::{add_entity, field, ok, refused};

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
