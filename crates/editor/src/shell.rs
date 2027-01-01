//! The winit window, the wgpu surface, and the loop that runs the
//! editor's interface.
//!
//! The editor runs natively. It draws only when something changed: after
//! input, or when egui asks for another frame, for example while a menu
//! opens.

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::ViewportId;
use render::wgpu;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::window::{Window, WindowId};

use crate::editor::Editor;
use crate::painter::{Painter, Target};
use crate::textured::TexturedViews;

/// The window's inner size when it opens, in logical pixels.
const SIZE: (u32, u32) = (1280, 800);

/// Why the editor could not run.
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

/// Called after each frame with the editor as it stands; the editor
/// closes when it returns `false`. Tests use it to watch the window.
pub type Watch = Box<dyn FnMut(&Editor) -> bool>;

/// Opens the editor's window on `editor` and runs it until the designer
/// closes it.
pub fn run(editor: Editor) -> Result<(), RunError> {
    run_shell(editor, None)
}

/// Like [`run`], calling `watch` after every frame. The window draws
/// frames all the time, so that `watch` sees each change soon.
pub fn run_watched(editor: Editor, watch: Watch) -> Result<(), RunError> {
    run_shell(editor, Some(watch))
}

fn run_shell(editor: Editor, watch: Option<Watch>) -> Result<(), RunError> {
    let event_loop = EventLoop::new().map_err(|e| RunError::Window(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut shell = Shell {
        display: event_loop.owned_display_handle(),
        editor,
        watch,
        open: None,
        error: None,
    };
    event_loop
        .run_app(&mut shell)
        .map_err(|e| RunError::Window(e.to_string()))?;
    shell.error.map_or(Ok(()), Err)
}

struct Shell {
    display: OwnedDisplayHandle,
    editor: Editor,
    watch: Option<Watch>,
    open: Option<Open>,
    error: Option<RunError>,
}

/// An open window with its graphics and its egui state.
struct Open {
    window: Arc<Window>,
    gpu: Gpu,
    painter: Painter,
    textured: TexturedViews,
    egui: egui_winit::State,
    title: String,
    /// When egui wants the next frame, if it does.
    repaint: Option<Instant>,
}

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

impl Shell {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<Open, RunError> {
        let title = self.editor.title();
        let attributes = Window::default_attributes()
            .with_title(title.clone())
            .with_inner_size(LogicalSize::new(SIZE.0, SIZE.1));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| RunError::Window(e.to_string()))?,
        );
        let gpu = pollster::block_on(start_gpu(self.display.clone(), Arc::clone(&window)))?;
        let painter = Painter::new(&gpu.device, gpu.config.format);
        let textured = TexturedViews::new(&gpu.device, &gpu.queue);
        let max_side = gpu.device.limits().max_texture_dimension_2d as usize;
        let egui = egui_winit::State::new(
            egui::Context::default(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(max_side),
        );
        window.request_redraw();
        Ok(Open {
            window,
            gpu,
            painter,
            textured,
            egui,
            title,
            repaint: None,
        })
    }

    /// One frame; `false` when the editor should close.
    fn frame(&mut self) -> bool {
        let Some(open) = &mut self.open else {
            return true;
        };
        let input = open.egui.take_egui_input(&open.window);
        let ctx = open.egui.egui_ctx().clone();
        let mut output = ctx.run_ui(input, |ui| self.editor.ui(ui));
        open.egui
            .handle_platform_output(&open.window, output.platform_output);
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        let painter = &mut open.painter;
        let delta = &mut output.textures_delta;
        painter.set_textures(&open.gpu.device, &open.gpu.queue, delta);
        let ppp = output.pixels_per_point;
        open.textured.draw(&self.editor, ppp, painter);
        draw(
            &mut open.gpu,
            &open.window,
            output.pixels_per_point,
            |gpu, t| {
                painter.paint(&gpu.device, &gpu.queue, t, &primitives);
            },
        );
        painter.free_textures(delta);
        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::MAX, |v| v.repaint_delay);
        open.repaint = Instant::now().checked_add(delay);
        let title = self.editor.title();
        if title != open.title {
            open.window.set_title(&title);
            open.title = title;
        }
        let watched = self.watch.as_mut().is_none_or(|watch| watch(&self.editor));
        watched && !self.editor.wants_exit()
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(open) => self.open = Some(open),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else {
            return;
        };
        match &event {
            // The editor asks first whether to save changes.
            WindowEvent::CloseRequested => {
                self.editor.request_exit();
                open.window.request_redraw();
                return;
            }
            WindowEvent::Resized(size) => {
                open.gpu.config.width = size.width.max(1);
                open.gpu.config.height = size.height.max(1);
                open.gpu
                    .surface
                    .configure(&open.gpu.device, &open.gpu.config);
            }
            WindowEvent::RedrawRequested => {
                if !self.frame() {
                    event_loop.exit();
                }
                return;
            }
            _ => {}
        }
        if open.egui.on_window_event(&open.window, &event).repaint {
            open.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(open) = &self.open else {
            return;
        };
        if self.watch.is_some() {
            open.window.request_redraw();
            return;
        }
        match open.repaint {
            Some(at) if at <= Instant::now() => open.window.request_redraw(),
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

/// Gets the window's next image, lets `paint` draw into it, and shows it.
fn draw(
    gpu: &mut Gpu,
    window: &Window,
    pixels_per_point: f32,
    paint: impl FnOnce(&Gpu, &Target<'_>),
) {
    let (texture, stale) = match gpu.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) => (t, false),
        wgpu::CurrentSurfaceTexture::Suboptimal(t) => (t, true),
        wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
            gpu.surface.configure(&gpu.device, &gpu.config);
            window.request_redraw();
            return;
        }
        _ => return,
    };
    let view = texture
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());
    let target = Target {
        view: &view,
        size: (gpu.config.width, gpu.config.height),
        pixels_per_point,
    };
    paint(gpu, &target);
    window.pre_present_notify();
    gpu.queue.present(texture);
    if stale {
        gpu.surface.configure(&gpu.device, &gpu.config);
    }
}

async fn start_gpu(display: OwnedDisplayHandle, window: Arc<Window>) -> Result<Gpu, RunError> {
    let graphics = |e: &dyn fmt::Display| RunError::Graphics(e.to_string());
    let descriptor = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display));
    let instance = wgpu::Instance::new(descriptor);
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
    // egui blends in gamma space, so a format that stores gamma-encoded
    // values shows it as intended; the painter converts for sRGB ones.
    let formats = surface.get_capabilities(&adapter).formats;
    if let Some(gamma) = formats.iter().find(|f| f.remove_srgb_suffix() == **f) {
        config.format = *gamma;
    }
    config.present_mode = wgpu::PresentMode::Fifo;
    surface.configure(&device, &config);
    Ok(Gpu {
        surface,
        device,
        queue,
        config,
    })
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
