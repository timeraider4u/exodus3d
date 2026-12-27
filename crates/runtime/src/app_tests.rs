//! The game loop without a window: frames drawn into an offscreen texture.
//! Skipped, with a note, where no graphics adapter is available.

use std::time::Duration;

use render::{Frame, wgpu};
use scene::glam::{Vec2, Vec3};
use web_time::Instant;
use winit::keyboard::KeyCode;

use super::*;

const SIZE: u32 = 16;

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    match pollster::block_on(render::request_device(&instance, None)) {
        Ok((_, device, queue)) => Some((device, queue)),
        Err(error) if std::env::var_os("RENDER_TESTS_REQUIRE_GPU").is_none() => {
            eprintln!("skipped: {error}");
            None
        }
        Err(error) => panic!("RENDER_TESTS_REQUIRE_GPU is set, but: {error}"),
    }
}

fn view(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// Records what the runtime did with it.
#[derive(Default)]
struct Probe {
    inits: u32,
    updates: Vec<f32>,
    draws: u32,
    /// `key_pressed(Space)` as each update saw it.
    space_in_updates: Vec<bool>,
    /// `key_pressed(Space)` and mouse motion as each draw saw them.
    draw_seen: Vec<(bool, Vec2)>,
    render: bool,
    task: Option<Task<u32>>,
    loaded: Option<u32>,
}

impl Game for Probe {
    fn init(&mut self, app: &mut App) {
        self.inits += 1;
        self.task = Some(app.spawn(async { 42 }));
        app.set_title("probe");
    }

    fn update(&mut self, app: &mut App, step: f32) {
        self.updates.push(step);
        self.space_in_updates
            .push(app.input().key_pressed(KeyCode::Space));
    }

    fn draw(&mut self, app: &mut App) {
        self.draws += 1;
        let input = app.input();
        self.draw_seen
            .push((input.key_pressed(KeyCode::Space), input.mouse_motion()));
        if let Some(v) = self.task.as_mut().and_then(Task::take) {
            self.loaded = Some(v);
        }
        if self.render {
            let stats = app.render(&Frame {
                clear_color: Vec3::ONE,
                ..Frame::default()
            });
            assert_eq!(stats, app.stats());
        }
    }
}

fn runner(game: Probe) -> Option<(Runner<Probe>, wgpu::Device)> {
    let (device, queue) = gpu()?;
    let renderer = Renderer::new(device.clone(), queue, wgpu::TextureFormat::Rgba8UnormSrgb);
    let config = Config {
        fixed_step: Duration::from_millis(10),
        max_steps_per_frame: 4,
        ..Config::default()
    };
    let app = App::new(renderer, wgpu::Backend::Noop, (SIZE, SIZE), 0.01);
    Some((Runner::new(game, app, &config), device))
}

#[test]
fn frames_run_init_updates_and_draws() {
    let Some((mut r, device)) = runner(Probe::default()) else {
        return;
    };
    let t0 = Instant::now();
    r.frame(t0, Some(view(&device)));
    assert_eq!(
        (r.game.inits, r.game.updates.len(), r.game.draws),
        (1, 0, 1)
    );
    assert_eq!(r.game.loaded, Some(42));
    assert_eq!(r.app.requests.title.as_deref(), Some("probe"));
    assert_eq!(r.app.backend(), wgpu::Backend::Noop);
    // No render in draw: the runtime clears the window itself.
    assert_eq!(r.app.stats().draws, 0);

    r.frame(t0 + Duration::from_millis(35), Some(view(&device)));
    assert_eq!(r.game.updates, vec![0.01; 3]);
    assert_eq!(r.game.inits, 1);
    assert!((r.app.time().delta - 0.035).abs() < 1e-6);
    assert!(r.app.fps() > 0.0);
    // At most four updates per frame.
    r.frame(t0 + Duration::from_millis(200), None);
    assert_eq!(r.game.updates.len(), 7);
    assert_eq!(r.app.pending_tasks(), 0);
}

#[test]
fn a_press_reaches_one_update_and_one_draw() {
    let Some((mut r, device)) = runner(Probe::default()) else {
        return;
    };
    let t0 = Instant::now();
    r.frame(t0, None);
    // Pressed during a frame with no update: the next frame's first update
    // still sees it, and only that one.
    r.app.feed(|i| i.key(KeyCode::Space, true, false));
    r.app.feed(|i| i.motion(Vec2::new(4.0, 0.0)));
    r.frame(t0 + Duration::from_millis(5), Some(view(&device)));
    assert_eq!(r.game.draw_seen.last(), Some(&(true, Vec2::new(4.0, 0.0))));
    assert!(r.game.space_in_updates.is_empty());
    r.frame(t0 + Duration::from_millis(30), None);
    assert_eq!(r.game.space_in_updates, vec![true, false, false]);
    assert_eq!(r.game.draw_seen.last(), Some(&(false, Vec2::ZERO)));
    assert!(r.app.input().key_down(KeyCode::Space));
}

#[test]
fn render_draws_only_inside_draw() {
    let probe = Probe {
        render: true,
        ..Probe::default()
    };
    let Some((mut r, device)) = runner(probe) else {
        return;
    };
    assert_eq!(
        r.app.render(&Frame::default()),
        render::FrameStats::default()
    );
    r.frame(Instant::now(), Some(view(&device)));
    assert_eq!(r.game.draws, 1);
}

#[test]
fn requests_reach_the_window() {
    let Some((mut r, _)) = runner(Probe::default()) else {
        return;
    };
    let app = &mut r.app;
    assert!(!app.mouse_look());
    app.set_mouse_look(true);
    assert!(app.mouse_look());
    app.exit();
    assert!(app.requests.exit);
    app.set_size((0, 0));
    assert_eq!(app.size(), (1, 1));
    let _ = app.renderer();
    assert!(format!("{app:?}").contains("size"));
}
