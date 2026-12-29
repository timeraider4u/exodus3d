//! Reads `.map` files with their side files and checks that writing them
//! again gives the same bytes:
//!
//! ```sh
//! cargo run --release -p brush --example roundtrip -- level.map [more.map ...]
//! ```
//!
//! The side file is `<name>.extras.json` beside each `.map`, if there is one.

use std::path::Path;
use std::process::ExitCode;

use brush::Level;

/// The side file's suffix in place of `.map`.
const EXTRAS_SUFFIX: &str = "extras.json";

fn check(path: &Path) -> Result<String, String> {
    let map = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let extras_path = path.with_extension(EXTRAS_SUFFIX);
    let extras = std::fs::read_to_string(&extras_path).ok();
    let level = Level::read(&map, extras.as_deref()).map_err(|e| e.to_string())?;
    let (map_again, extras_again) = level.write();
    if map_again != map {
        return Err("the .map text differs after writing it again".to_owned());
    }
    if extras_again != extras {
        return Err("the side file differs after writing it again".to_owned());
    }
    let entities = level.map.entities.len();
    let brushes: usize = level.map.entities.iter().map(|e| e.brushes.len()).sum();
    let changed = level.changed_brushes().len();
    Ok(format!(
        "{entities} entities, {brushes} brushes, side file: {}, brushes changed since: {changed}",
        if extras.is_some() { "yes" } else { "no" }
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
