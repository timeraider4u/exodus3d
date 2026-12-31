//! The edges of every brush, kept between frames.
//!
//! Working out a brush's edges means clipping its planes against each
//! other, too slow to do for every brush in every frame. The document
//! keeps each brush behind an [`Arc`] that a change replaces, so a brush
//! whose `Arc` is the same as in the last frame keeps its edges.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use brush::geometry::V3;
use edit::{Brush, BrushId, Content};

/// Corners closer than one part in this of a unit count as the same
/// corner when edges are matched, so that an edge two faces share is
/// drawn once.
const CORNER_KEY_SCALE: f64 = 1000.0;

/// An edge between two corners.
pub(crate) type Edge = [V3; 2];

/// One brush and its edges.
struct Outline {
    brush: Arc<Brush>,
    edges: Arc<[Edge]>,
}

/// The edges of every brush in the level, in level order.
#[derive(Default)]
pub(crate) struct Outlines {
    outlines: Vec<Outline>,
}

impl Outlines {
    /// Brings the edges up to date with `content`, working out only those
    /// of brushes that changed.
    pub(crate) fn update(&mut self, content: &Content) {
        let brushes: Vec<&Arc<Brush>> = content
            .entities
            .iter()
            .flat_map(|e| e.brushes.iter())
            .collect();
        let same = brushes.len() == self.outlines.len()
            && brushes
                .iter()
                .zip(&self.outlines)
                .all(|(b, o)| Arc::ptr_eq(b, &o.brush));
        if same {
            return;
        }
        let mut old: HashMap<BrushId, Outline> =
            self.outlines.drain(..).map(|o| (o.brush.id, o)).collect();
        self.outlines = brushes
            .into_iter()
            .map(|brush| match old.remove(&brush.id) {
                Some(o) if Arc::ptr_eq(&o.brush, brush) => o,
                _ => Outline {
                    brush: Arc::clone(brush),
                    edges: edges(brush).into(),
                },
            })
            .collect();
    }

    /// Each brush with its edges.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&Brush, &[Edge])> {
        self.outlines.iter().map(|o| (&*o.brush, &*o.edges))
    }
}

/// The edges of `brush`, each once; none when its planes do not close a
/// solid.
pub(crate) fn edges(brush: &Brush) -> Vec<Edge> {
    let Some(solid) = brush.solid() else {
        return Vec::new();
    };
    let key = |p: V3| p.map(|x| (x * CORNER_KEY_SCALE).round() as i64);
    let mut seen = HashSet::new();
    let mut edges = Vec::new();
    for polygon in solid.polygons() {
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            let (ka, kb) = (key(a), key(b));
            if seen.insert(if ka < kb { (ka, kb) } else { (kb, ka) }) {
                edges.push([a, b]);
            }
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::{Outlines, edges};
    use edit::{Command, Document};

    fn add_box(document: &mut Document, min: [f64; 3], max: [f64; 3]) {
        document
            .apply(Command::AddBox { min, max })
            .expect("a box is added");
    }

    #[test]
    fn a_box_has_twelve_edges() {
        let mut document = Document::new();
        add_box(&mut document, [0.0; 3], [64.0; 3]);
        let (_, brush) = document.content().brushes().next().expect("one brush");
        assert_eq!(edges(brush).len(), 12);
    }

    #[test]
    fn only_changed_brushes_are_worked_out_again() {
        let mut document = Document::new();
        add_box(&mut document, [0.0; 3], [64.0; 3]);
        let mut outlines = Outlines::default();
        outlines.update(document.content());
        let first = outlines.outlines[0].edges.clone();
        add_box(&mut document, [100.0; 3], [164.0; 3]);
        outlines.update(document.content());
        assert_eq!(outlines.iter().count(), 2);
        assert!(std::sync::Arc::ptr_eq(&first, &outlines.outlines[0].edges));
        document.apply(Command::Undo).expect("undo");
        outlines.update(document.content());
        assert_eq!(outlines.iter().count(), 1);
    }
}
