//! Loading the game's files through the engine, from the asset folder
//! (`arena::names`), and the game while they load.

use std::rc::Rc;

use arena::names::{
    CRYSTAL_FILE, CRYSTAL_SOUND, DOOR_SOUND, FANFARE_SOUND, LEVEL_FILE, LIFT_SOUND,
};
use assets::{AssetPath, AssetSource};
use audio::Sound;
use runtime::render::{BitmapFont, Frame, Overlay, WHITE};
use runtime::scene::{self, Level, Scene};
use runtime::{App, Game, KeyCode, Task};

use crate::{Arena, CAN_QUIT, MARGIN, TEXT_SCALE};

/// Where the files come from: a folder on disk, or in a browser the web
/// server that served the page.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Source = assets::DiskSource;
#[cfg(target_arch = "wasm32")]
pub(crate) type Source = assets::WebSource;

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

/// The game while its files load, then while it plays.
pub(crate) struct Loader {
    source: Rc<Source>,
    /// Where the files come from, for error messages.
    from: String,
    loading: Option<Task<Result<Assets, String>>>,
    arena: Option<Arena>,
    error: Option<String>,
}

impl Loader {
    pub(crate) fn new(source: Source, from: String) -> Self {
        Self {
            source: Rc::new(source),
            from,
            loading: None,
            arena: None,
            error: None,
        }
    }
}

impl Game for Loader {
    fn init(&mut self, app: &mut App) {
        let source = Rc::clone(&self.source);
        self.loading = Some(app.spawn(async move { load(source.as_ref()).await }));
    }

    fn update(&mut self, app: &mut App, step: f32) {
        if let Some(done) = self.loading.as_mut().and_then(Task::take) {
            self.loading = None;
            match done.and_then(Arena::new) {
                Ok(arena) => self.arena = Some(arena),
                Err(e) => self.error = Some(e),
            }
        }
        match &mut self.arena {
            Some(arena) => arena.update(app, step),
            None if CAN_QUIT && app.input().key_pressed(KeyCode::Escape) => app.exit(),
            None => {}
        }
    }

    fn draw(&mut self, app: &mut App) {
        if let Some(arena) = &mut self.arena {
            arena.draw(app);
            return;
        }
        let line = match &self.error {
            Some(e) => format!("cannot load the game from {}: {e}", self.from),
            None => "loading...".to_owned(),
        };
        let mut overlay = Overlay::new();
        overlay.text(&BitmapFont::DEBUG, MARGIN, MARGIN, TEXT_SCALE, WHITE, &line);
        app.render(&Frame {
            overlay: Some(&overlay),
            ..Frame::default()
        });
    }
}

/// The committed asset files, for tests.
#[cfg(test)]
pub(crate) fn committed() -> Assets {
    let source = assets::DiskSource::new(arena::names::ASSET_FOLDER);
    pollster::block_on(load(&source)).unwrap()
}
