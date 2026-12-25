//! Building glTF 2.0 binary files (`.glb`): the JSON document and one
//! binary buffer, written as the container of the glTF 2.0 specification.

use gltf_json as json;
use json::validation::Checked::Valid;
use json::validation::USize64;
use legacy_formats::RgbaImage;
use serde_json::json as value;

use crate::output::encode_png;

/// Bytes of the `.glb` header: magic, version and total length.
const GLB_HEADER_LEN: usize = 12;
/// Bytes before each chunk's data: its length and type.
const GLB_CHUNK_HEADER_LEN: usize = 8;
/// The container version that glTF 2.0 writes.
const GLB_VERSION: u32 = 2;

/// A glTF document being built, with its binary buffer.
pub(crate) struct Glb {
    /// The JSON document.
    pub(crate) root: json::Root,
    bin: Vec<u8>,
    /// The one texture sampler, once a texture needs it.
    sampler: Option<json::Index<json::texture::Sampler>>,
}

impl Glb {
    /// An empty document whose asset names this tool.
    pub(crate) fn new() -> Self {
        let root = json::Root {
            asset: json::Asset {
                generator: Some(format!("exodus3d migrate {}", env!("CARGO_PKG_VERSION"))),
                ..Default::default()
            },
            ..Default::default()
        };
        Self {
            root,
            bin: Vec::new(),
            sampler: None,
        }
    }

    /// Adds `bytes` to the binary chunk, 4-byte aligned.
    pub(crate) fn view(
        &mut self,
        bytes: &[u8],
        target: Option<json::buffer::Target>,
    ) -> json::Index<json::buffer::View> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.root.push(json::buffer::View {
            buffer: json::Index::new(0),
            byte_length: USize64::from(bytes.len()),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            name: None,
            target: target.map(Valid),
            extensions: None,
            extras: None,
        })
    }

    pub(crate) fn accessor(
        &mut self,
        data: &[f32],
        count: usize,
        type_: json::accessor::Type,
        bounds: Option<(Vec<f32>, Vec<f32>)>,
        target: Option<json::buffer::Target>,
    ) -> json::Index<json::Accessor> {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let (min, max) = bounds.map_or((None, None), |(a, b)| (Some(value!(a)), Some(value!(b))));
        self.root.push(json::Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(count),
            component_type: Valid(json::accessor::GenericComponentType(
                json::accessor::ComponentType::F32,
            )),
            extensions: None,
            extras: None,
            type_: Valid(type_),
            min,
            max,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    pub(crate) fn index_accessor(&mut self, indices: &[u32]) -> json::Index<json::Accessor> {
        let bytes: Vec<u8> = indices.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(json::buffer::Target::ElementArrayBuffer));
        self.root.push(json::Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(indices.len()),
            component_type: Valid(json::accessor::GenericComponentType(
                json::accessor::ComponentType::U32,
            )),
            extensions: None,
            extras: None,
            type_: Valid(json::accessor::Type::Scalar),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    /// `image` embedded as PNG, as a texture that repeats in both
    /// directions with linear filtering.
    pub(crate) fn texture(
        &mut self,
        image: &RgbaImage,
        name: Option<String>,
    ) -> Result<json::Index<json::Texture>, String> {
        let png = encode_png(image).map_err(|e| format!("cannot encode a texture: {e}"))?;
        let view = self.view(&png, None);
        let source = self.root.push(json::Image {
            buffer_view: Some(view),
            mime_type: Some(json::image::MimeType("image/png".to_owned())),
            name: name.clone(),
            uri: None,
            extensions: None,
            extras: None,
        });
        let sampler = match self.sampler {
            Some(s) => s,
            None => {
                let s = self.root.push(json::texture::Sampler {
                    mag_filter: Some(Valid(json::texture::MagFilter::Linear)),
                    min_filter: Some(Valid(json::texture::MinFilter::LinearMipmapLinear)),
                    name: None,
                    wrap_s: Valid(json::texture::WrappingMode::Repeat),
                    wrap_t: Valid(json::texture::WrappingMode::Repeat),
                    extensions: None,
                    extras: None,
                });
                self.sampler = Some(s);
                s
            }
        };
        Ok(self.root.push(json::Texture {
            name,
            sampler: Some(sampler),
            source,
            extensions: None,
            extras: None,
        }))
    }

    /// Joint numbers, four per vertex, as glTF's `JOINTS_0` wants them.
    pub(crate) fn joints_accessor(&mut self, joints: &[[u16; 4]]) -> json::Index<json::Accessor> {
        let bytes: Vec<u8> = joints
            .as_flattened()
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let view = self.view(&bytes, Some(json::buffer::Target::ArrayBuffer));
        self.root.push(json::Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(joints.len()),
            component_type: Valid(json::accessor::GenericComponentType(
                json::accessor::ComponentType::U16,
            )),
            extensions: None,
            extras: None,
            type_: Valid(json::accessor::Type::Vec4),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    pub(crate) fn time_accessor(&mut self, times: &[f32]) -> json::Index<json::Accessor> {
        let min = times.first().copied().unwrap_or_default();
        let max = times.last().copied().unwrap_or_default();
        self.accessor(
            times,
            times.len(),
            json::accessor::Type::Scalar,
            Some((vec![min], vec![max])),
            None,
        )
    }

    /// The `.glb` container: header, JSON chunk, binary chunk.
    pub(crate) fn finish(mut self) -> Result<Vec<u8>, String> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.root.buffers.push(json::Buffer {
            byte_length: USize64::from(self.bin.len()),
            name: None,
            uri: None,
            extensions: None,
            extras: None,
        });
        let mut text = serde_json::to_vec(&self.root).map_err(|e| e.to_string())?;
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = GLB_HEADER_LEN
            .saturating_add(GLB_CHUNK_HEADER_LEN)
            .saturating_add(text.len())
            .saturating_add(GLB_CHUNK_HEADER_LEN)
            .saturating_add(self.bin.len());
        let length =
            |n: usize| u32::try_from(n).map_err(|_| "the result is too large for .glb".to_owned());
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&GLB_VERSION.to_le_bytes());
        out.extend_from_slice(&length(total)?.to_le_bytes());
        out.extend_from_slice(&length(text.len())?.to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&length(self.bin.len())?.to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&self.bin);
        Ok(out)
    }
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

pub(crate) fn empty_node() -> json::Node {
    json::Node {
        camera: None,
        children: None,
        extensions: None,
        extras: None,
        matrix: None,
        mesh: None,
        name: None,
        rotation: None,
        scale: None,
        translation: None,
        skin: None,
        weights: None,
    }
}

pub(crate) fn channel(
    samplers: &mut Vec<json::animation::Sampler>,
    sampler: json::animation::Sampler,
    node: json::Index<json::Node>,
    property: json::animation::Property,
) -> json::animation::Channel {
    let index = json::Index::push(samplers, sampler);
    json::animation::Channel {
        sampler: index,
        target: json::animation::Target {
            extensions: None,
            extras: None,
            node,
            path: Valid(property),
        },
        extensions: None,
        extras: None,
    }
}

pub(crate) fn raw(value: &serde_json::Value) -> Result<json::Extras, String> {
    serde_json::value::to_raw_value(value)
        .map(Some)
        .map_err(|e| e.to_string())
}
