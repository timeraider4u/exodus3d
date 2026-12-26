//! A small, original first-person arena game. Stage 1, after the engine's
//! runtime milestone: walk through a test level, open a door, ride a lift
//! and collect the eight crystals.
//!
//! ```text
//! cargo run --release -p arena [-- assets folder]
//! ```
//!
//! Click for mouse look; W, A, S, D walk, Shift runs, Space jumps, R
//! starts a new round. Escape frees the pointer, a second Escape quits.
//! The game loads its level, crystal model and sounds from the `assets`
//! folder through the engine. Those files are made by the `make-assets`
//! program of this crate (see `ASSETS.md`).

mod crystals;
mod load;
mod movers;
mod round;

use std::rc::Rc;

use assets::DiskSource;
use audio::{Audio, Emitter, Listener, Mix, PlaySettings};
use load::{Assets, Sounds};
use round::Round;
use runtime::glam::{EulerRot, Mat4, Quat, Vec3};
use runtime::render::{
    BitmapFont, Camera, DrawItem, Frame, ModelHandle, Overlay, PointLight, WHITE,
};
use runtime::scene::{Level, Scene};
use runtime::{App, Config, Game, KeyCode, MouseButton, Task};

const WALK_SPEED: f32 = 4.0;
const RUN_SPEED: f32 = 6.5;
const JUMP_SPEED: f32 = 4.5;
/// Height of the player's eyes above the feet, in metres.
const EYE_HEIGHT: f32 = 1.6;
/// Radians of turn per pixel of mouse motion.
const LOOK_SPEED: f32 = 0.0025;
/// How far, in radians, the player can look up or down.
const PITCH_LIMIT: f32 = 1.5;
/// Minimum distance of door and lift sounds for the positional helper:
/// full volume up to 1 m, silent beyond 10 m (requirement 5.3).
const SOUND_DISTANCE: f32 = 1.0;
/// Size of the overlay text, in screen pixels per font pixel, and the
/// height of one line.
const TEXT_SCALE: f32 = 2.0;
const LINE: f32 = 20.0;
/// Margin of the overlay text from the screen's edges.
const MARGIN: f32 = 8.0;
const SECONDS_PER_MINUTE: f32 = 60.0;

/// The models once uploaded to the GPU.
struct Models {
    level: ModelHandle,
    crystal: ModelHandle,
}

struct Arena {
    level: Level,
    /// The crystal model.
    crystal: Scene,
    lights: Vec<PointLight>,
    round: Round,
    models: Option<Models>,
    sounds: Sounds,
    audio: Option<Audio>,
    /// Each door's or lift's sound while it plays, by mover.
    playing: Vec<Option<audio::Playing>>,
    yaw: f32,
    pitch: f32,
    error: Option<String>,
}

impl Arena {
    fn new(assets: Assets) -> Result<Self, String> {
        let Assets {
            level,
            crystal,
            sounds,
        } = assets;
        let round = Round::new(&level, &crystal)?;
        Ok(Self {
            lights: PointLight::all_in(&level.scene),
            playing: (0..round.mover_count()).map(|_| None).collect(),
            level,
            crystal,
            round,
            models: None,
            sounds,
            audio: None,
            yaw: 0.0,
            pitch: 0.0,
            error: None,
        })
    }

    /// Starts a new round.
    fn restart(&mut self) {
        match Round::new(&self.level, &self.crystal) {
            Ok(round) => self.round = round,
            Err(e) => self.error = Some(e),
        }
        for sound in self.playing.iter_mut().filter_map(Option::take) {
            let mut sound = sound;
            sound.stop();
        }
        self.yaw = 0.0;
    }

    /// Plays what happened in a step: the sounds of movers that started,
    /// moved with them and the listener, and the crystal chimes.
    fn play(&mut self, events: &round::Events) {
        let Some(audio) = &mut self.audio else {
            return;
        };
        let eye = self.round.walker.position + Vec3::Y * EYE_HEIGHT;
        let listener = Listener {
            position: eye,
            forward: Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z,
        };
        for (i, slot) in self.playing.iter_mut().enumerate() {
            let Some((kind, at)) = self.round.mover(i) else {
                continue;
            };
            let emitter = Emitter {
                blocked: self.round.line_blocked(eye, at),
                ..Emitter::at(at, SOUND_DISTANCE)
            };
            let mix = listener.hear(&emitter);
            if events.started.contains(&i) {
                let sound = match kind {
                    movers::Kind::Door => &self.sounds.door,
                    movers::Kind::Lift => &self.sounds.lift,
                };
                if let Some(old) = slot {
                    old.stop();
                }
                *slot = audio.play(sound, PlaySettings::once(mix)).ok();
            } else if let Some(sound) = slot {
                if sound.is_playing() {
                    sound.set_mix(mix);
                } else {
                    *slot = None;
                }
            }
        }
        let chime = if events.finished {
            Some(&self.sounds.fanfare)
        } else {
            (events.picked > 0).then_some(&self.sounds.crystal)
        };
        if let Some(sound) = chime {
            // A failed chime only means silence.
            let _ = audio.play(sound, PlaySettings::once(Mix::default()));
        }
    }
}

impl Game for Arena {
    fn update(&mut self, app: &mut App, step: f32) {
        let input = app.input();
        let (click, escape) = (
            input.button_pressed(MouseButton::Left),
            input.key_pressed(KeyCode::Escape),
        );
        if self.audio.is_none() && input.interacted() {
            // Browsers allow sound only after the first key or click.
            self.audio = Audio::new().ok();
        }
        if input.key_pressed(KeyCode::KeyR) {
            self.restart();
        }
        let input = app.input();
        if input.key_pressed(KeyCode::Space) {
            self.round.walker.jump(JUMP_SPEED);
        }
        let axis = |plus: KeyCode, minus: KeyCode| {
            f32::from(u8::from(input.key_down(plus))) - f32::from(u8::from(input.key_down(minus)))
        };
        let turn = Quat::from_rotation_y(self.yaw);
        let wish = (turn * Vec3::NEG_Z * axis(KeyCode::KeyW, KeyCode::KeyS)
            + turn * Vec3::X * axis(KeyCode::KeyD, KeyCode::KeyA))
        .normalize_or_zero();
        let speed = if input.key_down(KeyCode::ShiftLeft) {
            RUN_SPEED
        } else {
            WALK_SPEED
        };
        let events = self.round.step(&self.level, wish * speed, step);
        self.play(&events);
        if click {
            app.set_mouse_look(true);
        }
        if escape {
            if app.mouse_look() {
                app.set_mouse_look(false);
            } else {
                app.exit();
            }
        }
    }

    fn draw(&mut self, app: &mut App) {
        if app.mouse_look() {
            let turn = app.input().mouse_motion() * LOOK_SPEED;
            self.yaw -= turn.x;
            self.pitch = (self.pitch - turn.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        }
        if self.models.is_none() && self.error.is_none() {
            let r = app.renderer();
            match (
                r.upload_model(&self.level.scene),
                r.upload_model(&self.crystal),
            ) {
                (Ok(level), Ok(crystal)) => self.models = Some(Models { level, crystal }),
                (Err(e), _) | (_, Err(e)) => self.error = Some(e.to_string()),
            }
        }
        let mut overlay = Overlay::new();
        for (row, line) in self.status_lines(app).iter().enumerate() {
            let y = MARGIN + LINE * row as f32;
            overlay.text(&BitmapFont::DEBUG, MARGIN, y, TEXT_SCALE, WHITE, line);
        }
        let Some(models) = &self.models else {
            app.render(&Frame {
                overlay: Some(&overlay),
                ..Frame::default()
            });
            return;
        };
        let time = app.time().elapsed as f32;
        let crystals: Vec<[Mat4; 1]> = self
            .round
            .crystals
            .matrices(time)
            .into_iter()
            .map(|m| [m])
            .collect();
        let mut items = vec![DrawItem {
            model: models.level,
            nodes: &self.round.nodes,
            world: true,
        }];
        items.extend(crystals.iter().map(|nodes| DrawItem {
            model: models.crystal,
            nodes,
            world: false,
        }));
        let mut lights = self.lights.clone();
        lights.extend(self.round.crystals.lights());
        let eye = self.round.walker.position + Vec3::Y * EYE_HEIGHT;
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0);
        app.render(&Frame {
            camera: Camera {
                transform: Mat4::from_rotation_translation(rotation, eye),
                ..Camera::default()
            },
            lights: &lights,
            items: &items,
            overlay: Some(&overlay),
            ..Frame::default()
        });
    }
}

/// Minutes and seconds, as "1:05".
fn clock(seconds: f32) -> String {
    let whole = seconds.max(0.0) as u32;
    let per_minute = SECONDS_PER_MINUTE as u32;
    format!("{}:{:02}", whole / per_minute, whole % per_minute)
}

impl Arena {
    /// The overlay's lines: the round, frame statistics and help.
    fn status_lines(&self, app: &App) -> Vec<String> {
        if let Some(e) = &self.error {
            return vec![format!("cannot start: {e}")];
        }
        let c = &self.round.crystals;
        let found = c.total - c.left();
        let mut lines = vec![format!(
            "crystals {found}/{}   score {}   time {}",
            c.total,
            c.score,
            clock(self.round.elapsed)
        )];
        if let Some(took) = self.round.finished {
            lines.push(format!(
                "All crystals found in {}! R plays again.",
                clock(took)
            ));
        }
        lines.push(format!("{:.0} fps", app.fps()));
        lines.push(if app.mouse_look() {
            "WASD walk, Shift run, Space jump, R new round, Esc frees the mouse".to_owned()
        } else {
            "click for mouse look; Esc quits".to_owned()
        });
        lines
    }
}

/// The game while its files load, then while it plays.
struct Loader {
    source: Rc<DiskSource>,
    loading: Option<Task<Result<Assets, String>>>,
    arena: Option<Arena>,
    error: Option<String>,
}

impl Game for Loader {
    fn init(&mut self, app: &mut App) {
        let source = Rc::clone(&self.source);
        self.loading = Some(app.spawn(async move { load::load(source.as_ref()).await }));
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
            None if app.input().key_pressed(KeyCode::Escape) => app.exit(),
            None => {}
        }
    }

    fn draw(&mut self, app: &mut App) {
        if let Some(arena) = &mut self.arena {
            arena.draw(app);
            return;
        }
        let line = match &self.error {
            Some(e) => format!(
                "cannot load the game from {}: {e}",
                self.source.root().display()
            ),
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args_os().nth(1).map_or_else(
        || arena::names::ASSET_FOLDER.into(),
        std::path::PathBuf::from,
    );
    let game = Loader {
        source: Rc::new(DiskSource::new(folder)),
        loading: None,
        arena: None,
        error: None,
    };
    runtime::run(Config::default(), game)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_show_minutes_and_seconds() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(65.4), "1:05");
        assert_eq!(clock(-3.0), "0:00");
    }

    #[test]
    fn a_new_game_builds_and_restarts() {
        let mut arena = Arena::new(load::committed()).unwrap();
        assert_eq!(arena.playing.len(), 2);
        arena.round.walker.position = Vec3::splat(3.0);
        arena.yaw = 1.0;
        arena.restart();
        assert_eq!(
            arena.round.walker.position,
            arena::make::level::layout::START
        );
        assert!(arena.error.is_none() && arena.yaw == 0.0);
    }
}
