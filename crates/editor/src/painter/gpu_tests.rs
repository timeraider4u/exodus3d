//! The painter on a real graphics adapter, drawing into an offscreen
//! texture that is read back. Skipped, with a note, where no adapter is
//! available, unless `RENDER_TESTS_REQUIRE_GPU` is set, as in CI.

use std::sync::Arc;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, ImageDelta, Mesh, PaintCallback, Primitive};
use egui::{Color32, ColorImage, Pos2, Rect, TextureId, TextureOptions, pos2, vec2};
use render::wgpu;

use super::{INITIAL_CAPACITY, Painter, Target};

/// Pixels on each side of the target; one point is one pixel. 64 pixels
/// of four bytes fill one row of a copy exactly (wgpu's row alignment).
const SIZE: u32 = 64;
/// The target's format: no sRGB conversion, so colours read back as set.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The test texture: every texel the same, so any uv reads that colour.
const TEXTURE: TextureId = TextureId::User(1);
/// A texture that was never set.
const UNKNOWN: TextureId = TextureId::User(2);
/// Side of the test texture in texels.
const TEXELS: usize = 2;
const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// A device on a real adapter; `None`, with a note, where there is none,
/// unless `RENDER_TESTS_REQUIRE_GPU` is set.
pub(crate) fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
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

fn gpu() -> Option<Gpu> {
    let (device, queue) = device()?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: extent(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Some(Gpu {
        device,
        queue,
        texture,
        view,
    })
}

fn extent() -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: SIZE,
        height: SIZE,
        depth_or_array_layers: 1,
    }
}

impl Gpu {
    /// Paints `primitives` and returns the target's pixels, row by row.
    fn paint(&self, painter: &mut Painter, primitives: &[ClippedPrimitive]) -> Vec<[u8; 4]> {
        let target = Target {
            view: &self.view,
            size: (SIZE, SIZE),
            pixels_per_point: 1.0,
        };
        painter.paint(&self.device, &self.queue, &target, primitives);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(SIZE * SIZE * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            extent(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = buffer.get_mapped_range(..).unwrap().to_vec();
        bytes.as_chunks::<4>().0.to_vec()
    }
}

fn pixel(pixels: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
    pixels[(y * SIZE + x) as usize]
}

fn whole() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(SIZE as f32, SIZE as f32))
}

/// The whole texture.
fn uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
}

/// A rectangle of `color` on `texture`, clipped to `clip`.
fn rect(area: Rect, color: Color32, texture: TextureId, clip: Rect) -> ClippedPrimitive {
    let mut mesh = Mesh::with_texture(texture);
    mesh.add_rect_with_uv(area, uv(), color);
    ClippedPrimitive {
        clip_rect: clip,
        primitive: Primitive::Mesh(mesh),
    }
}

/// Sets the test texture to one colour, whole or as a change in place.
fn texture(color: Color32, whole: bool) -> TexturesDelta {
    let image = ColorImage::filled([TEXELS, TEXELS], color);
    let change = if whole {
        ImageDelta::full(image, TextureOptions::NEAREST)
    } else {
        ImageDelta::partial([0, 0], image, TextureOptions::NEAREST)
    };
    let mut delta = TexturesDelta::default();
    delta.set.insert(TEXTURE, [change].into_iter().collect());
    delta
}

#[test]
fn meshes_are_drawn_with_their_texture_inside_their_clip() {
    let Some(gpu) = gpu() else { return };
    let mut painter = Painter::new(&gpu.device, FORMAT);
    let mut delta = texture(Color32::WHITE, true);
    painter.set_textures(&gpu.device, &gpu.queue, &delta);
    let half = SIZE as f32 / 2.0;
    let left = Rect::from_min_max(Pos2::ZERO, pos2(half, SIZE as f32));
    let outside = Rect::from_min_size(pos2(SIZE as f32, 0.0), vec2(half, half));
    let primitives = [
        rect(whole(), Color32::RED, TEXTURE, left),
        // Each of these draws nothing.
        rect(whole(), Color32::GREEN, UNKNOWN, whole()),
        rect(whole(), Color32::GREEN, TEXTURE, outside),
        ClippedPrimitive {
            clip_rect: whole(),
            primitive: Primitive::Callback(PaintCallback {
                rect: whole(),
                callback: Arc::new(()),
            }),
        },
        ClippedPrimitive {
            clip_rect: whole(),
            primitive: Primitive::Mesh(Mesh::with_texture(TEXTURE)),
        },
    ];
    let pixels = gpu.paint(&mut painter, &primitives);
    assert_eq!(pixel(&pixels, 1, 1), RED, "inside the clip");
    assert_eq!(pixel(&pixels, SIZE - 2, 1), BLACK, "outside it, cleared");
    painter.free_textures(&mut delta);
    assert!(delta.is_empty(), "the delta is handled");
}

#[test]
fn a_texture_changes_in_place_and_is_freed() {
    let Some(gpu) = gpu() else { return };
    let mut painter = Painter::new(&gpu.device, FORMAT);
    let draw = [rect(whole(), Color32::WHITE, TEXTURE, whole())];
    let mut white = texture(Color32::WHITE, true);
    painter.set_textures(&gpu.device, &gpu.queue, &white);
    painter.free_textures(&mut white);
    let mut green = texture(Color32::GREEN, false);
    painter.set_textures(&gpu.device, &gpu.queue, &green);
    assert_eq!(pixel(&gpu.paint(&mut painter, &draw), 1, 1), GREEN);
    green.free.insert(TEXTURE);
    painter.free_textures(&mut green);
    // Without the texture the mesh is skipped; a change in place to a
    // texture that is not there, and an empty image, are ignored.
    let mut ignored = texture(Color32::RED, false);
    let empty = ImageDelta::full(ColorImage::new([0, 0], Vec::new()), TextureOptions::NEAREST);
    ignored.set.insert(UNKNOWN, [empty].into_iter().collect());
    painter.set_textures(&gpu.device, &gpu.queue, &ignored);
    painter.free_textures(&mut ignored);
    assert_eq!(pixel(&gpu.paint(&mut painter, &draw), 1, 1), BLACK);
}

#[test]
fn buffers_grow_for_a_large_frame() {
    let Some(gpu) = gpu() else { return };
    let mut painter = Painter::new(&gpu.device, FORMAT);
    let mut delta = texture(Color32::WHITE, true);
    painter.set_textures(&gpu.device, &gpu.queue, &delta);
    // Four vertices and six indices per rectangle: more than the buffers
    // hold at first.
    let mut mesh = Mesh::with_texture(TEXTURE);
    for _ in 0..INITIAL_CAPACITY {
        mesh.add_rect_with_uv(whole(), uv(), Color32::RED);
    }
    let primitives = [ClippedPrimitive {
        clip_rect: whole(),
        primitive: Primitive::Mesh(mesh),
    }];
    assert_eq!(pixel(&gpu.paint(&mut painter, &primitives), 1, 1), RED);
    painter.free_textures(&mut delta);
}

#[test]
fn a_texture_the_editor_draws_is_shown_like_egui_ones() {
    let Some(gpu) = gpu() else { return };
    let mut painter = Painter::new(&gpu.device, FORMAT);
    let own = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("own"),
        size: wgpu::Extent3d {
            width: TEXELS as u32,
            height: TEXELS as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: super::TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let texels = GREEN.repeat(TEXELS * TEXELS);
    gpu.queue.write_texture(
        own.as_image_copy(),
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(TEXELS as u32 * 4),
            rows_per_image: None,
        },
        own.size(),
    );
    painter.set_texture(&gpu.device, TEXTURE, &own);
    let pixels = gpu.paint(
        &mut painter,
        &[rect(whole(), Color32::WHITE, TEXTURE, whole())],
    );
    assert_eq!(pixel(&pixels, SIZE / 2, SIZE / 2), GREEN);
}
