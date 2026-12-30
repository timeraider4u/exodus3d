//! A whole session: a room built by a script of commands, undone to an
//! empty level and redone to the same files.

use brush::Level;
use brush::build::{BuildOptions, build};
use edit::{Command, Document, key_times};

use crate::common::{ok, script};

#[test]
fn a_scripted_room_undoes_to_an_empty_level_and_redoes_to_the_same_files() {
    let mut doc = Document::new();
    let empty = doc.level().write();
    script(&mut doc, include_str!("sessions/room.json"));
    let built = doc.save().write();
    assert!(!doc.is_modified());

    let content = doc.content();
    assert_eq!(content.brushes().count(), 7);
    assert_eq!(content.groups.len(), 2);
    assert!(content.brushes().all(|(_, b)| b.group == 1));
    let lift = content.model("lift1").expect("the lift model");
    assert_eq!(key_times(lift), [0.0, 4.0]);
    assert_eq!(content.model_brushes(lift.id).len(), 1);
    let light = content
        .entities
        .iter()
        .find(|e| e.classname() == "light")
        .unwrap();
    assert_eq!(light.get("light"), Some("300"));
    assert_eq!(light.get("origin"), Some("128 128 112"));
    assert_eq!(doc.sky().speed, 6.0);

    let mut steps = 0;
    while doc.undo_label().is_some() {
        ok(&mut doc, Command::Undo);
        steps += 1;
    }
    assert_eq!(doc.level().write(), empty);
    assert!(doc.is_modified());
    for _ in 0..steps {
        ok(&mut doc, Command::Redo);
    }
    assert_eq!(doc.level().write(), built);
    assert!(!doc.is_modified());
    assert!(doc.redo_label().is_none());
}

#[test]
fn the_scripted_room_builds_without_a_leak_and_reads_back() {
    let mut doc = Document::new();
    script(&mut doc, include_str!("sessions/room.json"));
    let (map, extras) = doc.save().write();
    let level = Level::read(&map, extras.as_deref()).expect("the saved files read back");
    assert_eq!(Document::open(level.clone()).level(), level);
    let built = build(&level, &mut |_| None, &BuildOptions::default());
    let check = built.leak.expect("a leak check");
    assert!(check.leak.is_none(), "the room leaks: {:?}", check.leak);
    assert!(check.outside.is_empty() && check.in_walls.is_empty());
}
