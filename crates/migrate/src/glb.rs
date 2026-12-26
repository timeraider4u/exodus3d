//! Writing `.glb` files: the engine's builder from `scene::glb`, plus what
//! only the converters need.

use gltf_json as json;
use json::validation::Checked::Valid;
use legacy_formats::RgbaImage;
pub(crate) use scene::glb::{Glb, channel, empty_node, raw};

use crate::output::encode_png;

/// An empty document whose asset names this tool.
pub(crate) fn new_glb() -> Glb {
    Glb::new(format!("exodus3d migrate {}", env!("CARGO_PKG_VERSION")))
}

/// `image` embedded as PNG, as a texture that repeats in both directions
/// with linear filtering.
pub(crate) fn texture(
    glb: &mut Glb,
    image: &RgbaImage,
    name: Option<String>,
) -> Result<json::Index<json::Texture>, String> {
    let png = encode_png(image).map_err(|e| format!("cannot encode a texture: {e}"))?;
    Ok(glb.texture(&png, name, scene::Sampler::default()))
}

/// An opaque, single-sided material without metal or shine: the old
/// formats have no such terms. `color` multiplies `texture`, if any.
pub(crate) fn pbr_material(
    name: String,
    color: [f32; 4],
    texture: Option<json::Index<json::Texture>>,
) -> json::Material {
    json::Material {
        alpha_cutoff: None,
        alpha_mode: Valid(json::material::AlphaMode::Opaque),
        double_sided: false,
        name: Some(name),
        pbr_metallic_roughness: json::material::PbrMetallicRoughness {
            base_color_factor: json::material::PbrBaseColorFactor(color),
            base_color_texture: texture.map(|index| json::texture::Info {
                index,
                tex_coord: 0,
                extensions: None,
                extras: None,
            }),
            metallic_factor: json::material::StrengthFactor(0.0),
            roughness_factor: json::material::StrengthFactor(1.0),
            metallic_roughness_texture: None,
            extensions: None,
            extras: None,
        },
        normal_texture: None,
        occlusion_texture: None,
        emissive_texture: None,
        emissive_factor: json::material::EmissiveFactor([0.0; 3]),
        extensions: None,
        extras: None,
    }
}
