use scene::glam::{Mat3, Mat4, Vec3};

use crate::camera::Frustum;
use crate::frame::{Frame, FrameStats};
use crate::gpu::RenderError;
use crate::model::{GpuModel, Uploader};
use crate::overlay::debug_font_rgba;
use crate::overlay_gpu::OverlayGpu;
use crate::pipeline::{
    DEPTH_FORMAT, DRAW_SIZE, FRAME_SIZE, JOINTS_SIZE, Layouts, PipelineKey, Pipelines,
};
use crate::texture::{self, Samplers};
use crate::{MAX_LIGHTS_PER_DRAW, lights};

/// Refers to a model uploaded with [`Renderer::upload_model`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModelHandle(usize);

/// Refers to an image uploaded with [`Renderer::upload_image`], for the
/// overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageHandle(pub(crate) usize);

impl ImageHandle {
    /// A white pixel, for plain rectangles.
    pub const WHITE: Self = Self(0);
    /// The image of [`BitmapFont::DEBUG`](crate::BitmapFont::DEBUG).
    pub const DEBUG_FONT: Self = Self(1);
}

/// One piece to draw, found while walking the frame's items.
struct Record {
    key: PipelineKey,
    model: usize,
    mesh: usize,
    primitive: usize,
    chunk: usize,
    material: usize,
    draw_block: u32,
    joint_block: u32,
    distance: f32,
}

/// Draws frames into a texture view of the colour format it was made for.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    encode_srgb: bool,
    layouts: Layouts,
    pipelines: Pipelines,
    samplers: Samplers,
    white: wgpu::TextureView,
    models: Vec<Option<GpuModel>>,
    images: Vec<Option<wgpu::BindGroup>>,
    frame_buffer: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    blocks: Blocks,
    depth: Option<((u32, u32), wgpu::TextureView)>,
    overlay: OverlayGpu,
    selected: Vec<usize>,
}

/// The per-draw and per-skin uniform buffers, grown as needed.
struct Blocks {
    draw_stride: u64,
    draws: wgpu::Buffer,
    joints: wgpu::Buffer,
    group: wgpu::BindGroup,
    draw_data: Vec<u8>,
    joint_data: Vec<u8>,
}

impl Renderer {
    /// A renderer drawing into targets of `color_format`. If the format is
    /// not sRGB, the shaders encode sRGB themselves.
    #[must_use]
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let layouts = Layouts::new(&device);
        let pipelines = Pipelines::new(&device, &layouts, color_format);
        let white = texture::upload(&device, &queue, Some("white"), 1, 1, &[255; 4], false);
        let frame_buffer = uniform_buffer(&device, "frame", FRAME_SIZE);
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &layouts.frame,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buffer.as_entire_binding(),
            }],
        });
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment.max(1));
        let blocks = Blocks::new(
            &device,
            &layouts,
            DRAW_SIZE.div_ceil(alignment) * alignment,
            64,
            4,
        );
        let overlay = OverlayGpu::new(&device, color_format);
        let mut renderer = Self {
            device,
            queue,
            encode_srgb: !color_format.has_srgb_suffix(),
            layouts,
            pipelines,
            samplers: Samplers::default(),
            white,
            models: Vec::new(),
            images: Vec::new(),
            frame_buffer,
            frame_group,
            blocks,
            depth: None,
            overlay,
            selected: Vec::new(),
        };
        let white_image = scene::Image {
            name: None,
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        };
        renderer.upload_image(&white_image, false);
        let font = scene::Image {
            name: None,
            width: 128,
            height: 64,
            rgba: debug_font_rgba(),
        };
        renderer.upload_image(&font, false);
        renderer
    }

    /// The device the renderer draws with.
    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The queue the renderer submits to.
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Uploads a scene's meshes, materials and images.
    pub fn upload_model(&mut self, scene: &scene::Scene) -> Result<ModelHandle, RenderError> {
        let model = Uploader {
            device: &self.device,
            queue: &self.queue,
            layouts: &self.layouts,
            samplers: &mut self.samplers,
            white: &self.white,
        }
        .model(scene)?;
        self.models.push(Some(model));
        Ok(ModelHandle(self.models.len() - 1))
    }

    /// Frees an uploaded model, for example when a level is left
    /// (requirement 1.6). Its handle is not used again.
    pub fn remove_model(&mut self, model: ModelHandle) {
        if let Some(slot) = self.models.get_mut(model.0) {
            *slot = None;
        }
    }

    /// Uploads an image for the overlay; `smooth` filters it when scaled,
    /// otherwise pixels stay sharp.
    pub fn upload_image(&mut self, image: &scene::Image, smooth: bool) -> ImageHandle {
        let view = texture::upload(
            &self.device,
            &self.queue,
            image.name.as_deref(),
            image.width,
            image.height,
            &image.rgba,
            false,
        );
        let filter = if smooth {
            scene::Filter::Linear
        } else {
            scene::Filter::Nearest
        };
        let sampler = self.samplers.get(
            &self.device,
            scene::Sampler {
                wrap_u: scene::Wrap::ClampToEdge,
                wrap_v: scene::Wrap::ClampToEdge,
                mag: filter,
                min: filter,
                mipmaps: false,
            },
        );
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay image"),
            layout: &self.overlay.image_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        self.images.push(Some(group));
        ImageHandle(self.images.len() - 1)
    }

    /// Frees an overlay image. The built-in images stay.
    pub fn remove_image(&mut self, image: ImageHandle) {
        if image.0 > ImageHandle::DEBUG_FONT.0
            && let Some(slot) = self.images.get_mut(image.0)
        {
            *slot = None;
        }
    }

    /// Draws one frame into `target`, which is `size` pixels large.
    pub fn render(
        &mut self,
        target: &wgpu::TextureView,
        size: (u32, u32),
        frame: &Frame<'_>,
    ) -> FrameStats {
        let size = (size.0.max(1), size.1.max(1));
        self.write_frame_uniform(frame, size);
        let mut stats = FrameStats::default();
        let records = self.collect(frame, size, &mut stats);
        self.blocks.upload(&self.device, &self.queue, &self.layouts);
        for record in &records {
            self.pipelines.ensure(&self.device, record.key);
        }
        let depth = self.depth_view(size);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let c = frame.clear_color;
            let c = if self.encode_srgb {
                c.map(linear_to_srgb)
            } else {
                c
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(c.x),
                            g: f64::from(c.y),
                            b: f64::from(c.z),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            let mut current: Option<PipelineKey> = None;
            for r in &records {
                let Some(model) = self.models.get(r.model).and_then(Option::as_ref) else {
                    continue;
                };
                let Some(primitive) = model.meshes.get(r.mesh).and_then(|m| m.get(r.primitive))
                else {
                    continue;
                };
                let (Some(chunk), Some(material)) = (
                    primitive.chunks.get(r.chunk),
                    model.materials.get(r.material),
                ) else {
                    continue;
                };
                if current != Some(r.key) {
                    let Some(pipeline) = self.pipelines.lookup(r.key) else {
                        continue;
                    };
                    pass.set_pipeline(pipeline);
                    current = Some(r.key);
                }
                let offsets = [
                    (u64::from(r.draw_block) * self.blocks.draw_stride) as u32,
                    (u64::from(r.joint_block) * JOINTS_SIZE) as u32,
                ];
                pass.set_bind_group(1, &material.bind_group, &[]);
                pass.set_bind_group(2, &self.blocks.group, &offsets);
                pass.set_vertex_buffer(0, primitive.vertices.slice(..));
                pass.set_index_buffer(primitive.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(chunk.first..chunk.first + chunk.count, 0, 0..1);
                stats.draws += 1;
                stats.triangles += u64::from(chunk.count / 3);
            }
        }
        if let Some(overlay) = frame.overlay {
            stats.overlay_quads = self.overlay.draw(
                &self.device,
                &self.queue,
                &mut encoder,
                target,
                size,
                self.encode_srgb,
                overlay,
                &self.images,
            );
        }
        self.queue.submit([encoder.finish()]);
        stats
    }

    fn write_frame_uniform(&self, frame: &Frame<'_>, size: (u32, u32)) {
        let mut data: Vec<f32> = frame
            .camera
            .view_projection(size.0, size.1)
            .to_cols_array()
            .to_vec();
        let p = frame.camera.position();
        let fog = frame.fog;
        let fog_color = fog.map_or(Vec3::ZERO, |f| f.color);
        let (start, end) = fog.map_or((0.0, 0.0), |f| (f.start, f.end));
        data.extend([p.x, p.y, p.z, frame.exposure]);
        data.extend([
            frame.ambient.x,
            frame.ambient.y,
            frame.ambient.z,
            frame.gamma,
        ]);
        data.extend([
            fog_color.x,
            fog_color.y,
            fog_color.z,
            if fog.is_some() { 1.0 } else { 0.0 },
        ]);
        data.extend([start, end, if self.encode_srgb { 1.0 } else { 0.0 }, 0.0]);
        data.extend([frame.sky_color.x, frame.sky_color.y, frame.sky_color.z, 0.0]);
        self.queue
            .write_buffer(&self.frame_buffer, 0, bytemuck::cast_slice(&data));
    }

    /// Walks the items, culls pieces out of view, picks their lights and
    /// fills the per-draw blocks.
    fn collect(
        &mut self,
        frame: &Frame<'_>,
        size: (u32, u32),
        stats: &mut FrameStats,
    ) -> Vec<Record> {
        let frustum = Frustum::new(frame.camera.view_projection(size.0, size.1));
        let eye = frame.camera.position();
        self.blocks.draw_data.clear();
        self.blocks.joint_data.clear();
        self.blocks.joint_data.resize(JOINTS_SIZE as usize, 0); // block 0: unused by static draws
        let mut records = Vec::new();
        for item in frame.items {
            let Some(model) = self.models.get(item.model.0).and_then(Option::as_ref) else {
                continue;
            };
            for placement in &model.placements {
                let Some(&node_matrix) = item.nodes.get(placement.node) else {
                    continue;
                };
                let Some(primitives) = model.meshes.get(placement.mesh) else {
                    continue;
                };
                let skin = placement.skin.and_then(|s| model.skins.get(s));
                let mut joint_block = 0u32;
                let mut skinned_box = None;
                if let Some(skin) = skin {
                    joint_block = (self.blocks.joint_data.len() as u64 / JOINTS_SIZE) as u32;
                    let mut lo = Vec3::splat(f32::INFINITY);
                    let mut hi = Vec3::splat(f32::NEG_INFINITY);
                    let mut block = vec![0f32; JOINTS_SIZE as usize / 4];
                    for (i, (&joint, inverse)) in
                        skin.joints.iter().zip(&skin.inverse_bind).enumerate()
                    {
                        let world = item.nodes.get(joint).copied().unwrap_or(Mat4::IDENTITY);
                        let p = world.w_axis.truncate();
                        (lo, hi) = (lo.min(p), hi.max(p));
                        if let Some(slot) = block.get_mut(i * 16..i * 16 + 16) {
                            slot.copy_from_slice(&(world * *inverse).to_cols_array());
                        }
                    }
                    self.blocks.joint_data.extend(bytemuck::cast_slice(&block));
                    // Vertices stay near their joints; a metre of margin covers the body.
                    skinned_box = Some((lo - Vec3::ONE, hi + Vec3::ONE));
                }
                for (p_index, primitive) in primitives.iter().enumerate() {
                    let Some(material) = model.materials.get(primitive.material) else {
                        continue;
                    };
                    let skinned = primitive.skinned && skin.is_some();
                    let key = PipelineKey {
                        blend: material.blend,
                        skinned,
                        double_sided: material.double_sided,
                    };
                    for (c_index, chunk) in primitive.chunks.iter().enumerate() {
                        let (lo, hi) = match (skinned, skinned_box) {
                            (true, Some(b)) => b,
                            _ => transform_box(node_matrix, chunk.min, chunk.max),
                        };
                        if !frustum.may_see(lo, hi) {
                            stats.culled += 1;
                            continue;
                        }
                        lights::select(
                            frame.lights,
                            lo,
                            hi,
                            item.world,
                            MAX_LIGHTS_PER_DRAW,
                            &mut self.selected,
                        );
                        let model_matrix = if skinned { Mat4::IDENTITY } else { node_matrix };
                        let draw_block =
                            self.blocks
                                .push_draw(model_matrix, frame.lights, &self.selected);
                        records.push(Record {
                            key,
                            model: item.model.0,
                            mesh: placement.mesh,
                            primitive: p_index,
                            chunk: c_index,
                            material: primitive.material,
                            draw_block,
                            joint_block: if skinned { joint_block } else { 0 },
                            distance: ((lo + hi) * 0.5).distance(eye),
                        });
                    }
                }
            }
        }
        // Opaque first, grouped by pipeline and material; then blended ones, far to near.
        records.sort_by(|a, b| {
            a.key.blend.cmp(&b.key.blend).then_with(|| {
                if a.key.blend {
                    b.distance.total_cmp(&a.distance)
                } else {
                    a.key.cmp(&b.key).then(a.material.cmp(&b.material))
                }
            })
        });
        records
    }

    fn depth_view(&mut self, size: (u32, u32)) -> wgpu::TextureView {
        if let Some((made, view)) = &self.depth
            && *made == size
        {
            return view.clone();
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.depth = Some((size, view.clone()));
        view
    }
}

impl Blocks {
    fn new(
        device: &wgpu::Device,
        layouts: &Layouts,
        draw_stride: u64,
        draws: u64,
        joints: u64,
    ) -> Self {
        let draws_buffer = uniform_buffer(device, "draws", draw_stride * draws);
        let joints_buffer = uniform_buffer(device, "joints", JOINTS_SIZE * joints);
        let group = draw_group(device, layouts, &draws_buffer, &joints_buffer);
        Self {
            draw_stride,
            draws: draws_buffer,
            joints: joints_buffer,
            group,
            draw_data: Vec::new(),
            joint_data: Vec::new(),
        }
    }

    /// Adds one draw's block and returns its number.
    fn push_draw(&mut self, model: Mat4, lights: &[crate::PointLight], selected: &[usize]) -> u32 {
        let block = (self.draw_data.len() as u64 / self.draw_stride) as u32;
        let normal = Mat3::from_mat4(model).inverse().transpose();
        let mut data: Vec<f32> = model.to_cols_array().to_vec();
        for column in [normal.x_axis, normal.y_axis, normal.z_axis] {
            data.extend([column.x, column.y, column.z, 0.0]);
        }
        let start = self.draw_data.len();
        self.draw_data.extend(bytemuck::cast_slice(&data));
        self.draw_data.extend((selected.len() as u32).to_le_bytes());
        self.draw_data.extend([0u8; 12]);
        for light in selected.iter().filter_map(|&i| lights.get(i)) {
            let c = light.color * light.intensity;
            let values = [
                light.position.x,
                light.position.y,
                light.position.z,
                light.range.max(1e-3),
                c.x,
                c.y,
                c.z,
                0.0,
            ];
            self.draw_data.extend(bytemuck::cast_slice(&values));
        }
        self.draw_data.resize(start + self.draw_stride as usize, 0);
        block
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layouts: &Layouts) {
        if self.draw_data.is_empty() {
            self.draw_data.resize(self.draw_stride as usize, 0);
        }
        let grow = |buffer: &wgpu::Buffer, needed: usize, label: &str| {
            (buffer.size() < needed as u64)
                .then(|| uniform_buffer(device, label, (needed as u64).next_power_of_two()))
        };
        let new_draws = grow(&self.draws, self.draw_data.len(), "draws");
        let new_joints = grow(&self.joints, self.joint_data.len(), "joints");
        if new_draws.is_some() || new_joints.is_some() {
            if let Some(b) = new_draws {
                self.draws = b;
            }
            if let Some(b) = new_joints {
                self.joints = b;
            }
            self.group = draw_group(device, layouts, &self.draws, &self.joints);
        }
        queue.write_buffer(&self.draws, 0, &self.draw_data);
        queue.write_buffer(&self.joints, 0, &self.joint_data);
    }
}

fn uniform_buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn draw_group(
    device: &wgpu::Device,
    layouts: &Layouts,
    draws: &wgpu::Buffer,
    joints: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let binding = |buffer, size| {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: 0,
            size: wgpu::BufferSize::new(size),
        })
    };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("draw"),
        layout: &layouts.draw,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: binding(draws, DRAW_SIZE),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: binding(joints, JOINTS_SIZE),
            },
        ],
    })
}

/// The box around a mesh-space box once transformed.
fn transform_box(m: Mat4, min: Vec3, max: Vec3) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for i in 0..8 {
        let corner = Vec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        );
        let p = m.transform_point3(corner);
        (lo, hi) = (lo.min(p), hi.max(p));
    }
    (lo, hi)
}

fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
