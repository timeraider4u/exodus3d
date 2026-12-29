//! Leaving out the sides of world faces that look out of the level, into
//! space that no entity reaches: the outside, or sealed pockets between
//! brushes. The compiled sample levels leave them out too (FN-009).

use std::collections::BTreeSet;

use crate::geometry::V3;
use crate::leak::Flood;

use super::faces::{self, FaceCounts, Owner, SeenFace};
use super::input::Input;

/// The share of the way from a face part's centre to its corners at which
/// [`facing_outside`] looks, besides the centre itself.
const CORNER_SAMPLE: f64 = 0.5;

/// Whether a face looks out of the level: some point in front of it is
/// space no entity reaches, and none is space an entity reaches.
fn facing_outside(flood: &Flood, polygon: &[V3], normal: V3) -> bool {
    let n = polygon.len().max(1) as f64;
    let centre: V3 = std::array::from_fn(|i| polygon.iter().map(|p| p[i]).sum::<f64>() / n);
    let samples = std::iter::once(centre).chain(
        polygon
            .iter()
            .map(|p| std::array::from_fn(|i| centre[i] + (p[i] - centre[i]) * CORNER_SAMPLE)),
    );
    let mut outside = false;
    for p in samples {
        match flood.faces_unreached(p, normal) {
            Some(true) => outside = true,
            Some(false) => return false,
            None => {}
        }
    }
    outside
}

/// The face with its back to the front.
fn turned(face: &SeenFace) -> SeenFace {
    let mut back = face.clone();
    back.polygon.reverse();
    back.normal = face.normal.map(|v| -v);
    back.double_sided = false;
    back
}

/// The world faces without their sides that look out of the level. A
/// two-sided face with one side left becomes one-sided, turned when only
/// its back is left.
///
/// The back of a face on a sealing see-through brush, such as a window,
/// looks into the brush, where the flood cannot tell; it is kept when the
/// front of some face of the same brush is kept, because the player looks
/// through that face at it. Faces of moving models are all kept.
pub(crate) fn drop_outward(
    input: &Input<'_>,
    flood: &Flood,
    seen: Vec<SeenFace>,
    counts: &mut FaceCounts,
) -> Vec<SeenFace> {
    let fronts: Vec<bool> = seen
        .iter()
        .map(|f| f.owner != Owner::World || !facing_outside(flood, &f.polygon, f.normal))
        .collect();
    let looked_into: BTreeSet<usize> = seen
        .iter()
        .zip(&fronts)
        .filter(|&(_, &front)| front)
        .map(|(f, _)| f.key.brush)
        .collect();
    let mut out = Vec::with_capacity(seen.len());
    for (face, front) in seen.into_iter().zip(fronts) {
        if face.owner != Owner::World {
            out.push(face);
            continue;
        }
        let sealing = input
            .brushes
            .get(face.key.brush)
            .is_some_and(|b| faces::seals(b.flags));
        let back = face.double_sided
            && if sealing {
                looked_into.contains(&face.key.brush)
            } else {
                let normal = face.normal.map(|v| -v);
                let polygon: Vec<V3> = face.polygon.iter().rev().copied().collect();
                !facing_outside(flood, &polygon, normal)
            };
        let dropped = usize::from(!front) + usize::from(face.double_sided && !back);
        counts.outward_parts = counts.outward_parts.saturating_add(dropped);
        match (front, back) {
            (true, true) => out.push(face),
            (true, false) => out.push(SeenFace {
                double_sided: false,
                ..face
            }),
            (false, true) => out.push(turned(&face)),
            (false, false) => {}
        }
    }
    out
}
