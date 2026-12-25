//! The level once loaded: the player, doors and lifts, the actor and the
//! door sounds.

use audio::{Audio, Emitter, Listener, PlaySettings, Sound};
use physics::{Filter, Hit, Walker, WalkerSettings, World};
use runtime::App;
use runtime::glam::{Mat4, Quat, Vec3};
use runtime::render::{ModelHandle, PointLight};
use runtime::scene::{Level, ModelId, Pose, Scene};

use crate::EYE_HEIGHT;
use crate::doors::{Door, Trigger};
use crate::place::{model_bounds, model_triggers, open_spot, peak_time};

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
pub(crate) struct Loaded {
    pub(crate) level: Level,
    pub(crate) actor: Option<Scene>,
    pub(crate) sound: Option<Sound>,
}

/// The level, ready to walk.
pub(crate) struct Playing {
    pub(crate) level: Level,
    world: World,
    pub(crate) walker: Walker,
    start: Vec3,
    /// The lowest point of the level.
    floor: f32,
    doors: Vec<DoorModel>,
    pub(crate) level_model: ModelHandle,
    pub(crate) nodes: Vec<Mat4>,
    rest: Vec<Mat4>,
    pub(crate) lights: Vec<PointLight>,
    pub(crate) actor: Option<(Scene, ModelHandle, Vec3, f32)>,
    sound: Option<Sound>,
}

impl Playing {
    pub(crate) fn new(app: &mut App, loaded: Loaded) -> Result<Self, String> {
        let Loaded {
            level,
            actor,
            sound,
        } = loaded;
        let mut world = World::from_level(&level).map_err(|e| e.to_string())?;
        let start = level
            .player_start()
            .ok_or("the level has no player start")?;
        let walker = Walker::in_world(&mut world, WalkerSettings::default(), start);
        let level_model = app
            .renderer()
            .upload_model(&level.scene)
            .map_err(|e| e.to_string())?;
        let lights = PointLight::all_in(&level.scene);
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
        let floor = level.scene.bounds().map_or(f32::MIN, |(lo, _)| lo.y);
        let mut playing = Self {
            level,
            floor,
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

    /// The actor's node matrices at `time` seconds: each motion in turn,
    /// three seconds each.
    pub(crate) fn actor_pose(&self, time: f32) -> Option<Vec<Mat4>> {
        let (scene, _, at, facing) = self.actor.as_ref()?;
        let mut pose = Pose::rest(scene);
        if !scene.animations.is_empty() {
            let index = (time / 3.0) as usize % scene.animations.len();
            let motion = &scene.animations[index];
            pose.apply(motion, motion.wrap_time(time, true), 1.0);
        }
        // Actors stand along +Z at about 0.67 m (SPEC_QUESTIONS Q-002).
        let place = Mat4::from_rotation_translation(Quat::from_rotation_y(*facing), *at)
            * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
            * Mat4::from_scale(Vec3::splat(2.5));
        Some(pose.world_matrices(scene, place))
    }

    /// One fixed step: doors and lifts move, then the player walks with
    /// velocity `walk`. A player who has fallen 20 m below the level goes
    /// back to the start. Returns the doors and lifts that started to move.
    pub(crate) fn step(&mut self, walk: Vec3, dt: f32) -> Vec<usize> {
        let started = self.move_doors(dt);
        self.walker.update(&mut self.world, walk, dt);
        if self.walker.position.y < self.floor - 20.0 {
            self.restart();
        }
        started
    }

    /// Puts the player back at the start, standing still.
    pub(crate) fn restart(&mut self) {
        self.walker.position = self.start;
        self.walker.velocity = Vec3::ZERO;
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
    pub(crate) fn play_sounds(&mut self, audio: &mut Audio, started: &[usize], forward: Vec3) {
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
