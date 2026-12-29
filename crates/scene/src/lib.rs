//! Engine-side scene data, loaded from glTF 2.0 binary files (`.glb`).
//!
//! A [`Scene`] holds what a `.glb` file describes, as plain data that the
//! renderer, physics and game code read: the node tree, triangle meshes,
//! materials with decoded images, lights, skins and animations. Nothing in
//! it talks to the GPU or opens files: bytes come from an
//! [`assets::AssetSource`] through [`load_scene`] or [`load_level`].
//!
//! On top of that:
//!
//! - [`Pose`] holds a changeable set of node transforms: posed from one
//!   animation or a blend of two, with single bones overridden, and turned
//!   into world and joint matrices for drawing (requirements 6.2–6.4 of
//!   `ENGINE_REQUIREMENTS.md`);
//! - [`Level`] reads what the level converter (`migrate levels`) stores in
//!   `extras`: the moving models with their motions, the sky settings and
//!   the entities grouped by class with typed fields (requirements 2.1–2.4,
//!   4.2, 4.3).
//!
//! [`Scene::to_glb`] writes a scene back as `.glb` bytes, for tools that
//! make levels and models; [`glb`] holds the builder it uses.
//!
//! Only embedded data is read: buffers from the binary chunk and PNG images
//! from buffer views, which is what the converters write. Coordinates are
//! glTF's: right-handed, Y up, metres.

mod animation;
mod entity;
mod error;
pub mod glb;
mod image;
mod level;
mod load;
mod material;
mod mesh;
mod pose;
mod scene;
mod transform;
mod write;

pub use animation::{Animation, Channel, Interpolation, Keys, Lerp, Track};
pub use entity::{Entities, Entity, EntityId, FieldDef, FieldType, Value};
pub use error::SceneError;
pub use image::Image;
pub use level::{DEFAULT_LIGHT_VALUE, LIGHT_CANDELA_PER_SQUARE_METRE, Level, Model, ModelId, Sky};
pub use material::{AlphaMode, Filter, Material, Sampler, TextureRef, Wrap};
pub use mesh::{Mesh, Primitive, transformed_box};
pub use pose::Pose;
pub use scene::{Light, LightKind, Node, PlacedLight, Scene, Skin};
pub use transform::Transform;

/// Re-exported so that users of this crate name the same math types.
pub use glam;

use assets::{AssetPath, AssetSource};

/// Loads and decodes the `.glb` file at `path`.
pub async fn load_scene(source: &impl AssetSource, path: &AssetPath) -> Result<Scene, SceneError> {
    let bytes = source.load(path).await?;
    Scene::from_glb(&bytes)
}

/// Loads a level written by `migrate levels`: the scene plus its models,
/// sky and entities.
pub async fn load_level(source: &impl AssetSource, path: &AssetPath) -> Result<Level, SceneError> {
    Ok(Level::new(load_scene(source, path).await?))
}
