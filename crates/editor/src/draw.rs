//! Draws the level into a pane: a flat view's grid and outlines, or the
//! 3D wireframe (`EDITOR_WORKFLOWS.md` 1.1), with the selection
//! highlighted (1.4).
//!
//! Everything is drawn as egui line segments. Lines wholly outside the
//! pane are left out before egui sees them.

use brush::geometry::V3;
use edit::{Brush, Document, ENTITY_PICK_RADIUS, FaceRef, MAX_CHANNEL};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};

use crate::gesture::Preview;
use crate::outlines::{Edge, Outlines};
use crate::view::{Camera, Flat, FlatView};

/// Grid lines stand at least this many points apart; closer, every
/// other line is left out.
pub(crate) const MIN_GRID_POINTS: f64 = 8.0;
/// The grid lines.
const GRID: Color32 = Color32::from_gray(48);
/// The lines through the origin.
const AXIS: Color32 = Color32::from_gray(96);
/// The outlines of selected brushes, faces and entities.
pub(crate) const SELECTED: Color32 = Color32::from_rgb(255, 80, 60);
/// Where a dragged selection will go.
pub(crate) const PREVIEW: Color32 = Color32::from_rgb(255, 200, 60);
/// The marks of entities that are not selected.
pub(crate) const ENTITY: Color32 = Color32::from_rgb(120, 200, 255);
/// Width of grid lines and outlines, in points.
const LINE_WIDTH: f32 = 1.0;
/// The smallest half side of an entity's mark in a flat view, in points,
/// so that it stays visible when the view is zoomed out.
const MIN_MARK_POINTS: f32 = 3.0;

/// What a pane draws: the level and its edges.
pub(crate) struct Scene<'a> {
    pub(crate) document: &'a Document,
    pub(crate) outlines: &'a Outlines,
    /// Where the selection is being dragged to, drawn beside it.
    pub(crate) preview: Option<Preview>,
}

impl Scene<'_> {
    /// Calls `line` for each edge drawn, the selected brushes and faces
    /// last so that they stay on top; only those when `only_selected`.
    fn each_line(&self, only_selected: bool, mut line: impl FnMut(V3, V3, Color32)) {
        let selection = self.document.selection();
        let visible = || {
            self.outlines
                .iter()
                .filter(|(b, _)| self.document.brush_visible(b))
        };
        if !only_selected {
            for (brush, outline) in visible().filter(|(b, _)| !selection.brushes.contains(&b.id)) {
                let color = self.group_color(brush);
                outline.edges.iter().for_each(|&[a, b]| line(a, b, color));
            }
        }
        for (brush, outline) in visible() {
            if selection.brushes.contains(&brush.id) {
                outline
                    .edges
                    .iter()
                    .for_each(|&[a, b]| line(a, b, SELECTED));
                if let Some(p) = self.preview {
                    let moved = |&[a, b]: &Edge| [p.apply(a), p.apply(b)];
                    outline
                        .edges
                        .iter()
                        .map(moved)
                        .for_each(|[a, b]| line(a, b, PREVIEW));
                }
            }
            let first = FaceRef {
                brush: brush.id,
                face: 0,
            };
            let last = FaceRef {
                brush: brush.id,
                face: usize::MAX,
            };
            for picked in selection.faces.range(first..=last) {
                let corners = outline.faces.iter().filter(|(f, _)| *f == picked.face);
                for (_, corners) in corners {
                    for (i, &a) in corners.iter().enumerate() {
                        line(a, corners[(i + 1) % corners.len()], SELECTED);
                    }
                }
            }
        }
    }

    /// Each entity drawn, where it stands, in its colour, and where a
    /// selected one is being dragged to; only the selected ones when
    /// `only_selected`.
    fn entities(&self, only_selected: bool) -> impl Iterator<Item = (V3, Color32)> {
        let selected = &self.document.selection().entities;
        self.document
            .content()
            .entities
            .iter()
            .filter(|e| self.document.entity_selectable(e))
            .flat_map(move |e| {
                let picked = selected.contains(&e.id);
                let at = self.document.origin_of(e);
                let shown = match (picked, only_selected) {
                    (true, _) => at.map(|at| (at, SELECTED)),
                    (false, false) => at.map(|at| (at, ENTITY)),
                    (false, true) => None,
                };
                let moved = self
                    .preview
                    .filter(|_| picked)
                    .and_then(|p| Some((p.apply(at?), PREVIEW)));
                [shown, moved].into_iter().flatten()
            })
    }

    /// The colour of the brush's group; white when it has none.
    fn group_color(&self, brush: &Brush) -> Color32 {
        let groups = &self.document.content().groups;
        let Some(group) = groups.iter().find(|g| g.id == brush.group) else {
            return Color32::WHITE;
        };
        let [r, g, b] = group
            .color
            .map(|c| (c.clamp(0.0, MAX_CHANNEL)).round() as u8);
        Color32::from_rgb(r, g, b)
    }
}

/// Adds the segment from `a` to `b` when part of it may lie in `rect`.
fn segment(shapes: &mut Vec<Shape>, rect: Rect, a: Pos2, b: Pos2, color: Color32) {
    if Rect::from_two_pos(a, b).intersects(rect) {
        shapes.push(Shape::line_segment([a, b], Stroke::new(LINE_WIDTH, color)));
    }
}

/// Draws a flat view: the grid at `grid` units, then the outlines and
/// the entities, each a square.
pub(crate) fn flat(painter: &Painter, flat: Flat, view: &FlatView, grid: u32, scene: &Scene<'_>) {
    let rect = painter.clip_rect();
    let mut shapes = Vec::new();
    grid_lines(&mut shapes, rect, view, grid);
    scene.each_line(false, |a, b, color| {
        let a = view.to_screen(rect, flat.project(a));
        let b = view.to_screen(rect, flat.project(b));
        segment(&mut shapes, rect, a, b, color);
    });
    let half = (ENTITY_PICK_RADIUS * view.zoom) as f32;
    let half = half.max(MIN_MARK_POINTS);
    for (at, color) in scene.entities(false) {
        let mark = Rect::from_center_size(
            view.to_screen(rect, flat.project(at)),
            vec2(half, half) * 2.0,
        );
        let corners = [
            mark.left_top(),
            mark.right_top(),
            mark.right_bottom(),
            mark.left_bottom(),
        ];
        for (i, &a) in corners.iter().enumerate() {
            segment(
                &mut shapes,
                rect,
                a,
                corners[(i + 1) % corners.len()],
                color,
            );
        }
    }
    painter.extend(shapes);
}

fn grid_lines(shapes: &mut Vec<Shape>, rect: Rect, view: &FlatView, grid: u32) {
    let spacing = view.grid_spacing(grid, MIN_GRID_POINTS);
    let lo = view.to_world(rect, rect.left_bottom());
    let hi = view.to_world(rect, rect.right_top());
    for axis in 0..2 {
        let first = (lo[axis] / spacing).floor();
        let last = (hi[axis] / spacing).ceil();
        let mut n = first;
        while n <= last {
            let at = n * spacing;
            let color = if n == 0.0 { AXIS } else { GRID };
            let (a, b) = if axis == 0 {
                ([at, lo[1]], [at, hi[1]])
            } else {
                ([lo[0], at], [hi[0], at])
            };
            let line = [view.to_screen(rect, a), view.to_screen(rect, b)];
            shapes.push(Shape::line_segment(line, Stroke::new(LINE_WIDTH, color)));
            n += 1.0;
        }
    }
}

/// The three lines of an entity's cross in a 3D view, one along each
/// axis, as wide as a ray still picks it.
fn cross(at: V3) -> [Edge; 3] {
    std::array::from_fn(|axis| {
        let (mut a, mut b) = (at, at);
        a[axis] -= ENTITY_PICK_RADIUS;
        b[axis] += ENTITY_PICK_RADIUS;
        [a, b]
    })
}

/// Draws the level as outlines through `camera`, and each entity as a
/// cross; only the selection when `only_selected`, as over the Texture
/// View.
pub(crate) fn wireframe(
    painter: &Painter,
    camera: &Camera,
    scene: &Scene<'_>,
    only_selected: bool,
) {
    let rect = painter.clip_rect();
    let mut shapes = Vec::new();
    let mut line = |a, b, color| {
        if let Some((a, b)) = camera.project_segment(rect, a, b) {
            segment(&mut shapes, rect, a, b, color);
        }
    };
    scene.each_line(only_selected, &mut line);
    for (at, color) in scene.entities(only_selected) {
        cross(at).into_iter().for_each(|[a, b]| line(a, b, color));
    }
    painter.extend(shapes);
}

#[cfg(test)]
#[path = "draw_tests.rs"]
mod tests;
