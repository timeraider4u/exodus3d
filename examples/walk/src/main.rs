//! Walks through a converted level:
//!
//! ```text
//! cargo run --release -p walk -- <folder> <level.glb> [actor.glb] [sound.wav]
//! ```
//!
//! All files are named relative to `<folder>`. The player starts at the
//! level's start point and walks with collision: sliding along walls,
//! climbing steps, falling, jumping and riding lifts. A door opens when
//! the player comes near and a lift ("MovingPlat") rises when the player
//! stands on it; each waits at its far point while the player is there and
//! returns 2 s after (see `doors.rs`). An actor, if given, stands in front
//! of the start and plays its motions one after another. A sound, if given,
//! plays at each door or lift as it starts to move and follows it, placed
//! by the positional helper.
//!
//! Click for mouse look; W, A, S, D walk, Shift runs, Space jumps, R goes
//! back to the start. Escape frees the pointer, a second Escape quits.

mod doors;
mod place;
mod playing;

use std::rc::Rc;

use assets::{AssetPath, DiskSource};
use audio::{Audio, Sound};
use playing::{Loaded, Playing};
use runtime::glam::{EulerRot, Mat4, Quat, Vec3};
use runtime::render::{BitmapFont, Camera, DrawItem, Frame, Overlay, WHITE};
use runtime::scene::{self, Pose};
use runtime::{App, Config, Game, KeyCode, MouseButton, Task};

const WALK_SPEED: f32 = 4.0;
const RUN_SPEED: f32 = 7.0;
const JUMP_SPEED: f32 = 4.5;
pub(crate) const EYE_HEIGHT: f32 = 1.6;
const LOOK_SPEED: f32 = 0.0025;

struct Walk {
    folder: Rc<DiskSource>,
    files: Vec<String>,
    loading: Option<Task<Result<Loaded, String>>>,
    playing: Option<Playing>,
    error: Option<String>,
    audio: Option<Audio>,
    yaw: f32,
    pitch: f32,
}

impl Game for Walk {
    fn init(&mut self, app: &mut App) {
        let (source, files) = (Rc::clone(&self.folder), self.files.clone());
        self.loading = Some(app.spawn(async move { load(&source, &files).await }));
        app.set_title(format!("walk: {}", self.files[0]));
    }

    fn update(&mut self, app: &mut App, step: f32) {
        if app.input().button_pressed(MouseButton::Left) {
            app.set_mouse_look(true);
        }
        if app.input().key_pressed(KeyCode::Escape) {
            if app.mouse_look() {
                app.set_mouse_look(false);
            } else {
                app.exit();
            }
        }
        if self.audio.is_none() && app.input().interacted() {
            // Browsers allow sound only after the first key or click.
            self.audio = Audio::new().ok();
        }
        let Some(p) = &mut self.playing else {
            return;
        };
        let input = app.input();
        if input.key_pressed(KeyCode::KeyR) {
            p.restart();
        }
        if input.key_pressed(KeyCode::Space) {
            p.walker.jump(JUMP_SPEED);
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
        let started = p.step(wish * speed, step);
        if let Some(audio) = &mut self.audio {
            p.play_sounds(audio, &started, turn * Vec3::NEG_Z);
        }
    }

    fn draw(&mut self, app: &mut App) {
        if app.mouse_look() {
            let turn = app.input().mouse_motion() * LOOK_SPEED;
            self.yaw -= turn.x;
            self.pitch = (self.pitch - turn.y).clamp(-1.5, 1.5);
        }
        if let Some(result) = self.loading.as_mut().and_then(Task::take) {
            self.loading = None;
            match result.and_then(|loaded| Playing::new(app, loaded)) {
                Ok(p) => {
                    // Look towards the actor at the start.
                    if let Some((_, _, _, facing)) = &p.actor {
                        self.yaw = *facing;
                    }
                    self.playing = Some(p);
                }
                Err(e) => self.error = Some(e),
            }
        }
        let mut overlay = Overlay::new();
        let font = &BitmapFont::DEBUG;
        let Some(p) = &self.playing else {
            let text = match &self.error {
                Some(e) => format!("cannot load: {e}"),
                None => format!("loading {}...", self.files[0]),
            };
            overlay.text(font, 16.0, 16.0, 2.0, WHITE, &text);
            app.render(&Frame {
                overlay: Some(&overlay),
                ..Frame::default()
            });
            return;
        };
        let actor_nodes = p.actor.as_ref().map(|(scene, _, at, facing)| {
            let mut pose = Pose::rest(scene);
            if !scene.animations.is_empty() {
                // Each motion in turn, three seconds each.
                let t = app.time().elapsed as f32;
                let index = (t / 3.0) as usize % scene.animations.len();
                let motion = &scene.animations[index];
                pose.apply(motion, motion.wrap_time(t, true), 1.0);
            }
            // Actors stand along +Z at about 0.67 m (SPEC_QUESTIONS Q-002).
            let place = Mat4::from_rotation_translation(Quat::from_rotation_y(*facing), *at)
                * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
                * Mat4::from_scale(Vec3::splat(2.5));
            pose.world_matrices(scene, place)
        });
        let mut items = vec![DrawItem {
            model: p.level_model,
            nodes: &p.nodes,
            world: true,
        }];
        if let (Some((_, model, _, _)), Some(nodes)) = (&p.actor, &actor_nodes) {
            items.push(DrawItem {
                model: *model,
                nodes,
                world: false,
            });
        }
        let stats = app.stats();
        let w = &p.walker;
        let lines = [
            format!(
                "{:.0} fps  {} draws  {} triangles",
                app.fps(),
                stats.draws,
                stats.triangles
            ),
            format!(
                "{:.1} {:.1} {:.1}  {}",
                w.position.x,
                w.position.y,
                w.position.z,
                if w.on_ground() {
                    "on ground"
                } else {
                    "in the air"
                }
            ),
            if app.mouse_look() {
                "WASD walk, Shift run, Space jump, R restart, Esc frees the mouse".to_owned()
            } else {
                "click for mouse look; Esc quits".to_owned()
            },
        ];
        for (row, line) in lines.iter().enumerate() {
            overlay.text(font, 8.0, 8.0 + 20.0 * row as f32, 2.0, WHITE, line);
        }
        let eye = w.position + Vec3::Y * EYE_HEIGHT;
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0);
        app.render(&Frame {
            camera: Camera {
                transform: Mat4::from_rotation_translation(rotation, eye),
                ..Camera::default()
            },
            lights: &p.lights,
            items: &items,
            overlay: Some(&overlay),
            ..Frame::default()
        });
    }
}

async fn load(source: &DiskSource, files: &[String]) -> Result<Loaded, String> {
    let path = |name: &str| AssetPath::new(name).map_err(|e| e.to_string());
    let level_file = files.first().ok_or("no level given")?;
    let level = scene::load_level(source, &path(level_file)?)
        .await
        .map_err(|e| e.to_string())?;
    let (mut actor, mut sound) = (None, None);
    for name in &files[1..] {
        if name.to_ascii_lowercase().ends_with(".wav") {
            sound = Some(
                Sound::load(source, &path(name)?)
                    .await
                    .map_err(|e| e.to_string())?,
            );
        } else {
            actor = Some(
                scene::load_scene(source, &path(name)?)
                    .await
                    .map_err(|e| e.to_string())?,
            );
        }
    }
    Ok(Loaded {
        level,
        actor,
        sound,
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((folder, files)) = args
        .split_first()
        .filter(|(_, f)| !f.is_empty() && f.len() <= 3)
    else {
        return Err("usage: walk <folder> <level.glb> [actor.glb] [sound.wav]".into());
    };
    let game = Walk {
        folder: Rc::new(DiskSource::new(folder)),
        files: files.to_vec(),
        loading: None,
        playing: None,
        error: None,
        audio: None,
        yaw: 0.0,
        pitch: 0.0,
    };
    runtime::run(Config::default(), game)?;
    Ok(())
}
