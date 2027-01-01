//! Draws egui's triangles with wgpu.
//!
//! The editor draws its interface itself, because no egui-wgpu release
//! works with wgpu 31 yet. egui hands over triangle meshes in points with
//! a clip rectangle each; this draws them in order, clipped by scissor
//! rectangles, with the textures egui has set.

#[cfg(test)]
pub(crate) mod gpu_tests;
mod textures;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, Primitive, Vertex};
use egui::{Pos2, Rect};
use render::wgpu;

pub(crate) use textures::FORMAT as TEXTURE_FORMAT;
use textures::Textures;

/// Bytes of one egui vertex: position, uv, colour.
const VERTEX_SIZE: u64 = size_of::<Vertex>() as u64;
/// Bytes of one index.
const INDEX_SIZE: u64 = size_of::<u32>() as u64;
/// Bytes of the uniform: the target's size in points, whether it is
/// linear, and one float of padding.
const UNIFORM_SIZE: u64 = 16;
/// Vertices and indices the buffers hold at first; they grow when needed.
const INITIAL_CAPACITY: u64 = 1 << 12;

/// Where to draw: a view of `size` pixels, at `pixels_per_point`.
pub(crate) struct Target<'a> {
    pub(crate) view: &'a wgpu::TextureView,
    pub(crate) size: (u32, u32),
    pub(crate) pixels_per_point: f32,
}

/// The egui painter.
pub(crate) struct Painter {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    textures: Textures,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    linear_target: bool,
}

impl Painter {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui screen"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
                },
                count: None,
            }],
        });
        let textures = Textures::new(device);
        let pipeline = pipeline(device, format, &uniform_layout, &textures.layout);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("egui screen"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui screen"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            uniform,
            uniform_group,
            textures,
            vertices: buffer(
                device,
                wgpu::BufferUsages::VERTEX,
                INITIAL_CAPACITY * VERTEX_SIZE,
            ),
            indices: buffer(
                device,
                wgpu::BufferUsages::INDEX,
                INITIAL_CAPACITY * INDEX_SIZE,
            ),
            linear_target: format.remove_srgb_suffix() != format,
        }
    }

    /// Creates and updates the textures `delta` sets. Called every frame
    /// before [`Self::paint`], also when nothing is drawn, because egui
    /// sends each change only once.
    pub(crate) fn set_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        delta: &TexturesDelta,
    ) {
        self.textures.set(device, queue, delta);
    }

    /// Shows `texture`, which the editor draws itself, as egui's `id`. It
    /// must be of [`TEXTURE_FORMAT`] and allow texture binding.
    pub(crate) fn set_texture(
        &mut self,
        device: &wgpu::Device,
        id: egui::TextureId,
        texture: &wgpu::Texture,
    ) {
        self.textures.set_texture(device, id, texture);
    }

    /// Drops the textures `delta` frees, after the frame that drew them,
    /// and empties `delta`: it has been handled.
    pub(crate) fn free_textures(&mut self, delta: &mut TexturesDelta) {
        self.textures.free(delta);
        delta.clear();
    }

    /// Clears the target and draws `primitives` over it.
    pub(crate) fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &Target<'_>,
        primitives: &[ClippedPrimitive],
    ) {
        let meshes = self.upload(device, queue, primitives);
        let ppp = target.pixels_per_point;
        let points = [target.size.0 as f32 / ppp, target.size.1 as f32 / ppp];
        let linear = if self.linear_target { 1.0 } else { 0.0 };
        let screen = [points[0], points[1], linear, 0.0f32];
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&screen));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("egui"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.uniform_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            for mesh in &meshes {
                let Some(group) = self.textures.group(mesh.texture) else {
                    continue;
                };
                let Some([x, y, w, h]) = scissor(mesh.clip, ppp, target.size) else {
                    continue;
                };
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(1, group, &[]);
                pass.draw_indexed(mesh.indices.clone(), mesh.base_vertex, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }

    /// Writes every mesh into the shared buffers, growing them when
    /// needed, and returns where each one is.
    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        primitives: &[ClippedPrimitive],
    ) -> Vec<Placed> {
        let mut vertices: Vec<Vertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut placed = Vec::new();
        for primitive in primitives {
            // The editor draws its 3D views as images, so it has no
            // callbacks; a clear is not used by egui's own widgets.
            let Primitive::Mesh(mesh) = &primitive.primitive else {
                continue;
            };
            if mesh.indices.is_empty() {
                continue;
            }
            let start = indices.len() as u32;
            placed.push(Placed {
                clip: primitive.clip_rect,
                texture: mesh.texture_id,
                indices: start..start + mesh.indices.len() as u32,
                base_vertex: vertices.len() as i32,
            });
            vertices.extend_from_slice(&mesh.vertices);
            indices.extend_from_slice(&mesh.indices);
        }
        let vertex_bytes: &[u8] = bytemuck::cast_slice(&vertices);
        let index_bytes: &[u8] = bytemuck::cast_slice(&indices);
        grow(
            device,
            &mut self.vertices,
            wgpu::BufferUsages::VERTEX,
            vertex_bytes.len(),
        );
        grow(
            device,
            &mut self.indices,
            wgpu::BufferUsages::INDEX,
            index_bytes.len(),
        );
        queue.write_buffer(&self.vertices, 0, vertex_bytes);
        queue.write_buffer(&self.indices, 0, index_bytes);
        placed
    }
}

/// Where one mesh sits in the shared buffers.
struct Placed {
    clip: Rect,
    texture: egui::TextureId,
    indices: std::ops::Range<u32>,
    base_vertex: i32,
}

/// The scissor rectangle `[x, y, width, height]` in pixels for a clip
/// rectangle in points, cut to the target; `None` when nothing is left.
fn scissor(clip: Rect, pixels_per_point: f32, size: (u32, u32)) -> Option<[u32; 4]> {
    let px = |p: Pos2, round: fn(f32) -> f32| {
        let x = round(p.x * pixels_per_point).clamp(0.0, size.0 as f32);
        let y = round(p.y * pixels_per_point).clamp(0.0, size.1 as f32);
        (x as u32, y as u32)
    };
    let (x0, y0) = px(clip.min, f32::floor);
    let (x1, y1) = px(clip.max, f32::ceil);
    (x1 > x0 && y1 > y0).then(|| [x0, y0, x1 - x0, y1 - y0])
}

fn buffer(device: &wgpu::Device, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("egui meshes"),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Replaces `buffer` with a larger one when `needed` bytes do not fit.
fn grow(
    device: &wgpu::Device,
    buffer: &mut wgpu::Buffer,
    usage: wgpu::BufferUsages,
    needed: usize,
) {
    let needed = needed as u64;
    if buffer.size() < needed {
        *buffer = self::buffer(device, usage, needed.next_power_of_two());
    }
}

fn pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    uniform_layout: &wgpu::BindGroupLayout,
    image_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("egui"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/egui.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("egui"),
        bind_group_layouts: &[Some(uniform_layout), Some(image_layout)],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("egui"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: VERTEX_SIZE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // egui's colours have premultiplied alpha.
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::{VERTEX_SIZE, scissor};
    use egui::{Rect, pos2};

    #[test]
    fn vertices_are_as_large_as_the_shader_reads_them() {
        // Two pairs of floats and four colour bytes.
        assert_eq!(VERTEX_SIZE, 8 + 8 + 4);
    }

    #[test]
    fn clip_rectangles_become_whole_pixels_inside_the_target() {
        let clip = Rect::from_min_max(pos2(10.2, 5.0), pos2(20.5, 15.0));
        assert_eq!(scissor(clip, 2.0, (100, 100)), Some([20, 10, 21, 20]));
        let past = Rect::from_min_max(pos2(-5.0, -5.0), pos2(500.0, 500.0));
        assert_eq!(scissor(past, 1.0, (64, 48)), Some([0, 0, 64, 48]));
    }

    #[test]
    fn clips_outside_the_target_draw_nothing() {
        let outside = Rect::from_min_max(pos2(200.0, 0.0), pos2(300.0, 10.0));
        assert_eq!(scissor(outside, 1.0, (100, 100)), None);
        assert_eq!(scissor(Rect::NOTHING, 1.0, (100, 100)), None);
    }
}
