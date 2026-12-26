//! The arena game's assets and the names that tie them to the game.
//!
//! [`make`] builds every asset (the test level, the crystal model and the
//! sounds) as file bytes; the `make-assets` program writes them into the
//! `assets` folder, where they are committed. The game itself (`src/main.rs`)
//! only loads those files through the engine, as it would load any other
//! level and sounds. [`names`] holds what both sides must agree on.

pub mod make;
pub mod names;
