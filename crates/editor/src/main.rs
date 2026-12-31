//! Starts the level editor.

use std::process::ExitCode;

fn main() -> ExitCode {
    match editor::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
