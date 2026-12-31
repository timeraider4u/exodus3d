//! Draws the level into a pane: a flat view's grid and outlines, or the
//! 3D wireframe (`EDITOR_WORKFLOWS.md` 1.1).
//!
//! Everything is drawn as egui line segments. Lines wholly outside the
//! pane are left out before egui sees them.

use edit::{Brush, Document, MAX_CHANNEL};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

use crate::outlines::{Edge, Outlines};
use crate::view::{Camera, Flat, FlatView};

/// Grid lines stand at least this many points apart; closer, every
/// other line is left out.
pub(crate) const MIN_GRID_POINTS: f64 = 8.0;
/// The grid lines.
const GRID: Color32 = Color32::from_gray(48);
/// The lines through the origin.
const AXIS: Color32 = Color32::from_gray(96);
/// The outlines of selected brushes.
const SELECTED: Color32 = Color32::from_rgb(255, 80, 60);
/// Width of grid lines and outlines, in points.
const LINE_WIDTH: f32 = 1.0;

/// What a pane draws: the level and its edges.
pub(crate) struct Scene<'a> {
    pub(crate) document: &'a Document,
    pub(crate) outlines: &'a Outlines,
}

impl Scene<'_> {
    /// Each brush that is drawn, with its edges and colour.
    fn brushes(&self) -> impl Iterator<Item = (&[Edge], Color32)> {
        let selected = &self.document.selection().brushes;
        self.outlines
            .iter()
            .filter(|(b, _)| self.document.brush_visible(b))
            .map(move |(brush, edges)| {
                let color = if selected.contains(&brush.id) {
                    SELECTED
                } else {
                    self.group_color(brush)
                };
                (edges, color)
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

/// Draws a flat view: the grid at `grid` units, then the outlines.
pub(crate) fn flat(painter: &Painter, flat: Flat, view: &FlatView, grid: u32, scene: &Scene<'_>) {
    let rect = painter.clip_rect();
    let mut shapes = Vec::new();
    grid_lines(&mut shapes, rect, view, grid);
    for (edges, color) in scene.brushes() {
        for &[a, b] in edges {
            let a = view.to_screen(rect, flat.project(a));
            let b = view.to_screen(rect, flat.project(b));
            segment(&mut shapes, rect, a, b, color);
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

/// Draws the level as outlines through `camera`.
pub(crate) fn wireframe(painter: &Painter, camera: &Camera, scene: &Scene<'_>) {
    let rect = painter.clip_rect();
    let mut shapes = Vec::new();
    for (edges, color) in scene.brushes() {
        for &[a, b] in edges {
            if let Some((a, b)) = camera.project_segment(rect, a, b) {
                segment(&mut shapes, rect, a, b, color);
            }
        }
    }
    painter.extend(shapes);
}

#[cfg(test)]
mod tests {
    use super::{SELECTED, Scene, flat, wireframe};
    use crate::outlines::Outlines;
    use crate::view::{Camera, Flat, FlatView};
    use edit::{Brush, BrushId};
    use edit::{Command, Document, How};
    use egui::{Color32, Rect, Shape, pos2};

    /// What a pane draws, as each line's colour.
    fn lines(draw: impl Fn(&egui::Painter)) -> Vec<Color32> {
        let ctx = egui::Context::default();
        let input = egui::RawInput::default();
        let mut output = ctx.run_ui(input, |ui| {
            let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 200.0));
            draw(&ui.painter_at(rect));
        });
        let colors = std::mem::take(&mut output.shapes)
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                Shape::LineSegment { stroke, .. } => Some(stroke.color),
                _ => None,
            })
            .collect();
        output.drop_without_applying_deltas();
        colors
    }

    fn level() -> (Document, Outlines) {
        let mut document = Document::new();
        let add = |d: &mut Document, min, max| d.apply(Command::AddBox { min, max }).map(|_| ());
        add(&mut document, [0.0; 3], [64.0; 3]).expect("added");
        add(&mut document, [128.0; 3], [192.0; 3]).expect("added");
        let (_, first) = document.content().brushes().next().expect("a brush");
        let select = Command::Select {
            brushes: vec![first.id],
            entities: Vec::new(),
            how: How::Replace,
        };
        document.apply(select).expect("selected");
        let mut outlines = Outlines::default();
        outlines.update(document.content());
        (document, outlines)
    }

    #[test]
    fn a_flat_view_draws_a_grid_and_each_brush_in_its_colour() {
        let (document, outlines) = level();
        let scene = Scene {
            document: &document,
            outlines: &outlines,
        };
        let view = FlatView {
            centre: [96.0, 96.0],
            zoom: 1.0,
        };
        let colors = lines(|p| flat(p, Flat::Top, &view, 16, &scene));
        let selected = colors.iter().filter(|&&c| c == SELECTED).count();
        let white = colors.iter().filter(|&&c| c == Color32::WHITE).count();
        assert_eq!((selected, white), (12, 12), "12 edges per box");
        assert!(colors.len() > 24, "and grid lines");
    }

    #[test]
    fn a_brush_in_a_missing_group_is_white_and_one_without_faces_has_no_edges() {
        let document = Document::new();
        let outlines = Outlines::default();
        let scene = Scene {
            document: &document,
            outlines: &outlines,
        };
        let brush = Brush {
            id: BrushId(1),
            faces: Vec::new(),
            name: String::new(),
            flags: 0,
            group: 99,
            hull_size: 1.0,
            source: None,
        };
        assert_eq!(scene.group_color(&brush), Color32::WHITE);
        assert!(crate::outlines::edges(&brush).is_empty());
    }

    #[test]
    fn the_wireframe_draws_what_lies_in_front_of_the_camera() {
        let (document, outlines) = level();
        let scene = Scene {
            document: &document,
            outlines: &outlines,
        };
        let mut camera = Camera::default();
        camera.frame([0.0; 3], [192.0; 3]);
        assert_eq!(lines(|p| wireframe(p, &camera, &scene)).len(), 24);
        camera.yaw += std::f64::consts::PI;
        assert!(lines(|p| wireframe(p, &camera, &scene)).is_empty());
    }
}
