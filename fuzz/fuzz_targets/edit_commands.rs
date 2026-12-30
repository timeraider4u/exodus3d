//! Editing sessions for the edit crate (not a Genesis3D format): the bytes
//! become commands, one opcode byte and a few argument bytes each. No
//! command may panic. Afterwards, undoing every step must give the empty
//! level back, and the saved files must read back into the same level.
#![no_main]

use edit::{Adjustment, Axis, Command, Document, FaceChange, GroupChange, Grid, How};

/// Positions are small multiples of this, in units.
const UNIT: f64 = 8.0;
/// The bytes each command takes after its opcode.
const ARGS: usize = 3;

fn axis(b: u8) -> Axis {
    match b % 3 {
        0 => Axis::X,
        1 => Axis::Y,
        _ => Axis::Z,
    }
}

/// A small signed number of units.
fn units(b: u8) -> f64 {
    f64::from(i16::from(b % 16) - 8) * UNIT
}

fn command(op: u8, a: [u8; ARGS], doc: &Document) -> Command {
    let p = [units(a[0]), units(a[1]), units(a[2])];
    let name = format!("m{}", a[0] % 4);
    match op % 32 {
        0 => Command::AddBox { min: p, max: p.map(|x| x + UNIT * f64::from(1 + a[1] % 4)) },
        1 => Command::Move { delta: p },
        2 => Command::Rotate { axis: axis(a[0]), degrees: f64::from(a[1]) * 5.0, about: None },
        3 => Command::Scale { min: p, max: p.map(|x| x + UNIT * f64::from(1 + a[2] % 8)) },
        4 => Command::Shear { axis: axis(a[0]), along: axis(a[1]), amount: units(a[2]) },
        5 => Command::Delete,
        6 => Command::Copy,
        7 => Command::Paste { offset: p },
        8 => Command::Duplicate { offset: p },
        9 => Command::MakeNewest,
        10 => Command::SelectAll,
        11 => Command::DeselectAll,
        12 => Command::SelectNext,
        13 => Command::SelectPrevious,
        14 => Command::AddModel { name },
        15 => Command::StartAnimating { name },
        16 => Command::StopAnimating { time: f64::from(a[1] % 8) * 0.5, replace: a[2] % 2 == 0 },
        17 => Command::CancelAnimating,
        18 | 19 => Command::Undo,
        20 => Command::Redo,
        21 => Command::BeginGroup { label: "group".to_owned() },
        22 => Command::EndGroup,
        23 => Command::CreateGroup { name: format!("g{}", a[0] % 4) },
        24 => Command::AddToGroup { id: u32::from(a[0] % 4) },
        25 => Command::EditGroup {
            id: u32::from(a[0] % 4),
            change: GroupChange { visible: Some(a[1] % 2 == 0), locked: Some(a[2] % 4 == 0), ..GroupChange::default() },
        },
        26 => Command::SetAdjustment(if a[0] % 2 == 0 { Adjustment::Brushes } else { Adjustment::Faces }),
        27 => Command::SetFaceAttributes(FaceChange { rotate: Some(f64::from(a[0]) * 15.0), flags: Some(u32::from(a[1]) << 4), ..FaceChange::default() }),
        28 => Command::AddEntity { class: "light".to_owned(), at: p },
        29 => Command::SelectInside { min: p, max: p.map(|x| x + UNIT * 4.0), how: How::Add },
        30 => Command::ScaleWorld { factor: f64::from(1 + a[0] % 4) * 0.5 },
        _ => Command::SetGrid(Grid { snap: a[0] % 2 == 0, size: 1 << (a[1] % 6), ..doc.settings().grid.clone() }),
    }
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let mut doc = Document::new();
    let empty = doc.level();
    for chunk in data.chunks_exact(1 + ARGS) {
        let op = chunk[0];
        let args = [chunk[1], chunk[2], chunk[3]];
        let _ = doc.apply(command(op, args, &doc));
    }
    let (map, extras) = doc.level().write();
    let read = brush::Level::read(&map, extras.as_deref()).expect("saved files read back");
    assert_eq!(Document::open(read).level(), doc.level(), "a reopened level differs");
    let _ = doc.apply(Command::CancelAnimating);
    while doc.apply(Command::EndGroup).is_ok() {}
    while doc.apply(Command::Undo).is_ok() {}
    assert_eq!(doc.level(), empty, "undoing every step did not give the empty level");
});
