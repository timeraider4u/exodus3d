//! What a click in a flat view selects: the brush or entity nearest the
//! pointer (`EDITOR_WORKFLOWS.md` 1.4).
//!
//! The spec does not say how "nearest" is measured (gap 6, Q-007 in
//! `docs/SPEC_QUESTIONS.md`). Here a brush is under the pointer when the
//! pointer lies inside its outline or near one of its edges, and its
//! distance is that to its nearest edge, so that a small brush inside a
//! large one can still be picked. An entity's distance is that to its
//! position.

use brush::geometry::V3;
use edit::{BrushId, Document, ENTITY_PICK_RADIUS, EntityId};

use crate::outlines::Outlines;
use crate::view::Flat;

/// What a click picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picked {
    Brush(BrushId),
    Entity(EntityId),
}

/// The brush or entity nearest `point` in the plane of `flat`, within
/// `reach` units of an edge or position (an entity also within its own
/// [`ENTITY_PICK_RADIUS`]); `None` when nothing is that near.
pub(crate) fn pick_flat(
    document: &Document,
    outlines: &Outlines,
    flat: Flat,
    point: [f64; 2],
    reach: f64,
) -> Option<Picked> {
    let mut best: Option<(f64, Picked)> = None;
    let mut offer = |distance: f64, picked| {
        if best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, picked));
        }
    };
    for (brush, outline) in outlines.iter() {
        if !document.brush_visible(brush) {
            continue;
        }
        let project = |corners: &[V3]| -> Vec<[f64; 2]> {
            corners.iter().map(|&c| flat.project(c)).collect()
        };
        let edge = outline
            .edges
            .iter()
            .map(|&[a, b]| to_segment(point, flat.project(a), flat.project(b)))
            .fold(f64::INFINITY, f64::min);
        let inside = outline
            .faces
            .iter()
            .any(|(_, corners)| inside(point, &project(corners)));
        if inside || edge <= reach {
            offer(edge, Picked::Brush(brush.id));
        }
    }
    for entity in &document.content().entities {
        let Some(at) = document
            .origin_of(entity)
            .filter(|_| document.entity_selectable(entity))
        else {
            continue;
        };
        let [u, v] = flat.project(at);
        let distance = (u - point[0]).hypot(v - point[1]);
        if distance <= reach.max(ENTITY_PICK_RADIUS) {
            offer(distance, Picked::Entity(entity.id));
        }
    }
    best.map(|(_, picked)| picked)
}

/// How far `p` is from the segment from `a` to `b`.
fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let length2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if length2 > 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t)
}

/// Whether `p` lies inside the convex `polygon`, wound either way. A
/// polygon seen edge on has no inside.
fn inside(p: [f64; 2], polygon: &[[f64; 2]]) -> bool {
    let (mut left, mut right) = (false, false);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let side = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        left |= side > 0.0;
        right |= side < 0.0;
    }
    left != right
}

#[cfg(test)]
mod tests {
    use super::{Picked, inside, pick_flat, to_segment};
    use crate::outlines::Outlines;
    use crate::view::Flat;
    use edit::{Command, Document};

    /// A large box from 0 to 256 with a small one from 32 to 64 inside
    /// it, and an entity at 200.
    fn level() -> (Document, Outlines) {
        let mut document = Document::new();
        for (min, max) in [([0.0; 3], [256.0; 3]), ([32.0; 3], [64.0; 3])] {
            document.apply(Command::AddBox { min, max }).expect("added");
        }
        let entity = Command::AddEntity {
            class: "light".to_owned(),
            at: [200.0; 3],
        };
        document.apply(entity).expect("placed");
        let mut outlines = Outlines::default();
        outlines.update(document.content());
        (document, outlines)
    }

    fn pick(point: [f64; 2]) -> Option<Picked> {
        let (document, outlines) = level();
        pick_flat(&document, &outlines, Flat::Top, point, 4.0)
    }

    fn brush(index: usize) -> Picked {
        let (document, _) = level();
        let (_, b) = document.content().brushes().nth(index).expect("a brush");
        Picked::Brush(b.id)
    }

    #[test]
    fn the_brush_with_the_nearest_edge_is_picked() {
        assert_eq!(pick([48.0, 48.0]), Some(brush(1)), "the small box inside");
        assert_eq!(pick([120.0, 120.0]), Some(brush(0)), "the large box");
        assert_eq!(pick([258.0, 100.0]), Some(brush(0)), "near its edge");
        assert_eq!(pick([300.0, 100.0]), None, "outside");
    }

    #[test]
    fn an_entity_is_picked_when_nearer_than_any_edge() {
        let (document, outlines) = level();
        let entity = document.content().entities.last().expect("the light").id;
        let picked = pick_flat(&document, &outlines, Flat::Front, [203.0, 198.0], 1.0);
        assert_eq!(picked, Some(Picked::Entity(entity)));
    }

    #[test]
    fn points_lie_inside_a_convex_polygon_wound_either_way() {
        let square = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let mut reversed = square;
        reversed.reverse();
        assert!(inside([1.0, 1.0], &square) && inside([1.0, 1.0], &reversed));
        assert!(!inside([3.0, 1.0], &square));
        let edge_on = [[0.0, 0.0], [2.0, 0.0], [1.0, 0.0]];
        assert!(!inside([1.0, 0.0], &edge_on));
    }

    #[test]
    fn the_distance_to_a_segment_is_to_its_nearest_point() {
        assert!((to_segment([1.0, 3.0], [0.0, 0.0], [2.0, 0.0]) - 3.0).abs() < 1e-12);
        assert!((to_segment([5.0, 4.0], [0.0, 0.0], [2.0, 0.0]) - 5.0).abs() < 1e-12);
        assert!((to_segment([3.0, 4.0], [0.0, 0.0], [0.0, 0.0]) - 5.0).abs() < 1e-12);
    }

    #[test]
    fn hidden_brushes_and_farther_items_are_passed_over() {
        let (mut document, _) = level();
        let near_edge = Command::AddEntity {
            class: "light".to_owned(),
            at: [250.0, 250.0, 250.0],
        };
        document.apply(near_edge).expect("placed");
        let mut outlines = Outlines::default();
        outlines.update(document.content());
        let picked = pick_flat(&document, &outlines, Flat::Top, [253.0, 253.0], 1.0);
        let (_, large) = document.content().brushes().next().expect("a brush");
        assert_eq!(picked, Some(Picked::Brush(large.id)), "its edge is nearer");
        let hide = edit::GroupChange {
            visible: Some(false),
            ..edit::GroupChange::default()
        };
        document
            .apply(Command::EditGroup {
                id: 0,
                change: hide,
            })
            .expect("hidden");
        let picked = pick_flat(&document, &outlines, Flat::Top, [48.0, 48.0], 1.0);
        assert_eq!(picked, None, "the whole group is hidden");
    }
}
