//! `migrate`: converts old game files to the engine's formats.
//!
//! Each subcommand reads one kind of old file and writes the new format. The
//! original files are only read, never changed.

mod actors;
mod animation;
mod glb;
mod input;
mod levels;
mod maps;
mod math;
mod output;
mod report;
mod textures;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use legacy_formats::gebm::Format18;

/// Convert old game files to modern formats.
#[derive(Debug, Parser)]
#[command(name = "migrate", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Convert textures and images to PNG: texture libraries (.txl), native
    /// bitmaps, .bmp files, and the old editor's EEGC, WAD2, .gfx and .pal
    /// files.
    Textures {
        /// A texture file, or a folder that is searched for them.
        input: PathBuf,
        /// The folder the PNG files are written to. It must not lie inside
        /// the input folder.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace PNG files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Do not use A_NAME.bmp as the alpha channel of NAME.bmp in the same
        /// folder.
        #[arg(long)]
        no_alpha_masks: bool,
        /// Read pixel format 18 in texture libraries as B, G, R, A, the way
        /// the RealityFactory texture packer wrote it.
        #[arg(long)]
        realityfactory_format18: bool,
    },
    /// Convert compiled levels (.bsp) to glTF 2.0 binary files (.glb), with
    /// materials, lights, entities and the motions of moving parts.
    Levels {
        /// A compiled level, or a folder that is searched for them.
        input: PathBuf,
        /// The folder the .glb files are written to. It must not lie inside
        /// the input folder.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Metres per level unit. The default makes one unit a centimetre.
        #[arg(long, default_value_t = levels::DEFAULT_SCALE)]
        scale: f32,
    },
    /// Convert actors (.act) to glTF binary files (.glb), with skeleton,
    /// skin and motions.
    Actors {
        /// An .act file, or a folder searched recursively.
        input: PathBuf,
        /// Folder for the .glb files.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
        /// Metres per old unit (default: one unit is a centimetre).
        #[arg(long, default_value_t = levels::DEFAULT_SCALE)]
        scale: f32,
    },
    /// Convert editable levels (.3dt) to Valve 220 .map files for map
    /// editors such as TrenchBroom, each with a side file
    /// (.extras.json) holding what a .map cannot.
    Maps {
        /// A .3dt file, or a folder searched recursively.
        input: PathBuf,
        /// Folder for the .map files.
        #[arg(short, long)]
        output: PathBuf,
        /// Replace files that already exist.
        #[arg(long)]
        overwrite: bool,
    },
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Textures {
            input,
            output,
            overwrite,
            no_alpha_masks,
            realityfactory_format18,
        } => textures::run(&textures::Options {
            input,
            output,
            overwrite,
            alpha_masks: !no_alpha_masks,
            format18: if realityfactory_format18 {
                Format18::RealityFactoryPacker
            } else {
                Format18::AsSpecified
            },
        }),
        Command::Levels {
            input,
            output,
            overwrite,
            scale,
        } => levels::run(&levels::Options {
            input,
            output,
            overwrite,
            scale,
        }),
        Command::Actors {
            input,
            output,
            overwrite,
            scale,
        } => actors::run(&actors::Options {
            input,
            output,
            overwrite,
            scale,
        }),
        Command::Maps {
            input,
            output,
            overwrite,
        } => maps::run(&maps::Options {
            input,
            output,
            overwrite,
        }),
    };
    match result {
        Ok(report) => {
            let mut stdout = std::io::stdout().lock();
            if let Err(e) = report.write(&mut stdout).and_then(|()| stdout.flush()) {
                eprintln!("migrate: cannot write the report: {e}");
                return ExitCode::FAILURE;
            }
            if report.failed() > 0 {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(input::RunError(message)) => {
            eprintln!("migrate: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the parsed text and the literal round to the same `f32`"
    )]
    fn actors_takes_a_scale() {
        let cli = Cli::try_parse_from(["migrate", "actors", "in", "-o", "out", "--scale", "0.02"])
            .unwrap();
        assert!(matches!(cli.command, Command::Actors { scale, .. } if scale == 0.02));
        assert!(Cli::try_parse_from(["migrate", "actors", "in"]).is_err());
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn textures_needs_an_output_folder() {
        assert!(Cli::try_parse_from(["migrate", "textures", "in"]).is_err());
        let cli =
            Cli::try_parse_from(["migrate", "textures", "in", "-o", "out", "--overwrite"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Textures {
                overwrite: true,
                ..
            }
        ));
    }
}
