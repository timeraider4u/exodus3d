//! Reading the chunks of a compiled level (spec 4.2–4.19).

use crate::error::invalid;
use crate::image::{RGB_PALETTE_BYTES, decode_windows_1252};
use crate::{ByteReader, ParseResult};

use super::chunk::{self, Chunk, Chunks, child, finite, index, optional_index, range, side, vec3};
use super::entities::parse_entities;
/// The only known version of a compiled level (spec 4.4).
const GBSP_VERSION: i32 = 15;
/// Bytes of a texture's zero-padded name (spec 4.11).
const TEXTURE_NAME_LEN: usize = 32;

use super::{Face, Leaf, Level, Lightmap, Model, Node, Plane, Sky, Surface, Texture};

/// The largest lightmap side accepted. The spec gives 18 (spec 4.7); a
/// little room is left for other compilers.
const MAX_LIGHTMAP_SIDE: u32 = 64;
/// The largest texture side accepted.
const MAX_TEXTURE_SIDE: u32 = 4096;

impl Level {
    /// Reads a compiled level and checks it (spec 4.2–4.19, 4.21).
    pub fn parse(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        let chunks = read_chunks(&mut r)?;
        let trailing_bytes = r.remaining();

        let header = chunks.get(chunk::HEADER)?;
        let build_time = header.only(header_element)?;
        // Collision nodes and portals are unused (spec 4.9, 4.16); only
        // their sizes are checked, when the chunks are read.
        chunks.get(chunk::COLLISION_NODES)?;
        chunks.get(chunk::PORTALS)?;
        let entity_chunk = chunks.get(chunk::ENTITIES)?;
        let entities = parse_entities(entity_chunk.bytes)
            .map_err(|e| entity_chunk.whole_error(e.to_string()))?;

        let level = Self {
            build_time,
            models: chunks.get(chunk::MODELS)?.elements(model)?,
            nodes: chunks.get(chunk::NODES)?.elements(node)?,
            leaves: chunks.get(chunk::LEAVES)?.elements(leaf)?,
            leaf_sides: chunks
                .get(chunk::LEAF_SIDES)?
                .elements(|r| Ok((index(r, "plane")?, side(r)?)))?,
            planes: chunks.get(chunk::PLANES)?.elements(plane)?,
            faces: chunks.get(chunk::FACES)?.elements(face)?,
            leaf_faces: chunks
                .get(chunk::LEAF_FACES)?
                .elements(|r| index(r, "face"))?,
            vertex_indices: chunks
                .get(chunk::VERTEX_INDICES)?
                .elements(|r| index(r, "vertex"))?,
            vertices: chunks.get(chunk::VERTICES)?.elements(vec3)?,
            vertex_colors: chunks.get(chunk::VERTEX_COLORS)?.elements(vec3)?,
            entities,
            surfaces: chunks.get(chunk::SURFACES)?.elements(surface)?,
            textures: chunks.get(chunk::TEXTURES)?.elements(texture)?,
            texture_pixels: chunks.get(chunk::TEXTURE_PIXELS)?.bytes.to_vec(),
            palettes: chunks.get(chunk::PALETTES)?.elements(|r| {
                let (rgb, _) = r.take(RGB_PALETTE_BYTES)?.as_chunks::<3>();
                Ok(rgb.to_vec())
            })?,
            light_data: chunks.get(chunk::LIGHT_DATA)?.bytes.to_vec(),
            clusters: chunks
                .get(chunk::CLUSTERS)?
                .elements(|r| optional_index(r, "row offset"))?,
            visibility: chunks.get(chunk::VISIBILITY)?.bytes.to_vec(),
            areas: chunks.get(chunk::AREAS)?.elements(|r| {
                let count = index(r, "portal count")?;
                Ok((count, index(r, "first portal")?))
            })?,
            area_portals: chunks
                .get(chunk::AREA_PORTALS)?
                .elements(|r| Ok((index(r, "model")?, index(r, "area")?)))?,
            sky: chunks.get(chunk::SKY)?.only(sky)?,
            motion_text: chunks.get(chunk::MOTIONS)?.bytes.to_vec(),
            trailing_bytes,
        };
        level.check(&chunks.offsets())?;
        Ok(level)
    }
}

/// Reads the chunk list up to the end chunk (spec 4.2, 4.3).
fn read_chunks<'a>(r: &mut ByteReader<'a>) -> ParseResult<Chunks<'a>> {
    let mut chunks = Chunks::default();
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
            return Ok(chunks);
        }
        let Some((expected, name)) = chunk::describe(kind) else {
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
        let too_many = || invalid(at, format!("{name}: {count} elements are too many"));
        let elements = u64::try_from(count)
            .map_err(|_| invalid(at, format!("{name}: negative count {count}")))?;
        let length = elements
            .checked_mul(u64::from(expected))
            .and_then(|l| usize::try_from(l).ok())
            .ok_or_else(too_many)?;
        let offset = r.position();
        let bytes = r.take(length)?;
        let chunk = Chunk {
            offset,
            bytes,
            size: usize::try_from(expected).unwrap_or(1),
            name,
        };
        if !chunks.insert(kind, chunk) {
            return Err(invalid(at, format!("{name} appear twice")));
        }
    }
}

/// Spec 4.4: tag, version and build time.
fn header_element(r: &mut ByteReader<'_>) -> ParseResult<[u16; 8]> {
    if r.take(5)? != b"GBSP\0" {
        return Err(invalid(0, "the tag is not \"GBSP\""));
    }
    r.skip(3)?;
    let version = r.i32_le()?;
    if version != GBSP_VERSION {
        return Err(invalid(
            0,
            format!("version {version}, only {GBSP_VERSION} is known"),
        ));
    }
    let mut time = [0u16; 8];
    for t in &mut time {
        *t = r.u16_le()?;
    }
    Ok(time)
}

/// Spec 4.15.
fn model(r: &mut ByteReader<'_>) -> ParseResult<Model> {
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
}

/// Spec 4.8.
fn node(r: &mut ByteReader<'_>) -> ParseResult<Node> {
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
}

/// Spec 4.10.
fn leaf(r: &mut ByteReader<'_>) -> ParseResult<Leaf> {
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
}

/// Spec 4.5.
fn plane(r: &mut ByteReader<'_>) -> ParseResult<Plane> {
    Ok(Plane {
        normal: vec3(r)?,
        distance: finite(r)?,
        class: r.i32_le()?,
    })
}

/// Spec 4.6.
fn face(r: &mut ByteReader<'_>) -> ParseResult<Face> {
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
    let styles: Vec<u8> = r
        .array::<4>()?
        .into_iter()
        .take_while(|&s| s != 255)
        .collect();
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
}

/// Spec 4.7.
fn surface(r: &mut ByteReader<'_>) -> ParseResult<Surface> {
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
}

/// Spec 4.11.
fn texture(r: &mut ByteReader<'_>) -> ParseResult<Texture> {
    let name = r.take(TEXTURE_NAME_LEN)?;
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
}

/// Spec 4.18.
fn sky(r: &mut ByteReader<'_>) -> ParseResult<Sky> {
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
}
