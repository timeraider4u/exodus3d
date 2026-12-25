//! Drawing the overlay's quads.

use crate::color::srgb_to_linear;
use crate::overlay::Overlay;
use crate::pipeline::texture_entries;

/// Bytes per overlay vertex: pixel position, uv, colour.
const VERTEX_SIZE: u64 = 8 + 8 + 16;
/// Bytes of the overlay's uniform: target width and height, whether to
/// encode sRGB, and one float of padding.
const UNIFORM_SIZE: u64 = 16;
/// Vertices the vertex buffer holds at first; it grows when needed.
const INITIAL_VERTICES: u64 = 256;
/// The corners of a quad, top left, top right, bottom left, bottom right,
/// as the two triangles that draw it.
const QUAD_TRIANGLES: [usize; 6] = [0, 2, 1, 1, 2, 3];

/// Where an overlay is drawn: a view `size` pixels large, and whether the
/// shader must encode sRGB itself.
#[derive(Clone, Copy)]
pub(crate) struct OverlayTarget<'a> {
    pub(crate) view: &'a wgpu::TextureView,
    pub(crate) size: (u32, u32),
    pub(crate) encode_srgb: bool,
}

pub(crate) struct OverlayGpu {
    pipeline: wgpu::RenderPipeline,
    pub(crate) image_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    staging: Vec<u8>,
}

impl OverlayGpu {
    pub(crate) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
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
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay image"),
            entries: &texture_entries(),
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/overlay.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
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
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            image_layout,
            uniform,
            uniform_group,
            vertices: vertex_buffer(device, INITIAL_VERTICES),
            staging: Vec::new(),
        }
    }

    /// Draws the overlay over what the target holds. Returns the quads
    /// drawn.
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &OverlayTarget<'_>,
        overlay: &Overlay,
        images: &[Option<wgpu::BindGroup>],
    ) -> u32 {
        let OverlayTarget {
            view,
            size,
            encode_srgb,
        } = *target;
        let quads: Vec<_> = overlay
            .quads
            .iter()
            .filter(|q| images.get(q.image.0).is_some_and(Option::is_some))
            .collect();
        if quads.is_empty() {
            return 0;
        }
        let flag = if encode_srgb { 1.0 } else { 0.0 };
        let screen = [size.0 as f32, size.1 as f32, flag, 0.0f32];
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&screen));
        self.staging.clear();
        for quad in &quads {
            let [x, y, w, h] = quad.rect;
            let [u0, v0, u1, v1] = quad.uv;
            let [r, g, b, a] = quad.color;
            let color = [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b), a];
            let corners = [
                (x, y, u0, v0),
                (x + w, y, u1, v0),
                (x, y + h, u0, v1),
                (x + w, y + h, u1, v1),
            ];
            for i in QUAD_TRIANGLES {
                let (px, py, u, v) = corners[i];
                self.staging.extend(bytemuck::cast_slice(&[px, py, u, v]));
                self.staging.extend(bytemuck::cast_slice(&color));
            }
        }
        let needed = self.staging.len() as u64;
        if self.vertices.size() < needed {
            self.vertices = vertex_buffer(device, needed.next_power_of_two() / VERTEX_SIZE + 1);
        }
        queue.write_buffer(&self.vertices, 0, &self.staging);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.uniform_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        // Consecutive quads with the same image are drawn together.
        let mut start = 0usize;
        while start < quads.len() {
            let image = quads[start].image;
            let end = quads[start..]
                .iter()
                .position(|q| q.image != image)
                .map_or(quads.len(), |n| start + n);
            if let Some(Some(group)) = images.get(image.0) {
                pass.set_bind_group(1, group, &[]);
                let per_quad = QUAD_TRIANGLES.len();
                pass.draw((start * per_quad) as u32..(end * per_quad) as u32, 0..1);
            }
            start = end;
        }
        quads.len() as u32
    }
}

fn vertex_buffer(device: &wgpu::Device, vertices: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("overlay vertices"),
        size: vertices * VERTEX_SIZE,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
