//! Renders a converted level headless to PNG files, to look at the result:
//!
//! ```text
//! cargo run -p render --example snapshot -- <folder> <level.glb> [actor.glb] <out-folder>
//! ```
//!
//! It draws four views from the level's first player start (one per
//! quarter turn), with the actor, if given, standing 2 m in front in the
//! middle of its first motion. Paths of the `.glb` files are relative to
//! the folder.

#![expect(clippy::print_stdout, reason = "this example reports to the terminal")]

use std::path::{Path, PathBuf};

use assets::{AssetPath, DiskSource};
use render::{BitmapFont, Camera, DrawItem, Frame, Overlay, PointLight, Renderer, WHITE, wgpu};
use scene::glam::{Mat4, Quat, Vec3};
use scene::{Pose, Scene};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (level, actor, out) = load(&args)?;
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let (adapter, device, queue) = pollster::block_on(render::request_device(&instance, None))?;
    println!("adapter: {}", adapter.get_info().name);
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let texture = target_texture(&device, format);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut renderer = Renderer::new(device, queue, format);

    let level_model = renderer.upload_model(&level.scene)?;
    let level_nodes = level.scene.world_matrices();
    let lights: Vec<PointLight> = PointLight::all_in(&level.scene);
    let start = level
        .player_start()
        .ok_or("the level has no player start")?;
    let eye = start + Vec3::Y * 0.6;
    println!("{} lights, eye at {eye:.2}", lights.len());

    let actor_model = actor
        .as_ref()
        .map(|a| renderer.upload_model(a))
        .transpose()?;
    std::fs::create_dir_all(out)?;
    for quarter in 0..4 {
        let yaw = quarter as f32 * std::f32::consts::FRAC_PI_2;
        let rotation = Quat::from_rotation_y(yaw);
        let forward = rotation * Vec3::NEG_Z;
        let camera = Camera {
            transform: Mat4::from_rotation_translation(rotation, eye),
            ..Camera::default()
        };
        let mut items = vec![DrawItem {
            model: level_model,
            nodes: &level_nodes,
            world: true,
        }];
        let actor_nodes = actor
            .as_ref()
            .map(|scene| actor_pose(scene, rotation, start + forward * 2.0));
        if let (Some(model), Some(nodes)) = (actor_model, &actor_nodes) {
            items.push(DrawItem {
                model,
                nodes,
                world: false,
            });
        }
        let mut overlay = Overlay::new();
        overlay.text(
            &BitmapFont::DEBUG,
            8.0,
            8.0,
            2.0,
            WHITE,
            &format!("view {quarter}"),
        );
        let frame = Frame {
            camera,
            lights: &lights,
            items: &items,
            overlay: Some(&overlay),
            ..Frame::default()
        };
        let stats = renderer.render(&view, (WIDTH, HEIGHT), &frame);
        let path = Path::new(out).join(format!("view{quarter}.png"));
        save(&renderer, &texture, &path)?;
        println!(
            "{}: {} draws, {} triangles, {} culled",
            path.display(),
            stats.draws,
            stats.triangles,
            stats.culled
        );
    }
    Ok(())
}

type Loaded<'a> = (scene::Level, Option<Scene>, &'a String);

/// The level and actor that the arguments name, and the output folder.
fn load(args: &[String]) -> Result<Loaded<'_>, Box<dyn std::error::Error>> {
    let (folder, level, actor, out) = match args {
        [f, l, o] => (f, l, None, o),
        [f, l, a, o] => (f, l, Some(a), o),
        _ => return Err("usage: snapshot <folder> <level.glb> [actor.glb] <out-folder>".into()),
    };
    let source = DiskSource::new(folder);
    let level = pollster::block_on(scene::load_level(&source, &AssetPath::new(level)?))?;
    let actor = match actor {
        Some(a) => Some(pollster::block_on(scene::load_scene(
            &source,
            &AssetPath::new(a)?,
        ))?),
        None => None,
    };
    Ok((level, actor, out))
}

/// The texture the views are drawn into and read back from.
fn target_texture(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The actor's node matrices in the middle of its first motion, standing
/// at `at` and turned by `rotation` to face the camera.
fn actor_pose(scene: &Scene, rotation: Quat, at: Vec3) -> Vec<Mat4> {
    let mut pose = Pose::rest(scene);
    if let Some(motion) = scene.animations.first() {
        pose.apply(motion, (motion.start + motion.end) * 0.5, 1.0);
    }
    // Actors stand along +Z (SPEC_QUESTIONS Q-002): turn them upright.
    let place = Mat4::from_rotation_translation(rotation, at)
        * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2)
        * Mat4::from_scale(Vec3::splat(2.5));
    pose.world_matrices(scene, place)
}

fn save(
    renderer: &Renderer,
    texture: &wgpu::Texture,
    path: &PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    let device = renderer.device();
    let row = WIDTH * 4; // 2560, a multiple of 256
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read back"),
        size: u64::from(row * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
    );
    renderer.queue().submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |r| {
        r.expect("the frame could not be read");
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    let pixels = buffer.get_mapped_range(..)?.to_vec();
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(&pixels)?;
    Ok(())
}
