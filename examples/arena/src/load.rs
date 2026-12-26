//! Loading the game's files through the engine, from the asset folder
//! (`arena::names`).

use arena::names::{
    CRYSTAL_FILE, CRYSTAL_SOUND, DOOR_SOUND, FANFARE_SOUND, LEVEL_FILE, LIFT_SOUND,
};
use assets::{AssetPath, AssetSource};
use audio::Sound;
use runtime::scene::{self, Level, Scene};

/// Every sound of the game.
pub(crate) struct Sounds {
    /// A door starts to move.
    pub(crate) door: Sound,
    /// The lift starts to move.
    pub(crate) lift: Sound,
    /// A crystal is picked up.
    pub(crate) crystal: Sound,
    /// The last crystal is picked up.
    pub(crate) fanfare: Sound,
}

/// Everything the game loads.
pub(crate) struct Assets {
    pub(crate) level: Level,
    /// The crystal model.
    pub(crate) crystal: Scene,
    pub(crate) sounds: Sounds,
}

fn path(name: &str) -> Result<AssetPath, String> {
    AssetPath::new(name).map_err(|e| e.to_string())
}

/// Loads every file the game needs from `source`.
pub(crate) async fn load(source: &impl AssetSource) -> Result<Assets, String> {
    let level = scene::load_level(source, &path(LEVEL_FILE)?)
        .await
        .map_err(|e| format!("{LEVEL_FILE}: {e}"))?;
    let crystal = scene::load_scene(source, &path(CRYSTAL_FILE)?)
        .await
        .map_err(|e| format!("{CRYSTAL_FILE}: {e}"))?;
    let mut sounds = Vec::new();
    for name in [DOOR_SOUND, LIFT_SOUND, CRYSTAL_SOUND, FANFARE_SOUND] {
        let sound = Sound::load(source, &path(name)?)
            .await
            .map_err(|e| format!("{name}: {e}"))?;
        sounds.push(sound);
    }
    let [door, lift, crystal_sound, fanfare] =
        <[Sound; 4]>::try_from(sounds).map_err(|_| "a sound is missing".to_owned())?;
    Ok(Assets {
        level,
        crystal,
        sounds: Sounds {
            door,
            lift,
            crystal: crystal_sound,
            fanfare,
        },
    })
}

/// The committed asset files, for tests.
#[cfg(test)]
pub(crate) fn committed() -> Assets {
    let source = assets::DiskSource::new(arena::names::ASSET_FOLDER);
    pollster::block_on(load(&source)).unwrap()
}
