//! Textures and samplers on the GPU.

use std::collections::HashMap;

use scene::{Filter, Sampler, Wrap};

use crate::mips;

/// One white, fully opaque RGBA8 pixel.
pub(crate) const OPAQUE_WHITE: [u8; 4] = [255; 4];

/// Uploads an RGBA8 sRGB image with its mip levels (or only the base level
/// when `mipmaps` is false). Images larger than the device allows are
/// replaced by their largest mip level that fits.
pub(crate) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: Option<&str>,
    width: u32,
    height: u32,
    rgba: &[u8],
    mipmaps: bool,
) -> wgpu::TextureView {
    let max = device.limits().max_texture_dimension_2d.max(1);
    let mut levels = if mipmaps {
        mips::chain(width, height, rgba)
    } else {
        let mut level = (width, height, rgba.to_vec());
        while level.0 > max || level.1 > max {
            level = mips::half(level.0, level.1, &level.2);
        }
        vec![level]
    };
    levels.retain(|(w, h, _)| *w <= max && *h <= max);
    if levels.is_empty() {
        levels.push((1, 1, OPAQUE_WHITE.to_vec()));
    }
    let (w, h, _) = levels[0];
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label,
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, (lw, lh, pixels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(lw * 4),
                rows_per_image: Some(*lh),
            },
            wgpu::Extent3d {
                width: *lw,
                height: *lh,
                depth_or_array_layers: 1,
            },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Samplers made once per distinct setting.
#[derive(Default)]
pub(crate) struct Samplers {
    made: HashMap<SamplerKey, wgpu::Sampler>,
}

type SamplerKey = (u8, u8, u8, u8, bool);

impl Samplers {
    pub(crate) fn get(&mut self, device: &wgpu::Device, sampler: Sampler) -> wgpu::Sampler {
        let key = (
            sampler.wrap_u as u8,
            sampler.wrap_v as u8,
            sampler.mag as u8,
            sampler.min as u8,
            sampler.mipmaps,
        );
        self.made
            .entry(key)
            .or_insert_with(|| {
                let filter = |f| match f {
                    Filter::Nearest => wgpu::FilterMode::Nearest,
                    Filter::Linear => wgpu::FilterMode::Linear,
                };
                let wrap = |w| match w {
                    Wrap::Repeat => wgpu::AddressMode::Repeat,
                    Wrap::MirroredRepeat => wgpu::AddressMode::MirrorRepeat,
                    Wrap::ClampToEdge => wgpu::AddressMode::ClampToEdge,
                };
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("material sampler"),
                    address_mode_u: wrap(sampler.wrap_u),
                    address_mode_v: wrap(sampler.wrap_v),
                    mag_filter: filter(sampler.mag),
                    min_filter: filter(sampler.min),
                    mipmap_filter: if sampler.mipmaps {
                        wgpu::MipmapFilterMode::Linear
                    } else {
                        wgpu::MipmapFilterMode::Nearest
                    },
                    ..wgpu::SamplerDescriptor::default()
                })
            })
            .clone()
    }
}
