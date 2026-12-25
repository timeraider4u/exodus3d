//! A scene uploaded to the GPU.

use scene::glam::{Mat4, Vec3};
use scene::{AlphaMode, Primitive, Scene};
use wgpu::util::DeviceExt;

use crate::chunk::{self, CELL_SIZE};
use crate::gpu::RenderError;
use crate::pipeline::{Layouts, MAX_JOINTS};
use crate::texture::{self, Samplers};

/// A range of indices drawn as one piece, with its box in mesh space.
pub(crate) struct ChunkRange {
    pub(crate) first: u32,
    pub(crate) count: u32,
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
}

pub(crate) struct GpuPrimitive {
    pub(crate) vertices: wgpu::Buffer,
    pub(crate) indices: wgpu::Buffer,
    pub(crate) skinned: bool,
    /// Index into the model's materials (the last one is the default).
    pub(crate) material: usize,
    pub(crate) chunks: Vec<ChunkRange>,
}

pub(crate) struct GpuMaterial {
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) blend: bool,
    pub(crate) double_sided: bool,
}

/// A mesh hung on a node, possibly skinned.
pub(crate) struct Placement {
    pub(crate) node: usize,
    pub(crate) mesh: usize,
    pub(crate) skin: Option<usize>,
}

pub(crate) struct GpuSkin {
    pub(crate) joints: Vec<usize>,
    pub(crate) inverse_bind: Vec<Mat4>,
}

pub(crate) struct GpuModel {
    pub(crate) meshes: Vec<Vec<GpuPrimitive>>,
    pub(crate) materials: Vec<GpuMaterial>,
    pub(crate) placements: Vec<Placement>,
    pub(crate) skins: Vec<GpuSkin>,
}

pub(crate) struct Uploader<'a> {
    pub(crate) device: &'a wgpu::Device,
    pub(crate) queue: &'a wgpu::Queue,
    pub(crate) layouts: &'a Layouts,
    pub(crate) samplers: &'a mut Samplers,
    pub(crate) white: &'a wgpu::TextureView,
}

impl Uploader<'_> {
    pub(crate) fn model(&mut self, scene: &Scene) -> Result<GpuModel, RenderError> {
        for skin in &scene.skins {
            if skin.joints.len() > MAX_JOINTS {
                return Err(RenderError::Unsupported(format!(
                    "a skin has {} joints; at most {MAX_JOINTS} are drawn",
                    skin.joints.len()
                )));
            }
        }
        let views: Vec<wgpu::TextureView> = scene
            .images
            .iter()
            .map(|i| {
                texture::upload(
                    self.device,
                    self.queue,
                    i.name.as_deref(),
                    i.width,
                    i.height,
                    &i.rgba,
                    true,
                )
            })
            .collect();
        let mut materials: Vec<GpuMaterial> = scene
            .materials
            .iter()
            .map(|m| self.material(m, &views))
            .collect();
        let default = materials.len();
        materials.push(self.material(&scene::Material::default(), &views));
        let meshes = scene
            .meshes
            .iter()
            .map(|mesh| {
                mesh.primitives
                    .iter()
                    .filter(|p| !p.indices.is_empty())
                    .map(|p| self.primitive(p, default))
                    .collect()
            })
            .collect();
        let placements = scene
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(node, n)| {
                Some(Placement {
                    node,
                    mesh: n.mesh?,
                    skin: n.skin,
                })
            })
            .collect();
        let skins = scene
            .skins
            .iter()
            .map(|s| GpuSkin {
                joints: s.joints.clone(),
                inverse_bind: s.inverse_bind.clone(),
            })
            .collect();
        Ok(GpuModel {
            meshes,
            materials,
            placements,
            skins,
        })
    }

    fn material(&mut self, material: &scene::Material, views: &[wgpu::TextureView]) -> GpuMaterial {
        let (cutoff, masked) = match material.alpha {
            AlphaMode::Mask { cutoff } => (cutoff, 1.0),
            _ => (0.0, 0.0),
        };
        let data: [f32; 12] = [
            material.base_color.x,
            material.base_color.y,
            material.base_color.z,
            material.base_color.w,
            material.emissive.x,
            material.emissive.y,
            material.emissive.z,
            0.0,
            cutoff,
            masked,
            if material.sky { 1.0 } else { 0.0 },
            0.0,
        ];
        let uniform = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: material.name.as_deref(),
                contents: bytemuck::cast_slice(&data),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let texture = material
            .texture
            .and_then(|t| Some((views.get(t.image)?, t.sampler)));
        let (view, sampler) = texture.unwrap_or((self.white, scene::Sampler::default()));
        let sampler = self.samplers.get(self.device, sampler);
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: material.name.as_deref(),
            layout: &self.layouts.material,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        GpuMaterial {
            bind_group,
            blend: material.alpha == AlphaMode::Blend,
            double_sided: material.double_sided,
        }
    }

    fn primitive(&self, primitive: &Primitive, default_material: usize) -> GpuPrimitive {
        let skinned = primitive.is_skinned();
        let mut bytes: Vec<u8> = Vec::new();
        for i in 0..primitive.positions.len() {
            let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
            bytes.extend(floats(&primitive.positions[i]));
            bytes.extend(floats(&primitive.normals[i]));
            bytes.extend(floats(&primitive.uvs[i]));
            if skinned {
                bytes.extend(primitive.joints[i].iter().flat_map(|j| j.to_le_bytes()));
                bytes.extend(floats(&primitive.weights[i]));
            }
        }
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("vertices"),
                contents: &bytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
        // Skinned meshes move as a whole, so they are not split.
        let pieces = if skinned {
            vec![chunk::Chunk {
                indices: primitive.indices.clone(),
                min: primitive.min,
                max: primitive.max,
            }]
        } else {
            chunk::split(&primitive.positions, &primitive.indices, CELL_SIZE)
        };
        let mut indices = Vec::with_capacity(primitive.indices.len());
        let chunks = pieces
            .into_iter()
            .map(|piece| {
                let first = indices.len() as u32;
                indices.extend_from_slice(&piece.indices);
                ChunkRange {
                    first,
                    count: piece.indices.len() as u32,
                    min: piece.min,
                    max: piece.max,
                }
            })
            .collect();
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        GpuPrimitive {
            vertices,
            indices,
            skinned,
            material: primitive.material.unwrap_or(default_material),
            chunks,
        }
    }
}
