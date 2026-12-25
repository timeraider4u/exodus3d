//! The renderer: draws scenes with wgpu, within WebGL2 limits so that the
//! same code runs in browsers.
//!
//! A program uploads [`scene::Scene`]s once with
//! [`Renderer::upload_model`], then describes each [`Frame`]: a
//! [`Camera`], the [`PointLight`]s, the models to draw with their node
//! matrices (from [`scene::Pose`] for animated ones), optional distance
//! [`Fog`] and a 2D [`Overlay`]. [`Renderer::render`] draws it into a
//! texture view and returns [`FrameStats`].
//!
//! What it covers from `ENGINE_REQUIREMENTS.md`: 7.1 (camera into a view),
//! 7.2 (zoom field of view), 7.4 (point lights, up to
//! [`MAX_LIGHTS_PER_DRAW`] per piece, chosen per piece from any number in
//! the frame), 7.5 in part (transparent, masked and sky surfaces), 7.9
//! (distance fog), 7.10 (far clip), 7.11 (gamma), 7.12 (overlay images
//! and bitmap-font text) and 11.2 (frame statistics). Skinned actors are
//! drawn on the GPU (6.1, 6.2) with up to 128 joints.
//!
//! Lighting has no shadows. Large meshes are split into 8 m cells at
//! upload, so that each cell is lit by the lights near it and cells out of
//! view are skipped.

mod camera;
mod chunk;
mod color;
mod frame;
mod gpu;
mod lights;
mod mips;
mod model;
mod overlay;
mod overlay_gpu;
mod pipeline;
mod renderer;
mod texture;

pub use camera::Camera;
pub use frame::{DrawItem, Fog, Frame, FrameStats};
pub use gpu::{RenderError, limits, request_device};
pub use lights::{MAX_LIGHTS_PER_DRAW, PointLight};
pub use overlay::{BitmapFont, Overlay, Quad, Rgba, WHITE};
pub use renderer::{ImageHandle, ModelHandle, Renderer};

/// Re-exported so that programs use the same wgpu as the renderer.
pub use wgpu;
