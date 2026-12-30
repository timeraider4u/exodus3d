//! Opens `.map` files with their side files as editor documents, saves
//! them again and checks that the files are unchanged:
//!
//! ```sh
//! cargo run --release -p edit --example reopen -- level.map [more.map ...]
//! ```
//!
//! The side file is `<name>.extras.json` beside each `.map`. Each level is
//! also moved away and back, and the result checked the same way.

use std::path::Path;
use std::process::ExitCode;

use brush::Level;
use edit::{Command, Document};

/// The side file's suffix in place of `.map`.
const EXTRAS_SUFFIX: &str = "extras.json";
/// How far everything moves and back, in units: a whole grid step.
const AWAY: f64 = 64.0;

fn apply(doc: &mut Document, command: Command) -> Result<(), String> {
    doc.apply(command).map(|_| ()).map_err(|e| e.to_string())
}

fn check(path: &Path) -> Result<String, String> {
    let map = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let extras = std::fs::read_to_string(path.with_extension(EXTRAS_SUFFIX)).ok();
    let level = Level::read(&map, extras.as_deref()).map_err(|e| e.to_string())?;
    let mut doc = Document::open(level);
    let (map_again, extras_again) = doc.save().write();
    if map_again != map {
        return Err("the .map text differs after saving".to_owned());
    }
    if extras.is_some() && extras_again != extras {
        return Err("the side file differs after saving".to_owned());
    }
    apply(&mut doc, Command::SelectAll)?;
    let selected = doc.selection().brushes.len() + doc.selection().entities.len();
    apply(
        &mut doc,
        Command::Move {
            delta: [AWAY, 0.0, 0.0],
        },
    )?;
    let moved = doc.level().write();
    apply(&mut doc, Command::Undo)?;
    if doc.level().write() != (map_again, extras_again) || doc.is_modified() {
        return Err("undo of a move did not bring the level back".to_owned());
    }
    apply(&mut doc, Command::Redo)?;
    if doc.level().write() != moved {
        return Err("redo of a move did not give the moved level".to_owned());
    }
    let brushes = doc.content().brushes().count();
    Ok(format!(
        "{brushes} brushes, {selected} selected and moved, undone and redone"
    ))
}

fn main() -> ExitCode {
    let mut failed = false;
    for arg in std::env::args().skip(1) {
        match check(Path::new(&arg)) {
            Ok(summary) => eprintln!("ok   {arg}: {summary}"),
            Err(why) => {
                eprintln!("FAIL {arg}: {why}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
