//! Boxes as triangle meshes, textured by world position so that the
//! pattern runs on across neighbouring boxes.

use runtime::glam::Vec3;
use runtime::scene::Primitive;

/// Metres of surface that one copy of a texture covers.
pub(crate) const TEXTURE_METRES: f32 = 2.0;

/// The six faces of a box: the outward normal and the two axes along the
/// face, chosen so that `u × v = normal`, which makes the corners run
/// counter-clockwise seen from outside, glTF's front side.
const FACES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::NEG_Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::Z),
    (Vec3::Z, Vec3::X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
];

/// The face's corners in (u, v) steps, counter-clockwise.
const CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

/// A solid box with corners `lo` and `hi`, in the frame of the node that
/// draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Block {
    pub(crate) lo: Vec3,
    pub(crate) hi: Vec3,
    /// Index of the block's material in the scene.
    pub(crate) material: usize,
}

impl Block {
    pub(crate) const fn new(lo: Vec3, hi: Vec3, material: usize) -> Self {
        Self { lo, hi, material }
    }
}

/// Adds a box's 24 corners and 12 triangles to `out`.
fn add_box(out: &mut Primitive, block: &Block, origin: Vec3) {
    let (lo, hi) = (block.lo.min(block.hi), block.lo.max(block.hi));
    let center = (lo + hi) * 0.5;
    let half = (hi - lo) * 0.5;
    for (normal, u, v) in FACES {
        let Ok(base) = u32::try_from(out.positions.len()) else {
            return;
        };
        let reach = |axis: Vec3| axis * half.dot(axis.abs());
        for (a, b) in CORNERS {
            let p = center + reach(normal) + reach(u) * a + reach(v) * b;
            let world = p + origin;
            out.positions.push(p.to_array());
            out.normals.push(normal.to_array());
            // Image rows run downwards, so v is turned over.
            out.uvs.push([
                world.dot(u) / TEXTURE_METRES,
                -world.dot(v) / TEXTURE_METRES,
            ]);
        }
        out.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i| base.saturating_add(i)));
    }
    out.min = out.min.min(lo);
    out.max = out.max.max(hi);
}

/// The blocks as one primitive per material, in material order. `origin`
/// is where the drawing node stands in the world, so that textures line
/// up with the boxes of other nodes.
pub(crate) fn primitives(blocks: &[Block], origin: Vec3) -> Vec<Primitive> {
    let mut materials: Vec<usize> = blocks.iter().map(|b| b.material).collect();
    materials.sort_unstable();
    materials.dedup();
    materials
        .into_iter()
        .map(|material| {
            let mut out = Primitive {
                material: Some(material),
                min: Vec3::INFINITY,
                max: Vec3::NEG_INFINITY,
                ..Primitive::default()
            };
            for block in blocks.iter().filter(|b| b.material == material) {
                add_box(&mut out, block, origin);
            }
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_point_outwards_and_wind_counter_clockwise() {
        let block = Block::new(Vec3::ZERO, Vec3::new(2.0, 1.0, 4.0), 0);
        let [p] = primitives(&[block], Vec3::ZERO).try_into().unwrap();
        assert_eq!(p.positions.len(), 24);
        assert_eq!(p.indices.len(), 36);
        assert_eq!((p.min, p.max), (block.lo, block.hi));
        let center = (block.lo + block.hi) * 0.5;
        for t in p.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(p.positions[i as usize]));
            let n = Vec3::from(p.normals[t[0] as usize]);
            assert!((b - a).cross(c - a).normalize().abs_diff_eq(n, 1e-6));
            assert!((a - center).dot(n) > 0.0);
        }
    }

    #[test]
    fn one_primitive_per_material_and_textures_follow_the_world() {
        let blocks = [
            Block::new(Vec3::ZERO, Vec3::ONE, 2),
            Block::new(Vec3::ONE, Vec3::splat(2.0), 0),
            Block::new(Vec3::splat(3.0), Vec3::splat(4.0), 2),
        ];
        let out = primitives(&blocks, Vec3::ZERO);
        let materials: Vec<_> = out.iter().map(|p| p.material).collect();
        assert_eq!(materials, [Some(0), Some(2)]);
        assert_eq!(out[1].positions.len(), 48);
        // The same box drawn by a node 2 m along x has its texture moved on.
        let moved = primitives(&blocks[..1], Vec3::new(TEXTURE_METRES, 0.0, 0.0));
        let here = primitives(&blocks[..1], Vec3::ZERO);
        let top = 8; // The first corner of the +y face.
        let du = moved[0].uvs[top][0] - here[0].uvs[top][0];
        assert!((du - 1.0).abs() < 1e-6);
    }
}
