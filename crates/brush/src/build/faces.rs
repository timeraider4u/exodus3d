//! Which parts of which faces are seen: brushes become convex solids,
//! subtract brushes cut earlier brushes of the same model (spec 6.6), and
//! each face loses the parts that lie inside another opaque brush.

use crate::csg::subtract;
use crate::extras::{FaceExtras, brush_flags, face_flags};
use crate::geometry::{ON_PLANE, Plane, Solid, V3, clip_behind, polygon_area};

use super::input::Input;

/// The smallest area, in square units, of a face part worth drawing.
const MIN_AREA: f64 = 1e-4;

/// Which mesh a face goes into: the static world, or a moving model by the
/// index of its `func_model` entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Owner {
    World,
    Model(usize),
}

/// Which face of which brush a face of a piece comes from: its texture
/// and properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FaceKey {
    /// Index into [`Input::brushes`].
    pub(crate) brush: usize,
    /// Index into that brush's faces.
    pub(crate) face: usize,
}

/// A convex solid after the cuts, and the brush it was made from.
struct Piece {
    source: usize,
    solid: Solid<FaceKey>,
    bounds: (V3, V3),
}

/// A part of a face that is seen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SeenFace {
    pub(crate) owner: Owner,
    pub(crate) key: FaceKey,
    /// Corners in map units, clockwise seen from the front.
    pub(crate) polygon: Vec<V3>,
    pub(crate) normal: V3,
    /// Whether the back is drawn too.
    pub(crate) double_sided: bool,
}

/// What the face pass counted, for the build's messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FaceCounts {
    /// Brushes left out because their planes enclose no volume.
    pub empty_brushes: usize,
    /// Subtract brushes that cut nothing.
    pub unused_cutters: usize,
    /// Sky faces, which are not drawn: the sky shows through them.
    pub sky_faces: usize,
    /// Sides of world face parts left out because they look out of the
    /// level.
    pub outward_parts: usize,
    /// Face parts drawn.
    pub drawn_parts: usize,
}

/// Brush flags that make a brush visible.
const VISIBLE: u32 = brush_flags::SOLID | brush_flags::WINDOW | brush_flags::EMPTY;

/// Brush flags that make a brush invisible whatever else it has.
const INVISIBLE: u32 = brush_flags::CLIP | brush_flags::HINT | brush_flags::SUBTRACT;

/// Whether a brush's faces are drawn: one of Solid, Window and Empty,
/// and none of Clip, Hint and Subtract. Doors have Solid and Area and are
/// drawn (`FORMAT_NOTES.md` FN-009); an Area brush without Solid is not.
pub(crate) fn drawn(flags: u32) -> bool {
    flags & VISIBLE != 0 && flags & INVISIBLE == 0
}

/// Whether a brush hides the faces behind it: drawn, solid and not
/// see-through.
pub(crate) fn hides(flags: u32) -> bool {
    drawn(flags)
        && flags & brush_flags::SOLID != 0
        && flags & (brush_flags::WINDOW | brush_flags::EMPTY) == 0
}

fn overlap(a: (V3, V3), b: (V3, V3)) -> bool {
    (0..3).all(|i| a.0[i] <= b.1[i] + ON_PLANE && b.0[i] <= a.1[i] + ON_PLANE)
}

/// The brush's solid, from the planes of its face lines.
fn solid_of(input: &Input<'_>, index: usize) -> Option<Solid<FaceKey>> {
    let brush = input.brushes.get(index)?.brush;
    let faces = brush
        .faces
        .iter()
        .enumerate()
        .filter_map(|(face, f)| {
            let [p1, p2, p3] = f.points;
            // (p3 − p1) × (p2 − p1) points out of the brush.
            let plane = Plane::from_points(p3, p1, p2)?;
            Some((plane, FaceKey { brush: index, face }))
        })
        .collect();
    Solid { faces }.trimmed()
}

/// The pieces of every brush after the subtract brushes have cut them.
fn pieces(input: &Input<'_>, counts: &mut FaceCounts) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    for (index, info) in input.brushes.iter().enumerate() {
        let Some(solid) = solid_of(input, index) else {
            counts.empty_brushes = counts.empty_brushes.saturating_add(1);
            continue;
        };
        if info.flags & brush_flags::SUBTRACT == 0 {
            if let Some(bounds) = solid.bounds() {
                pieces.push(Piece {
                    source: index,
                    solid,
                    bounds,
                });
            }
            continue;
        }
        let mut cut_any = false;
        let mut next = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let same_owner = input
                .brushes
                .get(piece.source)
                .is_some_and(|b| b.owner == info.owner);
            if !same_owner {
                next.push(piece);
                continue;
            }
            let parts = subtract(&piece.solid, &solid);
            if parts.len() != 1 || parts.first() != Some(&piece.solid) {
                cut_any = true;
            }
            next.extend(parts.into_iter().filter_map(|solid| {
                let bounds = solid.bounds()?;
                Some(Piece {
                    source: piece.source,
                    solid,
                    bounds,
                })
            }));
        }
        pieces = next;
        if !cut_any {
            counts.unused_cutters = counts.unused_cutters.saturating_add(1);
        }
    }
    pieces
}

/// The parts of `polygon` (on `face`) outside `solid`. A part on one of
/// the solid's planes facing the other way counts as inside; facing the
/// same way, it counts as outside only when `keep_shared` is set, so that
/// of two coplanar faces one is drawn.
fn outside(
    polygon: Vec<V3>,
    face: &Plane,
    solid: &Solid<FaceKey>,
    keep_shared: bool,
) -> Vec<Vec<V3>> {
    let mut out = Vec::new();
    let mut rest = polygon;
    for (plane, _) in &solid.faces {
        if plane.same_as(face) {
            if keep_shared {
                out.push(rest);
                return out;
            }
            continue;
        }
        if plane.same_as(&face.flipped()) {
            continue;
        }
        let sides = rest.iter().map(|&p| plane.side(p));
        let (lo, hi) = sides.fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        if hi <= ON_PLANE {
            continue;
        }
        if lo >= -ON_PLANE {
            out.push(rest);
            return out;
        }
        let front = clip_behind(&rest, &plane.flipped());
        if front.len() >= 3 && polygon_area(&front) > MIN_AREA {
            out.push(front);
        }
        rest = clip_behind(&rest, plane);
        if rest.len() < 3 || polygon_area(&rest) <= MIN_AREA {
            return out;
        }
    }
    out
}

fn face_extras<'a>(input: &'a Input<'_>, key: FaceKey) -> Option<&'a FaceExtras> {
    input.brushes.get(key.brush)?.faces.get(key.face)?.as_ref()
}

/// Every face part that is seen, in brush order.
pub(crate) fn seen_faces(input: &Input<'_>, counts: &mut FaceCounts) -> Vec<SeenFace> {
    let pieces = pieces(input, counts);
    let mut seen = Vec::new();
    for (a, piece) in pieces.iter().enumerate() {
        let Some(info) = input.brushes.get(piece.source) else {
            continue;
        };
        if !drawn(info.flags) {
            continue;
        }
        let occluders: Vec<(usize, &Piece)> = pieces
            .iter()
            .enumerate()
            .filter(|&(b, other)| {
                b != a
                    && overlap(piece.bounds, other.bounds)
                    && input
                        .brushes
                        .get(other.source)
                        .is_some_and(|o| o.owner == info.owner && hides(o.flags))
            })
            .collect();
        for ((plane, key), polygon) in piece.solid.faces.iter().zip(piece.solid.polygons()) {
            let flags = face_extras(input, *key).map_or(0, |f| f.flags);
            if flags & face_flags::SKY != 0 {
                counts.sky_faces = counts.sky_faces.saturating_add(1);
                continue;
            }
            let mut parts = vec![polygon];
            for &(b, other) in &occluders {
                parts = parts
                    .into_iter()
                    .flat_map(|p| outside(p, plane, &other.solid, a < b))
                    .collect();
                if parts.is_empty() {
                    break;
                }
            }
            let double_sided =
                info.flags & (brush_flags::WINDOW | brush_flags::EMPTY | brush_flags::SHEET) != 0
                    || flags & face_flags::SHEET != 0;
            for polygon in parts {
                if polygon.len() >= 3 && polygon_area(&polygon) > MIN_AREA {
                    seen.push(SeenFace {
                        owner: info.owner,
                        key: *key,
                        polygon,
                        normal: plane.normal,
                        double_sided,
                    });
                }
            }
        }
    }
    seen
}

/// Whether a world brush closes the level off: solid, window and clip
/// brushes do; empty and hint brushes do not.
pub(crate) fn seals(flags: u32) -> bool {
    flags & (brush_flags::SOLID | brush_flags::WINDOW | brush_flags::CLIP) != 0
        && flags & (brush_flags::EMPTY | brush_flags::HINT) == 0
}

/// The solids of the brushes that close the level off, for the leak check.
pub(crate) fn sealing_solids(input: &Input<'_>) -> Vec<Solid<FaceKey>> {
    let mut counts = FaceCounts::default();
    pieces(input, &mut counts)
        .into_iter()
        .filter(|p| {
            input
                .brushes
                .get(p.source)
                .is_some_and(|b| b.owner == Owner::World && seals(b.flags))
        })
        .map(|p| p.solid)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: FaceKey = FaceKey { brush: 0, face: 0 };

    /// The box from 0 to 10 on every axis.
    fn cube() -> Solid<FaceKey> {
        let mut faces = Vec::new();
        for axis in 0..3 {
            let mut normal = [0.0; 3];
            normal[axis] = 1.0;
            let plane = Plane {
                normal,
                distance: 10.0,
            };
            faces.push((plane, KEY));
            faces.push((
                Plane {
                    normal,
                    distance: 0.0,
                }
                .flipped(),
                KEY,
            ));
        }
        Solid { faces }
    }

    /// The plane z = 5, facing up.
    const ACROSS: Plane = Plane {
        normal: [0.0, 0.0, 1.0],
        distance: 5.0,
    };

    #[test]
    fn a_sliver_poking_out_of_a_solid_is_inside() {
        let polygon = vec![[2.0, 2.0, 5.0], [10.002, 5.0, 5.0], [2.0, 8.0, 5.0]];
        assert!(outside(polygon, &ACROSS, &cube(), false).is_empty());
    }

    #[test]
    fn a_sliver_poking_into_a_solid_is_outside() {
        let polygon = vec![[18.0, 2.0, 5.0], [18.0, 8.0, 5.0], [9.998, 5.0, 5.0]];
        let out = outside(polygon, &ACROSS, &cube(), false);
        assert_eq!(out.len(), 1);
        assert!(out[0].iter().all(|p| p[0] >= 10.0 - ON_PLANE));
    }
}
