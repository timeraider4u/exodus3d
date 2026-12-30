//! The winit window, the wgpu surface, and the events that feed the game.
//!
//! The graphics device starts asynchronously, because browsers only offer
//! it that way. Until it is ready the window shows nothing and the game is
//! not called. Frames are driven by redraw requests: each frame asks for
//! the next, so the loop runs at the display rate natively and with
//! `requestAnimationFrame` in a browser.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use render::{Renderer, wgpu};
use scene::glam::Vec2;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

use crate::app::{App, Runner};
use crate::input::Input;
use crate::pointer::Pointer;
#[cfg(target_arch = "wasm32")]
use crate::web::report;
use crate::{Config, Game, clock};

/// Pixels of a touchpad scroll that count as one wheel line.
const PIXELS_PER_LINE: f64 = 40.0;

/// Why the game could not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The window system could not start or open a window.
    Window(String),
    /// No graphics device could draw into the window.
    Graphics(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Window(why) => write!(f, "cannot open a window: {why}"),
            Self::Graphics(why) => write!(f, "cannot start graphics: {why}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Opens the window and runs `game` until it exits or the window closes.
///
/// Natively this returns when the game ends. In a browser it returns at
/// once and the page keeps the game running; errors there go to the
/// browser console.
pub fn run<G: Game>(config: Config, game: G) -> Result<(), RunError> {
    let event_loop = EventLoop::new().map_err(|e| RunError::Window(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let shell = Shell {
        display: event_loop.owned_display_handle(),
        config,
        game: Some(game),
        state: State::Idle,
        error: None,
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut shell = shell;
        event_loop
            .run_app(&mut shell)
            .map_err(|e| RunError::Window(e.to_string()))?;
        shell.error.map_or(Ok(()), Err)
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(shell);
        Ok(())
    }
}

type GpuStart = Pin<Box<dyn Future<Output = Result<Gpu, RunError>>>>;

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    backend: wgpu::Backend,
}

enum State<G> {
    Idle,
    Starting {
        window: Arc<Window>,
        start: GpuStart,
    },
    Running {
        window: Arc<Window>,
        gpu: Box<Gpu>,
        runner: Box<Runner<G>>,
        pointer: Pointer,
    },
    Done,
}

struct Shell<G> {
    display: OwnedDisplayHandle,
    config: Config,
    game: Option<G>,
    state: State<G>,
    error: Option<RunError>,
}

impl<G: Game> Shell<G> {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: RunError) {
        report(&error);
        self.error = Some(error);
        self.state = State::Done;
        event_loop.exit();
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), RunError> {
        let (w, h) = self.config.size;
        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(w, h));
        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use winit::platform::web::WindowAttributesExtWebSys;
            attributes.with_append(true)
        };
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| RunError::Window(e.to_string()))?,
        );
        #[cfg(target_arch = "wasm32")]
        crate::web::fill_page(&window);
        let start = Box::pin(start_gpu(
            self.display.clone(),
            Arc::clone(&window),
            self.config.vsync,
        ));
        window.request_redraw();
        self.state = State::Starting { window, start };
        Ok(())
    }

    /// Polls the graphics start; once it is ready, the game begins.
    fn poll_start(&mut self, event_loop: &ActiveEventLoop) {
        let State::Starting { window, start } = &mut self.state else {
            return;
        };
        let mut cx = Context::from_waker(Waker::noop());
        let gpu = match start.as_mut().poll(&mut cx) {
            Poll::Pending => {
                window.request_redraw();
                return;
            }
            Poll::Ready(Err(error)) => return self.fail(event_loop, error),
            Poll::Ready(Ok(gpu)) => gpu,
        };
        let window = Arc::clone(window);
        let Some(game) = self.game.take() else {
            return;
        };
        let renderer = Renderer::new(gpu.device.clone(), gpu.queue.clone(), gpu.config.format);
        let size = (gpu.config.width, gpu.config.height);
        let step = self.config.fixed_step.as_secs_f32();
        let app = App::new(renderer, gpu.backend, size, step);
        let runner = Box::new(Runner::new(game, app, &self.config));
        window.request_redraw();
        self.state = State::Running {
            window,
            gpu: Box::new(gpu),
            runner,
            pointer: Pointer::default(),
        };
    }
}

impl<G: Game> ApplicationHandler for Shell<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if matches!(self.state, State::Idle)
            && let Err(error) = self.open(event_loop)
        {
            self.fail(event_loop, error);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            self.state = State::Done;
            event_loop.exit();
            return;
        }
        if matches!(self.state, State::Starting { .. }) {
            if matches!(event, WindowEvent::RedrawRequested) {
                self.poll_start(event_loop);
            }
            return;
        }
        let State::Running {
            window,
            gpu,
            runner,
            pointer,
        } = &mut self.state
        else {
            return;
        };
        let app = &mut runner.app;
        match event {
            WindowEvent::RedrawRequested => {
                frame(window, gpu, runner, pointer);
                if runner.app.requests.exit {
                    self.state = State::Done;
                    event_loop.exit();
                } else {
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                resize(gpu, size);
                app.set_size((gpu.config.width, gpu.config.height));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    app.feed(|i| i.key(code, down, event.repeat));
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                app.feed(|i| i.button(button, down));
                if down {
                    pointer.clicked(window, &app.requests);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = Vec2::new(position.x as f32, position.y as f32);
                app.feed(|i| i.cursor_moved(Some(at)));
            }
            WindowEvent::CursorLeft { .. } => app.feed(|i| i.cursor_moved(None)),
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / PIXELS_PER_LINE) as f32,
                };
                app.feed(|i| i.scroll(lines));
            }
            WindowEvent::Focused(false) => {
                app.feed(Input::release_all);
                pointer.release(window);
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (State::Running { runner, .. }, DeviceEvent::MouseMotion { delta }) =
            (&mut self.state, event)
        {
            let delta = Vec2::new(delta.0 as f32, delta.1 as f32);
            runner.app.feed(|i| i.motion(delta));
        }
    }
}

/// One frame: requests from the game, the game itself, then presenting.
fn frame<G: Game>(window: &Window, gpu: &mut Gpu, runner: &mut Runner<G>, pointer: &mut Pointer) {
    let requests = &mut runner.app.requests;
    if let Some(title) = requests.title.take() {
        window.set_title(&title);
    }
    pointer.before_frame(window, requests);
    let texture = match gpu.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) => Some((t, false)),
        wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some((t, true)),
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            gpu.surface.configure(&gpu.device, &gpu.config);
            None
        }
        _ => None,
    };
    match texture {
        Some((texture, stale)) => {
            let view = texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            runner.frame(clock::now(), Some(view));
            window.pre_present_notify();
            gpu.queue.present(texture);
            if stale {
                gpu.surface.configure(&gpu.device, &gpu.config);
            }
        }
        None => runner.frame(clock::now(), None),
    }
    pointer.after_frame(window, &runner.app.requests);
}

fn resize(gpu: &mut Gpu, size: PhysicalSize<u32>) {
    gpu.config.width = size.width.max(1);
    gpu.config.height = size.height.max(1);
    gpu.surface.configure(&gpu.device, &gpu.config);
}

async fn start_gpu(
    display: OwnedDisplayHandle,
    window: Arc<Window>,
    vsync: bool,
) -> Result<Gpu, RunError> {
    let graphics = |e: &dyn fmt::Display| RunError::Graphics(e.to_string());
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(unused_mut, reason = "only a browser's page picks the backends")
    )]
    let mut descriptor =
        wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display));
    #[cfg(target_arch = "wasm32")]
    {
        descriptor.backends = crate::web::backends();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let instance = wgpu::Instance::new(descriptor);
    #[cfg(target_arch = "wasm32")]
    let instance = wgpu::util::new_instance_with_webgpu_detection(descriptor).await;
    let surface = instance
        .create_surface(Arc::clone(&window))
        .map_err(|e| graphics(&e))?;
    let (adapter, device, queue) = render::request_device(&instance, Some(&surface))
        .await
        .map_err(|e| graphics(&e))?;
    let size = window.inner_size();
    let mut config = surface
        .get_default_config(&adapter, size.width.max(1), size.height.max(1))
        .ok_or_else(|| graphics(&"the adapter cannot draw into this window"))?;
    config.present_mode = if vsync {
        wgpu::PresentMode::Fifo
    } else {
        wgpu::PresentMode::AutoNoVsync
    };
    surface.configure(&device, &config);
    Ok(Gpu {
        surface,
        device,
        queue,
        config,
        backend: adapter.get_info().backend,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn report(error: &RunError) {
    eprintln!("error: {error}");
}

#[cfg(test)]
mod tests {
    use super::RunError;

    #[test]
    fn run_errors_say_what_failed() {
        let window = RunError::Window("no display".to_owned());
        let graphics = RunError::Graphics("no adapter".to_owned());
        assert_eq!(window.to_string(), "cannot open a window: no display");
        assert_eq!(graphics.to_string(), "cannot start graphics: no adapter");
    }
}
