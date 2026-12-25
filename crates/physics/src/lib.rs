//! Collision queries against a level, built on rapier3d.
//!
//! A [`World`] holds a level's collision shapes: the static world as one
//! triangle mesh, each moving model (door, lift) as a triangle mesh placed
//! at the transform the game gives it, and actors as axis-aligned boxes.
//! On it the game runs the queries of `ENGINE_REQUIREMENTS.md` section 3:
//!
//! - [`World::sweep_box`] moves a box along a segment and reports the first
//!   contact: point, plane, fraction of the move done, and what was hit
//!   (requirement 3.1), filtered by a [`Filter`];
//! - [`World::ray`] is the same with a zero-size box (3.2);
//! - [`World::set_model_transform`] places a model, so that later queries
//!   meet it where it now is (3.5, 4.1), and [`World::model_blockers`]
//!   reports the actors a model's move would hit (4.4);
//! - [`World::set_actor_solid`] makes an actor's box not solid, as for a
//!   pickup or a trigger: moves pass through it, and [`World::overlaps`]
//!   still reports it (3.3).
//!
//! [`Walker`] is a walking character built from repeated box sweeps, as
//! requirement 3.7 describes: it slides along walls, climbs low steps,
//! falls under gravity and rides the model it stands on.
//!
//! Coordinates are those of [`scene`]: right-handed, Y up, metres. Shapes
//! come from a [`scene::Level`]'s meshes; this crate opens no files.
//! Content flags (requirements 3.3–3.4) are not in the converted levels
//! yet, so every drawn face blocks.

mod build;
mod convert;
mod query;
mod walker;
mod world;

pub use query::{Contact, Filter, Hit};
pub use walker::{Walker, WalkerSettings};
pub use world::{ActorId, BuildError, World};

/// Re-exported so that users of this crate name the same math types.
pub use scene::glam;
