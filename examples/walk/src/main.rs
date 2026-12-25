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

use std::rc::Rc;

use assets::{AssetPath, DiskSource};
use audio::{Audio, Emitter, Listener, PlaySettings, Sound};
use doors::{Door, Trigger};
use physics::{Filter, Hit, Walker, WalkerSettings, World};
use runtime::glam::{EulerRot, Mat4, Quat, Vec3};
use runtime::render::{
    BitmapFont, Camera, DrawItem, Frame, ModelHandle, Overlay, PointLight, WHITE,
};
use runtime::scene::{self, Level, ModelId, Pose, Scene};
use runtime::{App, Config, Game, KeyCode, MouseButton, Task};

const WALK_SPEED: f32 = 4.0;
const RUN_SPEED: f32 = 7.0;
const JUMP_SPEED: f32 = 4.5;
const EYE_HEIGHT: f32 = 1.6;
const LOOK_SPEED: f32 = 0.0025;
/// How close, in metres from its box at rest, the player must come to open a door.
const OPEN_DISTANCE: f32 = 2.0;
/// Minimum distance of door sounds for the positional helper: full volume
/// up to 1 m, silent beyond 10 m (requirement 5.3). With 3 m a door was
/// still at 77% of full volume 10 m away and sounded close (SPEC_QUESTIONS
/// Q-004 asks how the original turned that volume into loudness).
const SOUND_DISTANCE: f32 = 1.0;

/// A door or lift.
struct DoorModel {
    id: ModelId,
    node: usize,
    animation: usize,
    door: Door,
    /// Its box at rest.
    lo: Vec3,
    hi: Vec3,
    /// Its sound, while that plays.
    sound: Option<audio::Playing>,
}

/// Everything loaded from disk.
struct Loaded {
    level: Level,
    actor: Option<Scene>,
    sound: Option<Sound>,
}

/// The level, ready to walk.
struct Playing {
    level: Level,
    world: World,
    walker: Walker,
    start: Vec3,
    doors: Vec<DoorModel>,
    level_model: ModelHandle,
    nodes: Vec<Mat4>,
    rest: Vec<Mat4>,
    lights: Vec<PointLight>,
    actor: Option<(Scene, ModelHandle, Vec3, f32)>,
    sound: Option<Sound>,
}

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
            p.walker.position = p.start;
            p.walker.velocity = Vec3::ZERO;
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
        let started = p.move_doors(step);
        p.walker.update(&mut p.world, wish * speed, step);
        if let Some((lo, _)) = p.level.scene.bounds()
            && p.walker.position.y < lo.y - 20.0
        {
            p.walker.position = p.start;
            p.walker.velocity = Vec3::ZERO;
        }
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

impl Playing {
    fn new(app: &mut App, loaded: Loaded) -> Result<Self, String> {
        let Loaded {
            level,
            actor,
            sound,
        } = loaded;
        let mut world = World::from_level(&level).map_err(|e| e.to_string())?;
        let start = start_point(&level).ok_or("the level has no player start")?;
        let walker = Walker::in_world(&mut world, WalkerSettings::default(), start);
        let level_model = app
            .renderer()
            .upload_model(&level.scene)
            .map_err(|e| e.to_string())?;
        let lights = level
            .scene
            .placed_lights()
            .iter()
            .filter_map(|p| {
                Some(PointLight::from_scene(
                    level.scene.lights.get(p.light)?,
                    p.position,
                ))
            })
            .collect();
        let rest = level.scene.world_matrices();
        let triggers = model_triggers(&level);
        let doors = level
            .moving_models()
            .filter_map(|m| {
                let animation = m.animation?;
                let a = level.scene.animations.get(animation)?;
                let (lo, hi) = model_bounds(&level.scene, m.node, rest.get(m.node)?)?;
                let trigger = triggers
                    .iter()
                    .find(|(id, _)| *id == m.id)
                    .map_or(Trigger::Near, |(_, t)| *t);
                let peak = peak_time(&level.scene, m.node, animation, lo, hi);
                Some(DoorModel {
                    id: m.id,
                    node: m.node,
                    animation,
                    door: Door::new(trigger, a.start, peak, a.end),
                    lo,
                    hi,
                    sound: None,
                })
            })
            .collect();
        let actor = match actor {
            Some(scene) => {
                let model = app
                    .renderer()
                    .upload_model(&scene)
                    .map_err(|e| e.to_string())?;
                let (at, facing) = open_spot(&world, start);
                // A person-sized box, as the player's, so that the player
                // and doors collide with the actor.
                let size = WalkerSettings::default();
                world.add_actor(at, size.min, size.max);
                Some((scene, model, at, facing))
            }
            None => None,
        };
        let mut playing = Self {
            level,
            world,
            walker,
            start,
            doors,
            level_model,
            nodes: rest.clone(),
            rest,
            lights,
            actor,
            sound,
        };
        playing.move_doors(0.0);
        Ok(playing)
    }

    /// Advances every door and lift by `dt` and places the models.
    /// Returns the indices of those that started to move.
    fn move_doors(&mut self, dt: f32) -> Vec<usize> {
        let feet = self.walker.position;
        let standing_on = match self.walker.ground().map(|g| g.hit) {
            Some(Hit::Model(id)) => Some(id),
            _ => None,
        };
        let mut started = Vec::new();
        for i in 0..self.doors.len() {
            let d = &self.doors[i];
            let present = match d.door.trigger {
                Trigger::Near => feet.clamp(d.lo, d.hi).distance(feet) < OPEN_DISTANCE,
                Trigger::StandOn => standing_on == Some(d.id),
            };
            // On the way back, a model that would hit the player waits (4.4).
            let blocked = d.door.next_back_time(dt).is_some_and(|t| {
                let matrices = self.pose_with(i, t);
                matrices
                    .get(d.node)
                    .is_some_and(|m| !self.world.model_blockers(d.id, *m).is_empty())
            });
            if self.doors[i].door.advance(present, blocked, dt) {
                started.push(i);
            }
        }
        let matrices = self.pose_with(usize::MAX, 0.0);
        self.world.place_models(&self.level, &matrices);
        self.nodes = matrices;
        started
    }

    /// The level's node matrices with every model at its motion time, but
    /// model `index` at `time`.
    fn pose_with(&self, index: usize, time: f32) -> Vec<Mat4> {
        let mut pose = Pose::rest(&self.level.scene);
        for (i, d) in self.doors.iter().enumerate() {
            if let Some(a) = self.level.scene.animations.get(d.animation) {
                let t = if i == index { time } else { d.door.time };
                pose.apply(a, t, 1.0);
            }
        }
        pose.world_matrices(&self.level.scene, Mat4::IDENTITY)
    }

    /// Starts the sound of the models in `started` and moves every playing
    /// sound with its model and the listener (requirement 5.3).
    fn play_sounds(&mut self, audio: &mut Audio, started: &[usize], forward: Vec3) {
        let Some(sound) = &self.sound else {
            return;
        };
        let eye = self.walker.position + Vec3::Y * EYE_HEIGHT;
        let listener = Listener {
            position: eye,
            forward,
        };
        let probe = Filter {
            ignore_models: true,
            ignore_actors: true,
            ..Filter::default()
        };
        for (i, d) in self.doors.iter_mut().enumerate() {
            let moved = match (self.nodes.get(d.node), self.rest.get(d.node)) {
                (Some(now), Some(rest)) => now.w_axis.truncate() - rest.w_axis.truncate(),
                _ => Vec3::ZERO,
            };
            let at = (d.lo + d.hi) * 0.5 + moved;
            let emitter = Emitter {
                blocked: self.world.ray(eye, at, &probe).is_some(),
                ..Emitter::at(at, SOUND_DISTANCE)
            };
            let mix = listener.hear(&emitter);
            if started.contains(&i) {
                if let Some(old) = &mut d.sound {
                    old.stop();
                }
                d.sound = audio.play(sound, PlaySettings::once(mix)).ok();
            } else if let Some(playing) = &mut d.sound {
                if playing.is_playing() {
                    playing.set_mix(mix);
                } else {
                    d.sound = None;
                }
            }
        }
    }
}

/// Which models are lifts: those a "MovingPlat" entity names. Doors and
/// models no entity names open when the player comes near.
fn model_triggers(level: &Level) -> Vec<(ModelId, Trigger)> {
    let e = &level.entities;
    e.of_class("MovingPlat")
        .filter_map(|id| Some((e.model(id, "Model")?, Trigger::StandOn)))
        .chain(
            e.of_class("Door")
                .filter_map(|id| Some((e.model(id, "Model")?, Trigger::Near))),
        )
        .collect()
}

/// The motion time at which a model is furthest from its rest place,
/// sampled 30 times a second: a door fully open, a lift at the top.
fn peak_time(scene: &Scene, node: usize, animation: usize, lo: Vec3, hi: Vec3) -> f32 {
    let Some(a) = scene.animations.get(animation) else {
        return 0.0;
    };
    let at = |t: f32| {
        let mut pose = Pose::rest(scene);
        pose.apply(a, t, 1.0);
        pose.world_matrices(scene, Mat4::IDENTITY)
            .get(node)
            .copied()
            .unwrap_or(Mat4::IDENTITY)
    };
    let rest = at(a.start).inverse();
    let samples = ((a.end - a.start) * 30.0).ceil().max(1.0) as usize;
    (0..=samples)
        .map(|i| (a.start + i as f32 / 30.0).min(a.end))
        .map(|t| {
            // How far the box corners have moved from rest.
            let m = at(t) * rest;
            let moved = m.transform_point3(lo).distance(lo) + m.transform_point3(hi).distance(hi);
            (t, moved)
        })
        .fold(
            (a.start, f32::MIN),
            |best, s| if s.1 > best.1 { s } else { best },
        )
        .0
}

/// A place for the actor: up to 3 m from the start, in whichever of four
/// directions is most open, and the yaw that looks at it from the start.
fn open_spot(world: &World, start: Vec3) -> (Vec3, f32) {
    let eye = start + Vec3::Y * 1.0;
    let probe = Filter {
        ignore_actors: true,
        ..Filter::default()
    };
    let (yaw, free) = (0..4)
        .map(|i| {
            let yaw = i as f32 * std::f32::consts::FRAC_PI_2;
            let dir = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
            let free = world
                .ray(eye, eye + dir * 4.0, &probe)
                .map_or(4.0, |hit| hit.fraction * 4.0);
            (yaw, free)
        })
        .fold(
            (0.0, f32::MIN),
            |best, d| if d.1 > best.1 { d } else { best },
        );
    let distance = (free - 1.0).clamp(0.5, 3.0);
    (
        start + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * distance,
        yaw,
    )
}

/// A model's box in the world at its rest place.
fn model_bounds(scene: &Scene, node: usize, matrix: &Mat4) -> Option<(Vec3, Vec3)> {
    let mesh = scene.meshes.get(scene.nodes.get(node)?.mesh?)?;
    let corners = mesh.primitives.iter().flat_map(|p| {
        (0..8).map(move |i| {
            Vec3::new(
                if i & 1 == 0 { p.min.x } else { p.max.x },
                if i & 2 == 0 { p.min.y } else { p.max.y },
                if i & 4 == 0 { p.min.z } else { p.max.z },
            )
        })
    });
    corners
        .map(|c| matrix.transform_point3(c))
        .fold(None, |acc, c| match acc {
            None => Some((c, c)),
            Some((lo, hi)) => Some((c.min(lo), c.max(hi))),
        })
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

fn start_point(level: &Level) -> Option<Vec3> {
    let e = &level.entities;
    let id = e
        .of_class("PlayerStart")
        .chain(e.of_class("DeathMatchStart"))
        .next()?;
    e.position(id, "Origin").or_else(|| {
        level
            .scene
            .nodes
            .get(e.get(id)?.node?)
            .map(|n| n.transform.translation)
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
