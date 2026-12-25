//! Flies through a converted level in a window, to try the runtime:
//!
//! ```text
//! cargo run --release -p runtime --example flythrough -- <folder> <level.glb>
//! ```
//!
//! The level loads behind a loading screen. Click to turn on mouse look;
//! W, A, S, D move, Space and C go up and down, Shift is faster. Escape
//! gives the pointer back, and a second Escape ends the program. The top
//! left shows the frame rate and what was drawn.

use std::rc::Rc;

use assets::{AssetPath, DiskSource};
use runtime::glam::{EulerRot, Mat4, Quat, Vec3};
use runtime::render::{
    BitmapFont, Camera, DrawItem, Frame, ModelHandle, Overlay, PointLight, WHITE,
};
use runtime::scene::{self, Level, SceneError};
use runtime::{App, Config, Game, KeyCode, MouseButton, Task};

/// Radians per mouse unit.
const LOOK_SPEED: f32 = 0.0025;
/// Metres per second; Shift multiplies it by 4.
const FLY_SPEED: f32 = 4.0;

struct Fly {
    source: Rc<DiskSource>,
    path: AssetPath,
    loading: Option<Task<Result<Level, SceneError>>>,
    world: Option<World>,
    error: Option<String>,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
}

struct World {
    model: ModelHandle,
    nodes: Vec<Mat4>,
    lights: Vec<PointLight>,
}

impl Game for Fly {
    fn init(&mut self, app: &mut App) {
        let (source, path) = (Rc::clone(&self.source), self.path.clone());
        self.loading = Some(app.spawn(async move { scene::load_level(&*source, &path).await }));
        app.set_title(format!("flythrough: {}", self.path));
    }

    fn update(&mut self, app: &mut App, step: f32) {
        // Presses reach exactly one update.
        if app.input().button_pressed(MouseButton::Left) {
            app.set_mouse_look(true);
        }
        if app.input().key_pressed(KeyCode::Escape) {
            if app.mouse_look() {
                app.set_mouse_look(false);
            } else {
                app.exit();
            }
        }
        let input = app.input();
        let axis = |plus: KeyCode, minus: KeyCode| {
            f32::from(u8::from(input.key_down(plus))) - f32::from(u8::from(input.key_down(minus)))
        };
        let rotation = self.rotation();
        let wish = rotation * Vec3::NEG_Z * axis(KeyCode::KeyW, KeyCode::KeyS)
            + rotation * Vec3::X * axis(KeyCode::KeyD, KeyCode::KeyA)
            + Vec3::Y * axis(KeyCode::Space, KeyCode::KeyC);
        let speed = if input.key_down(KeyCode::ShiftLeft) {
            FLY_SPEED * 4.0
        } else {
            FLY_SPEED
        };
        self.eye += wish.normalize_or_zero() * speed * step;
    }

    fn draw(&mut self, app: &mut App) {
        // Mouse look turns once per frame, by the motion since the last draw.
        if app.mouse_look() {
            let turn = app.input().mouse_motion() * LOOK_SPEED;
            self.yaw -= turn.x;
            self.pitch = (self.pitch - turn.y).clamp(-1.5, 1.5);
        }
        if let Some(result) = self.loading.as_mut().and_then(Task::take) {
            self.loading = None;
            match result
                .map_err(|e| e.to_string())
                .and_then(|level| self.upload(app, &level))
            {
                Ok(world) => self.world = Some(world),
                Err(e) => self.error = Some(e),
            }
        }
        let mut overlay = Overlay::new();
        let font = &BitmapFont::DEBUG;
        let Some(world) = &self.world else {
            let text = match &self.error {
                Some(e) => format!("cannot load {}: {e}", self.path),
                None => {
                    let dots = ".".repeat(1 + (app.time().elapsed * 3.0) as usize % 3);
                    format!("loading {}{dots}", self.path)
                }
            };
            overlay.text(font, 16.0, 16.0, 2.0, WHITE, &text);
            app.render(&Frame {
                overlay: Some(&overlay),
                ..Frame::default()
            });
            return;
        };
        let stats = app.stats();
        let hint = if app.mouse_look() {
            "WASD, Space, C, Shift; Esc frees the mouse"
        } else {
            "click for mouse look; Esc quits"
        };
        let text = format!(
            "{:.0} fps  {} draws  {} triangles\n{:.1} {:.1} {:.1}\n{hint}",
            app.fps(),
            stats.draws,
            stats.triangles,
            self.eye.x,
            self.eye.y,
            self.eye.z
        );
        for (row, line) in text.lines().enumerate() {
            overlay.text(font, 8.0, 8.0 + 20.0 * row as f32, 2.0, WHITE, line);
        }
        let items = [DrawItem {
            model: world.model,
            nodes: &world.nodes,
            world: true,
        }];
        let frame = Frame {
            camera: Camera {
                transform: Mat4::from_rotation_translation(self.rotation(), self.eye),
                ..Camera::default()
            },
            lights: &world.lights,
            items: &items,
            overlay: Some(&overlay),
            ..Frame::default()
        };
        app.render(&frame);
    }
}

impl Fly {
    fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    fn upload(&mut self, app: &mut App, level: &Level) -> Result<World, String> {
        let model = app
            .renderer()
            .upload_model(&level.scene)
            .map_err(|e| e.to_string())?;
        let lights = level
            .scene
            .placed_lights()
            .iter()
            .filter_map(|p| {
                Some(PointLight::from_scene(
                    level.scene.lights.get(p.light)?,
                    p.position,
                ))
            })
            .collect();
        if let Some(start) = start_point(level) {
            self.eye = start + Vec3::Y * 0.6;
        }
        Ok(World {
            model,
            nodes: level.scene.world_matrices(),
            lights,
        })
    }
}

fn start_point(level: &Level) -> Option<Vec3> {
    let e = &level.entities;
    let id = e
        .of_class("PlayerStart")
        .chain(e.of_class("DeathMatchStart"))
        .next()?;
    e.position(id, "Origin").or_else(|| {
        level
            .scene
            .nodes
            .get(e.get(id)?.node?)
            .map(|n| n.transform.translation)
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, level] = args.as_slice() else {
        return Err("usage: flythrough <folder> <level.glb>".into());
    };
    let game = Fly {
        source: Rc::new(DiskSource::new(folder)),
        path: AssetPath::new(level)?,
        loading: None,
        world: None,
        error: None,
        eye: Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
    };
    runtime::run(Config::default(), game)?;
    Ok(())
}
