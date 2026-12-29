//! Brush geometry and the editor's level files.
//!
//! - [`geometry`]: planes, convex polygons and convex solids, in `f64`.
//! - [`csg`]: cutting one convex solid out of another.
//! - [`map`]: Valve 220 `.map` files, read and written.
//! - [`extras`]: the side file, `<name>.extras.json`, with what a `.map`
//!   cannot hold: face and brush properties, model motions, groups and
//!   compiler settings.
//! - [`Level`]: a `.map` with its side file, checked to belong together.
//!
//! Levels are in the map's axes and units: Z up, one unit is one texture
//! pixel at scale 1 and stands for one centimetre in the engine. Nothing
//! here opens files: callers pass and receive text.

pub mod csg;
pub mod extras;
pub mod geometry;
mod level;
pub mod map;

pub use level::{Level, LevelError};
