//! The level editor's window, on egui and wgpu.
//!
//! A level window has four panes, each showing the level as a flat view
//! (Top, Front or Side) or through a movable camera (3D Wireframe or
//! Texture View), as `EDITOR_WORKFLOWS.md` 1.1 describes. The window only
//! turns mouse and keys into the `edit` crate's commands; the document,
//! its undo history and its files are that crate's.
//!
//! egui is drawn by a small painter of the editor's own, because no
//! egui-wgpu release works with wgpu 31 yet.

mod draw;
mod editor;
mod mode;
mod outlines;
mod painter;
mod panes;
mod shell;
mod view;

pub use editor::Editor;
pub use mode::Mode;
pub use panes::{PANE_COUNT, Pane};
pub use shell::{RunError, Watch, run, run_watched};
pub use view::{Camera, Flat, FlatView};

/// Re-exported so that tests name the same types as the editor.
pub use egui;
