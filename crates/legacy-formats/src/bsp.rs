//! Compiled levels (`.bsp`, spec 4).
//!
//! [`Level::parse`] reads every chunk and checks every index and offset
//! between them, so that code using a [`Level`] can index its lists with
//! the stored values without further checks.

use crate::image::decode_windows_1252;
use crate::motion::{ModelMotion, parse_model_motions};
use crate::{ByteReader, ParseError, ParseResult, RgbaImage};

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

/// A texture (spec 4.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    /// The name in the texture library the level was built from.
    pub name: String,
    /// Flags; bit 0 = sky texture.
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

/// Chunk types (spec 4.3).
mod chunk {
    pub(super) const HEADER: i32 = 0;
    pub(super) const MODELS: i32 = 1;
    pub(super) const NODES: i32 = 2;
    pub(super) const COLLISION_NODES: i32 = 3;
    pub(super) const LEAVES: i32 = 4;
    pub(super) const CLUSTERS: i32 = 5;
    pub(super) const AREAS: i32 = 6;
    pub(super) const AREA_PORTALS: i32 = 7;
    pub(super) const LEAF_SIDES: i32 = 8;
    pub(super) const PORTALS: i32 = 9;
    pub(super) const PLANES: i32 = 10;
    pub(super) const FACES: i32 = 11;
    pub(super) const LEAF_FACES: i32 = 12;
    pub(super) const VERTEX_INDICES: i32 = 13;
    pub(super) const VERTICES: i32 = 14;
    pub(super) const VERTEX_COLORS: i32 = 15;
    pub(super) const ENTITIES: i32 = 16;
    pub(super) const SURFACES: i32 = 17;
    pub(super) const TEXTURES: i32 = 18;
    pub(super) const TEXTURE_PIXELS: i32 = 19;
    pub(super) const LIGHT_DATA: i32 = 20;
    pub(super) const VISIBILITY: i32 = 21;
    pub(super) const SKY: i32 = 22;
    pub(super) const PALETTES: i32 = 23;
    pub(super) const MOTIONS: i32 = 24;
    pub(super) const END: i32 = 0xFFFF;

    /// Element size and name of each chunk type (spec 4.3).
    pub(super) const TABLE: [(i32, u32, &str); 25] = [
        (HEADER, 28, "level header"),
        (MODELS, 80, "models"),
        (NODES, 44, "render nodes"),
        (COLLISION_NODES, 12, "collision nodes"),
        (LEAVES, 60, "leaves"),
        (CLUSTERS, 4, "clusters"),
        (AREAS, 8, "areas"),
        (AREA_PORTALS, 8, "area portals"),
        (LEAF_SIDES, 8, "leaf sides"),
        (PORTALS, 16, "portals"),
        (PLANES, 20, "planes"),
        (FACES, 36, "faces"),
        (LEAF_FACES, 4, "leaf face list"),
        (VERTEX_INDICES, 4, "vertex index list"),
        (VERTICES, 12, "vertices"),
        (VERTEX_COLORS, 12, "vertex colours"),
        (ENTITIES, 1, "entity data"),
        (SURFACES, 64, "surface descriptions"),
        (TEXTURES, 52, "texture headers"),
        (TEXTURE_PIXELS, 1, "texture pixels"),
        (LIGHT_DATA, 1, "light data"),
        (VISIBILITY, 1, "visibility data"),
        (SKY, 44, "sky settings"),
        (PALETTES, 768, "palettes"),
        (MOTIONS, 1, "model motions"),
    ];
}

/// The largest lightmap side accepted. The spec gives 18 (spec 4.7); a
/// little room is left for other compilers.
const MAX_LIGHTMAP_SIDE: u32 = 64;
/// The largest texture side accepted.
const MAX_TEXTURE_SIDE: u32 = 4096;

/// One chunk's bytes and where they start in the file.
#[derive(Clone, Copy)]
struct Chunk<'a> {
    offset: usize,
    bytes: &'a [u8],
    size: usize,
    name: &'static str,
}

impl<'a> Chunk<'a> {
    /// Decodes every element with `f`, which gets a reader over just that
    /// element and its index.
    fn elements<T>(
        &self,
        mut f: impl FnMut(&mut ByteReader<'a>, usize) -> ParseResult<T>,
    ) -> ParseResult<Vec<T>> {
        let mut out = Vec::new();
        if self.size == 0 {
            return Ok(out);
        }
        for (index, element) in self.bytes.chunks(self.size).enumerate() {
            let mut r = ByteReader::new(element);
            out.push(f(&mut r, index).map_err(|e| self.error(index, &e))?);
        }
        Ok(out)
    }

    fn count(&self) -> usize {
        self.bytes.len().checked_div(self.size).unwrap_or_default()
    }

    fn error(&self, index: usize, error: &ParseError) -> ParseError {
        let reason = match error {
            ParseError::Invalid { reason, .. } => reason.clone(),
            other => other.to_string(),
        };
        let at = self.offset.saturating_add(index.saturating_mul(self.size));
        invalid(at, format!("{} element {index}: {reason}", self.name))
    }

    fn whole_error(&self, reason: impl Into<String>) -> ParseError {
        invalid(self.offset, format!("{}: {}", self.name, reason.into()))
    }
}

impl Level {
    /// Reads a compiled level and checks it (spec 4.2–4.19, 4.21).
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        let mut chunks: [Option<Chunk<'_>>; 25] = [None; 25];
        let mut first = true;
        loop {
            let at = r.position();
            let kind = r.i32_le()?;
            let size = r.i32_le()?;
            let count = r.i32_le()?;
            if kind == chunk::END {
                if size != 0 || count != 0 {
                    return Err(invalid(at, "the end chunk must be empty"));
                }
                break;
            }
            let Some(&(_, expected, name)) = chunk::TABLE.iter().find(|(k, _, _)| *k == kind)
            else {
                return Err(invalid(at, format!("unknown chunk type {kind}")));
            };
            if first && kind != chunk::HEADER {
                return Err(invalid(at, "the file does not start with a level header"));
            }
            first = false;
            if u32::try_from(size).ok() != Some(expected) {
                return Err(invalid(
                    at,
                    format!("{name}: element size {size}, expected {expected}"),
                ));
            }
            let count = u64::try_from(count)
                .map_err(|_| invalid(at, format!("{name}: negative count {count}")))?;
            let length = count
                .checked_mul(u64::from(expected))
                .ok_or_else(|| invalid(at, format!("{name}: {count} elements are too many")))?;
            let length = usize::try_from(length)
                .map_err(|_| invalid(at, format!("{name}: {count} elements are too many")))?;
            let offset = r.position();
            let bytes = r.take(length)?;
            let slot = usize::try_from(kind)
                .ok()
                .and_then(|k| chunks.get_mut(k))
                .ok_or_else(|| invalid(at, format!("unknown chunk type {kind}")))?;
            if slot.is_some() {
                return Err(invalid(at, format!("{name} appear twice")));
            }
            *slot = Some(Chunk {
                offset,
                bytes,
                size: usize::try_from(expected).unwrap_or(1),
                name,
            });
        }
        let trailing_bytes = r.remaining();
        let get = |kind: i32| -> ParseResult<Chunk<'_>> {
            let name = chunk::TABLE
                .iter()
                .find(|(k, _, _)| *k == kind)
                .map_or("chunk", |(_, _, n)| *n);
            usize::try_from(kind)
                .ok()
                .and_then(|k| chunks.get(k).copied().flatten())
                .ok_or_else(|| invalid(0, format!("the {name} chunk is missing")))
        };

        let header = get(chunk::HEADER)?;
        if header.count() != 1 {
            return Err(header.whole_error("must hold exactly one element"));
        }
        let build_time = header
            .elements(|r, _| {
                if r.take(5)? != b"GBSP\0" {
                    return Err(invalid(0, "the tag is not \"GBSP\""));
                }
                r.skip(3)?;
                let version = r.i32_le()?;
                if version != 15 {
                    return Err(invalid(0, format!("version {version}, only 15 is known")));
                }
                let mut time = [0u16; 8];
                for t in &mut time {
                    *t = r.u16_le()?;
                }
                Ok(time)
            })?
            .into_iter()
            .next()
            .unwrap_or_default();

        // Collision nodes and portals are unused (spec 4.9, 4.16); only
        // their sizes are checked, above.
        let _ = (get(chunk::COLLISION_NODES)?, get(chunk::PORTALS)?);

        let models = get(chunk::MODELS)?.elements(|r, _| {
            let root_node = index(r, "root node")?;
            let _collision_root = r.i32_le()?;
            let min = vec3(r)?;
            let max = vec3(r)?;
            let origin = vec3(r)?;
            let faces = range(r, "faces")?;
            let leaves = range(r, "leaves")?;
            // FN-003: moving models store first cluster −1 with count 0.
            let clusters = match (r.i32_le()?, index(r, "cluster count")?) {
                (-1, 0) => (0, 0),
                (first, count) => (
                    u32::try_from(first)
                        .map_err(|_| invalid(0, format!("first cluster {first} is negative")))?,
                    count,
                ),
            };
            let areas = [r.i32_le()?, r.i32_le()?];
            Ok(Model {
                root_node,
                min,
                max,
                origin,
                faces,
                leaves,
                clusters,
                areas,
            })
        })?;
        let nodes = get(chunk::NODES)?.elements(|r, _| {
            let children = [child(r)?, child(r)?];
            let count = index(r, "face count")?;
            let first = index(r, "first face")?;
            Ok(Node {
                children,
                faces: (first, count),
                plane: index(r, "plane")?,
                min: vec3(r)?,
                max: vec3(r)?,
            })
        })?;
        let leaves = get(chunk::LEAVES)?.elements(|r, _| {
            let contents = r.u32_le()?;
            let min = vec3(r)?;
            let max = vec3(r)?;
            let faces = range(r, "leaf faces")?;
            let _portals = (r.i32_le()?, r.i32_le()?);
            let cluster = optional_index(r, "cluster")?;
            let area = index(r, "area")?;
            let first_side = r.i32_le()?;
            let side_count = index(r, "side count")?;
            let sides = match u32::try_from(first_side) {
                Ok(first) => (first, side_count),
                Err(_) if side_count == 0 => (0, 0),
                Err(_) => return Err(invalid(0, "sides without a first side")),
            };
            Ok(Leaf {
                contents,
                min,
                max,
                faces,
                cluster,
                area,
                sides,
            })
        })?;
        let leaf_sides =
            get(chunk::LEAF_SIDES)?.elements(|r, _| Ok((index(r, "plane")?, side(r)?)))?;
        let planes = get(chunk::PLANES)?.elements(|r, _| {
            Ok(Plane {
                normal: vec3(r)?,
                distance: finite(r)?,
                class: r.i32_le()?,
            })
        })?;
        let faces = get(chunk::FACES)?.elements(|r, _| {
            let vertices = range(r, "vertices")?;
            if vertices.1 < 3 {
                return Err(invalid(0, format!("{} vertices; at least 3", vertices.1)));
            }
            let plane = index(r, "plane")?;
            let flipped = side(r)?;
            let surface = index(r, "surface")?;
            let light_offset = r.i32_le()?;
            let width = r.i32_le()?;
            let height = r.i32_le()?;
            let style_bytes = r.array::<4>()?;
            let styles: Vec<u8> = style_bytes.into_iter().take_while(|&s| s != 255).collect();
            let lightmap = match u32::try_from(light_offset) {
                Ok(offset) => {
                    let size = |v: i32| {
                        u32::try_from(v)
                            .ok()
                            .filter(|v| (1..=MAX_LIGHTMAP_SIDE).contains(v))
                    };
                    let (Some(width), Some(height)) = (size(width), size(height)) else {
                        return Err(invalid(0, format!("lightmap size {width} × {height}")));
                    };
                    Some(Lightmap {
                        offset,
                        width,
                        height,
                    })
                }
                Err(_) => None,
            };
            Ok(Face {
                vertices,
                plane,
                flipped,
                surface,
                lightmap,
                styles,
            })
        })?;
        let leaf_faces = get(chunk::LEAF_FACES)?.elements(|r, _| index(r, "face"))?;
        let vertex_indices = get(chunk::VERTEX_INDICES)?.elements(|r, _| index(r, "vertex"))?;
        let vertices = get(chunk::VERTICES)?.elements(|r, _| vec3(r))?;
        let vertex_colors = get(chunk::VERTEX_COLORS)?.elements(|r, _| vec3(r))?;
        let surfaces = get(chunk::SURFACES)?.elements(|r, _| {
            let u_axis = vec3(r)?;
            let v_axis = vec3(r)?;
            let shift = [finite(r)?, finite(r)?];
            let scale = [finite(r)?, finite(r)?];
            if scale.contains(&0.0) {
                return Err(invalid(0, "draw scale 0"));
            }
            Ok(Surface {
                u_axis,
                v_axis,
                shift,
                scale,
                flags: r.u32_le()?,
                face_light: finite(r)?,
                reflectivity: finite(r)?,
                opacity: finite(r)?,
                mip_bias: finite(r)?,
                texture: index(r, "texture")?,
            })
        })?;
        let textures = get(chunk::TEXTURES)?.elements(|r, _| {
            let name = r.take(32)?;
            let name = name.split(|&b| b == 0).next().unwrap_or_default();
            let flags = r.u32_le()?;
            let side = |r: &mut ByteReader<'_>| -> ParseResult<u32> {
                let v = r.i32_le()?;
                u32::try_from(v)
                    .ok()
                    .filter(|v| (1..=MAX_TEXTURE_SIDE).contains(v))
                    .ok_or_else(|| invalid(0, format!("texture side {v}")))
            };
            Ok(Texture {
                name: decode_windows_1252(name),
                flags,
                width: side(r)?,
                height: side(r)?,
                offset: index(r, "pixel offset")?,
                palette: index(r, "palette")?,
            })
        })?;
        let texture_pixels = get(chunk::TEXTURE_PIXELS)?.bytes.to_vec();
        let palettes = get(chunk::PALETTES)?.elements(|r, _| {
            let (rgb, _) = r.take(768)?.as_chunks::<3>();
            Ok(rgb.to_vec())
        })?;
        let light_data = get(chunk::LIGHT_DATA)?.bytes.to_vec();
        let clusters = get(chunk::CLUSTERS)?.elements(|r, _| optional_index(r, "row offset"))?;
        let visibility = get(chunk::VISIBILITY)?.bytes.to_vec();
        let areas = get(chunk::AREAS)?.elements(|r, _| {
            let count = index(r, "portal count")?;
            Ok((count, index(r, "first portal")?))
        })?;
        let area_portals = get(chunk::AREA_PORTALS)?
            .elements(|r, _| Ok((index(r, "model")?, index(r, "area")?)))?;
        let sky_chunk = get(chunk::SKY)?;
        if sky_chunk.count() != 1 {
            return Err(sky_chunk.whole_error("must hold exactly one element"));
        }
        let sky = sky_chunk
            .elements(|r, _| {
                let axis = vec3(r)?;
                let speed = finite(r)?;
                let mut textures = [None; 6];
                for t in &mut textures {
                    *t = optional_index(r, "sky texture")?;
                }
                Ok(Sky {
                    axis,
                    speed,
                    textures,
                    scale: finite(r)?,
                })
            })?
            .into_iter()
            .next()
            .ok_or_else(|| sky_chunk.whole_error("missing"))?;
        let entity_chunk = get(chunk::ENTITIES)?;
        let entities = parse_entities(entity_chunk.bytes)
            .map_err(|e| entity_chunk.whole_error(e.to_string()))?;
        let motion_text = get(chunk::MOTIONS)?.bytes.to_vec();

        let level = Self {
            build_time,
            models,
            nodes,
            leaves,
            leaf_sides,
            planes,
            faces,
            leaf_faces,
            vertex_indices,
            vertices,
            vertex_colors,
            entities,
            surfaces,
            textures,
            texture_pixels,
            palettes,
            light_data,
            clusters,
            visibility,
            areas,
            area_portals,
            sky,
            motion_text,
            trailing_bytes,
        };
        level.check(&chunks)?;
        Ok(level)
    }

    /// Checks every index and offset between the chunks (spec 4.21).
    fn check(&self, chunks: &[Option<Chunk<'_>>; 25]) -> ParseResult<()> {
        let chunk = |kind: i32| {
            usize::try_from(kind)
                .ok()
                .and_then(|k| chunks.get(k).copied().flatten())
                .map_or(0, |c| c.offset)
        };
        let fail = |kind: i32, what: &str, i: usize, reason: String| {
            invalid(chunk(kind), format!("{what} {i}: {reason}"))
        };
        let within = |first: u32, count: u32, len: usize| {
            u64::from(first).saturating_add(u64::from(count)) <= len as u64
        };
        let below = |value: u32, len: usize| (value as usize) < len;

        for (i, face) in self.faces.iter().enumerate() {
            let err = |reason: String| fail(chunk::FACES, "face", i, reason);
            let (first, count) = face.vertices;
            if !within(first, count, self.vertex_indices.len()) {
                return Err(err(format!(
                    "vertices {first}+{count} outside the index list"
                )));
            }
            if !below(face.plane, self.planes.len()) {
                return Err(err(format!("plane {} does not exist", face.plane)));
            }
            if !below(face.surface, self.surfaces.len()) {
                return Err(err(format!("surface {} does not exist", face.surface)));
            }
            if let Some(map) = face.lightmap {
                let styles = face.styles.len().max(1) as u64;
                // Both sides are at most MAX_LIGHTMAP_SIDE and styles at most 4.
                let samples = u64::from(map.width)
                    .saturating_mul(u64::from(map.height))
                    .saturating_mul(3)
                    .saturating_mul(styles);
                let end = u64::from(map.offset)
                    .saturating_add(1)
                    .saturating_add(samples);
                if end > self.light_data.len() as u64 {
                    return Err(err("lightmap outside the light data".to_owned()));
                }
                let format = usize::try_from(map.offset)
                    .ok()
                    .and_then(|o| self.light_data.get(o));
                if format != Some(&1) {
                    return Err(err(format!("lightmap format {format:?}, expected 1")));
                }
            }
        }
        if self.vertex_colors.len() != self.vertex_indices.len() {
            return Err(fail(
                chunk::VERTEX_COLORS,
                "vertex colours",
                0,
                format!(
                    "{} colours for {} vertex indices",
                    self.vertex_colors.len(),
                    self.vertex_indices.len()
                ),
            ));
        }
        if let Some((i, v)) = self
            .vertex_indices
            .iter()
            .enumerate()
            .find(|(_, v)| !below(**v, self.vertices.len()))
        {
            return Err(fail(
                chunk::VERTEX_INDICES,
                "vertex index",
                i,
                format!("vertex {v} does not exist"),
            ));
        }
        if let Some((i, f)) = self
            .leaf_faces
            .iter()
            .enumerate()
            .find(|(_, f)| !below(**f, self.faces.len()))
        {
            return Err(fail(
                chunk::LEAF_FACES,
                "leaf face",
                i,
                format!("face {f} does not exist"),
            ));
        }
        for (i, s) in self.surfaces.iter().enumerate() {
            if !below(s.texture, self.textures.len()) {
                return Err(fail(
                    chunk::SURFACES,
                    "surface",
                    i,
                    format!("texture {} does not exist", s.texture),
                ));
            }
        }
        for (i, t) in self.textures.iter().enumerate() {
            let err = |reason: String| fail(chunk::TEXTURES, "texture", i, reason);
            // Four mip levels back to back (spec 4.11).
            let full = u64::from(t.width).saturating_mul(u64::from(t.height));
            let all = full
                .saturating_add(full / 4)
                .saturating_add(full / 16)
                .saturating_add(full / 64);
            if u64::from(t.offset).saturating_add(all) > self.texture_pixels.len() as u64 {
                return Err(err("pixels outside the pixel data".to_owned()));
            }
            if !below(t.palette, self.palettes.len()) {
                return Err(err(format!("palette {} does not exist", t.palette)));
            }
        }
        for (i, m) in self.models.iter().enumerate() {
            let err = |reason: &str| fail(chunk::MODELS, "model", i, reason.to_owned());
            if !below(m.root_node, self.nodes.len()) && !(m.root_node == 0 && self.nodes.is_empty())
            {
                return Err(err("root node does not exist"));
            }
            if !within(m.faces.0, m.faces.1, self.faces.len()) {
                return Err(err("faces outside the face list"));
            }
            if !within(m.leaves.0, m.leaves.1, self.leaves.len()) {
                return Err(err("leaves outside the leaf list"));
            }
            if !within(m.clusters.0, m.clusters.1, self.clusters.len()) {
                return Err(err("clusters outside the cluster list"));
            }
        }
        if self.models.is_empty() {
            return Err(fail(
                chunk::MODELS,
                "models",
                0,
                "the world model is missing".to_owned(),
            ));
        }
        for (i, n) in self.nodes.iter().enumerate() {
            let err = |reason: String| fail(chunk::NODES, "node", i, reason);
            for c in n.children {
                match c {
                    Child::Node(k) if !below(k, self.nodes.len()) => {
                        return Err(err(format!("child node {k} does not exist")));
                    }
                    Child::Leaf(k) if !below(k, self.leaves.len()) => {
                        return Err(err(format!("child leaf {k} does not exist")));
                    }
                    _ => {}
                }
            }
            if !within(n.faces.0, n.faces.1, self.faces.len()) {
                return Err(err("faces outside the face list".to_owned()));
            }
            if !below(n.plane, self.planes.len()) {
                return Err(err(format!("plane {} does not exist", n.plane)));
            }
        }
        for (i, l) in self.leaves.iter().enumerate() {
            let err = |reason: &str| fail(chunk::LEAVES, "leaf", i, reason.to_owned());
            if !within(l.faces.0, l.faces.1, self.leaf_faces.len()) {
                return Err(err("faces outside the leaf face list"));
            }
            if l.cluster.is_some_and(|c| !below(c, self.clusters.len())) {
                return Err(err("cluster does not exist"));
            }
            if !below(l.area, self.areas.len()) && !(l.area == 0 && self.areas.is_empty()) {
                return Err(err("area does not exist"));
            }
            if !within(l.sides.0, l.sides.1, self.leaf_sides.len()) {
                return Err(err("sides outside the leaf side list"));
            }
        }
        if let Some((i, _)) = self
            .leaf_sides
            .iter()
            .enumerate()
            .find(|(_, (p, _))| !below(*p, self.planes.len()))
        {
            return Err(fail(
                chunk::LEAF_SIDES,
                "leaf side",
                i,
                "plane does not exist".to_owned(),
            ));
        }
        // Visibility rows: one bit per cluster of the world model, padded to
        // 4 bytes (spec 4.13).
        let world_clusters = self.models.first().map_or(0, |m| m.clusters.1 as usize);
        let row = world_clusters.div_ceil(8).next_multiple_of(4);
        for (i, c) in self.clusters.iter().enumerate() {
            if let Some(offset) = c
                && (*offset as usize).saturating_add(row) > self.visibility.len()
            {
                return Err(fail(
                    chunk::CLUSTERS,
                    "cluster",
                    i,
                    "visibility row outside the data".to_owned(),
                ));
            }
        }
        for (i, (count, first)) in self.areas.iter().enumerate() {
            if !within(*first, *count, self.area_portals.len()) {
                return Err(fail(
                    chunk::AREAS,
                    "area",
                    i,
                    "portals outside the portal list".to_owned(),
                ));
            }
        }
        for (i, (model, area)) in self.area_portals.iter().enumerate() {
            if !below(*model, self.models.len()) || !below(*area, self.areas.len()) {
                return Err(fail(
                    chunk::AREA_PORTALS,
                    "area portal",
                    i,
                    "model or area does not exist".to_owned(),
                ));
            }
        }
        if let Some(t) = self
            .sky
            .textures
            .iter()
            .flatten()
            .find(|t| !below(**t, self.textures.len()))
        {
            return Err(fail(
                chunk::SKY,
                "sky settings",
                0,
                format!("texture {t} does not exist"),
            ));
        }
        Ok(())
    }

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
            let alpha = if transparent && i == 255 { 0 } else { 255 };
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

/// Entity data (spec 4.17).
fn parse_entities(bytes: &[u8]) -> ParseResult<Vec<Entity>> {
    let mut r = ByteReader::new(bytes);
    let count = bounded_count(&mut r, "entities")?;
    let mut entities = Vec::new();
    for _ in 0..count {
        let pairs = bounded_count(&mut r, "pairs")?;
        let mut entity = Entity::default();
        for _ in 0..pairs {
            let key = string(&mut r)?;
            let value = string(&mut r)?;
            entity.pairs.push((key, value));
        }
        entities.push(entity);
    }
    if !r.at_end() {
        return Err(invalid(
            r.position(),
            format!("{} bytes after the last entity", r.remaining()),
        ));
    }
    Ok(entities)
}

/// A count of items that need at least 4 bytes each, checked against the
/// bytes left so that no huge list is reserved.
fn bounded_count(r: &mut ByteReader<'_>, what: &str) -> ParseResult<usize> {
    let at = r.position();
    let value = r.i32_le()?;
    let n = usize::try_from(value).map_err(|_| invalid(at, format!("{what}: count {value}")))?;
    if n > r.remaining() / 4 {
        return Err(invalid(
            at,
            format!("{what}: {n} cannot fit in {} bytes", r.remaining()),
        ));
    }
    Ok(n)
}

/// A length-prefixed, zero-terminated string (spec 4.17).
fn string(r: &mut ByteReader<'_>) -> ParseResult<String> {
    let at = r.position();
    let length = r.i32_le()?;
    let length = usize::try_from(length)
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| invalid(at, format!("string length {length}")))?;
    let bytes = r.take(length)?;
    let Some((0, text)) = bytes.split_last() else {
        return Err(invalid(at, "string is not zero-terminated"));
    };
    Ok(decode_windows_1252(text))
}

fn index(r: &mut ByteReader<'_>, what: &str) -> ParseResult<u32> {
    let at = r.position();
    let value = r.i32_le()?;
    u32::try_from(value).map_err(|_| invalid(at, format!("{what} {value} is negative")))
}

fn optional_index(r: &mut ByteReader<'_>, what: &str) -> ParseResult<Option<u32>> {
    let at = r.position();
    match r.i32_le()? {
        -1 => Ok(None),
        value => u32::try_from(value)
            .map(Some)
            .map_err(|_| invalid(at, format!("{what} {value} is negative"))),
    }
}

/// First element and count.
fn range(r: &mut ByteReader<'_>, what: &str) -> ParseResult<(u32, u32)> {
    let first = index(r, what)?;
    Ok((first, index(r, what)?))
}

fn child(r: &mut ByteReader<'_>) -> ParseResult<Child> {
    let value = r.i32_le()?;
    Ok(match u32::try_from(value) {
        Ok(node) => Child::Node(node),
        // −(c + 1) without overflow: !c is −c − 1.
        Err(_) => Child::Leaf(u32::try_from(!value).unwrap_or_default()),
    })
}

fn side(r: &mut ByteReader<'_>) -> ParseResult<bool> {
    let at = r.position();
    match r.i32_le()? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid(at, format!("side {other}, expected 0 or 1"))),
    }
}

fn finite(r: &mut ByteReader<'_>) -> ParseResult<f32> {
    let at = r.position();
    let v = r.f32_le()?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(invalid(at, "not a finite number"))
    }
}

fn vec3(r: &mut ByteReader<'_>) -> ParseResult<Vec3> {
    Ok([finite(r)?, finite(r)?, finite(r)?])
}

fn invalid(offset: usize, reason: impl Into<String>) -> ParseError {
    ParseError::Invalid {
        offset,
        reason: reason.into(),
    }
}
