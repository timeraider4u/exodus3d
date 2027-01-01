//! The panes: drawing the level in them, and moving their views with
//! the mouse (`EDITOR_WORKFLOWS.md` 1.3).

use brush::geometry::V3;
use egui::{
    Align2, Color32, FontId, Key, Rect, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};

use super::Editor;
use super::select::RECTANGLE;
use crate::draw::{self, Scene};
use crate::mode::Mode;
use crate::panes::{Pane, layout, texture_id};
use crate::view::{EMPTY_EXTENT, Flat};

/// Width of a pane's border, in points.
const BORDER: f32 = 1.0;
/// The border of the current pane.
const CURRENT_BORDER: Color32 = Color32::from_rgb(230, 180, 60);
/// The border of the other panes.
const OTHER_BORDER: Color32 = Color32::from_gray(80);
/// Space between a pane's corner and its name, in points.
const NAME_INSET: f32 = 4.0;
/// What a Texture View shows before the level is built.
pub(super) const NOT_BUILT: &str = "Build Quick BSP (View menu) to see the level";
/// The names of the axes, for the status bar.
const AXIS_NAMES: [&str; 3] = ["x", "y", "z"];

/// Which mouse buttons a drag holds.
#[derive(Debug, Clone, Copy)]
struct Buttons {
    left: bool,
    right: bool,
}

impl Editor {
    pub(super) fn draw_panes(&mut self, ui: &mut Ui) {
        self.rects = layout(ui.max_rect());
        if !self.framed && self.rects[0].is_positive() {
            self.frame_level();
            self.framed = true;
        }
        self.outlines.update(self.document.content());
        let moves_view = self.mode == Mode::Camera || ui.input(|i| i.key_down(Key::Space));
        let buttons = ui.input(|i| Buttons {
            left: i.pointer.primary_down(),
            right: i.pointer.secondary_down(),
        });
        self.pointer = None;
        for (i, rect) in self.rects.into_iter().enumerate() {
            let id = ui.scope_id().with(("pane", i));
            let response = ui.interact(rect, id, Sense::click_and_drag());
            if response.clicked() || response.secondary_clicked() || response.drag_started() {
                self.current = i;
            }
            if response.dragged() && moves_view {
                self.navigate(self.panes[i], response.drag_delta(), buttons);
            } else if self.mode == Mode::Selection && !moves_view {
                self.select_in(ui, i, &response);
            }
            if let (Some(flat), Some(at)) = (self.panes[i].flat(), response.hover_pos()) {
                let point = self.flat_views[flat.index()].to_world(rect, at);
                self.pointer = Some(coordinates(flat, point));
            }
            self.draw_pane(ui, i);
        }
        if !buttons.left {
            self.rectangle = None;
        }
    }

    fn draw_pane(&self, ui: &Ui, i: usize) {
        let rect = self.rects[i];
        let painter = ui.painter_at(rect);
        let scene = Scene {
            document: &self.document,
            outlines: &self.outlines,
        };
        if let Some(flat) = self.panes[i].flat() {
            let grid = self.document.settings().grid.size;
            let view = &self.flat_views[flat.index()];
            draw::flat(&painter, flat, view, grid, &scene);
        } else if self.panes[i] == Pane::Wireframe {
            draw::wireframe(&painter, &self.camera, &scene, false);
        } else if self.preview.build().is_some() {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture_id(i), rect, whole, Color32::WHITE);
            draw::wireframe(&painter, &self.camera, &scene, true);
        } else {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                NOT_BUILT,
                FontId::proportional(TextStyle::Body.resolve(ui.style()).size),
                ui.visuals().weak_text_color(),
            );
        }
        if let Some(rectangle) = self.rectangle.filter(|r| r.pane == i) {
            let stroke = Stroke::new(BORDER, RECTANGLE);
            painter.rect_stroke(rectangle.rect(), 0.0, stroke, StrokeKind::Inside);
        }
        let color = if i == self.current {
            CURRENT_BORDER
        } else {
            OTHER_BORDER
        };
        painter.rect_stroke(rect, 0.0, Stroke::new(BORDER, color), StrokeKind::Inside);
        painter.text(
            rect.min + vec2(NAME_INSET, NAME_INSET),
            Align2::LEFT_TOP,
            self.panes[i].label(),
            FontId::proportional(TextStyle::Body.resolve(ui.style()).size),
            ui.visuals().text_color(),
        );
    }

    /// Moves the view of a `pane` by a drag of `delta` points.
    fn navigate(&mut self, pane: Pane, delta: Vec2, buttons: Buttons) {
        if let Some(flat) = pane.flat() {
            let view = &mut self.flat_views[flat.index()];
            if buttons.right && !buttons.left {
                view.drag_zoom(delta);
            } else {
                view.scroll(delta);
            }
            return;
        }
        match (buttons.left, buttons.right) {
            (true, true) => self.camera.slide(delta),
            (false, true) => self.camera.look(delta),
            _ => self.camera.walk(delta),
        }
    }

    /// Aims every view at the whole level, or at a box around the origin
    /// when the level is empty. The 3D views take the level's saved
    /// camera instead, if it has one.
    fn frame_level(&mut self) {
        let boxes = self
            .document
            .content()
            .brushes()
            .filter(|(_, b)| self.document.brush_visible(b))
            .filter_map(|(_, b)| b.bounds());
        let (lo, hi) = union(boxes).unwrap_or(([-EMPTY_EXTENT; 3], [EMPTY_EXTENT; 3]));
        for (i, pane) in self.panes.into_iter().enumerate() {
            if let Some(flat) = pane.flat() {
                let rect = self.rects[i];
                let view = &mut self.flat_views[flat.index()];
                view.frame(rect, flat.project(lo), flat.project(hi));
            }
        }
        match self.saved_camera.take() {
            Some(camera) => self.camera = camera,
            None => self.camera.frame(lo, hi),
        }
    }

    /// Centres the flat views on the selection, keeping their zoom, and
    /// turns the camera to it (Ctrl+R). A selected face counts with its
    /// whole brush.
    pub(super) fn centre_on_selection(&mut self) {
        let content = self.document.content();
        let selection = self.document.selection();
        let brushes = selection
            .brushes
            .iter()
            .copied()
            .chain(selection.faces.iter().map(|f| f.brush))
            .filter_map(|id| content.brush(id)?.bounds());
        let entities = selection
            .entities
            .iter()
            .filter_map(|&id| content.entities.iter().find(|e| e.id == id))
            .filter_map(|e| self.document.origin_of(e))
            .map(|p| (p, p));
        let Some((lo, hi)) = union(brushes.chain(entities)) else {
            return;
        };
        let centre = [0, 1, 2].map(|a| (lo[a] + hi[a]) * 0.5);
        for flat in Flat::ALL {
            self.flat_views[flat.index()].centre = flat.project(centre);
        }
        self.camera.look_at(centre);
    }
}

/// The smallest box around all `boxes`.
fn union(boxes: impl Iterator<Item = (V3, V3)>) -> Option<(V3, V3)> {
    boxes.reduce(|(lo, hi), (l, h)| {
        (
            [0, 1, 2].map(|a| lo[a].min(l[a])),
            [0, 1, 2].map(|a| hi[a].max(h[a])),
        )
    })
}

/// The status bar's text for a point in a flat view, in whole units.
fn coordinates(flat: Flat, point: [f64; 2]) -> String {
    let (u, v) = flat.axes();
    let (nu, nv) = (AXIS_NAMES[u], AXIS_NAMES[v]);
    format!("{nu} {:.0}, {nv} {:.0}", point[0], point[1])
}

#[cfg(test)]
mod tests {
    use super::{coordinates, union};
    use crate::view::Flat;

    #[test]
    fn the_status_bar_names_the_views_axes() {
        assert_eq!(coordinates(Flat::Side, [12.4, -3.6]), "y 12, z -4");
    }

    #[test]
    fn the_union_of_boxes_holds_them_all() {
        let boxes = [([0.0, 5.0, 0.0], [1.0; 3]), ([-1.0; 3], [0.0, 9.0, 0.0])];
        assert_eq!(union(boxes.into_iter()), Some(([-1.0; 3], [1.0, 9.0, 1.0])));
        assert_eq!(union(std::iter::empty()), None);
    }
}
