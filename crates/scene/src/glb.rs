//! Building glTF 2.0 binary files (`.glb`): the JSON document and one
//! binary buffer, written as the container of the glTF 2.0 specification.
//!
//! [`Scene::to_glb`](crate::Scene::to_glb) writes a whole scene with it;
//! tools that write glTF from their own data, such as the level and actor
//! converter, build the document piece by piece. Nothing here opens files.

pub use gltf::json;
use json::validation::Checked::Valid;
use json::validation::USize64;
use serde_json::json as value;

use crate::{Filter, Sampler, Wrap};

/// Bytes of the `.glb` header: magic, version and total length.
const GLB_HEADER_LEN: usize = 12;
/// Bytes before each chunk's data: its length and type.
const GLB_CHUNK_HEADER_LEN: usize = 8;
/// The container version that glTF 2.0 writes.
const GLB_VERSION: u32 = 2;

/// A glTF document being built, with its binary buffer.
#[derive(Debug)]
pub struct Glb {
    /// The JSON document.
    pub root: json::Root,
    bin: Vec<u8>,
    /// The texture samplers written so far, each once.
    samplers: Vec<(Sampler, json::Index<json::texture::Sampler>)>,
}

impl Glb {
    /// An empty document whose asset names `generator`, the program that
    /// writes it.
    #[must_use]
    pub fn new(generator: String) -> Self {
        let root = json::Root {
            asset: json::Asset {
                generator: Some(generator),
                ..Default::default()
            },
            ..Default::default()
        };
        Self {
            root,
            bin: Vec::new(),
            samplers: Vec::new(),
        }
    }

    /// Adds `bytes` to the binary chunk, 4-byte aligned.
    pub fn view(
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

    /// `count` elements of `type_` from `data`, as 32-bit floats; `bounds`
    /// are the smallest and largest value of each component.
    pub fn accessor(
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

    /// Vertex indices, as 32-bit integers.
    pub fn index_accessor(&mut self, indices: &[u32]) -> json::Index<json::Accessor> {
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

    /// A PNG file embedded as an image, used as a texture with `sampler`.
    pub fn texture(
        &mut self,
        png: &[u8],
        name: Option<String>,
        sampler: Sampler,
    ) -> json::Index<json::Texture> {
        let source = self.image(png, name.clone());
        self.texture_of(source, name, sampler)
    }

    /// A PNG file embedded as an image.
    pub fn image(&mut self, png: &[u8], name: Option<String>) -> json::Index<json::Image> {
        let view = self.view(png, None);
        self.root.push(json::Image {
            buffer_view: Some(view),
            mime_type: Some(json::image::MimeType("image/png".to_owned())),
            name,
            uri: None,
            extensions: None,
            extras: None,
        })
    }

    /// A texture that shows image `source` with `sampler`.
    pub fn texture_of(
        &mut self,
        source: json::Index<json::Image>,
        name: Option<String>,
        sampler: Sampler,
    ) -> json::Index<json::Texture> {
        let sampler = self.sampler(sampler);
        self.root.push(json::Texture {
            name,
            sampler: Some(sampler),
            source,
            extensions: None,
            extras: None,
        })
    }

    /// The sampler for `sampler`, written the first time it is used.
    fn sampler(&mut self, sampler: Sampler) -> json::Index<json::texture::Sampler> {
        if let Some(&(_, index)) = self.samplers.iter().find(|(s, _)| *s == sampler) {
            return index;
        }
        let wrap = |w| {
            Valid(match w {
                Wrap::Repeat => json::texture::WrappingMode::Repeat,
                Wrap::MirroredRepeat => json::texture::WrappingMode::MirroredRepeat,
                Wrap::ClampToEdge => json::texture::WrappingMode::ClampToEdge,
            })
        };
        let mag = match sampler.mag {
            Filter::Nearest => json::texture::MagFilter::Nearest,
            Filter::Linear => json::texture::MagFilter::Linear,
        };
        let min = match (sampler.min, sampler.mipmaps) {
            (Filter::Nearest, false) => json::texture::MinFilter::Nearest,
            (Filter::Linear, false) => json::texture::MinFilter::Linear,
            (Filter::Nearest, true) => json::texture::MinFilter::NearestMipmapNearest,
            (Filter::Linear, true) => json::texture::MinFilter::LinearMipmapLinear,
        };
        let index = self.root.push(json::texture::Sampler {
            mag_filter: Some(Valid(mag)),
            min_filter: Some(Valid(min)),
            name: None,
            wrap_s: wrap(sampler.wrap_u),
            wrap_t: wrap(sampler.wrap_v),
            extensions: None,
            extras: None,
        });
        self.samplers.push((sampler, index));
        index
    }

    /// Joint numbers, four per vertex, as glTF's `JOINTS_0` wants them.
    pub fn joints_accessor(&mut self, joints: &[[u16; 4]]) -> json::Index<json::Accessor> {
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

    /// Animation key times, with their first and last as bounds.
    pub fn time_accessor(&mut self, times: &[f32]) -> json::Index<json::Accessor> {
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
    pub fn finish(mut self) -> Result<Vec<u8>, String> {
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

/// A node with nothing set.
#[must_use]
pub fn empty_node() -> json::Node {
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

/// A channel that animates `property` of `node` with `sampler`, which is
/// added to `samplers`.
pub fn channel(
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

/// `value` as glTF `extras`.
pub fn raw(value: &serde_json::Value) -> Result<json::Extras, String> {
    serde_json::value::to_raw_value(value)
        .map(Some)
        .map_err(|e| e.to_string())
}
