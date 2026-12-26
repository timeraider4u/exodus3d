//! Every asset of the game, made by code (see `ASSETS.md`).

pub mod crystal;
pub mod level;
pub mod sounds;

use crate::names::{
    CRYSTAL_FILE, CRYSTAL_SOUND, DOOR_SOUND, FANFARE_SOUND, LEVEL_FILE, LIFT_SOUND,
};

/// The program named in the `.glb` files as their writer.
const GENERATOR: &str = "exodus3d arena make-assets";

/// Every asset file of the game: its name in the asset folder and its
/// bytes. The same code always makes the same bytes.
pub fn all() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let glb = |scene: runtime::scene::Scene| scene.to_glb(GENERATOR).map_err(|e| e.to_string());
    Ok(vec![
        (LEVEL_FILE, glb(level::test_level())?),
        (CRYSTAL_FILE, glb(crystal::crystal_scene())?),
        (DOOR_SOUND, sounds::door()),
        (LIFT_SOUND, sounds::lift()),
        (CRYSTAL_SOUND, sounds::crystal()),
        (FANFARE_SOUND, sounds::fanfare()),
    ])
}

#[cfg(test)]
mod tests;
