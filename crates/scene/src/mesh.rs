use glam::{Mat4, Vec3};

use crate::error::{SceneError, unsupported};

/// A mesh: one or more primitives, each with its own material.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    /// The mesh's name, if it has one.
    pub name: Option<String>,
    /// Its parts, each drawn with one material.
    pub primitives: Vec<Primitive>,
}

/// Triangles that share one material.
///
/// Every vertex list has one entry per vertex. A missing normal list is
/// filled with face normals; missing texture coordinates are zero; joint and
/// weight lists are empty unless the mesh is skinned.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Primitive {
    /// Vertex positions, in the node's space.
    pub positions: Vec<[f32; 3]>,
    /// Vertex normals, unit length.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates (set 0); v = 0 is the image's top row.
    pub uvs: Vec<[f32; 2]>,
    /// Up to four joints per vertex, as indices into the skin's joint list.
    pub joints: Vec<[u16; 4]>,
    /// The weight of each of the four joints.
    pub weights: Vec<[f32; 4]>,
    /// Three vertex indices per triangle, counter-clockwise from the front.
    pub indices: Vec<u32>,
    /// Index into [`Scene::materials`](crate::Scene::materials), or `None`
    /// for glTF's default material.
    pub material: Option<usize>,
    /// The smallest corner of the box around the positions.
    pub min: Vec3,
    /// The largest corner of the box around the positions.
    pub max: Vec3,
}

impl Primitive {
    /// Number of triangles.
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Whether the primitive carries joints and weights.
    #[must_use]
    pub fn is_skinned(&self) -> bool {
        !self.joints.is_empty()
    }
}

pub(crate) fn read_primitive(
    primitive: &gltf::Primitive<'_>,
    blob: &[u8],
) -> Result<Primitive, SceneError> {
    if primitive.mode() != gltf::mesh::Mode::Triangles {
        return Err(unsupported(format!(
            "primitive mode {:?}; only triangle lists are read",
            primitive.mode()
        )));
    }
    let reader = primitive.reader(|buffer| match buffer.source() {
        gltf::buffer::Source::Bin => Some(blob),
        gltf::buffer::Source::Uri(_) => None,
    });
    let positions: Vec<[f32; 3]> = reader
        .read_positions()
        .ok_or_else(|| unsupported("a primitive has no positions"))?
        .collect();
    let count = positions.len();
    let indices: Vec<u32> = match reader.read_indices() {
        Some(indices) => indices.into_u32().collect(),
        None => (0..u32::try_from(count).map_err(|_| unsupported("too many vertices"))?).collect(),
    };
    if !indices.len().is_multiple_of(3) {
        return Err(unsupported("triangle list length is not a multiple of 3"));
    }
    if indices.iter().any(|&i| i as usize >= count) {
        return Err(unsupported("a vertex index is out of range"));
    }
    let normals = match reader.read_normals() {
        Some(normals) => normals.collect(),
        None => face_normals(&positions, &indices),
    };
    let uvs = match reader.read_tex_coords(0) {
        Some(uvs) => uvs.into_f32().collect(),
        None => vec![[0.0; 2]; count],
    };
    let joints: Vec<[u16; 4]> = reader
        .read_joints(0)
        .map(|j| j.into_u16().collect())
        .unwrap_or_default();
    let weights: Vec<[f32; 4]> = reader
        .read_weights(0)
        .map(|w| w.into_f32().collect())
        .unwrap_or_default();
    let lengths_match = normals.len() == count
        && uvs.len() == count
        && joints.len() == weights.len()
        && (joints.is_empty() || joints.len() == count);
    if !lengths_match {
        return Err(unsupported("vertex attribute lists differ in length"));
    }
    let (min, max) = bounds(&positions);
    Ok(Primitive {
        positions,
        normals,
        uvs,
        joints,
        weights,
        indices,
        material: primitive.material().index(),
        min,
        max,
    })
}

/// The smallest box around the box from `min` to `max` once `matrix` has
/// moved it: the box of its eight transformed corners.
#[must_use]
pub fn transformed_box(matrix: &Mat4, min: Vec3, max: Vec3) -> (Vec3, Vec3) {
    (0..8)
        .map(|i| {
            matrix.transform_point3(Vec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            ))
        })
        .fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
}

fn bounds(positions: &[[f32; 3]]) -> (Vec3, Vec3) {
    if positions.is_empty() {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    positions.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), &p| (lo.min(p.into()), hi.max(p.into())),
    )
}

/// Each vertex gets the normal of the last triangle that uses it, which is
/// right for flat-shaded meshes where triangles do not share vertices.
fn face_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| Vec3::from(positions[i as usize]));
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        for &i in tri {
            normals[i as usize] = n.into();
        }
    }
    normals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_normals_follow_winding() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let n = face_normals(&positions, &[0, 1, 2]);
        assert_eq!(n, vec![[0.0, 0.0, 1.0]; 3]);
        let degenerate = face_normals(&[[0.0; 3]; 3], &[0, 1, 2]);
        assert_eq!(degenerate[0], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn bounds_cover_all_points() {
        let (lo, hi) = bounds(&[[1.0, -2.0, 3.0], [-1.0, 5.0, 0.0]]);
        assert_eq!(lo, Vec3::new(-1.0, -2.0, 0.0));
        assert_eq!(hi, Vec3::new(1.0, 5.0, 3.0));
        assert_eq!(bounds(&[]), (Vec3::ZERO, Vec3::ZERO));
    }

    #[test]
    fn transformed_boxes_hold_every_corner() {
        let (lo, hi) = (Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 3.0, 2.0));
        assert_eq!(transformed_box(&Mat4::IDENTITY, lo, hi), (lo, hi));
        let moved = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0));
        let (a, b) = transformed_box(&moved, lo, hi);
        assert_eq!((a, b), (lo + Vec3::X * 10.0, hi + Vec3::X * 10.0));
        // A quarter turn about y swaps the x and z extents.
        let turned = Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let (a, b) = transformed_box(&turned, lo, hi);
        assert!(a.abs_diff_eq(Vec3::new(-2.0, 0.0, -1.0), 1e-5), "{a}");
        assert!(b.abs_diff_eq(Vec3::new(2.0, 3.0, 1.0), 1e-5), "{b}");
    }
}
