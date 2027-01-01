//! The Options menu: Snap To Grid and the Grid Settings dialog
//! (`EDITOR_WORKFLOWS.md` 1.6).

use edit::{Command, GRID_SIZES, Grid, ROTATION_SNAPS};
use egui::{Context, Id, Key, Modifiers, Ui};

use super::Editor;
use super::file::Asking;

/// The smallest rotation snap that can be typed, in degrees.
const MIN_TYPED_SNAP: f64 = 1.0;
/// The largest rotation snap that can be typed: a full turn.
const MAX_TYPED_SNAP: f64 = 360.0;

impl Editor {
    /// The Options menu.
    pub(super) fn options_menu(&mut self, ui: &mut Ui) {
        let mut grid = self.document.settings().grid.clone();
        if ui.checkbox(&mut grid.snap, "Snap To Grid").changed() {
            self.run(Command::SetGrid(grid.clone()));
            ui.close();
        }
        if ui.button("Grid Settings...").clicked() {
            self.asking = Some(Asking::Grid(grid));
            ui.close();
        }
    }
}

/// Draws the Grid Settings dialog over `grid`. Returns `Some(true)` for
/// OK, `Some(false)` for Cancel or Escape, and `None` while it stays open.
pub(super) fn settings_dialog(ctx: &Context, grid: &mut Grid) -> Option<bool> {
    let modal = egui::Modal::new(Id::unique("grid settings")).show(ctx, |ui| {
        ui.heading("Grid Settings");
        ui.label("Grid snap (texels)");
        ui.horizontal(|ui| {
            for size in GRID_SIZES {
                ui.radio_value(&mut grid.size, size, size.to_string());
            }
        });
        ui.label("Rotation snap (degrees)");
        ui.horizontal(|ui| {
            for snap in ROTATION_SNAPS {
                ui.radio_value(&mut grid.rotation_snap, snap, snap.to_string());
            }
            ui.add(
                egui::DragValue::new(&mut grid.rotation_snap)
                    .range(MIN_TYPED_SNAP..=MAX_TYPED_SNAP),
            );
        });
        ui.checkbox(&mut grid.snap_rotation, "Snap rotations");
        ui.horizontal(|ui| {
            if ui.button("OK").clicked() {
                Some(true)
            } else if ui.button("Cancel").clicked() {
                Some(false)
            } else {
                None
            }
        })
        .inner
    });
    let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    modal.inner.or(escape.then_some(false))
}
