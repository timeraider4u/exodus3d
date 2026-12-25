//! Splitting large meshes into pieces, so that each piece is lit by the
//! lights near it and pieces out of view are skipped.

use std::collections::BTreeMap;

use scene::glam::{IVec3, Vec3};

/// Edge length of the cells that triangles are sorted into, in metres.
pub(crate) const CELL_SIZE: f32 = 8.0;

/// Triangles of one primitive that fall into one cell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chunk {
    /// Vertex indices, three per triangle.
    pub(crate) indices: Vec<u32>,
    /// Box around the chunk's triangles, in the mesh's space.
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
}

/// Sorts triangles into cubic cells by their centre. A primitive that fits
/// in one cell stays whole.
pub(crate) fn split(positions: &[[f32; 3]], indices: &[u32], cell: f32) -> Vec<Chunk> {
    let point = |i: u32| Vec3::from(positions.get(i as usize).copied().unwrap_or_default());
    let mut cells: BTreeMap<(i32, i32, i32), Chunk> = BTreeMap::new();
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(point);
        let key: IVec3 = ((a + b + c) / (3.0 * cell)).floor().as_ivec3();
        let chunk = cells.entry(key.into()).or_insert_with(|| Chunk {
            indices: Vec::new(),
            min: Vec3::splat(f32::INFINITY),
            max: Vec3::splat(f32::NEG_INFINITY),
        });
        chunk.indices.extend_from_slice(tri);
        chunk.min = chunk.min.min(a.min(b).min(c));
        chunk.max = chunk.max.max(a.max(b).max(c));
    }
    cells.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangles_go_to_the_cell_of_their_centre() {
        let positions = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [20.0, 0.0, 0.0],
            [21.0, 0.0, 0.0],
            [20.0, 1.0, 0.0],
        ];
        let chunks = split(&positions, &[0, 1, 2, 3, 4, 5, 2, 1, 0], CELL_SIZE);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].indices, [0, 1, 2, 2, 1, 0]);
        assert_eq!(chunks[0].max, Vec3::new(1.0, 1.0, 0.0));
        assert_eq!(chunks[1].indices, [3, 4, 5]);
        assert_eq!(chunks[1].min, Vec3::new(20.0, 0.0, 0.0));
        assert!(split(&positions, &[], CELL_SIZE).is_empty());
    }
}
