//! Turns the editor's brushes into the solids the designer sees, by
//! carrying out subtract and hollow brushes (spec 6.6): a `.map` file has
//! neither.

use legacy_formats::DecodeNotes;
use legacy_formats::editable::{Brush, BrushKind, brush_flags};

use brush::csg::subtract;
use brush::geometry::{Plane, Solid, V3, add};

/// Which face of which simple brush a face comes from: its texture and
/// properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FaceRef {
    /// Index into the level's simple brushes, in file order.
    pub(crate) brush: usize,
    /// Index into that brush's faces.
    pub(crate) face: usize,
}

/// A convex solid to write, and the simple brush it was cut from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub(crate) source: usize,
    pub(crate) solid: Solid<FaceRef>,
}

/// The planes of a simple brush, from the first three points of each face
/// (spec 6.6a). Faces whose points do not span a plane are left out.
pub(crate) fn solid_of(
    index: usize,
    brush: &Brush,
    shift: V3,
    notes: &mut DecodeNotes,
) -> Option<Solid<FaceRef>> {
    let BrushKind::Faces(faces) = &brush.kind else {
        return None;
    };
    let mut planes = Vec::with_capacity(faces.len());
    for (i, face) in faces.iter().enumerate() {
        let point = |k: usize| face.points.get(k).map(|p| add(p.map(f64::from), shift));
        let plane = match (point(0), point(1), point(2)) {
            (Some(a), Some(b), Some(c)) => Plane::from_points(a, b, c),
            _ => None,
        };
        match plane {
            Some(plane) => planes.push((plane, FaceRef { brush: index, face: i })),
            None => notes.warnings.push(format!(
                "brush {:?}: face {i} has no plane (its first points are in a line) and is left out",
                brush.name
            )),
        }
    }
    let solid = Solid { faces: planes }.trimmed();
    if solid.is_none() {
        notes.warnings.push(format!(
            "brush {:?} encloses no volume and is left out",
            brush.name
        ));
    }
    solid
}

/// Carries out the subtract and hollow brushes of a level, given its
/// simple brushes in file order with their group chains. `shift` gives
/// the move for the brushes of each model id (see `model_shifts`).
pub(crate) fn combine(
    simple: &[(Vec<&Brush>, &Brush)],
    shift: impl Fn(u32) -> V3,
    notes: &mut DecodeNotes,
) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut unused_cutters = 0usize;
    for (index, (parents, brush)) in simple.iter().enumerate() {
        let Some(solid) = solid_of(index, brush, shift(brush.model_id), notes) else {
            continue;
        };
        if brush.flags & brush_flags::SUBTRACT == 0 {
            pieces.push(Piece {
                source: index,
                solid,
            });
            continue;
        }
        // Spec 6.6: the inner brush of a hollow brush cuts only the outer
        // brush, its first sibling; other subtract brushes cut every
        // earlier ordinary brush of the same model.
        let outer = hollow_outer(simple, parents, brush);
        let mut cut_any = false;
        let mut next = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let source = simple.get(piece.source).map(|(_, b)| *b);
            let target = match outer {
                Some(o) => piece.source == o,
                None => source.is_some_and(|b| b.model_id == brush.model_id),
            };
            if !target {
                next.push(piece);
                continue;
            }
            let parts = subtract(&piece.solid, &solid);
            if parts.len() != 1 || parts.first() != Some(&piece.solid) {
                cut_any = true;
            }
            next.extend(parts.into_iter().map(|solid| Piece {
                source: piece.source,
                solid,
            }));
        }
        pieces = next;
        if !cut_any {
            unused_cutters = unused_cutters.saturating_add(1);
        }
    }
    if unused_cutters > 0 {
        notes.dropped.push(format!(
            "{unused_cutters} subtract brushes that cut nothing"
        ));
    }
    pieces
}

/// For the inner brush of a hollow brush, the index of the outer brush.
fn hollow_outer(
    simple: &[(Vec<&Brush>, &Brush)],
    parents: &[&Brush],
    brush: &Brush,
) -> Option<usize> {
    if brush.flags & brush_flags::HOLLOW_CUT == 0 {
        return None;
    }
    let parent = parents.last()?;
    if parent.flags & brush_flags::HOLLOW == 0 {
        return None;
    }
    let BrushKind::Group(children) = &parent.kind else {
        return None;
    };
    let first = children.first()?;
    simple.iter().position(|(_, b)| std::ptr::eq(*b, first))
}
