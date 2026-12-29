//! Constructive solid geometry on convex solids: what is left of a brush
//! when another brush is cut out of it.

use crate::geometry::{ON_PLANE, Solid, V3};

/// Whether two boxes overlap by more than the plane tolerance.
fn boxes_overlap(a: (V3, V3), b: (V3, V3)) -> bool {
    (0..3).all(|i| a.0[i] < b.1[i] - ON_PLANE && b.0[i] < a.1[i] - ON_PLANE)
}

/// `piece` minus `cutter`: up to one convex piece per cutter plane. The
/// faces the cut creates carry the cutter's face data, so they show the
/// cutter's textures. A `piece` the cutter does not touch comes back
/// unchanged, as the only element.
pub fn subtract<F: Clone>(piece: &Solid<F>, cutter: &Solid<F>) -> Vec<Solid<F>> {
    let (Some(a), Some(b)) = (piece.bounds(), cutter.bounds()) else {
        return vec![piece.clone()];
    };
    if !boxes_overlap(a, b) {
        return vec![piece.clone()];
    }
    let mut inside = piece.clone();
    inside.faces.extend(cutter.faces.iter().cloned());
    if inside.trimmed().is_none() {
        return vec![piece.clone()];
    }
    let mut out = Vec::new();
    let mut remaining = piece.clone();
    for (plane, face) in &cutter.faces {
        let mut outside = remaining.clone();
        outside.faces.push((plane.flipped(), face.clone()));
        if let Some(part) = outside.trimmed() {
            out.push(part);
        }
        remaining.faces.push((*plane, face.clone()));
        match remaining.trimmed() {
            Some(r) => remaining = r,
            None => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Plane;

    /// An axis-aligned box from `lo` to `hi`; each face carries `tag`.
    fn cuboid(lo: V3, hi: V3, tag: char) -> Solid<char> {
        let mut faces = Vec::new();
        for i in 0..3 {
            let mut n = [0.0; 3];
            n[i] = 1.0;
            faces.push((
                Plane {
                    normal: n,
                    distance: hi[i],
                },
                tag,
            ));
            n[i] = -1.0;
            faces.push((
                Plane {
                    normal: n,
                    distance: -lo[i],
                },
                tag,
            ));
        }
        Solid { faces }
    }

    fn volume(s: &Solid<char>) -> f64 {
        let (lo, hi) = s.bounds().unwrap();
        (0..3).map(|i| hi[i] - lo[i]).product()
    }

    #[test]
    fn cutting_a_hole_leaves_the_rest() {
        let wall = cuboid([0.0; 3], [64.0, 16.0, 64.0], 'w');
        let door = cuboid([16.0, -8.0, 0.0], [48.0, 24.0, 48.0], 'd');
        let parts = subtract(&wall, &door);
        let left: f64 = parts.iter().map(volume).sum();
        let expected = 64.0 * 16.0 * 64.0 - 32.0 * 16.0 * 48.0;
        assert!((left - expected).abs() < 1e-6, "{left}");
        // The faces the cut made carry the door's tag.
        assert!(parts.iter().any(|p| p.faces.iter().any(|(_, t)| *t == 'd')));
    }

    #[test]
    fn untouched_pieces_come_back_unchanged() {
        let wall = cuboid([0.0; 3], [64.0; 3], 'w');
        let far = cuboid([100.0; 3], [120.0; 3], 'f');
        assert_eq!(subtract(&wall, &far), vec![wall.clone()]);
        // Touching faces only, no overlap.
        let beside = cuboid([64.0, 0.0, 0.0], [80.0, 64.0, 64.0], 'b');
        assert_eq!(subtract(&wall, &beside), vec![wall.clone()]);
        // Overlapping boxes but planes that do not meet the piece.
        let all = cuboid([-1.0; 3], [65.0; 3], 'a');
        assert!(subtract(&wall, &all).is_empty());
    }
}
