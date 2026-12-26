//! One round of the game, without drawing or sound: the collision world,
//! the player, the doors and the lift, and the crystals.

use physics::{ActorId, Filter, Hit, Walker, WalkerSettings, World};
use runtime::glam::{Mat4, Vec3};
use runtime::scene::{Level, ModelId, Pose, Scene, transformed_box};

use arena::names::{DOOR_NAME, LIFT_NAME};

use crate::crystals::Crystals;
use crate::movers::{End, Kind, Mover, Presence};

/// How close, in metres from its box, the player must come to open a door.
const OPEN_DISTANCE: f32 = 2.0;
/// How close, in metres across from its box, the player must stand to
/// call the lift, and how far above or below the floor of the end it is
/// called to.
const CALL_DISTANCE: f32 = 2.5;
const CALL_HEIGHT: f32 = 1.0;
/// Metres below the level's lowest point at which a falling player is
/// put back at the start.
const FALL_LIMIT: f32 = 20.0;

/// A door or the lift, with its model.
struct Slider {
    id: ModelId,
    node: usize,
    animation: usize,
    mover: Mover,
    /// Its box at rest, in world space.
    lo: Vec3,
    hi: Vec3,
    /// Where its node stands at rest, and how far its far end lies from
    /// there.
    rest_at: Vec3,
    reach: Vec3,
}

/// What happened in one step.
#[derive(Debug, Default)]
pub(crate) struct Events {
    /// The movers that started to move, by index.
    pub(crate) started: Vec<usize>,
    /// How many crystals were picked up.
    pub(crate) picked: usize,
    /// Whether the last crystal was picked up.
    pub(crate) finished: bool,
}

/// One round: everything that changes while playing.
pub(crate) struct Round {
    world: World,
    pub(crate) walker: Walker,
    sliders: Vec<Slider>,
    pub(crate) crystals: Crystals,
    /// The level's node matrices, with every model posed.
    pub(crate) nodes: Vec<Mat4>,
    /// Seconds played.
    pub(crate) elapsed: f32,
    /// The seconds the round took, once every crystal is found.
    pub(crate) finished: Option<f32>,
    start: Vec3,
    floor: f32,
}

/// A model's box at rest, in world space.
fn rest_box(level: &Level, node: usize, matrix: &Mat4) -> Option<(Vec3, Vec3)> {
    let mesh = level.scene.meshes.get(level.scene.nodes.get(node)?.mesh?)?;
    mesh.primitives
        .iter()
        .map(|p| transformed_box(matrix, p.min, p.max))
        .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
}

impl Round {
    /// A new round of `level`: the player at the start, every door shut,
    /// the lift down and every crystal in place. `crystal` is the crystal
    /// model.
    pub(crate) fn new(level: &Level, crystal: &Scene) -> Result<Self, String> {
        let mut world = World::from_level(level).map_err(|e| e.to_string())?;
        let start = level
            .player_start()
            .ok_or("the level has no player start")?;
        let walker = Walker::in_world(&mut world, WalkerSettings::default(), start);
        let crystals = Crystals::place(level, crystal, &mut world);
        let rest = level.scene.world_matrices();
        let sliders = level
            .moving_models()
            .filter_map(|m| {
                let kind = match m.name.as_deref()? {
                    DOOR_NAME => Kind::Door,
                    LIFT_NAME => Kind::Lift,
                    _ => return None,
                };
                let animation = m.animation?;
                let a = level.scene.animations.get(animation)?;
                let mut far = Pose::rest(&level.scene);
                far.apply(a, a.end, 1.0);
                let far = far.world_matrices(&level.scene, Mat4::IDENTITY);
                let (matrix, far) = (rest.get(m.node)?, far.get(m.node)?);
                let (lo, hi) = rest_box(level, m.node, matrix)?;
                Some(Slider {
                    id: m.id,
                    node: m.node,
                    animation,
                    mover: Mover::new(kind, a.end - a.start),
                    lo,
                    hi,
                    rest_at: matrix.w_axis.truncate(),
                    reach: far.w_axis.truncate() - matrix.w_axis.truncate(),
                })
            })
            .collect();
        let floor = level.scene.bounds().map_or(f32::MIN, |(lo, _)| lo.y);
        Ok(Self {
            world,
            walker,
            sliders,
            crystals,
            nodes: rest,
            elapsed: 0.0,
            finished: None,
            start,
            floor,
        })
    }

    /// One fixed step: models move, the player walks with velocity
    /// `walk`, and crystals the player touches are picked up.
    pub(crate) fn step(&mut self, level: &Level, walk: Vec3, dt: f32) -> Events {
        let started = self.move_models(level, dt);
        self.walker.update(&mut self.world, walk, dt);
        if self.walker.position.y < self.floor - FALL_LIMIT {
            self.walker.position = self.start;
            self.walker.velocity = Vec3::ZERO;
        }
        let picked = self.crystals.collect(&mut self.world, &self.walker);
        let finished = self.finished.is_none() && self.crystals.left() == 0;
        if self.finished.is_none() {
            self.elapsed += dt;
        }
        if finished {
            self.finished = Some(self.elapsed);
        }
        Events {
            started,
            picked,
            finished,
        }
    }

    /// The middle of mover `index` now, and its kind.
    pub(crate) fn mover(&self, index: usize) -> Option<(Kind, Vec3)> {
        let s = self.sliders.get(index)?;
        let moved = self.nodes.get(s.node)?.w_axis.truncate() - s.rest_at;
        Some((s.mover.kind, (s.lo + s.hi) * 0.5 + moved))
    }

    /// Whether the static level stands between `a` and `b`, for sounds
    /// (requirement 5.3).
    pub(crate) fn line_blocked(&self, a: Vec3, b: Vec3) -> bool {
        let filter = Filter {
            ignore_models: true,
            ignore_actors: true,
            ..Filter::default()
        };
        self.world.ray(a, b, &filter).is_some()
    }

    /// How many doors and lifts there are.
    pub(crate) fn mover_count(&self) -> usize {
        self.sliders.len()
    }

    /// What the player does near slider `s`.
    fn presence(&self, s: &Slider) -> Presence {
        let feet = self.walker.position;
        let riding =
            matches!(self.walker.ground().map(|g| g.hit), Some(Hit::Model(id)) if id == s.id);
        let across = Vec3::new(feet.x, 0.0, feet.z);
        let (lo, hi) = (s.lo.with_y(0.0), s.hi.with_y(0.0));
        let close = across.clamp(lo, hi).distance(across) < CALL_DISTANCE;
        let level_with = |top: f32| close && (feet.y - top).abs() < CALL_HEIGHT;
        let waiting_at = if level_with(s.hi.y) {
            Some(End::Near)
        } else if level_with(s.hi.y + s.reach.y) {
            Some(End::Far)
        } else {
            None
        };
        Presence {
            near: feet.clamp(s.lo, s.hi).distance(feet) < OPEN_DISTANCE,
            riding,
            waiting_at,
        }
    }

    /// Advances every mover and places the models. Returns the indices of
    /// those that started to move.
    fn move_models(&mut self, level: &Level, dt: f32) -> Vec<usize> {
        let mut started = Vec::new();
        for i in 0..self.sliders.len() {
            let presence = self.presence(&self.sliders[i]);
            self.sliders[i].mover.decide(presence, dt);
            let rider = presence.riding.then(|| self.walker.actor()).flatten();
            let next = self.sliders[i].mover.next_time(dt);
            let wait = self.would_hit(level, i, next, rider);
            let s = &mut self.sliders[i];
            if wait {
                s.mover.blocked();
            }
            if s.mover.advance(dt, wait) {
                started.push(i);
            }
        }
        let matrices = self.pose(level, None);
        self.world.place_models(level, &matrices);
        self.nodes = matrices;
        started
    }

    /// Whether slider `index` at motion time `time` would overlap an
    /// actor other than `rider` (requirement 4.4).
    fn would_hit(&self, level: &Level, index: usize, time: f32, rider: Option<ActorId>) -> bool {
        let s = &self.sliders[index];
        self.pose(level, Some((index, time)))
            .get(s.node)
            .is_some_and(|m| {
                self.world
                    .model_blockers(s.id, *m)
                    .iter()
                    .any(|&a| Some(a) != rider)
            })
    }

    /// The level's node matrices with every model at its motion time, or
    /// one model at another time.
    fn pose(&self, level: &Level, instead: Option<(usize, f32)>) -> Vec<Mat4> {
        let mut pose = Pose::rest(&level.scene);
        for (i, s) in self.sliders.iter().enumerate() {
            if let Some(a) = level.scene.animations.get(s.animation) {
                let time = match instead {
                    Some((index, time)) if index == i => time,
                    _ => s.mover.time(),
                };
                pose.apply(a, time, 1.0);
            }
        }
        pose.world_matrices(&level.scene, Mat4::IDENTITY)
    }
}

#[cfg(test)]
mod tests;
