//! Writes every asset file of the arena game into its asset folder:
//!
//! ```text
//! cargo run -p arena --bin make-assets [folder]
//! ```
//!
//! The folder defaults to `examples/arena/assets`, where the files are
//! committed. Run it after changing the code that makes them; a test fails
//! while the committed files are out of date.

use std::io::Write;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from(arena::names::ASSET_FOLDER), PathBuf::from);
    std::fs::create_dir_all(&folder)?;
    let mut out = std::io::stdout().lock();
    for (name, bytes) in arena::make::all()? {
        let path = folder.join(name);
        std::fs::write(&path, &bytes)?;
        writeln!(out, "{} ({} bytes)", path.display(), bytes.len())?;
    }
    Ok(())
}
