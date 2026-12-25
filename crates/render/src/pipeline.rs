//! Bind group layouts and the mesh pipelines.

use std::collections::HashMap;
use std::num::NonZeroU64;

/// Size of one draw's uniform block (see `DrawData` in `mesh.wgsl`).
pub(crate) const DRAW_SIZE: u64 = 64 + 48 + 16 + 32 * crate::MAX_LIGHTS_PER_DRAW as u64;
/// The most joints a skinned mesh may have.
pub(crate) const MAX_JOINTS: usize = 128;
/// Size of one skinned draw's joint block.
pub(crate) const JOINTS_SIZE: u64 = 64 * MAX_JOINTS as u64;
/// Size of the frame uniform block.
pub(crate) const FRAME_SIZE: u64 = 64 + 16 * 5;
/// Size of a material's uniform block.
pub(crate) const MATERIAL_SIZE: u64 = 16 * 3;
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;

/// What makes one mesh pipeline differ from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PipelineKey {
    /// Drawn after the opaque meshes, blended, without writing depth.
    pub(crate) blend: bool,
    pub(crate) skinned: bool,
    pub(crate) double_sided: bool,
}

pub(crate) struct Layouts {
    pub(crate) frame: wgpu::BindGroupLayout,
    pub(crate) material: wgpu::BindGroupLayout,
    pub(crate) draw: wgpu::BindGroupLayout,
}

fn uniform(binding: u32, dynamic: bool, size: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

pub(crate) fn texture_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

impl Layouts {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let frame = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[uniform(0, false, FRAME_SIZE)],
        });
        let [texture, sampler] = texture_entries();
        let material = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                uniform(0, false, MATERIAL_SIZE),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    ..texture
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    ..sampler
                },
            ],
        });
        let draw = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("draw"),
            entries: &[uniform(0, true, DRAW_SIZE), uniform(1, true, JOINTS_SIZE)],
        });
        Self {
            frame,
            material,
            draw,
        }
    }
}

pub(crate) struct Pipelines {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
    made: HashMap<PipelineKey, wgpu::RenderPipeline>,
}

const STATIC_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
const SKINNED_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint16x4, 4 => Float32x4
];
/// Bytes per vertex: position, normal, uv; skinned adds joints and weights.
pub(crate) const STATIC_STRIDE: u64 = 32;
pub(crate) const SKINNED_STRIDE: u64 = 32 + 8 + 16;

impl Pipelines {
    pub(crate) fn new(
        device: &wgpu::Device,
        layouts: &Layouts,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/mesh.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh"),
            bind_group_layouts: &[
                Some(&layouts.frame),
                Some(&layouts.material),
                Some(&layouts.draw),
            ],
            immediate_size: 0,
        });
        Self {
            shader,
            layout,
            color_format,
            made: HashMap::new(),
        }
    }

    pub(crate) fn lookup(&self, key: PipelineKey) -> Option<&wgpu::RenderPipeline> {
        self.made.get(&key)
    }

    /// Makes the pipeline for `key` unless it exists.
    pub(crate) fn ensure(&mut self, device: &wgpu::Device, key: PipelineKey) {
        let Self {
            shader,
            layout,
            color_format,
            made,
        } = self;
        made.entry(key).or_insert_with(|| {
            let (entry, stride, attributes): (_, _, &[wgpu::VertexAttribute]) = if key.skinned {
                ("vs_skinned", SKINNED_STRIDE, &SKINNED_ATTRIBUTES)
            } else {
                ("vs_static", STATIC_STRIDE, &STATIC_ATTRIBUTES)
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("mesh"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: (!key.double_sided).then_some(wgpu::Face::Back),
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!key.blend),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: *color_format,
                        blend: key.blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
    }
}
