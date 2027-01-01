//! egui's textures on the GPU: the font atlas and any images egui shows.

use std::collections::HashMap;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ImageDelta, TextureId};
use egui::{TextureFilter, TextureOptions, TextureWrapMode};
use render::wgpu;

/// egui's colours are gamma-encoded sRGB, stored as they are: the shader
/// works in gamma space, as egui expects.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// One texture and the bind group that samples it.
struct Entry {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// The textures egui has asked for, by its ids.
pub(crate) struct Textures {
    pub(crate) layout: wgpu::BindGroupLayout,
    entries: HashMap<TextureId, Entry>,
}

impl Textures {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("egui image"),
            entries: &[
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
            ],
        });
        Self {
            layout,
            entries: HashMap::new(),
        }
    }

    /// The bind group of a texture, if egui has set it.
    pub(crate) fn group(&self, id: TextureId) -> Option<&wgpu::BindGroup> {
        self.entries.get(&id).map(|e| &e.group)
    }

    /// Creates and updates the textures egui sets this frame.
    pub(crate) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        delta: &TexturesDelta,
    ) {
        for (id, images) in &delta.set {
            for image in images {
                self.set_one(device, queue, *id, image);
            }
        }
    }

    /// Drops the textures egui no longer needs. Called after the frame
    /// that may still have drawn them.
    pub(crate) fn free(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.entries.remove(id);
        }
    }

    fn set_one(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: TextureId,
        delta: &ImageDelta,
    ) {
        let egui::ImageData::Color(image) = &delta.image;
        let [width, height] = image.resolution().map(|n| n as u32);
        if width == 0 || height == 0 {
            return;
        }
        let origin = match delta.pos {
            Some([x, y]) => wgpu::Origin3d {
                x: x as u32,
                y: y as u32,
                z: 0,
            },
            None => {
                let entry = self.create(device, (width, height), delta.options);
                self.entries.insert(id, entry);
                wgpu::Origin3d::ZERO
            }
        };
        let Some(entry) = self.entries.get(&id) else {
            return;
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &entry.texture,
                mip_level: 0,
                origin,
                aspect: wgpu::TextureAspect::All,
            },
            image.as_raw(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn create(&self, device: &wgpu::Device, size: (u32, u32), options: TextureOptions) -> Entry {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("egui image"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let group = self.sampling(device, &texture, options);
        Entry { texture, group }
    }

    /// Shows `texture`, which the editor draws itself, as egui's `id`,
    /// in place of what `id` showed before.
    pub(crate) fn set_texture(
        &mut self,
        device: &wgpu::Device,
        id: TextureId,
        texture: &wgpu::Texture,
    ) {
        let group = self.sampling(device, texture, TextureOptions::LINEAR);
        let texture = texture.clone();
        self.entries.insert(id, Entry { texture, group });
    }

    /// A bind group that samples `texture` as `options` say.
    fn sampling(
        &self,
        device: &wgpu::Device,
        texture: &wgpu::Texture,
        options: TextureOptions,
    ) -> wgpu::BindGroup {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let address = address_mode(options.wrap_mode);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("egui image"),
            address_mode_u: address,
            address_mode_v: address,
            mag_filter: filter(options.magnification),
            min_filter: filter(options.minification),
            ..wgpu::SamplerDescriptor::default()
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("egui image"),
            layout: &self.layout,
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
        })
    }
}

fn filter(filter: TextureFilter) -> wgpu::FilterMode {
    match filter {
        TextureFilter::Nearest => wgpu::FilterMode::Nearest,
        TextureFilter::Linear => wgpu::FilterMode::Linear,
    }
}

fn address_mode(mode: TextureWrapMode) -> wgpu::AddressMode {
    match mode {
        TextureWrapMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
        TextureWrapMode::Repeat => wgpu::AddressMode::Repeat,
        TextureWrapMode::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
    }
}

#[cfg(test)]
mod tests {
    use super::{address_mode, filter};
    use egui::{TextureFilter, TextureWrapMode};
    use render::wgpu;

    #[test]
    fn egui_options_map_to_wgpu() {
        assert_eq!(filter(TextureFilter::Nearest), wgpu::FilterMode::Nearest);
        assert_eq!(filter(TextureFilter::Linear), wgpu::FilterMode::Linear);
        let mirrored = address_mode(TextureWrapMode::MirroredRepeat);
        assert_eq!(mirrored, wgpu::AddressMode::MirrorRepeat);
        let clamp = address_mode(TextureWrapMode::ClampToEdge);
        assert_eq!(clamp, wgpu::AddressMode::ClampToEdge);
        assert_eq!(
            address_mode(TextureWrapMode::Repeat),
            wgpu::AddressMode::Repeat
        );
    }
}
