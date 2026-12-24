//! The one way engine crates load assets.
//!
//! Engine crates never open files themselves. They take an [`AssetSource`]
//! and ask it for bytes by [`AssetPath`]. The program picks the source:
//!
//! - `DiskSource` reads from a folder (native builds only);
//! - `WebSource` fetches over HTTP (browser builds only);
//! - [`MemorySource`] serves bytes held in memory, for tests and for assets
//!   built into the program.
//!
//! Loading is asynchronous so that the browser's main thread never blocks,
//! and no source needs threads.

mod error;
mod memory;
mod path;
mod source;

#[cfg(not(target_arch = "wasm32"))]
mod disk;
#[cfg(target_arch = "wasm32")]
mod web;

pub use error::AssetError;
pub use memory::MemorySource;
pub use path::AssetPath;
pub use source::AssetSource;

#[cfg(not(target_arch = "wasm32"))]
pub use disk::DiskSource;
#[cfg(target_arch = "wasm32")]
pub use web::WebSource;
