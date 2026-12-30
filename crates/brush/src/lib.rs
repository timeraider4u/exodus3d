//! Brush geometry and the editor's level files.
//!
//! - [`geometry`]: planes, convex polygons and convex solids, in `f64`.
//! - [`csg`]: cutting one convex solid out of another.
//! - [`map`]: Valve 220 `.map` files, read and written.
//! - [`extras`]: the side file, `<name>.extras.json`, with what a `.map`
//!   cannot hold: face and brush properties, model motions, groups and
//!   compiler settings.
//! - [`motion`]: key curves of moving models (spec 5.10).
//! - [`shapes`]: new brushes from a few settings, such as boxes.
//! - [`texture`]: the old editor's texture projection (spec 6.6a).
//! - [`Level`]: a `.map` with its side file, checked to belong together.
//! - [`build`]: a level to the scene the engine plays, with a leak check
//!   ([`leak`]).
//!
//! Levels are in the map's axes and units: Z up, one unit is one texture
//! pixel at scale 1 and stands for one centimetre in the engine. Nothing
//! here opens files: callers pass and receive text.

pub mod build;
pub mod csg;
pub mod extras;
pub mod geometry;
pub mod leak;
mod level;
pub mod map;
pub mod motion;
pub mod shapes;
pub mod texture;

pub use level::{Level, LevelError};
