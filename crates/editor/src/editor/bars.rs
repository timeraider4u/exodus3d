//! The window's bars: the menu, the mode bar and the command panel
//! (`EDITOR_WORKFLOWS.md` 1.1, 1.2, 1.6).

use edit::{Adjustment, Axis, Command};
use egui::Ui;

use super::Editor;
use super::file::Action;
use crate::gesture::view_axis;
use crate::mode::{Mode, Tool};
use crate::panes::{Pane, step};
use crate::preview::TEXTURES_FOLDER;
use crate::tabs::Tab;

/// The names of the axes that X, Y and Z lock, for the status bar.
const LOCK_NAMES: [&str; 3] = ["X", "Y", "Z"];

impl Editor {
    pub(super) fn menu(&mut self, ui: &mut Ui) {
        ui.menu_button("File", |ui| {
            if ui.button("New (Ctrl+N)").clicked() {
                self.ask(Action::New);
                ui.close();
            }
            if ui.button("Open... (Ctrl+O)").clicked() {
                self.ask(Action::Open);
                ui.close();
            }
            if ui.button("Save (Ctrl+S)").clicked() {
                self.save(None);
                ui.close();
            }
            if ui.button("Save As...").clicked() {
                self.save_as(None);
                ui.close();
            }
            ui.separator();
            if ui.button("Exit").clicked() {
                self.ask(Action::Exit);
                ui.close();
            }
        });
        ui.menu_button("Edit", |ui| self.edit_menu(ui));
        ui.menu_button("Brush", |ui| {
            if ui.button("Rotate 90").clicked() {
                let axis = self.panes[self.current]
                    .flat()
                    .map_or(Axis::Z, |flat| view_axis(flat).0);
                self.run(Command::Rotate90 { axis });
                ui.close();
            }
        });
        ui.menu_button("Options", |ui| self.options_menu(ui));
        ui.menu_button("View", |ui| {
            for pane in Pane::ALL {
                let shown = self.panes[self.current] == pane;
                if ui.radio(shown, pane.label()).clicked() {
                    self.panes[self.current] = pane;
                    ui.close();
                }
            }
            ui.separator();
            ui.checkbox(&mut self.preview.auto, "Auto Rebuild BSP");
            if ui.button("Build Quick BSP").clicked() {
                self.preview.rebuild(&self.document);
                ui.close();
            }
            ui.separator();
            if ui.button("Next pane (F6)").clicked() {
                self.current = step(self.current, false);
            }
            if ui.button("Previous pane (Shift+F6)").clicked() {
                self.current = step(self.current, true);
            }
            ui.separator();
            if ui.button("Centre on selection (Ctrl+R)").clicked() {
                self.centre_on_selection();
                ui.close();
            }
        });
    }

    /// The command panel: its tabs, each still empty.
    pub(super) fn command_panel(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for tab in Tab::ALL {
                let response = ui.selectable_label(self.tab == tab, tab.label());
                if response.clicked() {
                    self.tab = tab;
                }
                self.tab_rects[tab.index()] = response.rect;
            }
        });
        ui.separator();
    }

    /// The modes, then the tools; a tool clicked again is put away.
    pub(super) fn mode_bar(&mut self, ui: &mut Ui) {
        for mode in Mode::ALL {
            let text = format!("{} ({})", mode.label(), mode.key().name());
            if ui.selectable_label(self.mode == mode, text).clicked() {
                self.mode = mode;
            }
        }
        ui.separator();
        for tool in Tool::ALL {
            let text = format!("{} ({})", tool.label(), tool.key().name());
            if ui.selectable_label(self.tool == Some(tool), text).clicked() {
                self.toggle_tool(tool);
            }
        }
    }

    /// Chooses `tool`, or puts it away when it is the one in use.
    pub(super) fn toggle_tool(&mut self, tool: Tool) {
        self.tool = if self.tool == Some(tool) {
            None
        } else {
            Some(tool)
        };
    }

    /// The status bar's text: the pane, mode and tool, the adjustment,
    /// the locked axes, the selection, then the latest message.
    pub(super) fn status(&self) -> String {
        let pane = self.panes[self.current].label();
        let mut status = format!("{pane} view, {} mode", self.mode.label());
        if let Some(tool) = self.tool {
            status = format!("{status}, {}", tool.label());
        }
        let settings = self.document.settings();
        if settings.adjustment == Adjustment::Faces {
            status = format!("{status}, face adjustment");
        }
        let locked: Vec<&str> = LOCK_NAMES
            .iter()
            .zip(settings.grid.locked_axes)
            .filter_map(|(name, lock)| lock.then_some(*name))
            .collect();
        if !locked.is_empty() {
            status = format!("{status}, {} locked", locked.join(" "));
        }
        let selection = self.document.selection();
        let selected = selection.brushes.len() + selection.entities.len() + selection.faces.len();
        if selected > 0 {
            status = format!("{status}, {selected} selected");
        }
        if let Some(note) = self.drag_note().as_ref().or(self.note.as_ref()) {
            status = format!("{status}, {note}");
        }
        if let Some(pointer) = &self.pointer {
            status = format!("{status}, {pointer}");
        }
        if self.panes[self.current] == Pane::Textured {
            status = match self.preview.folder() {
                Some(folder) => format!("{status}, textures from {}", folder.display()),
                None => format!("{status}, no {TEXTURES_FOLDER} folder found"),
            };
        }
        status
    }
}
