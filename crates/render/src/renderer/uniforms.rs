//! The per-frame uniform block and the depth buffer.

use scene::glam::Vec3;

use super::Renderer;
use crate::frame::Frame;
use crate::pipeline::DEPTH_FORMAT;

impl Renderer {
    /// Writes the camera, fog, ambient and sky values of `frame`.
    pub(super) fn write_frame_uniform(&self, frame: &Frame<'_>, size: (u32, u32)) {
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

    /// A depth buffer of `size`, made again only when the size changes.
    pub(super) fn depth_view(&mut self, size: (u32, u32)) -> wgpu::TextureView {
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
