//! The collision world: static level, moving models and actor boxes.

use std::collections::BTreeMap;
use std::fmt;

use rapier3d::geometry::TriMeshFlags;
use rapier3d::math::Pose;
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, RigidBodyBuilder, RigidBodyHandle,
    SharedShape,
};
use scene::glam::{Mat4, Vec3};
use scene::{Level, ModelId};

use crate::build::{Triangles, level_shapes};
use crate::convert::{pose_from_matrix, pose_to_matrix, to_rapier};
use crate::query::Hit;

/// An actor's box in a [`World`], by number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActorId(pub u32);

/// A level's triangles could not be made into a collision shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError {
    /// The model whose shape failed; model 0 is the static world.
    pub model: ModelId,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "collision shape of model {}: {}",
            self.model.0, self.message
        )
    }
}

impl std::error::Error for BuildError {}

struct ModelSlot {
    body: RigidBodyHandle,
    collider: Option<ColliderHandle>,
    /// The pose before the last call to `set_model_transform`.
    previous: Pose,
}

struct ActorSlot {
    collider: ColliderHandle,
    position: Vec3,
    min: Vec3,
    max: Vec3,
    /// Whether moves stop at the box; see [`World::set_actor_solid`].
    solid: bool,
}

/// The collision shapes of a level, and the actors in it.
///
/// Every change ([`set_model_transform`](Self::set_model_transform), the
/// actor methods) takes effect at once: the next query sees it.
pub struct World {
    pub(crate) rapier: PhysicsWorld,
    models: BTreeMap<ModelId, ModelSlot>,
    actors: BTreeMap<ActorId, ActorSlot>,
    next_actor: u32,
}

impl fmt::Debug for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("World")
            .field("models", &self.models.len())
            .field("actors", &self.actors.len())
            .finish_non_exhaustive()
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// Flags for every triangle mesh: shared corners are merged, and slivers
/// that cannot be hit are dropped.
fn mesh_flags() -> TriMeshFlags {
    TriMeshFlags::MERGE_DUPLICATE_VERTICES | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES
}

fn trimesh(model: ModelId, triangles: &Triangles) -> Result<SharedShape, BuildError> {
    let vertices = triangles.vertices.iter().map(|&v| to_rapier(v)).collect();
    SharedShape::trimesh_with_flags(vertices, triangles.indices.clone(), mesh_flags()).map_err(
        |e| BuildError {
            model,
            message: e.to_string(),
        },
    )
}

impl World {
    /// An empty world: nothing to hit.
    #[must_use]
    pub fn new() -> Self {
        Self {
            rapier: PhysicsWorld::new(),
            models: BTreeMap::new(),
            actors: BTreeMap::new(),
            next_actor: 0,
        }
    }

    /// The collision shapes of a level: its world mesh, and each moving
    /// model's mesh at the model's rest transform. Every drawn triangle
    /// blocks, from both sides.
    pub fn from_level(level: &Level) -> Result<Self, BuildError> {
        let mut world = Self::new();
        let (statics, models) = level_shapes(level);
        if !statics.is_empty() {
            let shape = trimesh(ModelId(0), &statics)?;
            let collider = ColliderBuilder::new(shape).user_data(Hit::World.encode());
            world.rapier.insert_collider(collider, None);
        }
        for model in models {
            let pose = pose_from_matrix(model.rest);
            let body = world
                .rapier
                .insert_body(RigidBodyBuilder::kinematic_position_based().pose(pose));
            let collider = if model.triangles.is_empty() {
                None
            } else {
                let shape = trimesh(model.id, &model.triangles)?;
                let collider = ColliderBuilder::new(shape).user_data(Hit::Model(model.id).encode());
                Some(world.rapier.insert_collider(collider, Some(body)))
            };
            world.models.insert(
                model.id,
                ModelSlot {
                    body,
                    collider,
                    previous: pose,
                },
            );
        }
        world.refresh();
        Ok(world)
    }

    /// Brings rapier's search structure up to date after a change.
    fn refresh(&mut self) {
        self.rapier.detect_collisions(&(), &());
    }

    /// The moving models, by number.
    pub fn models(&self) -> impl Iterator<Item = ModelId> + '_ {
        self.models.keys().copied()
    }

    /// Places a model: its node's world matrix, as
    /// [`scene::Pose::world_matrices`] gives it. Scale is ignored, since
    /// levels do not scale models. Returns `false` for an unknown model.
    ///
    /// The previous placement is kept for [`carry`](Self::carry), so a
    /// model should be placed once per physics step.
    pub fn set_model_transform(&mut self, id: ModelId, matrix: Mat4) -> bool {
        let Some(slot) = self.models.get_mut(&id) else {
            return false;
        };
        let Some(body) = self.rapier.bodies.get_mut(slot.body) else {
            return false;
        };
        slot.previous = *body.position();
        body.set_position(pose_from_matrix(matrix), true);
        self.refresh();
        true
    }

    /// Places every moving model of `level` from node world matrices, such
    /// as those of the level's [`scene::Pose`].
    pub fn place_models(&mut self, level: &Level, world_matrices: &[Mat4]) {
        let mut changed = false;
        for model in level.moving_models() {
            let (Some(slot), Some(&matrix)) = (
                self.models.get_mut(&model.id),
                world_matrices.get(model.node),
            ) else {
                continue;
            };
            if let Some(body) = self.rapier.bodies.get_mut(slot.body) {
                slot.previous = *body.position();
                body.set_position(pose_from_matrix(matrix), true);
                changed = true;
            }
        }
        if changed {
            self.refresh();
        }
    }

    fn model_pose(&self, id: ModelId) -> Option<&Pose> {
        let slot = self.models.get(&id)?;
        Some(self.rapier.bodies.get(slot.body)?.position())
    }

    /// A model's current placement, without scale.
    #[must_use]
    pub fn model_transform(&self, id: ModelId) -> Option<Mat4> {
        self.model_pose(id).map(pose_to_matrix)
    }

    /// Where a point fixed to a model is now, if it was at `point` before
    /// the model's last placement. Points on an unknown model stay put.
    #[must_use]
    pub fn carry(&self, id: ModelId, point: Vec3) -> Vec3 {
        let (Some(slot), Some(now)) = (self.models.get(&id), self.model_pose(id)) else {
            return point;
        };
        let local = slot.previous.inverse_transform_point(to_rapier(point));
        crate::convert::from_rapier(now.transform_point(local))
    }

    /// The solid actors whose boxes the model would overlap at `matrix`
    /// (requirement 4.4). The game decides whether to block, push or
    /// ignore them.
    #[must_use]
    pub fn model_blockers(&self, id: ModelId, matrix: Mat4) -> Vec<ActorId> {
        let Some(collider) = self
            .models
            .get(&id)
            .and_then(|s| s.collider)
            .and_then(|c| self.rapier.colliders.get(c))
        else {
            return Vec::new();
        };
        let only_actors = |_: ColliderHandle, c: &rapier3d::prelude::Collider| {
            Hit::decode(c.user_data).is_some_and(|h| matches!(h, Hit::Actor(_)) && self.blocks(h))
        };
        let filter = QueryFilter::default().predicate(&only_actors);
        let mut out: Vec<ActorId> = self
            .rapier
            .intersect_shape(pose_from_matrix(matrix), collider.shape(), filter)
            .filter_map(|(_, c)| match Hit::decode(c.user_data) {
                Some(Hit::Actor(a)) => Some(a),
                _ => None,
            })
            .collect();
        out.sort();
        out
    }

    /// Adds an actor's box: `min` and `max` are the box's corners as
    /// offsets from `position`. The box is solid: other queries hit it
    /// until it is removed or made not solid.
    pub fn add_actor(&mut self, position: Vec3, min: Vec3, max: Vec3) -> ActorId {
        let id = ActorId(self.next_actor);
        self.next_actor = self.next_actor.wrapping_add(1);
        let (lo, hi) = (min.min(max), min.max(max));
        let half = ((hi - lo) * 0.5).max(Vec3::splat(1e-4));
        let collider = ColliderBuilder::cuboid(half.x, half.y, half.z)
            .translation(to_rapier(position + (lo + hi) * 0.5))
            .user_data(Hit::Actor(id).encode());
        let collider = self.rapier.insert_collider(collider, None);
        self.actors.insert(
            id,
            ActorSlot {
                collider,
                position,
                min: lo,
                max: hi,
                solid: true,
            },
        );
        self.refresh();
        id
    }

    /// Moves an actor's box. Returns `false` for an unknown actor.
    pub fn set_actor_position(&mut self, id: ActorId, position: Vec3) -> bool {
        let Some(slot) = self.actors.get_mut(&id) else {
            return false;
        };
        let Some(collider) = self.rapier.colliders.get_mut(slot.collider) else {
            return false;
        };
        slot.position = position;
        collider.set_translation(to_rapier(position + (slot.min + slot.max) * 0.5));
        self.refresh();
        true
    }

    /// An actor's position and box corners (offsets from the position).
    #[must_use]
    pub fn actor(&self, id: ActorId) -> Option<(Vec3, Vec3, Vec3)> {
        self.actors.get(&id).map(|s| (s.position, s.min, s.max))
    }

    /// Makes an actor's box solid or not. Box sweeps, rays, the
    /// [`Walker`](crate::Walker) and [`model_blockers`](Self::model_blockers)
    /// pass through a box that is not solid, such as a pickup or a trigger;
    /// [`overlaps`](Self::overlaps) still reports it (the contents query,
    /// requirement 3.3). Returns `false` for an unknown actor.
    pub fn set_actor_solid(&mut self, id: ActorId, solid: bool) -> bool {
        self.actors.get_mut(&id).map(|s| s.solid = solid).is_some()
    }

    /// Whether an actor's box is solid; `None` for an unknown actor.
    #[must_use]
    pub fn actor_solid(&self, id: ActorId) -> Option<bool> {
        self.actors.get(&id).map(|s| s.solid)
    }

    /// Whether moves stop at `hit`: everything but actors that are not solid.
    pub(crate) fn blocks(&self, hit: Hit) -> bool {
        match hit {
            Hit::Actor(a) => self.actors.get(&a).is_some_and(|s| s.solid),
            Hit::World | Hit::Model(_) => true,
        }
    }

    /// Removes an actor's box. Returns `false` for an unknown actor.
    pub fn remove_actor(&mut self, id: ActorId) -> bool {
        let Some(slot) = self.actors.remove(&id) else {
            return false;
        };
        let removed = self.rapier.remove_collider(slot.collider).is_some();
        self.refresh();
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_meshes_are_named_in_the_error() {
        let flat = Triangles {
            vertices: vec![Vec3::ZERO; 3],
            indices: vec![[0, 1, 2]],
        };
        let out = trimesh(ModelId(4), &flat);
        if let Err(e) = out {
            assert_eq!(e.model, ModelId(4));
            assert!(e.to_string().starts_with("collision shape of model 4: "));
        }
        let error = BuildError {
            model: ModelId(2),
            message: "broken".into(),
        };
        assert_eq!(error.to_string(), "collision shape of model 2: broken");
    }
}
