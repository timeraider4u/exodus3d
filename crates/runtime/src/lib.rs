//! Window, game loop and input, on winit and the `render` crate.
//!
//! A game implements [`Game`] and hands it to [`run`]. The runtime opens a
//! window (a canvas in a browser), starts the renderer, and then calls the
//! game every frame:
//!
//! 1. it polls the work the game started with [`App::spawn`], such as
//!    loading a level through an `AssetSource`, so loading never blocks
//!    and needs no threads; the game draws a loading screen until its
//!    [`Task`] is ready;
//! 2. it calls [`Game::update`] zero or more times with a fixed step
//!    ([`Config::fixed_step`], 1/60 s by default), for physics and game
//!    rules;
//! 3. it calls [`Game::draw`] once, which draws with [`App::render`].
//!
//! What it covers from `ENGINE_REQUIREMENTS.md`: a high-resolution clock
//! and frame time (9.1, [`Time`]); keyboard state and events, mouse
//! buttons, pointer position, and mouse look with a hidden, captured
//! pointer (9.2, [`Input`], [`App::set_mouse_look`]); loading while running
//! (1.6, [`App::spawn`]); and frame statistics (11.2, [`App::stats`],
//! [`App::fps`]).
//!
//! The same code runs natively and in browsers. In a browser the window is
//! a canvas added to the page, filling it; [`run`] returns at once and the
//! browser drives the frames. WebGPU is used where the browser has it, and
//! WebGL2 elsewhere; `?backend=webgl2` or `?backend=webgpu` in the page
//! address keeps to one ([`App::backend`] tells which runs).

mod app;
mod clock;
mod input;
#[cfg(any(target_arch = "wasm32", test))]
mod page;
mod pointer;
mod tasks;
#[cfg(target_arch = "wasm32")]
mod web;
mod window;

use std::time::Duration;

pub use app::App;
pub use clock::{MAX_FRAME_TIME, Time, now};
pub use input::Input;
pub use tasks::Task;
pub use window::{RunError, run};

/// Re-exported so that games name the same types as the runtime.
pub use render;
pub use scene;
pub use scene::glam;
/// Physical keys and mouse buttons, as [`Input`] names them.
pub use winit::event::MouseButton;
pub use winit::keyboard::KeyCode;

/// A game, as the runtime drives it. Every method has an empty default.
pub trait Game: 'static {
    /// Called once, after the renderer has started and before the first
    /// update. A good place to start loading.
    fn init(&mut self, app: &mut App) {
        let _ = app;
    }

    /// One fixed update of `step` seconds ([`Config::fixed_step`]).
    fn update(&mut self, app: &mut App, step: f32) {
        let _ = (app, step);
    }

    /// Draws the frame with [`App::render`]. Without a render the window
    /// shows the clear colour.
    fn draw(&mut self, app: &mut App) {
        let _ = app;
    }
}

/// How to open the window and run the loop.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Window title.
    pub title: String,
    /// Inner window size in logical pixels. Ignored in a browser, where the
    /// canvas fills the page.
    pub size: (u32, u32),
    /// Length of one fixed update.
    pub fixed_step: Duration,
    /// Most fixed updates in one frame. A slower machine runs the game
    /// slower rather than falling further behind.
    pub max_steps_per_frame: u32,
    /// Wait for the display before showing each frame (no tearing, at most
    /// the display's frame rate).
    pub vsync: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            title: "exodus3d".to_owned(),
            size: (1280, 720),
            fixed_step: Duration::from_secs(1) / 60,
            max_steps_per_frame: 8,
            vsync: true,
        }
    }
}
