//! What the game sees of the runtime, and the loop that drives it.

use std::future::Future;

use render::{Frame, FrameStats, Renderer, wgpu};
use web_time::Instant;

use crate::clock::{FixedStep, Time};
use crate::input::Input;
use crate::tasks::{Task, Tasks};
use crate::{Config, Game};

/// The runtime as the game sees it: input, time, the renderer, loading
/// work, and requests to the window.
pub struct App {
    renderer: Renderer,
    backend: wgpu::Backend,
    /// Input since the last update, which updates see.
    update_input: Input,
    /// Input since the last draw, which draws see.
    draw_input: Input,
    drawing: bool,
    time: Time,
    tasks: Tasks,
    size: (u32, u32),
    target: Option<wgpu::TextureView>,
    rendered: bool,
    stats: FrameStats,
    fps: f32,
    pub(crate) requests: Requests,
}

/// What the game asked of the window since the window last looked.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Requests {
    pub(crate) exit: bool,
    pub(crate) mouse_look: bool,
    pub(crate) title: Option<String>,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("size", &self.size)
            .field("time", &self.time)
            .field("tasks", &self.tasks)
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl App {
    pub(crate) fn new(
        renderer: Renderer,
        backend: wgpu::Backend,
        size: (u32, u32),
        step: f32,
    ) -> Self {
        Self {
            renderer,
            backend,
            update_input: Input::default(),
            draw_input: Input::default(),
            drawing: false,
            time: Time {
                delta: 0.0,
                elapsed: 0.0,
                step,
                blend: 0.0,
                frame: 0,
            },
            tasks: Tasks::default(),
            size,
            target: None,
            rendered: false,
            stats: FrameStats::default(),
            fps: 0.0,
            requests: Requests::default(),
        }
    }

    /// The renderer, to upload models and images.
    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// The graphics interface the renderer draws with, such as
    /// `BrowserWebGpu`, or `Gl` for WebGL2 in a browser.
    pub fn backend(&self) -> wgpu::Backend {
        self.backend
    }

    /// Keyboard and mouse. In [`Game::update`], "pressed", "released",
    /// mouse motion and the wheel count what happened since the previous
    /// update, so each press reaches exactly one update even when a frame
    /// runs several or none. In [`Game::draw`] they count what happened
    /// since the previous draw, which suits mouse look.
    pub fn input(&self) -> &Input {
        if self.drawing {
            &self.draw_input
        } else {
            &self.update_input
        }
    }

    /// Passes an input event to both views.
    pub(crate) fn feed(&mut self, event: impl Fn(&mut Input)) {
        event(&mut self.update_input);
        event(&mut self.draw_input);
    }

    /// Frame time, elapsed time and the fixed step.
    pub fn time(&self) -> &Time {
        &self.time
    }

    /// The drawing area in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Starts work that runs alongside the game, such as loading a level
    /// (requirement 1.6). It is polled before every frame; the game checks
    /// the returned [`Task`] and draws a loading screen until it is ready.
    pub fn spawn<T: 'static>(&mut self, work: impl Future<Output = T> + 'static) -> Task<T> {
        self.tasks.spawn(work)
    }

    /// Number of spawned tasks not finished yet.
    pub fn pending_tasks(&self) -> usize {
        self.tasks.pending()
    }

    /// Draws `frame` into the window. Only does something inside
    /// [`Game::draw`]; a later call in the same draw draws over the first.
    /// A draw that renders nothing shows the clear colour.
    pub fn render(&mut self, frame: &Frame<'_>) -> FrameStats {
        let Some(target) = &self.target else {
            return FrameStats::default();
        };
        self.stats = self.renderer.render(target, self.size, frame);
        self.rendered = true;
        self.stats
    }

    /// What the last [`App::render`] drew (requirement 11.2).
    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    /// Frames per second, smoothed over about half a second.
    pub fn fps(&self) -> f32 {
        self.fps
    }

    /// Turns mouse look on or off. While on, the pointer is hidden and held
    /// in the window, and [`Input::mouse_motion`] gives the movement.
    ///
    /// A browser locks the pointer only right after a click, so there mouse
    /// look takes effect when it is turned on in answer to a click (in the
    /// update that sees the press), or else at the next click. When the
    /// browser gives the pointer back, as it does on Escape, mouse look
    /// turns off.
    pub fn set_mouse_look(&mut self, on: bool) {
        self.requests.mouse_look = on;
    }

    /// Whether mouse look is on: asked for, and not ended by the browser.
    pub fn mouse_look(&self) -> bool {
        self.requests.mouse_look
    }

    /// Sets the window title.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.requests.title = Some(title.into());
    }

    /// Ends the program after this frame. In a browser the page stays and
    /// the game loop stops.
    pub fn exit(&mut self) {
        self.requests.exit = true;
    }

    pub(crate) fn set_size(&mut self, size: (u32, u32)) {
        self.size = (size.0.max(1), size.1.max(1));
    }
}

/// Runs a game: one call per frame, independent of the window.
pub(crate) struct Runner<G> {
    pub(crate) game: G,
    pub(crate) app: App,
    clock: FixedStep,
    started: bool,
}

impl<G: Game> Runner<G> {
    pub(crate) fn new(game: G, app: App, config: &Config) -> Self {
        Self {
            game,
            app,
            clock: FixedStep::new(config.fixed_step, config.max_steps_per_frame),
            started: false,
        }
    }

    /// One frame at `now`: background work, fixed updates, then the draw
    /// into `target`.
    pub(crate) fn frame(&mut self, now: Instant, target: Option<wgpu::TextureView>) {
        if !self.started {
            self.started = true;
            self.game.init(&mut self.app);
        }
        self.app.tasks.poll();
        let steps = self.clock.begin(now);
        self.app.time = self.clock.time();
        if self.app.time.delta > 0.0 {
            let fps = 1.0 / self.app.time.delta;
            let k = (self.app.time.delta * 2.0).min(1.0);
            self.app.fps = if self.app.fps == 0.0 {
                fps
            } else {
                self.app.fps + (fps - self.app.fps) * k
            };
        }
        let step = self.app.time.step;
        for _ in 0..steps {
            self.game.update(&mut self.app, step);
            self.app.update_input.end_frame();
        }
        self.app.target = target;
        self.app.rendered = false;
        self.app.drawing = true;
        self.game.draw(&mut self.app);
        self.app.drawing = false;
        if !self.app.rendered && self.app.target.is_some() {
            self.app.render(&Frame::default());
        }
        self.app.target = None;
        self.app.draw_input.end_frame();
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
