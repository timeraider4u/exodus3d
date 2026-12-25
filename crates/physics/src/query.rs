//! Box sweeps and ray tests (requirements 3.1, 3.2).

use rapier3d::math::Pose;
use rapier3d::parry::query::{ShapeCastOptions, ShapeCastStatus};
use rapier3d::prelude::{Collider, ColliderHandle, Cuboid, QueryFilter, Ray};
use scene::ModelId;
use scene::glam::Vec3;

use crate::convert::{from_rapier, to_rapier};
use crate::world::{ActorId, World};

/// What a query hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hit {
    /// The static level.
    World,
    /// A moving model, such as a door or a lift.
    Model(ModelId),
    /// An actor's box.
    Actor(ActorId),
}

const KIND_SHIFT: u32 = 64;

impl Hit {
    /// Packs the hit into a collider's user data.
    pub(crate) fn encode(self) -> u128 {
        match self {
            Self::World => 0,
            Self::Model(m) => (1u128 << KIND_SHIFT) | m.0 as u128,
            Self::Actor(a) => (2u128 << KIND_SHIFT) | u128::from(a.0),
        }
    }

    pub(crate) fn decode(data: u128) -> Option<Self> {
        let low = data & u128::from(u64::MAX);
        match data >> KIND_SHIFT {
            0 => Some(Self::World),
            1 => usize::try_from(low).ok().map(|m| Self::Model(ModelId(m))),
            2 => u32::try_from(low).ok().map(|a| Self::Actor(ActorId(a))),
            _ => None,
        }
    }
}

/// The first contact of a sweep or ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Where the moving box first touches, in world space.
    pub point: Vec3,
    /// The surface's unit normal, facing against the move. Zero when the
    /// box started inside something and no normal could be found.
    pub normal: Vec3,
    /// The surface plane's distance from the origin along `normal`, so
    /// that points `p` on the plane have `normal.dot(p) == distance`.
    pub distance: f32,
    /// How much of the move was done before the contact, 0 to 1.
    pub fraction: f32,
    /// What was hit.
    pub hit: Hit,
    /// Whether the box already overlapped what it hit at the start.
    pub started_inside: bool,
}

/// Which shapes a query may hit (requirement 3.1). The default hits
/// everything.
#[derive(Clone, Copy, Default)]
pub struct Filter<'a> {
    /// Pass through moving models.
    pub ignore_models: bool,
    /// Pass through all actors.
    pub ignore_actors: bool,
    /// Pass through this one actor, usually the one doing the query.
    pub skip_actor: Option<ActorId>,
    /// Hit only the actors for which this returns `true`.
    pub actor_test: Option<&'a dyn Fn(ActorId) -> bool>,
}

impl std::fmt::Debug for Filter<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Filter")
            .field("ignore_models", &self.ignore_models)
            .field("ignore_actors", &self.ignore_actors)
            .field("skip_actor", &self.skip_actor)
            .field("actor_test", &self.actor_test.is_some())
            .finish()
    }
}

impl Filter<'_> {
    /// A filter that hits everything except one actor.
    #[must_use]
    pub fn skipping(actor: ActorId) -> Self {
        Self {
            skip_actor: Some(actor),
            ..Self::default()
        }
    }

    fn accepts(&self, hit: Hit) -> bool {
        match hit {
            Hit::World => true,
            Hit::Model(_) => !self.ignore_models,
            Hit::Actor(a) => {
                !self.ignore_actors
                    && self.skip_actor != Some(a)
                    && self.actor_test.is_none_or(|test| test(a))
            }
        }
    }
}

fn hit_of(collider: &Collider) -> Option<Hit> {
    Hit::decode(collider.user_data)
}

/// Turns a normal to face against `motion`, as a surface hit by a move
/// faces the mover; triangle meshes are hit from both sides.
fn facing(normal: Vec3, motion: Vec3) -> Vec3 {
    let n = normal.normalize_or_zero();
    if n.dot(motion) > 0.0 { -n } else { n }
}

fn contact(point: Vec3, normal: Vec3, fraction: f32, hit: Hit, inside: bool) -> Contact {
    Contact {
        point,
        normal,
        distance: normal.dot(point),
        fraction: fraction.clamp(0.0, 1.0),
        hit,
        started_inside: inside,
    }
}

impl World {
    /// Whether a sweep or ray stops at `collider`: the filter accepts it
    /// and it is solid.
    fn stops(&self, collider: &Collider, filter: &Filter<'_>) -> bool {
        hit_of(collider).is_some_and(|h| filter.accepts(h) && self.blocks(h))
    }

    /// Moves the box with corners `position + min` and `position + max`
    /// from `start` to `end` and reports the first contact, or `None` if
    /// the whole move is free (requirement 3.1). The box keeps its axes
    /// aligned with the world's. Actors that are not solid are passed
    /// through, as by rays.
    ///
    /// A box that starts inside something and moves out of it is not
    /// stopped by it, so that a mover pushed into a wall can leave.
    #[must_use]
    pub fn sweep_box(
        &self,
        start: Vec3,
        end: Vec3,
        min: Vec3,
        max: Vec3,
        filter: &Filter<'_>,
    ) -> Option<Contact> {
        self.sweep_box_with_gap(start, end, (min, max), 0.0, filter)
    }

    /// A box sweep that stops `gap` short of what it hits, measured along
    /// the surface normal. A box that starts closer than `gap` is stopped
    /// at once only if it moves towards the surface, so that it can slide
    /// along it.
    pub(crate) fn sweep_box_with_gap(
        &self,
        start: Vec3,
        end: Vec3,
        (min, max): (Vec3, Vec3),
        gap: f32,
        filter: &Filter<'_>,
    ) -> Option<Contact> {
        let (lo, hi) = (min.min(max), min.max(max));
        let half = (hi - lo) * 0.5;
        if half.max_element() <= 0.0 {
            return self.ray(start + lo, end + lo, filter);
        }
        let center = (lo + hi) * 0.5;
        let motion = end - start;
        let shape = Cuboid::new(to_rapier(half.max(Vec3::splat(1e-5))));
        let accept = |_: ColliderHandle, c: &Collider| self.stops(c, filter);
        let query = QueryFilter::default().predicate(&accept);
        let from = Pose::from_translation(to_rapier(start + center));
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            target_distance: gap.max(0.0),
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let (handle, cast) =
            self.rapier
                .cast_shape(&from, to_rapier(motion), &shape, options, query)?;
        let hit = self.rapier.colliders.get(handle).and_then(hit_of)?;
        let inside = cast.status == ShapeCastStatus::PenetratingOrWithinTargetDist;
        let normal = facing(from_rapier(cast.normal1), motion);
        Some(contact(
            from_rapier(cast.witness1),
            normal,
            cast.time_of_impact,
            hit,
            inside,
        ))
    }

    /// The first contact of the segment from `start` to `end`, or `None`
    /// (requirement 3.2). A ray that starts inside an actor's box hits it
    /// at fraction 0 with a zero normal.
    #[must_use]
    pub fn ray(&self, start: Vec3, end: Vec3, filter: &Filter<'_>) -> Option<Contact> {
        let motion = end - start;
        if motion.length_squared() == 0.0 {
            return None;
        }
        let accept = |_: ColliderHandle, c: &Collider| self.stops(c, filter);
        let query = QueryFilter::default().predicate(&accept);
        let ray = Ray::new(to_rapier(start), to_rapier(motion));
        let (handle, hit) = self
            .rapier
            .cast_ray_and_get_normal(&ray, 1.0, true, query)?;
        let what = self.rapier.colliders.get(handle).and_then(hit_of)?;
        let fraction = hit.time_of_impact;
        let normal = facing(from_rapier(hit.normal), motion);
        Some(contact(
            start + motion * fraction,
            normal,
            fraction,
            what,
            fraction == 0.0 && normal == Vec3::ZERO,
        ))
    }

    /// Everything the box with corners `position + min`, `position + max`
    /// overlaps, each once (the actor part of requirement 3.3). Actors that
    /// are not solid are reported too.
    #[must_use]
    pub fn overlaps(&self, position: Vec3, min: Vec3, max: Vec3, filter: &Filter<'_>) -> Vec<Hit> {
        let (lo, hi) = (min.min(max), min.max(max));
        let half = ((hi - lo) * 0.5).max(Vec3::splat(1e-5));
        let shape = Cuboid::new(to_rapier(half));
        let at = Pose::from_translation(to_rapier(position + (lo + hi) * 0.5));
        let accept = |_: ColliderHandle, c: &Collider| hit_of(c).is_some_and(|h| filter.accepts(h));
        let query = QueryFilter::default().predicate(&accept);
        let mut out: Vec<Hit> = Vec::new();
        for (_, collider) in self.rapier.intersect_shape(at, &shape, query) {
            if let Some(hit) = hit_of(collider)
                && !out.contains(&hit)
            {
                out.push(hit);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_round_trip_through_user_data() {
        for hit in [
            Hit::World,
            Hit::Model(ModelId(7)),
            Hit::Actor(ActorId(u32::MAX)),
        ] {
            assert_eq!(Hit::decode(hit.encode()), Some(hit));
        }
        assert_eq!(Hit::decode(3u128 << KIND_SHIFT), None);
    }

    #[test]
    fn normals_face_against_the_move() {
        assert_eq!(facing(Vec3::Y, Vec3::NEG_Y), Vec3::Y);
        assert_eq!(facing(Vec3::Y, Vec3::Y), Vec3::NEG_Y);
        assert_eq!(facing(Vec3::ZERO, Vec3::Y), Vec3::ZERO);
    }

    #[test]
    fn filters_pick_what_may_be_hit() {
        let a = ActorId(1);
        let b = ActorId(2);
        assert!(Filter::default().accepts(Hit::Actor(a)));
        assert!(!Filter::skipping(a).accepts(Hit::Actor(a)));
        assert!(Filter::skipping(a).accepts(Hit::Actor(b)));
        let only_b = |id: ActorId| id == b;
        let test = Filter {
            actor_test: Some(&only_b),
            ..Filter::default()
        };
        assert!(!test.accepts(Hit::Actor(a)) && test.accepts(Hit::Actor(b)));
        let no_models = Filter {
            ignore_models: true,
            ignore_actors: true,
            ..Filter::default()
        };
        assert!(!no_models.accepts(Hit::Model(ModelId(1))));
        assert!(!no_models.accepts(Hit::Actor(a)));
        assert!(no_models.accepts(Hit::World));
        assert!(format!("{test:?}").contains("actor_test: true"));
    }
}
