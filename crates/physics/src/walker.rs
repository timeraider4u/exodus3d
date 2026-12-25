//! A walking character made of repeated box sweeps (requirement 3.7).

use scene::glam::Vec3;

use crate::query::{Contact, Filter, Hit};
use crate::world::{ActorId, World};

/// Skins of room kept when the walker looks for a floor: how far the box
/// is narrowed on each side, and how far below a step it reaches.
const FLOOR_SKINS: f32 = 4.0;
/// The part of a skin that a slide leans away from a surface it touches.
const LEAN_SKINS: f32 = 0.25;
/// How much further, in metres, a step-up must get than a plain slide to
/// be kept.
const STEP_GAIN: f32 = 1e-4;

/// How a [`Walker`] is shaped and moves. Lengths are in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkerSettings {
    /// The box's smallest corner, as an offset from the walker's position
    /// (its feet).
    pub min: Vec3,
    /// The box's largest corner.
    pub max: Vec3,
    /// The highest step it climbs without jumping.
    pub step_height: f32,
    /// The steepest floor it stands on, as the floor normal's smallest
    /// upward (Y) part: 0.7 allows slopes up to about 45°.
    pub min_floor_normal: f32,
    /// Downward acceleration in metres per second squared.
    pub gravity: f32,
    /// The gap it keeps to surfaces, so that it never starts a move
    /// touching one.
    pub skin: f32,
}

impl Default for WalkerSettings {
    /// A person-sized box: 0.6 m wide and 1.7 m tall (actors in the
    /// converted sample levels stand about 1.7 m), climbing 0.4 m steps.
    fn default() -> Self {
        Self {
            min: Vec3::new(-0.3, 0.0, -0.3),
            max: Vec3::new(0.3, 1.7, 0.3),
            step_height: 0.4,
            min_floor_normal: 0.7,
            gravity: 9.81,
            skin: 0.002,
        }
    }
}

/// A character that walks through a [`World`]: it slides along walls,
/// climbs steps, falls, and rides the model it stands on.
#[derive(Debug, Clone, PartialEq)]
pub struct Walker {
    /// Shape and movement settings.
    pub settings: WalkerSettings,
    /// The feet: the point the box corners are offsets from.
    pub position: Vec3,
    /// Current velocity; only its vertical part carries over between
    /// updates, the horizontal part is set by each [`update`](Self::update).
    pub velocity: Vec3,
    ground: Option<Contact>,
    actor: Option<ActorId>,
}

/// The result of a slide: where it ended and whether anything was hit.
struct Slide {
    end: Vec3,
    blocked: bool,
}

impl Walker {
    /// A walker at `position`, not yet known to stand on anything. It is
    /// not in the world, so other queries do not hit it.
    #[must_use]
    pub fn new(settings: WalkerSettings, position: Vec3) -> Self {
        Self {
            settings,
            position,
            velocity: Vec3::ZERO,
            ground: None,
            actor: None,
        }
    }

    /// A walker that also adds its box to `world` as an actor, so that
    /// other sweeps and rays hit it. Its own moves pass through the box.
    pub fn in_world(world: &mut World, settings: WalkerSettings, position: Vec3) -> Self {
        let actor = world.add_actor(position, settings.min, settings.max);
        Self {
            actor: Some(actor),
            ..Self::new(settings, position)
        }
    }

    /// The walker's actor box in the world, if it has one.
    #[must_use]
    pub fn actor(&self) -> Option<ActorId> {
        self.actor
    }

    /// The floor it stands on, as of the last update.
    #[must_use]
    pub fn ground(&self) -> Option<&Contact> {
        self.ground.as_ref()
    }

    /// Whether it stands on a floor.
    #[must_use]
    pub fn on_ground(&self) -> bool {
        self.ground.is_some()
    }

    /// Starts a jump with this upward speed, if it stands on a floor.
    pub fn jump(&mut self, speed: f32) -> bool {
        if self.ground.take().is_some() {
            self.velocity.y = speed;
            true
        } else {
            false
        }
    }

    fn filter(&self) -> Filter<'static> {
        Filter {
            skip_actor: self.actor,
            ..Filter::default()
        }
    }

    /// Moves along `motion` until something is hit, and stops `skin`
    /// short of it, measured along the hit surface's normal.
    fn advance(&self, world: &World, from: Vec3, motion: Vec3) -> (Vec3, Option<Contact>) {
        let s = &self.settings;
        self.advance_box(world, from, motion, (s.min, s.max))
    }

    fn advance_box(
        &self,
        world: &World,
        from: Vec3,
        motion: Vec3,
        shape: (Vec3, Vec3),
    ) -> (Vec3, Option<Contact>) {
        if motion.length_squared() <= f32::EPSILON * f32::EPSILON {
            return (from, None);
        }
        let skin = self.settings.skin;
        match world.sweep_box_with_gap(from, from + motion, shape, skin, &self.filter()) {
            None => (from + motion, None),
            Some(contact) => (from + motion * contact.fraction, Some(contact)),
        }
    }

    /// Moves straight down by up to `reach` onto a floor. The box is
    /// narrowed by a few skins, so that a wall it keeps its gap to is not
    /// met first.
    fn floor_below(&self, world: &World, position: Vec3, reach: f32) -> Option<(Vec3, Contact)> {
        let s = &self.settings;
        let inset = Vec3::new(s.skin * FLOOR_SKINS, 0.0, s.skin * FLOOR_SKINS);
        let narrow = (s.min.min(s.max) + inset, s.max.max(s.min) - inset);
        let (end, contact) = self.advance_box(world, position, Vec3::NEG_Y * reach, narrow);
        contact
            .filter(|c| self.is_floor(c.normal))
            .map(|c| (end, c))
    }

    fn is_floor(&self, normal: Vec3) -> bool {
        normal.y >= self.settings.min_floor_normal
    }

    /// Slides along every surface hit, for up to four contacts. Walls too
    /// steep to stand on count as vertical while on the ground, so that
    /// walking does not climb them.
    fn slide(&self, world: &World, start: Vec3, motion: Vec3, grounded: bool) -> Slide {
        let mut position = start;
        let mut remaining = motion;
        let mut planes: Vec<Vec3> = Vec::new();
        let mut blocked = false;
        for _ in 0..4 {
            if remaining.length_squared() <= 1e-12 {
                break;
            }
            let (end, contact) = self.advance(world, position, remaining);
            let done = (end - position).length();
            let length = remaining.length();
            position = end;
            let Some(contact) = contact else {
                break;
            };
            blocked = true;
            let mut normal = contact.normal;
            if normal == Vec3::ZERO {
                break; // stuck inside; nothing to slide along
            }
            if grounded && !self.is_floor(normal) && normal.y > 0.0 {
                normal = Vec3::new(normal.x, 0.0, normal.z).normalize_or(normal);
            }
            remaining *= ((length - done) / length).max(0.0);
            remaining -= normal * remaining.dot(normal);
            let mut away = normal;
            if let Some(&previous) = planes.last()
                && remaining.dot(previous) < 0.0
            {
                // Two walls meet: move along their crease, or stop.
                let crease = previous.cross(normal).normalize_or_zero();
                remaining = crease * crease.dot(remaining);
                away += previous;
            }
            // A move along a surface closer than the skin can read as one
            // into it, since contact normals carry rounding noise; leaning
            // a little away keeps the next sweep from stopping at once.
            remaining += away * (self.settings.skin * LEAN_SKINS);
            planes.push(normal);
        }
        Slide {
            end: position,
            blocked,
        }
    }

    /// A slide that also tries to step up: lift by the step height, slide,
    /// and settle back onto a floor; kept if it gets further.
    fn step_slide(&self, world: &World, start: Vec3, motion: Vec3, grounded: bool) -> Vec3 {
        let plain = self.slide(world, start, motion, grounded);
        if !grounded || !plain.blocked {
            return plain.end;
        }
        let lift = Vec3::Y * self.settings.step_height;
        let (raised, _) = self.advance(world, start, lift);
        let flat = Vec3::new(motion.x, 0.0, motion.z);
        let moved = self.slide(world, raised, flat, grounded).end;
        let drop = raised.y - start.y + self.settings.skin * FLOOR_SKINS;
        let horizontal = |p: Vec3| Vec3::new(p.x - start.x, 0.0, p.z - start.z).length();
        match self.floor_below(world, moved, drop) {
            Some((settled, _)) if horizontal(settled) > horizontal(plain.end) + STEP_GAIN => {
                settled
            }
            _ => plain.end,
        }
    }

    /// Moves the walker for `dt` seconds, walking with the horizontal
    /// velocity `walk` (its Y part is ignored).
    ///
    /// Before moving, a walker standing on a model moves with it, so the
    /// models should be placed for this step first.
    pub fn update(&mut self, world: &mut World, walk: Vec3, dt: f32) {
        if let Some(Contact {
            hit: Hit::Model(model),
            ..
        }) = self.ground
        {
            self.position = world.carry(model, self.position);
        }
        let grounded = self.ground.is_some();
        if grounded && self.velocity.y <= 0.0 {
            self.velocity.y = 0.0;
        } else {
            self.velocity.y -= self.settings.gravity * dt;
        }
        self.velocity.x = walk.x;
        self.velocity.z = walk.z;
        let start = self.position;
        let mut end = self.step_slide(world, start, self.velocity * dt, grounded);
        let mut ground = None;
        if grounded && self.velocity.y <= 0.0 {
            // Keep to the floor when walking down slopes and steps.
            if let Some((settled, floor)) = self.floor_below(world, end, self.settings.step_height)
            {
                end = settled;
                ground = Some(floor);
            }
        }
        if ground.is_none() && self.velocity.y <= 0.0 {
            ground = self
                .floor_below(world, end, self.settings.skin * FLOOR_SKINS)
                .map(|(_, floor)| floor);
        }
        if dt > 0.0 {
            let rose = (end.y - start.y) / dt;
            if self.velocity.y > 0.0 && rose < self.velocity.y * 0.5 {
                self.velocity.y = 0.0; // hit the ceiling
            }
        }
        if ground.is_some() {
            self.velocity.y = 0.0;
        }
        self.ground = ground;
        self.position = end;
        if let Some(actor) = self.actor {
            world.set_actor_position(actor, end);
        }
    }
}
