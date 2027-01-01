//! The level editor's window, on egui and wgpu.
//!
//! A level window has four panes, each showing the level as a flat view
//! (Top, Front or Side) or through a movable camera (3D Wireframe or
//! Texture View), as `EDITOR_WORKFLOWS.md` 1.1 describes. The window only
//! turns mouse and keys into the `edit` crate's commands; the document
//! and its undo history are that crate's. The editor reads and writes a
//! level's `.map` and side file, and keeps the 3D view's camera in the
//! level's Camera entity. The Texture View draws a quick build of the
//! level with the engine's renderer. A command panel with six tabs is
//! docked at the window's side. In Selection mode, clicks, rectangles and
//! keys select brushes, faces and entities (1.4); the Move/Rotate
//! tool moves, turns and copies them, and the Scale and Shear tools
//! resize and slant them with handles (1.5). The Options menu sets the
//! grid and snapping (1.6).
//!
//! egui is drawn by a small painter of the editor's own, because no
//! egui-wgpu release works with wgpu 31 yet.

mod attributes;
mod dialog;
mod draw;
mod editor;
mod files;
mod gesture;
mod handles;
mod library;
mod mode;
mod outlines;
mod painter;
mod panes;
mod pick;
mod preview;
mod shell;
mod tabs;
mod textured;
mod view;

pub use editor::Editor;
pub use files::{FileError, MAP_EXTENSION};
pub use mode::{Mode, Tool};
pub use panes::{PANE_COUNT, Pane};
pub use shell::{RunError, Watch, run, run_watched};
pub use tabs::{TAB_COUNT, Tab};
pub use view::{Camera, Flat, FlatView};

/// Re-exported so that tests name the same types as the editor.
pub use egui;
