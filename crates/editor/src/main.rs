//! Starts the level editor, on an empty level or on the `.map` named
//! by its one argument:
//!
//! ```sh
//! editor [level.map]
//! ```

use std::path::Path;
use std::process::ExitCode;

use editor::Editor;

fn main() -> ExitCode {
    let editor = match std::env::args_os().nth(1) {
        Some(path) => Editor::open_file(Path::new(&path)),
        None => Editor::new(),
    };
    match editor::run(editor) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
