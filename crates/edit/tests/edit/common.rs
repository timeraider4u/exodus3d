//! Helpers shared by the tests.

use edit::{BrushId, Command, Document, EditError, EntityId, Outcome};

/// Applies a command that must succeed.
pub(crate) fn ok(doc: &mut Document, command: Command) -> Outcome {
    match doc.apply(command.clone()) {
        Ok(outcome) => outcome,
        Err(e) => panic!("{command:?} was refused: {e}"),
    }
}

/// Applies a command that must be refused, and checks that the level did
/// not change.
pub(crate) fn refused(doc: &mut Document, command: Command) -> EditError {
    let before = doc.level();
    let error = doc
        .apply(command.clone())
        .expect_err(&format!("{command:?} should be refused"));
    assert_eq!(
        doc.level(),
        before,
        "a refused {command:?} changed the level"
    );
    error
}

/// Applies a JSON list of commands.
pub(crate) fn script(doc: &mut Document, json: &str) {
    let commands: Vec<Command> = serde_json::from_str(json).expect("a list of commands");
    for command in commands {
        ok(doc, command);
    }
}

/// Adds a box and returns its id.
pub(crate) fn add_box(doc: &mut Document, min: [f64; 3], max: [f64; 3]) -> BrushId {
    ok(doc, Command::AddBox { min, max });
    *doc.selection()
        .brushes
        .iter()
        .next()
        .expect("the new box is selected")
}

/// Adds an entity and returns its id.
pub(crate) fn add_entity(doc: &mut Document, class: &str, at: [f64; 3]) -> EntityId {
    ok(
        doc,
        Command::AddEntity {
            class: class.to_owned(),
            at,
        },
    );
    *doc.selection()
        .entities
        .iter()
        .next()
        .expect("the new entity is selected")
}

/// Selects only these brushes.
pub(crate) fn select(doc: &mut Document, brushes: &[BrushId]) {
    ok(
        doc,
        Command::Select {
            brushes: brushes.to_vec(),
            entities: Vec::new(),
            how: edit::How::Replace,
        },
    );
}

/// The box around a brush.
pub(crate) fn bounds(doc: &Document, id: BrushId) -> ([f64; 3], [f64; 3]) {
    doc.content()
        .brush(id)
        .and_then(edit::Brush::bounds)
        .expect("a closed brush")
}

/// Whether two points are within rounding of each other.
pub(crate) fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// The value of an entity's key.
pub(crate) fn field(doc: &Document, id: EntityId, key: &str) -> String {
    doc.content()
        .entity(id)
        .and_then(|e| e.get(key))
        .unwrap_or_default()
        .to_owned()
}

/// A document with a lift: a 64 × 64 × 8 box made a model named "lift".
pub(crate) fn lift() -> (Document, edit::BrushId) {
    let mut doc = Document::new();
    let a = add_box(&mut doc, [0.0; 3], [64.0, 64.0, 8.0]);
    ok(
        &mut doc,
        Command::AddModel {
            name: "lift".to_owned(),
        },
    );
    (doc, a)
}

pub(crate) fn keys(doc: &Document, kind: usize) -> Vec<Vec<f64>> {
    let path = &doc
        .content()
        .model("lift")
        .unwrap()
        .motion
        .as_ref()
        .unwrap()
        .paths[0];
    let list = if kind == 0 {
        &path.translation
    } else {
        &path.rotation
    };
    list.as_ref().unwrap().keys.clone()
}
