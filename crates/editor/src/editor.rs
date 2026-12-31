//! The level window's interface: menu, panes and status bar.

use edit::Document;
use egui::{Color32, Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Ui};

use crate::panes::{DEFAULT_PANES, PANE_COUNT, Pane, layout, step};

/// The window title before the level's name.
const TITLE: &str = "exodus3d editor";
/// The name of a level that has not been saved yet.
const UNTITLED: &str = "Untitled";
/// Width of a pane's border, in points.
const BORDER: f32 = 1.0;
/// The border of the current pane.
const CURRENT_BORDER: Color32 = Color32::from_rgb(230, 180, 60);
/// The border of the other panes.
const OTHER_BORDER: Color32 = Color32::from_gray(80);
/// Space between a pane's corner and its name, in points.
const NAME_INSET: f32 = 4.0;

/// One level being edited, and how its window shows it.
pub struct Editor {
    document: Document,
    name: Option<String>,
    panes: [Pane; PANE_COUNT],
    current: usize,
    rects: [Rect; PANE_COUNT],
    exit: bool,
}

impl Editor {
    /// A window on an empty level.
    #[must_use]
    pub fn new() -> Self {
        Self {
            document: Document::new(),
            name: None,
            panes: DEFAULT_PANES,
            current: 0,
            rects: [Rect::NOTHING; PANE_COUNT],
            exit: false,
        }
    }

    /// The level.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// What each pane shows, top left to bottom right.
    #[must_use]
    pub fn panes(&self) -> [Pane; PANE_COUNT] {
        self.panes
    }

    /// The pane that keys and the View menu act on.
    #[must_use]
    pub fn current(&self) -> usize {
        self.current
    }

    /// Where each pane was drawn in the last frame, in points from the
    /// window's top left.
    #[must_use]
    pub fn pane_rects(&self) -> [Rect; PANE_COUNT] {
        self.rects
    }

    /// The window title: the level's name, marked when it has changes.
    #[must_use]
    pub fn title(&self) -> String {
        let name = self.name.as_deref().unwrap_or(UNTITLED);
        let mark = if self.document.is_modified() { "*" } else { "" };
        format!("{name}{mark} - {TITLE}")
    }

    /// Whether the designer asked to quit.
    #[must_use]
    pub fn wants_exit(&self) -> bool {
        self.exit
    }

    /// Draws the window's interface for one frame and acts on its input.
    pub fn ui(&mut self, ui: &mut Ui) {
        self.keys(ui);
        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.menu(ui));
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            let pane = self.panes[self.current].label();
            ui.label(format!("{pane} view"));
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.draw_panes(ui));
    }

    fn keys(&mut self, ui: &Ui) {
        // Shift+F6 first: matching F6 alone ignores Shift.
        let (back, forward) = ui.input_mut(|input| {
            let back = input.count_and_consume_key(Modifiers::SHIFT, Key::F6);
            (back, input.count_and_consume_key(Modifiers::NONE, Key::F6))
        });
        for _ in 0..back {
            self.current = step(self.current, true);
        }
        for _ in 0..forward {
            self.current = step(self.current, false);
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        ui.menu_button("File", |ui| {
            if ui.button("Exit").clicked() {
                self.exit = true;
            }
        });
        ui.menu_button("View", |ui| {
            for pane in Pane::ALL {
                let shown = self.panes[self.current] == pane;
                if ui.radio(shown, pane.label()).clicked() {
                    self.panes[self.current] = pane;
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Next pane (F6)").clicked() {
                self.current = step(self.current, false);
            }
            if ui.button("Previous pane (Shift+F6)").clicked() {
                self.current = step(self.current, true);
            }
        });
    }

    fn draw_panes(&mut self, ui: &mut Ui) {
        self.rects = layout(ui.max_rect());
        for (i, rect) in self.rects.into_iter().enumerate() {
            let response = ui.interact(
                rect,
                ui.scope_id().with(("pane", i)),
                Sense::click_and_drag(),
            );
            if response.clicked() || response.drag_started() {
                self.current = i;
            }
            let color = if i == self.current {
                CURRENT_BORDER
            } else {
                OTHER_BORDER
            };
            let painter = ui.painter_at(rect);
            painter.rect_stroke(rect, 0.0, Stroke::new(BORDER, color), StrokeKind::Inside);
            painter.text(
                rect.min + egui::vec2(NAME_INSET, NAME_INSET),
                egui::Align2::LEFT_TOP,
                self.panes[i].label(),
                egui::FontId::proportional(egui::TextStyle::Body.resolve(ui.style()).size),
                ui.visuals().text_color(),
            );
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Editor;
    use crate::panes::{PANE_COUNT, Pane};
    use egui::epaint::Shape;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2};

    /// Frames a menu may take to open or close after a click.
    const SETTLE: usize = 3;

    /// Runs one frame of the editor's interface with `events`, and returns
    /// each text it drew with where it stands.
    fn frame(editor: &mut Editor, ctx: &egui::Context, events: Vec<Event>) -> Vec<(String, Rect)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0))),
            events,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| editor.ui(ui));
        let mut texts = Vec::new();
        for clipped in std::mem::take(&mut output.shapes) {
            texts_in(&clipped.shape, &mut texts);
        }
        output.drop_without_applying_deltas();
        texts
    }

    fn texts_in(shape: &Shape, texts: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(text) => {
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                texts.push((text.galley.text().to_owned(), rect));
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|s| texts_in(s, texts)),
            _ => {}
        }
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    /// Clicks the text `label` where the editor last drew it.
    fn click(editor: &mut Editor, ctx: &egui::Context, label: &str) {
        let texts = frame(editor, ctx, Vec::new());
        let (_, rect) = texts
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("'{label}' is shown"));
        let at = rect.center();
        frame(editor, ctx, vec![Event::PointerMoved(at), button(at, true)]);
        frame(editor, ctx, vec![button(at, false)]);
        for _ in 0..SETTLE {
            frame(editor, ctx, Vec::new());
        }
    }

    fn f6(shift: bool) -> Event {
        let modifiers = if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        Event::Key {
            key: Key::F6,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn a_new_window_shows_an_untitled_level_in_four_panes() {
        let editor = Editor::new();
        assert_eq!(editor.title(), "Untitled - exodus3d editor");
        assert_eq!(editor.current(), 0);
        let panes = editor.panes();
        assert_eq!(panes.len(), PANE_COUNT);
        assert!(panes.contains(&Pane::Wireframe));
    }

    #[test]
    fn f6_and_shift_f6_move_between_panes() {
        let ctx = egui::Context::default();
        let mut editor = Editor::new();
        frame(&mut editor, &ctx, vec![f6(false)]);
        assert_eq!(editor.current(), 1);
        frame(&mut editor, &ctx, vec![f6(true), f6(true)]);
        assert_eq!(editor.current(), PANE_COUNT - 1);
    }

    #[test]
    fn the_panes_fill_the_space_under_the_menu() {
        let ctx = egui::Context::default();
        let mut editor = Editor::new();
        frame(&mut editor, &ctx, Vec::new());
        let rects = editor.pane_rects();
        assert!(rects.iter().all(|r| r.width() > 0.0 && r.height() > 0.0));
        assert!(rects[0].min.y > 0.0, "the menu is above the panes");
        assert!((rects[1].max.x - 800.0).abs() < 1.0);
    }

    #[test]
    fn the_view_menu_sets_the_current_pane_and_moves_between_panes() {
        let ctx = egui::Context::default();
        let mut editor = Editor::default();
        click(&mut editor, &ctx, "View");
        click(&mut editor, &ctx, Pane::Textured.label());
        assert_eq!(editor.panes()[0], Pane::Textured);
        click(&mut editor, &ctx, "View");
        click(&mut editor, &ctx, "Next pane (F6)");
        assert_eq!(editor.current(), 1);
        click(&mut editor, &ctx, "View");
        click(&mut editor, &ctx, "Previous pane (Shift+F6)");
        assert_eq!(editor.current(), 0);
        assert!(!editor.document().is_modified(), "only the view changed");
    }

    #[test]
    fn file_exit_closes_the_editor() {
        let ctx = egui::Context::default();
        let mut editor = Editor::new();
        click(&mut editor, &ctx, "File");
        assert!(!editor.wants_exit());
        click(&mut editor, &ctx, "Exit");
        assert!(editor.wants_exit());
    }
}
