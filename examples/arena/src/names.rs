//! What the asset files and the game agree on: file names, model names
//! and entity classes and keys.

/// The folder of the committed asset files, as built into the game; the
/// game takes another on its command line.
pub const ASSET_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

/// Where a browser fetches the asset files from, relative to the page:
/// `scripts/web-build.sh` copies them into this folder beside it.
pub const WEB_ASSET_URL: &str = "assets";

/// The test level.
pub const LEVEL_FILE: &str = "level.glb";
/// The crystal model.
pub const CRYSTAL_FILE: &str = "crystal.glb";
/// The sound of a door that starts to move.
pub const DOOR_SOUND: &str = "door.wav";
/// The sound of the lift that starts to move.
pub const LIFT_SOUND: &str = "lift.wav";
/// The sound of a crystal picked up.
pub const CRYSTAL_SOUND: &str = "crystal.wav";
/// The sound of the last crystal picked up.
pub const FANFARE_SOUND: &str = "fanfare.wav";

/// The name of the door model; the game finds doors by it.
pub const DOOR_NAME: &str = "door";
/// The name of the lift model.
pub const LIFT_NAME: &str = "lift";
/// The entity class of the player start, which the engine's
/// `Level::player_start` looks for.
pub const START_CLASS: &str = "PlayerStart";
/// The entity class of crystals.
pub const CRYSTAL_CLASS: &str = "Crystal";
/// The key of a crystal's score.
pub const VALUE_KEY: &str = "value";
