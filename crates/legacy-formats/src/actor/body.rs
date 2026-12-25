//! Body geometry (spec 5.4): vertices and normals in their bones' frames,
//! the bone hierarchy, materials and triangles per detail level.

use crate::error::invalid;
use crate::motion::read_string_list;
use crate::{ByteReader, ParseResult};

/// A point or vector, X, Y, Z.
pub type Vec3 = [f32; 3];

/// The largest count spec 5.4 allows.
const MAX_COUNT: u16 = 0xEFFF;

/// A body: the "Geometry" member and the bitmaps (spec 5.3, 5.4).
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// Vertices, grouped by bone.
    pub vertices: Vec<Vertex>,
    /// Normals.
    pub normals: Vec<Normal>,
    /// Bones; a parent always comes before its children.
    pub bones: Vec<Bone>,
    /// Materials.
    pub materials: Vec<Material>,
    /// Triangles of each detail level, highest detail first.
    pub levels: Vec<Vec<Triangle>>,
    /// The "Bitmaps" members: material index and the file's bytes, a native
    /// bitmap or a Windows bitmap (spec 5.3), sorted by index.
    pub bitmaps: Vec<(u32, Vec<u8>)>,
}

/// A vertex (spec 5.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// Position in the frame of its bone.
    pub position: Vec3,
    /// Texture coordinates u, v.
    pub uv: [f32; 2],
    /// Bit k set: used at detail level k.
    pub level_mask: u8,
    /// The bone it follows.
    pub bone: u16,
}

/// A normal (spec 5.4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Normal {
    /// Unit normal in the frame of its bone.
    pub normal: Vec3,
    /// Bit k set: used at detail level k.
    pub level_mask: u8,
    /// The bone it follows.
    pub bone: u16,
}

/// A bone (spec 5.4).
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    /// The bone's name (spec 5.4, item 10).
    pub name: String,
    /// Box of its own vertices, in its frame; empty is min 9·10⁹, max −9·10⁹.
    pub min: Vec3,
    /// See `min`.
    pub max: Vec3,
    /// Placement relative to the parent bone (spec 5.8).
    pub attachment: Transform,
    /// The parent bone, or `None` for a root.
    pub parent: Option<u16>,
}

/// A transform: p ↦ R·p + t (spec 5.8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// The rotation matrix, row by row.
    pub rotation: [[f32; 3]; 3],
    /// The translation.
    pub translation: Vec3,
}

/// A material (spec 5.4).
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// The material's name.
    pub name: String,
    /// Whether "Bitmaps" holds a bitmap for this material.
    pub has_bitmap: bool,
    /// Colour R, G, B, 0–255.
    pub color: Vec3,
}

/// A triangle (spec 5.4): counter-clockwise seen from its normals' side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triangle {
    /// Vertex indices.
    pub vertices: [u16; 3],
    /// Normal indices, one per corner.
    pub normals: [u16; 3],
    /// Material index.
    pub material: u16,
}

impl Body {
    /// Reads the "Geometry" member (spec 5.4) and checks every index in it.
    /// The bitmaps are filled in by the caller.
    pub fn parse_geometry(data: &[u8]) -> ParseResult<Self> {
        let mut r = ByteReader::new(data);
        if &r.array::<4>()? != b"BOD^" {
            return Err(invalid(0, "the signature is not \"BOD^\""));
        }
        let version = r.u32_le()?;
        if version != super::ACTOR_VERSION {
            return Err(invalid(
                4,
                format!(
                    "version 0x{version:X}, only 0x{:X} is known",
                    super::ACTOR_VERSION
                ),
            ));
        }
        // Spec 5.4: the stored overall box is not valid; it is skipped.
        r.skip(24)?;
        let vertices = list(&mut r, 24, "vertices", |r| {
            Ok(Vertex {
                position: vec3(r)?,
                uv: [finite(r)?, finite(r)?],
                level_mask: r.u8()?,
                bone: skip_then_u16(r)?,
            })
        })?;
        let normals = list(&mut r, 16, "normals", |r| {
            Ok(Normal {
                normal: vec3(r)?,
                level_mask: r.u8()?,
                bone: skip_then_u16(r)?,
            })
        })?;
        let bones = read_bones(&mut r)?;
        let mut materials = list(&mut r, 16, "materials", |r| {
            Ok(Material {
                name: String::new(),
                has_bitmap: r.u32_le()? != 0,
                color: vec3(r)?,
            })
        })?;
        names(
            &mut r,
            "material",
            materials.iter_mut().map(|m| &mut m.name),
        )?;

        let levels = read_levels(&mut r)?;
        if !r.at_end() {
            return Err(invalid(
                r.position(),
                format!("{} bytes after the last triangle list", r.remaining()),
            ));
        }
        let body = Self {
            vertices,
            normals,
            bones,
            materials,
            levels,
            bitmaps: Vec::new(),
        };
        body.check()?;
        Ok(body)
    }

    /// Spec 5.4: every bone, normal, vertex and material index exists, and
    /// parents come before their children.
    fn check(&self) -> ParseResult<()> {
        let bones = self.bones.len();
        for (i, b) in self.bones.iter().enumerate() {
            if b.parent.is_some_and(|p| usize::from(p) >= i) {
                return Err(invalid(
                    0,
                    format!("bone {i}: its parent does not come before it"),
                ));
            }
        }
        if let Some(i) = self
            .vertices
            .iter()
            .position(|v| usize::from(v.bone) >= bones)
        {
            return Err(invalid(0, format!("vertex {i}: its bone does not exist")));
        }
        if let Some(i) = self
            .normals
            .iter()
            .position(|n| usize::from(n.bone) >= bones)
        {
            return Err(invalid(0, format!("normal {i}: its bone does not exist")));
        }
        for (level, triangles) in self.levels.iter().enumerate() {
            for (i, t) in triangles.iter().enumerate() {
                let bad = t
                    .vertices
                    .iter()
                    .any(|&v| usize::from(v) >= self.vertices.len())
                    || t.normals
                        .iter()
                        .any(|&n| usize::from(n) >= self.normals.len())
                    || usize::from(t.material) >= self.materials.len();
                if bad {
                    return Err(invalid(
                        0,
                        format!("detail level {level}, triangle {i}: an index does not exist"),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The bitmap file of a material, if "Bitmaps" holds one.
    #[must_use]
    pub fn bitmap(&self, material: usize) -> Option<&[u8]> {
        let index = u32::try_from(material).ok()?;
        self.bitmaps
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, bytes)| bytes.as_slice())
    }
}

/// A 16-bit count, at most [`MAX_COUNT`], then that many records of `size`
/// bytes read by `f`.
fn list<'a, T>(
    r: &mut ByteReader<'a>,
    size: usize,
    what: &str,
    mut f: impl FnMut(&mut ByteReader<'a>) -> ParseResult<T>,
) -> ParseResult<Vec<T>> {
    let at = r.position();
    let n = r.u16_le()?;
    if n > MAX_COUNT {
        return Err(invalid(at, format!("{n} {what}, more than {MAX_COUNT}")));
    }
    let n = usize::from(n);
    if n > r.remaining().checked_div(size).unwrap_or(0) {
        return Err(invalid(
            at,
            format!("{n} {what} cannot fit in {} bytes", r.remaining()),
        ));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let start = r.position();
        let mut record = ByteReader::new(r.take(size)?);
        let item = f(&mut record).map_err(|e| match e {
            crate::ParseError::Invalid { reason, .. } => {
                invalid(start, format!("{what} {i}: {reason}"))
            }
            other => other,
        })?;
        out.push(item);
    }
    Ok(out)
}

/// A string list with one entry per item (spec 5.4 items 10 and 13).
fn names<'s>(
    r: &mut ByteReader<'_>,
    what: &str,
    slots: impl ExactSizeIterator<Item = &'s mut String>,
) -> ParseResult<()> {
    let at = r.position();
    let list = read_string_list(r)?;
    if list.len() != slots.len() {
        return Err(invalid(
            at,
            format!("{} {what} names for {} {what}s", list.len(), slots.len()),
        ));
    }
    for (slot, name) in slots.zip(list) {
        *slot = name;
    }
    Ok(())
}

/// One padding byte, then a u16 index (spec 5.4 vertex and normal records).
fn skip_then_u16(r: &mut ByteReader<'_>) -> ParseResult<u16> {
    r.skip(1)?;
    r.u16_le()
}

/// Spec 5.8: a 3 × 3 rotation row by row, then a translation.
fn transform(r: &mut ByteReader<'_>) -> ParseResult<Transform> {
    let mut rotation = [[0f32; 3]; 3];
    for row in &mut rotation {
        *row = vec3(r)?;
    }
    Ok(Transform {
        rotation,
        translation: vec3(r)?,
    })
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

/// The bone list and the bone names (spec 5.4).
fn read_bones(r: &mut ByteReader<'_>) -> ParseResult<Vec<Bone>> {
    let bones = list(r, 76, "bones", |r| {
        let min = vec3(r)?;
        let max = vec3(r)?;
        let attachment = transform(r)?;
        let at = r.position();
        let parent = match r.i16_le()? {
            -1 => None,
            p => Some(u16::try_from(p).map_err(|_| invalid(at, format!("parent {p}")))?),
        };
        r.skip(2)?;
        Ok(Bone {
            name: String::new(),
            min,
            max,
            attachment,
            parent,
        })
    })?;
    let mut bones = bones;
    names(r, "bone", bones.iter_mut().map(|b| &mut b.name))?;
    Ok(bones)
}

/// The detail levels' triangle lists (spec 5.4): 1 to 4 of them.
fn read_levels(r: &mut ByteReader<'_>) -> ParseResult<Vec<Vec<Triangle>>> {
    let at = r.position();
    let level_count = r.i32_le()?;
    if !(1..=4).contains(&level_count) {
        return Err(invalid(
            at,
            format!("{level_count} detail levels, expected 1 to 4"),
        ));
    }
    let mut levels = Vec::new();
    for _ in 0..level_count {
        let at = r.position();
        let n = usize::try_from(r.u32_le()?).unwrap_or(usize::MAX);
        if n > r.remaining() / 14 {
            return Err(invalid(
                at,
                format!("{n} triangles cannot fit in {} bytes", r.remaining()),
            ));
        }
        let mut triangles = Vec::with_capacity(n);
        for _ in 0..n {
            triangles.push(Triangle {
                vertices: [r.u16_le()?, r.u16_le()?, r.u16_le()?],
                normals: [r.u16_le()?, r.u16_le()?, r.u16_le()?],
                material: r.u16_le()?,
            });
        }
        levels.push(triangles);
    }
    Ok(levels)
}
