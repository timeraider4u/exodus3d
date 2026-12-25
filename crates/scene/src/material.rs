use glam::{Vec3, Vec4};
use serde_json::Value as Json;

/// How a material's alpha is used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlphaMode {
    /// Alpha is ignored.
    Opaque,
    /// Pixels with alpha below the cutoff are not drawn; the rest are opaque.
    Mask {
        /// The alpha below which a pixel is dropped.
        cutoff: f32,
    },
    /// The colour is blended with what is behind it by its alpha.
    Blend,
}

/// How texture coordinates outside 0–1 are treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrap {
    /// The texture repeats.
    Repeat,
    /// The texture repeats, mirrored every other time.
    MirroredRepeat,
    /// The edge pixels are stretched.
    ClampToEdge,
}

/// How texture pixels are filtered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// The nearest pixel.
    Nearest,
    /// A blend of the nearest pixels.
    Linear,
}

/// How a texture is sampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sampler {
    /// Wrapping along u.
    pub wrap_u: Wrap,
    /// Wrapping along v.
    pub wrap_v: Wrap,
    /// Filter when the texture is magnified.
    pub mag: Filter,
    /// Filter when the texture is minified.
    pub min: Filter,
    /// Whether mip levels should be made and used.
    pub mipmaps: bool,
}

impl Default for Sampler {
    /// Repeat, linear filtering, with mip levels: glTF's usual choice.
    fn default() -> Self {
        Self {
            wrap_u: Wrap::Repeat,
            wrap_v: Wrap::Repeat,
            mag: Filter::Linear,
            min: Filter::Linear,
            mipmaps: true,
        }
    }
}

/// A texture used by a material: an image and how it is sampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureRef {
    /// Index into [`Scene::images`](crate::Scene::images).
    pub image: usize,
    /// How the image is sampled.
    pub sampler: Sampler,
    /// Which texture-coordinate set the texture uses (only set 0 is loaded).
    pub tex_coord: u32,
}

/// A surface's look, from glTF's metallic-roughness material.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// The material's name, if it has one.
    pub name: Option<String>,
    /// Linear RGBA multiplied with the texture.
    pub base_color: Vec4,
    /// The base colour texture, if any.
    pub texture: Option<TextureRef>,
    /// How alpha is used.
    pub alpha: AlphaMode,
    /// Whether back faces are drawn too.
    pub double_sided: bool,
    /// Light the surface gives off, linear RGB.
    pub emissive: Vec3,
    /// Whether the level converter marked this as a sky surface
    /// (`extras.sky`). A sky surface shows the sky instead of its texture.
    pub sky: bool,
    /// The material's `extras`, if any.
    pub extras: Option<Json>,
}

impl Default for Material {
    /// glTF's default material: white, opaque, one-sided.
    fn default() -> Self {
        Self {
            name: None,
            base_color: Vec4::ONE,
            texture: None,
            alpha: AlphaMode::Opaque,
            double_sided: false,
            emissive: Vec3::ZERO,
            sky: false,
            extras: None,
        }
    }
}

pub(crate) fn read_material(material: &gltf::Material<'_>) -> Material {
    let pbr = material.pbr_metallic_roughness();
    let texture = pbr.base_color_texture().map(|info| TextureRef {
        image: info.texture().source().index(),
        sampler: read_sampler(&info.texture().sampler()),
        tex_coord: info.tex_coord(),
    });
    let alpha = match material.alpha_mode() {
        gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
        gltf::material::AlphaMode::Mask => AlphaMode::Mask {
            cutoff: material.alpha_cutoff().unwrap_or(0.5),
        },
        gltf::material::AlphaMode::Blend => AlphaMode::Blend,
    };
    let extras = crate::load::extras(material.extras());
    let sky = extras
        .as_ref()
        .and_then(|e| e.get("sky"))
        .and_then(Json::as_bool)
        .unwrap_or(false);
    Material {
        name: material.name().map(str::to_owned),
        base_color: Vec4::from(pbr.base_color_factor()),
        texture,
        alpha,
        double_sided: material.double_sided(),
        emissive: Vec3::from(material.emissive_factor()),
        sky,
        extras,
    }
}

fn read_sampler(sampler: &gltf::texture::Sampler<'_>) -> Sampler {
    use gltf::texture::{MagFilter, MinFilter, WrappingMode};
    let wrap = |mode| match mode {
        WrappingMode::Repeat => Wrap::Repeat,
        WrappingMode::MirroredRepeat => Wrap::MirroredRepeat,
        WrappingMode::ClampToEdge => Wrap::ClampToEdge,
    };
    let mag = match sampler.mag_filter() {
        Some(MagFilter::Nearest) => Filter::Nearest,
        Some(MagFilter::Linear) | None => Filter::Linear,
    };
    let (min, mipmaps) = match sampler.min_filter() {
        Some(MinFilter::Nearest) => (Filter::Nearest, false),
        Some(MinFilter::Linear) => (Filter::Linear, false),
        Some(MinFilter::NearestMipmapNearest | MinFilter::NearestMipmapLinear) => {
            (Filter::Nearest, true)
        }
        Some(MinFilter::LinearMipmapNearest | MinFilter::LinearMipmapLinear) | None => {
            (Filter::Linear, true)
        }
    };
    Sampler {
        wrap_u: wrap(sampler.wrap_s()),
        wrap_v: wrap(sampler.wrap_t()),
        mag,
        min,
        mipmaps,
    }
}
