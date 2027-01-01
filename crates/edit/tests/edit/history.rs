//! Undo, redo, groups, and refused commands.

use edit::{Command, Document, EditError};

use crate::common::{add_box, bounds, ok, refused};

#[test]
fn a_refused_command_changes_nothing_and_is_no_step() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0; 3]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "door".to_owned(),
        },
    );
    // The second name is taken: refused, and the brush stays where it is.
    let e = refused(
        &mut doc,
        Command::AddModel {
            name: "door".to_owned(),
        },
    );
    assert!(matches!(e, EditError::Invalid(_)));
    assert_eq!(
        doc.content().model_of(a).map(|m| m.name.as_str()),
        Some("door")
    );
    ok(&mut doc, Command::Undo);
    assert!(doc.content().model("door").is_none());
}

#[test]
fn a_group_undoes_as_one_step() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0; 3]);
    ok(
        &mut doc,
        Command::BeginGroup {
            label: "drag".to_owned(),
        },
    );
    for _ in 0..3 {
        ok(
            &mut doc,
            Command::Move {
                delta: [8.0, 0.0, 0.0],
            },
        );
    }
    // Undo is refused while the group is open.
    assert!(matches!(
        doc.apply(Command::Undo),
        Err(EditError::NoHistory(_))
    ));
    ok(&mut doc, Command::EndGroup);
    assert_eq!(doc.undo_label(), Some("drag"));
    assert_eq!(bounds(&doc, a).0, [24.0, 0.0, 0.0]);
    ok(&mut doc, Command::Undo);
    assert_eq!(bounds(&doc, a).0, [0.0; 3]);
    assert_eq!(doc.redo_label(), Some("drag"));
    assert!(matches!(
        doc.apply(Command::EndGroup),
        Err(EditError::NoHistory(_))
    ));
}

#[test]
fn an_empty_group_leaves_no_step() {
    let mut doc = Document::new();
    ok(
        &mut doc,
        Command::BeginGroup {
            label: "nothing".to_owned(),
        },
    );
    ok(
        &mut doc,
        Command::BeginGroup {
            label: "inner".to_owned(),
        },
    );
    ok(&mut doc, Command::SelectAll);
    ok(&mut doc, Command::EndGroup);
    ok(&mut doc, Command::EndGroup);
    assert!(doc.undo_label().is_none());
}

#[test]
fn a_new_change_drops_the_redo_list() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [64.0; 3]);
    ok(&mut doc, Command::Undo);
    assert!(doc.redo_label().is_some());
    add_box(&mut doc, [0.0; 3], [32.0; 3]);
    assert!(doc.redo_label().is_none());
    let e = refused(&mut doc, Command::Redo);
    assert_eq!(e.to_string(), "nothing to redo");
}

#[test]
fn undo_brings_back_the_selection_of_its_time() {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0; 3]);
    ok(&mut doc, Command::Delete);
    assert!(doc.selection().is_empty());
    ok(&mut doc, Command::Undo);
    assert!(doc.selection().brushes.contains(&a));
}

#[test]
fn selecting_and_settings_are_not_steps_and_do_not_modify() {
    let mut doc = Document::new();
    ok(&mut doc, Command::SelectAll);
    ok(
        &mut doc,
        Command::SetTexture {
            name: "x".to_owned(),
        },
    );
    assert!(doc.undo_label().is_none());
    assert!(!doc.is_modified());
    assert_eq!(
        refused(&mut doc, Command::Undo).to_string(),
        "nothing to undo"
    );
}

#[test]
fn commands_read_and_write_as_json() {
    let commands = [
        Command::Move {
            delta: [1.0, 2.0, 3.0],
        },
        Command::Rotate {
            axis: edit::Axis::Z,
            degrees: 90.0,
            about: None,
        },
        Command::SetGrid(edit::Grid::default()),
        Command::StopAnimating {
            time: 2.0,
            replace: true,
        },
    ];
    for command in commands {
        let text = serde_json::to_string(&command).unwrap();
        assert_eq!(serde_json::from_str::<Command>(&text).unwrap(), command);
    }
    let text = r#"{"do": "paste"}"#;
    assert_eq!(
        serde_json::from_str::<Command>(text).unwrap(),
        Command::Paste { offset: [0.0; 3] }
    );
}

#[test]
fn marking_saved_clears_the_changes_until_the_next_one() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [64.0; 3]);
    assert!(doc.is_modified());
    doc.mark_saved();
    assert!(!doc.is_modified());
    ok(&mut doc, Command::Undo);
    assert!(doc.is_modified(), "undo past the save is a change");
}

#[test]
fn undo_and_redo_bring_back_the_revision_of_the_content() {
    let mut doc = Document::new();
    assert_eq!(doc.revision(), 0);
    add_box(&mut doc, [0.0; 3], [64.0; 3]);
    let one = doc.revision();
    add_box(&mut doc, [128.0; 3], [192.0; 3]);
    let two = doc.revision();
    assert!(one != 0 && two != one);
    ok(&mut doc, Command::Undo);
    assert_eq!(doc.revision(), one);
    ok(&mut doc, Command::Redo);
    assert_eq!(doc.revision(), two);
    ok(&mut doc, Command::Undo);
    add_box(&mut doc, [256.0; 3], [320.0; 3]);
    assert!(
        ![0, one, two].contains(&doc.revision()),
        "a new change, a new number"
    );
}
