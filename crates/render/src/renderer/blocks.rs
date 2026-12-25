//! The per-draw and per-skin uniform blocks.

use scene::glam::{Mat3, Mat4, Vec3};

use crate::PointLight;
use crate::model::GpuSkin;
use crate::pipeline::{DRAW_SIZE, JOINTS_SIZE, Layouts};

/// The per-draw and per-skin uniform buffers, grown as needed.
pub(super) struct Blocks {
    pub(super) draw_stride: u64,
    pub(super) draws: wgpu::Buffer,
    pub(super) joints: wgpu::Buffer,
    pub(super) group: wgpu::BindGroup,
    pub(super) draw_data: Vec<u8>,
    pub(super) joint_data: Vec<u8>,
}

impl Blocks {
    pub(super) fn new(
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
    pub(super) fn push_draw(
        &mut self,
        model: Mat4,
        lights: &[PointLight],
        selected: &[usize],
    ) -> u32 {
        let block = (self.draw_data.len() as u64 / self.draw_stride) as u32;
        let chosen: Vec<&PointLight> = selected.iter().filter_map(|&i| lights.get(i)).collect();
        write_draw_block(
            &mut self.draw_data,
            self.draw_stride as usize,
            model,
            &chosen,
        );
        block
    }

    /// Adds one skin's joint block for the node matrices `nodes` and
    /// returns its number and a box that holds the skinned vertices.
    pub(super) fn push_joints(&mut self, skin: &GpuSkin, nodes: &[Mat4]) -> (u32, (Vec3, Vec3)) {
        let block = (self.joint_data.len() as u64 / JOINTS_SIZE) as u32;
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        let mut data = vec![0f32; JOINTS_SIZE as usize / 4];
        for (i, (&joint, inverse)) in skin.joints.iter().zip(&skin.inverse_bind).enumerate() {
            let world = nodes.get(joint).copied().unwrap_or(Mat4::IDENTITY);
            let p = world.w_axis.truncate();
            (lo, hi) = (lo.min(p), hi.max(p));
            if let Some(slot) = data.get_mut(i * 16..i * 16 + 16) {
                slot.copy_from_slice(&(world * *inverse).to_cols_array());
            }
        }
        self.joint_data.extend(bytemuck::cast_slice(&data));
        // Vertices stay near their joints; a metre of margin covers the body.
        (block, (lo - Vec3::ONE, hi + Vec3::ONE))
    }

    pub(super) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layouts: &Layouts) {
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

pub(super) fn uniform_buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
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

/// Appends one draw block of `stride` bytes: the model matrix, the normal
/// matrix as three padded columns, the light count padded to 16 bytes, then
/// per light its position and range, and its colour times its intensity.
fn write_draw_block(out: &mut Vec<u8>, stride: usize, model: Mat4, lights: &[&PointLight]) {
    let start = out.len();
    let normal = Mat3::from_mat4(model).inverse().transpose();
    out.extend(bytemuck::cast_slice(&model.to_cols_array()));
    for column in [normal.x_axis, normal.y_axis, normal.z_axis] {
        out.extend(bytemuck::cast_slice(&[column.x, column.y, column.z, 0.0]));
    }
    out.extend((lights.len() as u32).to_le_bytes());
    out.extend([0u8; 12]);
    for light in lights {
        let c = light.color * light.intensity;
        let p = light.position;
        let values = [p.x, p.y, p.z, light.range.max(1e-3), c.x, c.y, c.z, 0.0];
        out.extend(bytemuck::cast_slice(&values));
    }
    out.resize(start + stride, 0);
}

#[cfg(test)]
mod tests {
    use scene::glam::Vec3;

    use super::*;

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect()
    }

    #[test]
    fn a_draw_block_holds_matrices_and_lights_in_shader_order() {
        let model = Mat4::from_scale_rotation_translation(
            Vec3::new(2.0, 2.0, 2.0),
            scene::glam::Quat::IDENTITY,
            Vec3::new(1.0, 2.0, 3.0),
        );
        let light = PointLight {
            position: Vec3::new(4.0, 5.0, 6.0),
            color: Vec3::new(1.0, 0.5, 0.25),
            intensity: 2.0,
            range: 0.0,
            lights_world: true,
        };
        let mut out = vec![7u8; 4];
        write_draw_block(&mut out, 256, model, &[&light]);
        assert_eq!(out.len(), 4 + 256);
        let block = &out[4..];
        assert_eq!(floats(&block[..64]), model.to_cols_array());
        // The normal matrix of a uniform scale by 2 is a scale by 0.5.
        assert_eq!(
            floats(&block[64..112]),
            [0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0]
        );
        assert_eq!(block[112..116], 1u32.to_le_bytes());
        assert_eq!(block[116..128], [0; 12]);
        assert_eq!(
            floats(&block[128..160]),
            [4.0, 5.0, 6.0, 1e-3, 2.0, 1.0, 0.5, 0.0]
        );
        assert!(block[160..].iter().all(|&b| b == 0));
    }
}
