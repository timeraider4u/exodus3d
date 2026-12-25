//! Chunk types and sizes (spec 4.3), and readers for the fields that
//! chunk elements share.

use crate::error::invalid;
use crate::image::RGB_PALETTE_BYTES;
use crate::{ByteReader, ParseError, ParseResult};

use super::{Child, Vec3};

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
    (PALETTES, RGB_PALETTE_BYTES as u32, "palettes"),
    (MOTIONS, 1, "model motions"),
];

/// The element size and name of a chunk type (spec 4.3).
pub(super) fn describe(kind: i32) -> Option<(u32, &'static str)> {
    let &(_, size, name) = TABLE.get(usize::try_from(kind).ok()?)?;
    Some((size, name))
}

/// One chunk's bytes and where they start in the file.
#[derive(Clone, Copy)]
pub(super) struct Chunk<'a> {
    pub(super) offset: usize,
    pub(super) bytes: &'a [u8],
    pub(super) size: usize,
    pub(super) name: &'static str,
}

impl<'a> Chunk<'a> {
    /// Decodes every element with `f`, which gets a reader over just that
    /// element.
    pub(super) fn elements<T>(
        &self,
        mut f: impl FnMut(&mut ByteReader<'a>) -> ParseResult<T>,
    ) -> ParseResult<Vec<T>> {
        let mut out = Vec::new();
        if self.size == 0 {
            return Ok(out);
        }
        for (index, element) in self.bytes.chunks(self.size).enumerate() {
            let mut r = ByteReader::new(element);
            out.push(f(&mut r).map_err(|e| self.error(index, &e))?);
        }
        Ok(out)
    }

    /// Decodes the chunk's single element.
    pub(super) fn only<T>(
        &self,
        f: impl FnMut(&mut ByteReader<'a>) -> ParseResult<T>,
    ) -> ParseResult<T> {
        if self.bytes.len() != self.size {
            return Err(self.whole_error("must hold exactly one element"));
        }
        self.elements(f)?
            .pop()
            .ok_or_else(|| self.whole_error("must hold exactly one element"))
    }

    fn error(&self, index: usize, error: &ParseError) -> ParseError {
        let reason = match error {
            ParseError::Invalid { reason, .. } => reason.clone(),
            other => other.to_string(),
        };
        let at = self.offset.saturating_add(index.saturating_mul(self.size));
        invalid(at, format!("{} element {index}: {reason}", self.name))
    }

    pub(super) fn whole_error(&self, reason: impl Into<String>) -> ParseError {
        invalid(self.offset, format!("{}: {}", self.name, reason.into()))
    }
}

/// The chunks of one file, at most one of each type.
#[derive(Default)]
pub(super) struct Chunks<'a>([Option<Chunk<'a>>; TABLE.len()]);

impl<'a> Chunks<'a> {
    /// Stores a chunk; `false` if one of its type is already stored or the
    /// type is unknown.
    pub(super) fn insert(&mut self, kind: i32, chunk: Chunk<'a>) -> bool {
        match usize::try_from(kind).ok().and_then(|k| self.0.get_mut(k)) {
            Some(slot @ None) => {
                *slot = Some(chunk);
                true
            }
            _ => false,
        }
    }

    /// The chunk of type `kind`; every type is required (spec 4.3).
    pub(super) fn get(&self, kind: i32) -> ParseResult<Chunk<'a>> {
        usize::try_from(kind)
            .ok()
            .and_then(|k| self.0.get(k).copied().flatten())
            .ok_or_else(|| {
                let name = describe(kind).map_or("chunk", |(_, n)| n);
                invalid(0, format!("the {name} chunk is missing"))
            })
    }

    /// Where each chunk's elements start, by type, for error messages.
    pub(super) fn offsets(&self) -> Offsets {
        Offsets(self.0.map(|c| c.map_or(0, |c| c.offset)))
    }
}

/// Where each chunk's elements start in the file, by chunk type.
#[derive(Debug, Clone, Default)]
pub(super) struct Offsets(pub(super) [usize; TABLE.len()]);

impl Offsets {
    pub(super) fn of(&self, kind: i32) -> usize {
        usize::try_from(kind)
            .ok()
            .and_then(|k| self.0.get(k).copied())
            .unwrap_or_default()
    }
}

pub(super) fn index(r: &mut ByteReader<'_>, what: &str) -> ParseResult<u32> {
    let at = r.position();
    let value = r.i32_le()?;
    u32::try_from(value).map_err(|_| invalid(at, format!("{what} {value} is negative")))
}

pub(super) fn optional_index(r: &mut ByteReader<'_>, what: &str) -> ParseResult<Option<u32>> {
    let at = r.position();
    match r.i32_le()? {
        -1 => Ok(None),
        value => u32::try_from(value)
            .map(Some)
            .map_err(|_| invalid(at, format!("{what} {value} is negative"))),
    }
}

/// First element and count.
pub(super) fn range(r: &mut ByteReader<'_>, what: &str) -> ParseResult<(u32, u32)> {
    let first = index(r, what)?;
    Ok((first, index(r, what)?))
}

pub(super) fn child(r: &mut ByteReader<'_>) -> ParseResult<Child> {
    let value = r.i32_le()?;
    Ok(match u32::try_from(value) {
        Ok(node) => Child::Node(node),
        // −(c + 1) without overflow: !c is −c − 1.
        Err(_) => Child::Leaf(u32::try_from(!value).unwrap_or_default()),
    })
}

pub(super) fn side(r: &mut ByteReader<'_>) -> ParseResult<bool> {
    let at = r.position();
    match r.i32_le()? {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(invalid(at, format!("side {other}, expected 0 or 1"))),
    }
}

pub(super) fn finite(r: &mut ByteReader<'_>) -> ParseResult<f32> {
    let at = r.position();
    let v = r.f32_le()?;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(invalid(at, "not a finite number"))
    }
}

pub(super) fn vec3(r: &mut ByteReader<'_>) -> ParseResult<Vec3> {
    Ok([finite(r)?, finite(r)?, finite(r)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_indexed_by_chunk_type() {
        for (position, (kind, _, _)) in TABLE.iter().enumerate() {
            assert_eq!(usize::try_from(*kind).unwrap(), position);
        }
        assert_eq!(describe(END), None);
        assert_eq!(describe(-1), None);
        assert_eq!(describe(FACES), Some((36, "faces")));
    }

    #[test]
    fn leaf_children_are_stored_negated() {
        // −(c + 1): −1 is leaf 0, i32::MIN is the last leaf.
        let mut bytes = Vec::new();
        for v in [5, -1, i32::MIN] {
            bytes.extend(v.to_le_bytes());
        }
        let mut r = ByteReader::new(&bytes);
        assert_eq!(child(&mut r).unwrap(), Child::Node(5));
        assert_eq!(child(&mut r).unwrap(), Child::Leaf(0));
        assert_eq!(child(&mut r).unwrap(), Child::Leaf(i32::MAX.unsigned_abs()));
    }

    #[test]
    fn field_readers_refuse_bad_values() {
        let bytes: Vec<u8> = [-2i32, 2, -5]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .chain(f32::NAN.to_le_bytes())
            .collect();
        let mut r = ByteReader::new(&bytes);
        assert!(index(&mut r, "x").is_err());
        assert!(side(&mut r).is_err());
        assert!(optional_index(&mut r, "x").is_err());
        assert!(finite(&mut r).is_err());
    }

    #[test]
    fn a_chunk_type_is_stored_once() {
        let chunk = Chunk {
            offset: 0,
            bytes: &[],
            size: 4,
            name: "clusters",
        };
        let mut chunks = Chunks::default();
        assert!(chunks.insert(CLUSTERS, chunk));
        assert!(!chunks.insert(CLUSTERS, chunk));
        assert!(!chunks.insert(99, chunk));
        assert!(chunks.get(FACES).is_err());
        assert!(chunk.only(|r| r.i32_le()).is_err());
    }
}
