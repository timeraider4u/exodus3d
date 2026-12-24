//! Brushes and their faces (spec 6.4–6.6a).

use crate::ParseResult;
use crate::actor::Transform;
use crate::error::invalid;

use super::Version;
use super::tokens::Tokens;

/// Deepest nesting of group brushes read; deeper files are refused, so a
/// hostile file cannot exhaust the stack.
const MAX_DEPTH: usize = 32;

/// The brush flag bits (spec 6.5).
pub mod brush_flags {
    /// Solid, visible.
    pub const SOLID: u32 = 0x1;
    /// The inner cutting part of a hollow brush.
    pub const HOLLOW_CUT: u32 = 0x10;
    /// A cutting brush (spec 6.6).
    pub const SUBTRACT: u32 = 0x80;
    /// A group brush forming a hollow shell (spec 6.6).
    pub const HOLLOW: u32 = 0x400;
    /// Hidden in the editor.
    pub const HIDDEN: u32 = 0x1000;
    /// Cannot be edited in the editor.
    pub const LOCKED: u32 = 0x2000;
}

/// A brush (spec 6.5).
#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
    /// The name the designer gave it.
    pub name: String,
    /// Brush flags (spec 6.5); see [`brush_flags`].
    pub flags: u32,
    /// 0 for the static world, otherwise the model it belongs to.
    pub model_id: u32,
    /// The group it belongs to (spec 6.9).
    pub group_id: u32,
    /// Wall thickness of a hollow brush, at least 1.
    pub hull_size: f32,
    /// Its children or its faces.
    pub kind: BrushKind,
}

/// What a brush holds (spec 6.5, `Type`).
#[derive(Debug, Clone, PartialEq)]
pub enum BrushKind {
    /// Type 1: a group of brushes.
    Group(Vec<Brush>),
    /// Type 2: a convex solid with these faces.
    Faces(Vec<Face>),
}

/// A face of a simple brush (spec 6.6a).
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// Face flags (spec 6.6a).
    pub flags: u32,
    /// Light emitted by a light-source face.
    pub light: i32,
    /// Mip-map bias.
    pub mipmap_bias: f32,
    /// Opacity 0–255 for transparent and mirror faces.
    pub translucency: f32,
    /// Reflectivity.
    pub reflectivity: f32,
    /// Corners in world coordinates, clockwise seen from outside.
    pub points: Vec<[f32; 3]>,
    /// Texture placement.
    pub texture: TexInfo,
    /// Lightmap scale in U and V.
    pub light_scale: [f32; 2],
    /// Texture lock (version 1.32 and later): orientation and reference
    /// point (spec 6.6a).
    pub texture_lock: Option<(Transform, [f32; 3])>,
}

/// Texture placement of a face (spec 6.6a).
#[derive(Debug, Clone, PartialEq)]
pub struct TexInfo {
    /// Rotation in degrees.
    pub rotate: f32,
    /// Shift in U and V, in texture pixels.
    pub shift: [f32; 2],
    /// World units per texture pixel in U and V.
    pub scale: [f32; 2],
    /// Texture name in the level's library; looked up ignoring case.
    pub name: String,
}

impl Brush {
    /// Every simple brush in this brush, depth first, with the chain of
    /// group brushes above it (outermost first).
    pub fn simple_brushes(&self) -> Vec<(Vec<&Brush>, &Brush)> {
        let mut out = Vec::new();
        let mut stack: Vec<(Vec<&Brush>, &Brush)> = vec![(Vec::new(), self)];
        while let Some((parents, brush)) = stack.pop() {
            match &brush.kind {
                BrushKind::Faces(_) => out.push((parents, brush)),
                BrushKind::Group(children) => {
                    for child in children.iter().rev() {
                        let mut chain = parents.clone();
                        chain.push(brush);
                        stack.push((chain, child));
                    }
                }
            }
        }
        out
    }
}

/// Spec 6.4: "Brushlist" and that many brushes.
pub(super) fn brush_list(
    t: &mut Tokens<'_>,
    version: Version,
    depth: usize,
) -> ParseResult<Vec<Brush>> {
    let at = t.position();
    if depth > MAX_DEPTH {
        return Err(invalid(
            at,
            format!("group brushes nested deeper than {MAX_DEPTH}"),
        ));
    }
    // A brush takes well over 40 bytes.
    let n = t.keyword_count("Brushlist", 40)?;
    let mut brushes = Vec::with_capacity(n);
    for _ in 0..n {
        brushes.push(brush(t, version, depth)?);
    }
    Ok(brushes)
}

/// Spec 6.5.
fn brush(t: &mut Tokens<'_>, version: Version, depth: usize) -> ParseResult<Brush> {
    t.keyword("Brush")?;
    let name = t.quoted("brush name")?;
    let flags = t.keyword_number("Flags")?;
    let model_id = t.keyword_number("ModelId")?;
    let group_id = t.keyword_number("GroupId")?;
    // Spec 6.5: values below 1 are raised to 1.
    let hull_size = t.keyword_float("HullSize")?.max(1.0);
    let at = t.position();
    let kind = match t.keyword_number::<u32>("Type")? {
        1 => BrushKind::Group(brush_list(t, version, depth.saturating_add(1))?),
        2 => BrushKind::Faces(faces(t, version)?),
        other => return Err(invalid(at, format!("brush type {other}, expected 1 or 2"))),
    };
    Ok(Brush {
        name,
        flags,
        model_id,
        group_id,
        hull_size,
        kind,
    })
}

/// Spec 6.6a: "BrushFaces" and at least 4 faces.
fn faces(t: &mut Tokens<'_>, version: Version) -> ParseResult<Vec<Face>> {
    let at = t.position();
    let n = t.keyword_count("BrushFaces", 60)?;
    if n < 4 {
        return Err(invalid(
            at,
            format!("a brush needs at least 4 faces, found {n}"),
        ));
    }
    let mut faces = Vec::with_capacity(n);
    for _ in 0..n {
        faces.push(face(t, version)?);
    }
    Ok(faces)
}

fn face(t: &mut Tokens<'_>, version: Version) -> ParseResult<Face> {
    let at = t.position();
    // A point takes at least "Vec3d 0 0 0".
    let points = t.keyword_count("NumPoints", 11)?;
    if points < 3 {
        return Err(invalid(
            at,
            format!("a face needs at least 3 points, found {points}"),
        ));
    }
    let flags = t.keyword_number("Flags")?;
    let light = t.keyword_number("Light")?;
    let mipmap_bias = t.keyword_float("MipMapBias")?;
    let translucency = t.keyword_float("Translucency")?;
    let reflectivity = t.keyword_float("Reflectivity")?;
    let mut corners = Vec::with_capacity(points);
    for _ in 0..points {
        t.keyword("Vec3d")?;
        corners.push(t.vec3("Vec3d")?);
    }
    t.keyword("TexInfo")?;
    // Spec 6.14: from 1.33 the rotation may be a decimal number.
    let rotate = t.keyword_float("Rotate")?;
    t.keyword("Shift")?;
    let shift = [t.float("Shift")?, t.float("Shift")?];
    t.keyword("Scale")?;
    let scale = [t.float("Scale")?, t.float("Scale")?];
    let name = t.keyword_quoted("Name")?;
    t.keyword("LightScale")?;
    let light_scale = [t.float("LightScale")?, t.float("LightScale")?];
    let texture_lock = if version >= Version(1, 32) {
        t.keyword("Transform")?;
        let mut rotation = [[0f32; 3]; 3];
        for row in &mut rotation {
            *row = t.vec3("Transform")?;
        }
        let translation = t.vec3("Transform")?;
        let pos = {
            t.keyword("Pos")?;
            t.vec3("Pos")?
        };
        Some((
            Transform {
                rotation,
                translation,
            },
            pos,
        ))
    } else {
        None
    };
    Ok(Face {
        flags,
        light,
        mipmap_bias,
        translucency,
        reflectivity,
        points: corners,
        texture: TexInfo {
            rotate,
            shift,
            scale,
            name,
        },
        light_scale,
        texture_lock,
    })
}
