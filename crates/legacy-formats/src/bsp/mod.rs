//! Compiled levels (`.bsp`, spec 4).
//!
//! [`Level::parse`] reads every chunk and checks every index and offset
//! between them, so that code using a [`Level`] can index its lists with
//! the stored values without further checks.

mod check;
mod chunk;
mod entities;
mod parse;

use crate::image::OPAQUE;
use crate::motion::{ModelMotion, parse_model_motions};
use crate::{ParseResult, RgbaImage};

/// The palette index that a transparent texture shows as transparent
/// (spec 4.11).
const TRANSPARENT_INDEX: u8 = 255;

/// A point or vector, X, Y, Z (spec 4.1: right-handed, +Y up).
pub type Vec3 = [f32; 3];

/// A palette of 256 colours, R, G, B (spec 4.11).
pub type Palette = Vec<[u8; 3]>;

/// A compiled level (spec 4).
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// Build time: year, month, day of week, day, hour, minute, second,
    /// millisecond (spec 4.4).
    pub build_time: [u16; 8],
    /// Model 0 is the world; the others can move (spec 4.15).
    pub models: Vec<Model>,
    /// Render nodes (spec 4.8).
    pub nodes: Vec<Node>,
    /// Leaves (spec 4.10).
    pub leaves: Vec<Leaf>,
    /// Leaf sides: plane index and side (spec 4.10).
    pub leaf_sides: Vec<(u32, bool)>,
    /// Planes (spec 4.5).
    pub planes: Vec<Plane>,
    /// Faces (spec 4.6).
    pub faces: Vec<Face>,
    /// Faces visible from each leaf (spec 4.3, chunk 12).
    pub leaf_faces: Vec<u32>,
    /// Vertex numbers of the faces (spec 4.3, chunk 13).
    pub vertex_indices: Vec<u32>,
    /// Vertex positions (spec 4.3, chunk 14).
    pub vertices: Vec<Vec3>,
    /// One colour per entry of [`Level::vertex_indices`] (spec 4.6).
    pub vertex_colors: Vec<Vec3>,
    /// Entities (spec 4.17).
    pub entities: Vec<Entity>,
    /// Surface descriptions (spec 4.7).
    pub surfaces: Vec<Surface>,
    /// Textures (spec 4.11).
    pub textures: Vec<Texture>,
    /// Palette indices of all textures (spec 4.11, chunk 19).
    pub texture_pixels: Vec<u8>,
    /// Palettes (spec 4.11, chunk 23).
    pub palettes: Vec<Palette>,
    /// Lightmaps (spec 4.12).
    pub light_data: Vec<u8>,
    /// Visibility row offset of each cluster, if it has one (spec 4.13).
    pub clusters: Vec<Option<u32>>,
    /// Visibility rows (spec 4.13).
    pub visibility: Vec<u8>,
    /// Areas: number and first area portal (spec 4.14).
    pub areas: Vec<(u32, u32)>,
    /// Area portals: model and the area on the far side (spec 4.14).
    pub area_portals: Vec<(u32, u32)>,
    /// Sky settings (spec 4.18).
    pub sky: Sky,
    /// The model motions chunk as stored: text (spec 4.19).
    pub motion_text: Vec<u8>,
    /// Bytes after the end chunk, which should not exist (spec 4.2).
    pub trailing_bytes: usize,
}

/// A model (spec 4.15).
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// Root render node.
    pub root_node: u32,
    /// Bounding box minimum.
    pub min: Vec3,
    /// Bounding box maximum.
    pub max: Vec3,
    /// The point the model rotates about.
    pub origin: Vec3,
    /// First face and number of faces.
    pub faces: (u32, u32),
    /// First leaf and number of leaves.
    pub leaves: (u32, u32),
    /// First cluster and number of clusters.
    pub clusters: (u32, u32),
    /// The areas on the two sides, for models that separate areas.
    pub areas: [i32; 2],
}

/// A render node (spec 4.8).
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Front and back child.
    pub children: [Child; 2],
    /// First face and number of faces on the node's plane.
    pub faces: (u32, u32),
    /// The splitting plane.
    pub plane: u32,
    /// Bounding box minimum.
    pub min: Vec3,
    /// Bounding box maximum.
    pub max: Vec3,
}

/// A child of a render node (spec 4.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Child {
    /// Another node.
    Node(u32),
    /// A leaf.
    Leaf(u32),
}

/// A leaf (spec 4.10).
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    /// Contents flags (spec 4.10).
    pub contents: u32,
    /// Bounding box minimum.
    pub min: Vec3,
    /// Bounding box maximum.
    pub max: Vec3,
    /// First entry and number of entries in [`Level::leaf_faces`].
    pub faces: (u32, u32),
    /// The leaf's cluster, if it has visibility information.
    pub cluster: Option<u32>,
    /// The leaf's area.
    pub area: u32,
    /// First entry and number of entries in [`Level::leaf_sides`].
    pub sides: (u32, u32),
}

/// Contents flags of leaves (spec 4.10).
pub mod contents {
    /// Solid and visible.
    pub const SOLID: u32 = 0x1;
    /// Solid, visible, see-through.
    pub const WINDOW: u32 = 0x2;
    /// Not solid but visible.
    pub const EMPTY: u32 = 0x4;
    /// Solid but invisible.
    pub const CLIP: u32 = 0x40;
}

/// A plane (spec 4.5).
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    /// Unit normal.
    pub normal: Vec3,
    /// Distance from the origin along the normal.
    pub distance: f32,
    /// Plane class, 0–6.
    pub class: i32,
}

/// A face (spec 4.6).
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// First entry and number of entries in [`Level::vertex_indices`].
    pub vertices: (u32, u32),
    /// The face's plane.
    pub plane: u32,
    /// Whether the face points the opposite way from its plane.
    pub flipped: bool,
    /// The face's surface description.
    pub surface: u32,
    /// The face's lightmaps, if it has any.
    pub lightmap: Option<Lightmap>,
    /// Light styles, 0 to 4 of them (spec 4.12).
    pub styles: Vec<u8>,
}

/// Where a face's lightmaps are (spec 4.6, 4.12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lightmap {
    /// Offset of the format byte in [`Level::light_data`].
    pub offset: u32,
    /// Width in samples.
    pub width: u32,
    /// Height in samples.
    pub height: u32,
}

/// A surface description (spec 4.7).
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// U axis.
    pub u_axis: Vec3,
    /// V axis.
    pub v_axis: Vec3,
    /// Shift in U and V, in texture pixels.
    pub shift: [f32; 2],
    /// Draw scale in U and V; never zero.
    pub scale: [f32; 2],
    /// Surface flags (module [`surface`]).
    pub flags: u32,
    /// Light emitted, for the compiler.
    pub face_light: f32,
    /// Reflectivity, for the compiler.
    pub reflectivity: f32,
    /// Opacity, 0–255.
    pub opacity: f32,
    /// Mip-map bias.
    pub mip_bias: f32,
    /// The texture.
    pub texture: u32,
}

/// Surface flags (spec 4.7).
pub mod surface {
    /// The world is drawn reflected in this face.
    pub const MIRROR: u32 = 0x0001;
    /// No lightmap; not affected by dynamic lights.
    pub const FULL_BRIGHT: u32 = 0x0002;
    /// Not drawn: the sky shows through.
    pub const SKY: u32 = 0x0004;
    /// The compiler made light from this face.
    pub const LIGHT: u32 = 0x0008;
    /// Drawn see-through, with palette index 255 transparent.
    pub const TRANSPARENT: u32 = 0x0010;
    /// Lit by the vertex colours.
    pub const GOURAUD: u32 = 0x0020;
    /// Also lit by the vertex colours.
    pub const FLAT: u32 = 0x0040;
    /// No lightmap.
    pub const NO_LIGHTMAP: u32 = 0x8000;
}

/// Bits of [`Texture::flags`] (spec 4.11).
pub mod texture_flags {
    /// A sky texture.
    pub const SKY: u32 = 0x1;
}

/// A texture (spec 4.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    /// The name in the texture library the level was built from.
    pub name: String,
    /// Flags, from [`texture_flags`].
    pub flags: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Offset of the pixels in [`Level::texture_pixels`].
    pub offset: u32,
    /// The texture's palette.
    pub palette: u32,
}

/// An entity: key/value pairs as the editor wrote them (spec 4.17).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entity {
    /// The pairs in stored order.
    pub pairs: Vec<(String, String)>,
}

impl Entity {
    /// The first value of `key`, compared case-insensitively (spec 4.17).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// The entity's class, if it has one.
    pub fn class(&self) -> Option<&str> {
        self.get("classname")
    }
}

/// Sky settings (spec 4.18).
#[derive(Debug, Clone, PartialEq)]
pub struct Sky {
    /// Rotation axis.
    pub axis: Vec3,
    /// Rotation speed in degrees per minute.
    pub speed: f32,
    /// Texture of each side: top, bottom, left, right, front, back.
    pub textures: [Option<u32>; 6],
    /// Draw scale.
    pub scale: f32,
}

impl Level {
    /// The vertex positions of a face, in stored order: clockwise when seen
    /// from the front (spec 4.1). Returns `None` for a face that does not
    /// exist.
    pub fn face_vertices(&self, face: &Face) -> Option<Vec<Vec3>> {
        let (first, count) = face.vertices;
        let first = first as usize;
        let ids = self
            .vertex_indices
            .get(first..first.checked_add(count as usize)?)?;
        ids.iter()
            .map(|&v| self.vertices.get(v as usize).copied())
            .collect()
    }

    /// The vertex colours of a face, in the same order (spec 4.6).
    pub fn face_colors(&self, face: &Face) -> Option<&[Vec3]> {
        let (first, count) = face.vertices;
        let first = first as usize;
        self.vertex_colors
            .get(first..first.checked_add(count as usize)?)
    }

    /// The full-size level of a texture as RGBA. With `transparent`, palette
    /// index 255 becomes fully transparent (spec 4.11).
    pub fn texture_rgba(&self, texture: u32, transparent: bool) -> Option<RgbaImage> {
        let t = self.textures.get(texture as usize)?;
        let palette = self.palettes.get(t.palette as usize)?;
        let count = (t.width as usize).checked_mul(t.height as usize)?;
        let start = t.offset as usize;
        let indices = self.texture_pixels.get(start..start.checked_add(count)?)?;
        let mut pixels = Vec::with_capacity(count.checked_mul(4)?);
        for &i in indices {
            let [r, g, b] = palette.get(usize::from(i)).copied().unwrap_or_default();
            let alpha = if transparent && i == TRANSPARENT_INDEX {
                0
            } else {
                OPAQUE
            };
            pixels.extend_from_slice(&[r, g, b, alpha]);
        }
        RgbaImage::from_pixels(t.width, t.height, pixels)
    }

    /// The model motions (spec 4.19).
    pub fn model_motions(&self) -> ParseResult<Vec<ModelMotion>> {
        if self
            .motion_text
            .iter()
            .all(|&b| b == 0 || b.is_ascii_whitespace())
        {
            return Ok(Vec::new());
        }
        parse_model_motions(&self.motion_text)
    }
}
