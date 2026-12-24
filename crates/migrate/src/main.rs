//! `migrate`: converts old game files to the engine's formats.
//!
//! Each subcommand reads one kind of old file and writes the new format. The
//! original files are only read, never changed.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Convert old game files to modern formats.
#[derive(Debug, Parser)]
#[command(name = "migrate", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Convert textures to PNG.
    Textures {
        /// A texture file, or a folder that is searched for them.
        input: PathBuf,
        /// The folder the PNG files are written to.
        #[arg(short, long)]
        output: PathBuf,
    },
}

/// A conversion that cannot run, with the message shown to the user.
#[derive(Debug)]
struct Failure(String);

fn run(cli: Cli) -> Result<(), Failure> {
    match cli.command {
        Command::Textures { input, output } => Err(Failure(format!(
            "texture conversion is not available yet (planned for milestone 2); \
             nothing was read from {} or written to {}",
            input.display(),
            output.display()
        ))),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure(message)) => {
            eprintln!("migrate: {message}");
            ExitCode::FAILURE
        }
    }
}

// The old-format parsers are linked from the start, so the dependency rule
// (only `migrate` uses `legacy-formats`) is visible in the build graph.
use legacy_formats as _;

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn textures_needs_an_output_folder() {
        assert!(Cli::try_parse_from(["migrate", "textures", "in"]).is_err());
        let cli = Cli::try_parse_from(["migrate", "textures", "in", "-o", "out"]).unwrap();
        assert!(matches!(cli.command, Command::Textures { .. }));
    }

    #[test]
    fn unfinished_conversion_fails_clearly() {
        let cli = Cli::try_parse_from(["migrate", "textures", "in", "-o", "out"]).unwrap();
        let Failure(message) = run(cli).unwrap_err();
        assert!(message.contains("milestone 2"));
    }
}
