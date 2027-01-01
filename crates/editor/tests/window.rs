//! Opens the editor's real window and drives it with real input on
//! whatever X display there is (Xvfb in CI): keys, clicks and drags go
//! through winit and egui to the editor. Input comes from `xdotool`, through the
//! X test extension.
//!
//! A window needs the main thread, so this test has its own `main`
//! (`harness = false`). Without a display or `xdotool` it is skipped,
//! unless `RUNTIME_TESTS_REQUIRE_WINDOW` is set, as in CI.

#[path = "window/checks.rs"]
mod checks;
#[path = "window/steps.rs"]
mod steps;

use std::process::Command;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use edit::Document;
use editor::{Editor, Flat, Pane, run_watched};

use self::steps::{BOX_SIZE, Before, STEPS, Step, TEXTURES, folder, level};

/// `xdotool` finds the window by this part of its title.
const TITLE: &str = "exodus3d editor";
/// How long one step may wait for its input to arrive.
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
/// Set in CI: a missing display or `xdotool` fails instead of skipping.
const REQUIRE: &str = "RUNTIME_TESTS_REQUIRE_WINDOW";
/// Stands for the editor window's id in a step's `xdotool` arguments.
pub(crate) const WINDOW: &str = "{window}";
/// Stands for the centre of pane N, in pixels from the window's top left,
/// when followed by N and `}`.
pub(crate) const PANE: &str = "{pane ";
/// Stands for a point [`DRAG`] pixels right of a pane's centre, when
/// followed by the pane's number and `}`.
pub(crate) const PANE_RIGHT: &str = "{right of pane ";
/// Stands for the centre of the command panel's tab N, when followed by
/// N and `}`.
pub(crate) const TAB: &str = "{tab ";
/// Stands for the middle of the box's right side in flat pane N, when
/// followed by N and `}`: where a Scale drag takes hold of that side.
pub(crate) const BOX_SIDE: &str = "{box side in pane ";
/// Stands for a point [`DRAG`] pixels right of [`BOX_SIDE`], when
/// followed by the pane's number and `}`.
pub(crate) const BOX_SIDE_RIGHT: &str = "{right of box side in pane ";
/// How much brighter each test texture is than the one before.
const SHADE_STEP: u8 = 100;
/// How far the drag steps move the mouse, in pixels.
const DRAG: i32 = 60;
/// The pane at the bottom left, a Texture View in this test: no step
/// uses it, so every frame draws a quick build into it.
const TEXTURED_PANE: usize = 2;

/// Points in pixels that a step's placeholders stand for.
struct Points {
    panes: Vec<(f32, f32)>,
    tabs: Vec<(f32, f32)>,
    /// The box's right side in each flat pane.
    sides: Vec<Option<(f32, f32)>>,
}

/// `text` with each placeholder replaced by its point in pixels.
fn place(text: &str, points: &Points) -> String {
    let mut out = text.to_owned();
    for (i, &(x, y)) in points.tabs.iter().enumerate() {
        let (x, y) = (x as i32, y as i32);
        out = out.replace(&format!("{TAB}{i}}}"), &format!("{x} {y}"));
    }
    for (i, &(x, y)) in points.panes.iter().enumerate() {
        let (x, y) = (x as i32, y as i32);
        out = out.replace(&format!("{PANE}{i}}}"), &format!("{x} {y}"));
        let right = x + DRAG;
        out = out.replace(&format!("{PANE_RIGHT}{i}}}"), &format!("{right} {y}"));
    }
    for (i, side) in points.sides.iter().enumerate() {
        if let Some((x, y)) = side {
            let (x, y) = (*x as i32, *y as i32);
            out = out.replace(&format!("{BOX_SIDE}{i}}}"), &format!("{x} {y}"));
            let right = x + DRAG;
            out = out.replace(&format!("{BOX_SIDE_RIGHT}{i}}}"), &format!("{right} {y}"));
        }
    }
    out
}

/// The middle of the box's right side in each flat pane, in pixels.
fn box_sides(editor: &Editor) -> Vec<Option<(f32, f32)>> {
    let bounds = editor
        .document()
        .content()
        .brushes()
        .next()
        .and_then(|(_, b)| b.bounds());
    let rects = editor.pane_rects();
    editor
        .panes()
        .iter()
        .zip(rects)
        .map(|(pane, rect)| {
            let flat = pane.flat()?;
            let (lo, hi) = bounds?;
            let (lo, hi) = (flat.project(lo), flat.project(hi));
            let at = editor
                .flat_view(flat)
                .to_screen(rect, [hi[0], (lo[1] + hi[1]) * 0.5]);
            Some((at.x, at.y))
        })
        .collect()
}

/// Runs `xdotool` and returns the first line it printed.
fn xdotool(args: &[&str]) -> String {
    let out = Command::new("xdotool")
        .args(args)
        .output()
        .expect("xdotool runs");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "xdotool {args:?} failed: {err}");
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().next().unwrap_or_default().to_owned()
}

/// What the editor saw, read after the loop has ended.
static SEEN: Mutex<Vec<&str>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Probe {
    step: usize,
    sent: Option<(Instant, Before)>,
    window: Option<String>,
    /// The `xdotool` of the last step. It runs beside the event loop, so
    /// that the window keeps drawing frames while a drag pauses.
    running: Option<JoinHandle<()>>,
}

impl Probe {
    /// Watches one frame; `false` once every step has arrived.
    fn watch(&mut self, editor: &Editor) -> bool {
        let Some(step) = STEPS.get(self.step) else {
            self.finish();
            return false;
        };
        let Some((sent, before)) = &self.sent else {
            self.send(step, editor);
            return true;
        };
        let sent = *sent;
        if (step.arrived)(editor, before) {
            SEEN.lock().expect("not poisoned").push(step.name);
            self.step += 1;
            self.sent = None;
        } else {
            assert!(
                sent.elapsed() < STEP_TIMEOUT,
                "step '{}' timed out",
                step.name
            );
        }
        true
    }

    fn send(&mut self, step: &Step, editor: &Editor) {
        let window = self
            .window
            .get_or_insert_with(|| xdotool(&["search", "--name", TITLE]));
        let rects = editor.pane_rects();
        let centre = |r: &egui::Rect| (r.center().x, r.center().y);
        let points = Points {
            panes: rects.iter().map(centre).collect(),
            tabs: editor.tab_rects().iter().map(centre).collect(),
            sides: box_sides(editor),
        };
        let send = place(&(step.send)(), &points);
        let args: Vec<String> = send
            .split_whitespace()
            .map(|a| {
                if a == WINDOW {
                    window.clone()
                } else {
                    a.to_owned()
                }
            })
            .collect();
        self.finish();
        self.running = Some(std::thread::spawn(move || {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            xdotool(&args);
        }));
        let before = Before {
            width: rects[1].max.x,
            top: editor.flat_view(Flat::Top).centre,
            yaw: editor.camera().yaw,
        };
        self.sent = Some((Instant::now(), before));
    }

    /// Waits for the last step's `xdotool`, passing on its failure.
    fn finish(&mut self) {
        if let Some(running) = self.running.take() {
            running.join().expect("xdotool ran");
        }
    }
}

/// A level with one box, which the selection steps pick in the middle of
/// the Top and 3D views, where the views first aim.
fn one_box() -> Document {
    let mut document = Document::new();
    let add = edit::Command::AddBox {
        min: [0.0; 3],
        max: [BOX_SIZE; 3],
    };
    document.apply(add).expect("the box is added");
    document
}

/// Saves [`one_box`] as [`level`], with a textures folder of
/// [`TEXTURES`] beside it, each a small PNG of its own colour.
fn save_level() {
    let textures = folder().join("textures");
    std::fs::create_dir_all(&textures).expect("the folders are made");
    for (i, name) in TEXTURES.iter().enumerate() {
        let shade = u8::try_from(i).expect("few textures") * SHADE_STEP;
        let image = scene::Image {
            name: None,
            width: 2,
            height: 2,
            rgba: [shade, shade, shade, u8::MAX].repeat(4),
        };
        let png = image.to_png().expect("encoded");
        std::fs::write(textures.join(format!("{name}.png")), png).expect("written");
    }
    let (map, extras) = one_box().level().write();
    std::fs::write(level(), map).expect("the level is written");
    if let Some(extras) = extras {
        std::fs::write(brush::extras::extras_path(&level()), extras).expect("written");
    }
}

fn main() {
    let has_display = std::env::var_os("DISPLAY").is_some();
    let has_xdotool = Command::new("xdotool").arg("version").output().is_ok();
    if !(has_display && has_xdotool) {
        assert!(
            std::env::var_os(REQUIRE).is_none(),
            "{REQUIRE} is set, but there is no X display or no xdotool"
        );
        eprintln!("window test skipped: needs an X display and xdotool");
        return;
    }
    save_level();
    let mut probe = Probe::default();
    let mut editor = Editor::open_file(&level());
    editor.set_pane(TEXTURED_PANE, Pane::Textured);
    let result = run_watched(editor, Box::new(move |e| probe.watch(e)));
    let _ = std::fs::remove_dir_all(folder());
    result.expect("the editor runs");
    let seen = SEEN.lock().expect("not poisoned");
    let names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    assert_eq!(*seen, names, "every step arrived, in order");
    eprintln!("window test: {} steps passed", seen.len());
}
