//! A model's keys and events, and recording a key (1.9).

use edit::{Axis, Command, Document, EditError, key_times};

use crate::common::{bounds, keys, lift, ok, refused};

fn animate(name: &str) -> Command {
    Command::StartAnimating {
        name: name.to_owned(),
    }
}

fn stop(time: f64, replace: bool) -> Command {
    Command::StopAnimating { time, replace }
}

#[test]
fn recording_a_key_stores_the_move_and_puts_the_brushes_back() {
    let (mut doc, a) = lift();
    ok(&mut doc, animate("lift"));
    assert_eq!(doc.recording(), Some("lift"));
    ok(
        &mut doc,
        Command::Move {
            delta: [0.0, 0.0, 96.0],
        },
    );
    ok(
        &mut doc,
        Command::Rotate {
            axis: Axis::Z,
            degrees: 90.0,
            about: None,
        },
    );
    // Only moves and turns while recording.
    assert_eq!(refused(&mut doc, Command::Delete), EditError::Recording);
    assert_eq!(refused(&mut doc, Command::Undo), EditError::Recording);
    let e = refused(
        &mut doc,
        Command::StopAnimating {
            time: 0.0,
            replace: false,
        },
    );
    assert!(matches!(e, EditError::Invalid(_)));
    ok(
        &mut doc,
        Command::StopAnimating {
            time: 2.5,
            replace: false,
        },
    );
    assert_eq!(doc.recording(), None);
    assert_eq!(
        bounds(&doc, a),
        ([0.0; 3], [64.0, 64.0, 8.0]),
        "back at time 0"
    );
    let t = keys(&doc, 0);
    assert_eq!(t[1][0], 2.5);
    assert!(
        t[1][1..]
            .iter()
            .zip([0.0, 0.0, 96.0])
            .all(|(x, y)| (x - y).abs() < 1e-9)
    );
    let r = keys(&doc, 1);
    let half = std::f64::consts::FRAC_1_SQRT_2;
    assert!(
        (r[1][1] - half).abs() < 1e-9 && (r[1][4] - half).abs() < 1e-9,
        "{r:?}"
    );
    assert_eq!(doc.content().model("lift").unwrap().current_key_time, 2.5);
    // Animate to Stop is one step.
    assert_eq!(doc.undo_label(), Some("animate"));
    ok(&mut doc, Command::Undo);
    assert_eq!(keys(&doc, 0).len(), 1);
}

#[test]
fn a_key_at_a_taken_time_needs_replace() {
    let (mut doc, a) = lift();
    for (dz, replace) in [(32.0, false), (64.0, true)] {
        ok(
            &mut doc,
            Command::StartAnimating {
                name: "lift".to_owned(),
            },
        );
        ok(
            &mut doc,
            Command::Move {
                delta: [0.0, 0.0, dz],
            },
        );
        if replace {
            let e = refused(
                &mut doc,
                Command::StopAnimating {
                    time: 1.0,
                    replace: false,
                },
            );
            assert_eq!(e, EditError::KeyExists(1.0));
            assert_eq!(
                doc.recording(),
                Some("lift"),
                "still recording after the refusal"
            );
        }
        ok(&mut doc, Command::StopAnimating { time: 1.0, replace });
    }
    // The second recording started at the key at 1 s (z + 32) and moved
    // 64 more.
    assert_eq!(keys(&doc, 0)[1], [1.0, 0.0, 0.0, 96.0]);
    assert_eq!(bounds(&doc, a).0, [0.0; 3]);
}

#[test]
fn cancelling_a_recording_leaves_the_model_as_before() {
    let (mut doc, a) = lift();
    let before = doc.level();
    ok(&mut doc, animate("lift"));
    ok(
        &mut doc,
        Command::Move {
            delta: [16.0, 0.0, 0.0],
        },
    );
    ok(&mut doc, Command::CancelAnimating);
    assert_eq!(doc.level(), before);
    assert_eq!(bounds(&doc, a).0, [0.0; 3]);
    assert_eq!(
        refused(&mut doc, Command::CancelAnimating),
        EditError::NotRecording
    );
    assert_eq!(doc.undo_label(), Some("change"), "the step before Animate");
}

/// The lift with a second key, 64 up at 3 s.
fn lift_with_key() -> Document {
    let (mut doc, _) = lift();
    ok(&mut doc, animate("lift"));
    ok(
        &mut doc,
        Command::Move {
            delta: [0.0, 0.0, 64.0],
        },
    );
    ok(&mut doc, stop(3.0, false));
    doc
}

fn event(add: bool, time: f64, text: &str) -> Command {
    let (name, text) = ("lift".to_owned(), text.to_owned());
    if add {
        Command::AddEvent { name, time, text }
    } else {
        Command::DeleteEvent { name, time, text }
    }
}

#[test]
fn events_are_kept_in_time_order() {
    let mut doc = lift_with_key();
    ok(&mut doc, event(true, 1.5, "clank"));
    ok(&mut doc, event(true, 0.5, "start"));
    let motion = doc.content().model("lift").unwrap().motion.clone().unwrap();
    assert_eq!(motion.events[0], (0.5, "start".to_owned()));
    ok(&mut doc, event(false, 1.5, "clank"));
    refused(&mut doc, event(false, 1.5, "clank"));
    refused(&mut doc, event(true, -1.0, "early"));
}

#[test]
fn keys_are_shown_and_deleted_but_not_the_first() {
    let mut doc = lift_with_key();
    let at = |time: f64, show: bool| {
        let name = "lift".to_owned();
        if show {
            Command::ShowKey { name, time }
        } else {
            Command::DeleteKey { name, time }
        }
    };
    ok(&mut doc, at(0.0, true));
    refused(&mut doc, at(1.0, true));
    refused(&mut doc, at(0.0, false));
    ok(&mut doc, at(3.0, true));
    ok(&mut doc, at(3.0, false));
    let model = doc.content().model("lift").unwrap();
    assert_eq!((key_times(model), model.current_key_time), (vec![0.0], 0.0));
    refused(&mut doc, at(3.0, false));
}
