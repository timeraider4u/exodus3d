//! Opens the editor's real window and drives it with real input on
//! whatever X display there is (Xvfb in CI): keys, clicks and drags go
//! through winit and egui to the editor. Input comes from `xdotool`, through the
//! X test extension.
//!
//! A window needs the main thread, so this test has its own `main`
//! (`harness = false`). Without a display or `xdotool` it is skipped,
//! unless `RUNTIME_TESTS_REQUIRE_WINDOW` is set, as in CI.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use edit::Document;
use editor::{Editor, Flat, Mode, PANE_COUNT, Pane, Tab, run_watched};

/// `xdotool` finds the window by this part of its title.
const TITLE: &str = "exodus3d editor";
/// The size the resize step changes the window to: small enough for CI's
/// 640×480 screen, so that the click after it lands inside the window.
const RESIZED: (u32, u32) = (600, 440);
/// How long one step may wait for its input to arrive.
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
/// Set in CI: a missing display or `xdotool` fails instead of skipping.
const REQUIRE: &str = "RUNTIME_TESTS_REQUIRE_WINDOW";
/// Stands for the editor window's id in a step's `xdotool` arguments.
const WINDOW: &str = "{window}";
/// Stands for the centre of pane N, in pixels from the window's top left,
/// when followed by N and `}`.
const PANE: &str = "{pane ";
/// Stands for a point [`DRAG`] pixels right of a pane's centre, when
/// followed by the pane's number and `}`.
const PANE_RIGHT: &str = "{right of pane ";
/// Stands for the centre of the command panel's tab N, when followed by
/// N and `}`.
const TAB: &str = "{tab ";
/// How far the drag steps move the mouse, in pixels.
const DRAG: i32 = 60;
/// X's number for the left mouse button.
const LEFT_BUTTON: u8 = 1;
/// X's number for the right mouse button.
const RIGHT_BUTTON: u8 = 3;
/// How long a drag waits between its parts, in seconds.
const PAUSE: &str = "0.2";
/// The pane at the top left, a Top view in a new window.
const TOP_PANE: usize = 0;
/// The pane at the top right, a 3D view in a new window.
const VIEW_PANE: usize = 1;
/// The pane at the bottom left, a Texture View in this test: no step
/// uses it, so every frame draws a quick build into it.
const TEXTURED_PANE: usize = 2;
/// The side of the box the selection steps pick, in units.
const BOX_SIZE: f64 = 128.0;
/// How long `xdotool type` waits between keys, in milliseconds.
const TYPE_DELAY: &str = "20";

/// The level the file steps save and open again: a whole path, typed
/// into the dialog's name field.
fn level() -> PathBuf {
    std::env::temp_dir().join(format!("editor-window-{}.map", std::process::id()))
}

/// `xdotool` arguments that type the level's path. `type` takes all the
/// arguments after it as text, so Enter is a step of its own.
fn type_level() -> String {
    format!("type --delay {TYPE_DELAY} {}", level().display())
}

/// One step: what to send, and how the editor shows that it arrived.
struct Step {
    name: &'static str,
    /// `xdotool` arguments.
    send: fn() -> String,
    arrived: fn(&Editor, &Before) -> bool,
}

/// What the editor showed when the step's input was sent.
struct Before {
    /// The right edge of the top right pane, in points.
    width: f32,
    /// The centre of the Top view.
    top: [f64; 2],
    /// The camera's heading.
    yaw: f64,
}

/// In order: each step starts from what the one before left.
const STEPS: &[Step] = &[
    // Without a window manager, nothing else gives the window the focus.
    Step {
        name: "focus",
        send: || format!("windowfocus --sync {WINDOW}"),
        arrived: |_, _| true,
    },
    Step {
        name: "F6",
        send: || "key F6".to_owned(),
        arrived: |e, _| e.current() == 1,
    },
    Step {
        name: "Shift+F6",
        send: || "key shift+F6".to_owned(),
        arrived: |e, _| e.current() == 0,
    },
    // The window opens larger than a small screen: shrink it before
    // clicking, or the click may fall outside the screen.
    Step {
        name: "resize",
        send: || format!("windowsize --sync {WINDOW} {} {}", RESIZED.0, RESIZED.1),
        arrived: |e, before| (e.pane_rects()[1].max.x - before.width).abs() > 1.0,
    },
    Step {
        name: "click a pane",
        send: || {
            format!(
                "mousemove --window {WINDOW} {PANE}{}}} click {LEFT_BUTTON}",
                PANE_COUNT - 1
            )
        },
        arrived: |e, _| e.current() == PANE_COUNT - 1,
    },
    Step {
        name: "click a tab",
        send: || {
            format!(
                "mousemove --window {WINDOW} {TAB}{}}} click {LEFT_BUTTON}",
                Tab::Console.index()
            )
        },
        arrived: |e, _| e.tab() == Tab::Console,
    },
    Step {
        name: "A switches to Selection mode",
        send: || "key a".to_owned(),
        arrived: |e, _| e.mode() == Mode::Selection,
    },
    Step {
        name: "Ctrl+D deselects the box",
        send: || "key ctrl+d".to_owned(),
        arrived: |e, _| e.document().selection().is_empty(),
    },
    Step {
        name: "a click in the Top view selects the box",
        send: || format!("mousemove --window {WINDOW} {PANE}{TOP_PANE}}} click {LEFT_BUTTON}"),
        arrived: |e, _| e.document().selection().brushes.len() == 1,
    },
    Step {
        name: "Delete removes it",
        send: || "key Delete".to_owned(),
        arrived: |e, _| e.document().content().brushes().count() == 0,
    },
    Step {
        name: "Ctrl+Z brings it back",
        send: || "key ctrl+z".to_owned(),
        arrived: |e, _| e.document().content().brushes().count() == 1,
    },
    Step {
        name: "Ctrl+D deselects it again",
        send: || "key ctrl+d".to_owned(),
        arrived: |e, _| e.document().selection().is_empty(),
    },
    Step {
        name: "a click in the 3D view selects the box",
        send: || format!("mousemove --window {WINDOW} {PANE}{VIEW_PANE}}} click {LEFT_BUTTON}"),
        arrived: |e, _| e.document().selection().brushes.len() == 1,
    },
    Step {
        name: "C switches back to Camera mode",
        send: || "key c".to_owned(),
        arrived: |e, _| e.mode() == Mode::Camera,
    },
    // The pauses let each part of a drag arrive in a frame of its own, as
    // a hand would.
    Step {
        name: "left drag scrolls the Top view",
        send: || drag(TOP_PANE, LEFT_BUTTON),
        arrived: |e, before| {
            (e.flat_view(Flat::Top).centre[0] - before.top[0]).abs() > f64::EPSILON
        },
    },
    Step {
        name: "right drag turns the 3D view",
        send: || drag(VIEW_PANE, RIGHT_BUTTON),
        arrived: |e, before| (e.camera().yaw - before.yaw).abs() > f64::EPSILON,
    },
    Step {
        name: "Ctrl+S asks for a name",
        send: || "key ctrl+s".to_owned(),
        arrived: |e, _| e.is_asking(),
    },
    // The next step waits for this one's `xdotool` to finish typing.
    Step {
        name: "type the level's path",
        send: type_level,
        arrived: |_, _| true,
    },
    Step {
        name: "Enter saves the level",
        send: || "key Return".to_owned(),
        arrived: |e, _| e.path() == Some(level().as_path()) && !e.is_asking(),
    },
    Step {
        name: "Ctrl+N starts a new level",
        send: || "key ctrl+n".to_owned(),
        arrived: |e, _| e.path().is_none(),
    },
    Step {
        name: "Ctrl+O asks for a level",
        send: || "key ctrl+o".to_owned(),
        arrived: |e, _| e.is_asking(),
    },
    // The next step waits for this one's `xdotool` to finish typing.
    Step {
        name: "type the level's path",
        send: type_level,
        arrived: |_, _| true,
    },
    Step {
        name: "Enter opens the level",
        send: || "key Return".to_owned(),
        arrived: |e, _| e.path() == Some(level().as_path()) && !e.is_asking(),
    },
    // Built for the empty level, the new one and the one opened.
    Step {
        name: "the Texture View built each level",
        send: || "sleep 0".to_owned(),
        arrived: |e, _| e.builds() >= 3,
    },
];

/// `xdotool` arguments that drag from the centre of `pane` to the right
/// with X's mouse button `button`.
fn drag(pane: usize, button: u8) -> String {
    format!(
        "mousemove --window {WINDOW} {PANE}{pane}}} mousedown {button} sleep {PAUSE} \
         mousemove --window {WINDOW} {PANE_RIGHT}{pane}}} sleep {PAUSE} mouseup {button}"
    )
}

/// `text` with each pane and tab placeholder replaced by its point in
/// pixels.
fn place(text: &str, centres: &[(f32, f32)], tabs: &[(f32, f32)]) -> String {
    let mut out = text.to_owned();
    for (i, &(x, y)) in tabs.iter().enumerate() {
        let (x, y) = (x as i32, y as i32);
        out = out.replace(&format!("{TAB}{i}}}"), &format!("{x} {y}"));
    }
    for (i, &(x, y)) in centres.iter().enumerate() {
        let (x, y) = (x as i32, y as i32);
        out = out.replace(&format!("{PANE}{i}}}"), &format!("{x} {y}"));
        let right = x + DRAG;
        out = out.replace(&format!("{PANE_RIGHT}{i}}}"), &format!("{right} {y}"));
    }
    out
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
        let centres: Vec<(f32, f32)> = rects.iter().map(|r| (r.center().x, r.center().y)).collect();
        let tabs: Vec<(f32, f32)> = editor
            .tab_rects()
            .iter()
            .map(|r| (r.center().x, r.center().y))
            .collect();
        let send = place(&(step.send)(), &centres, &tabs);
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
    let mut probe = Probe::default();
    let mut editor = Editor::with_document(one_box());
    editor.set_pane(TEXTURED_PANE, Pane::Textured);
    let result = run_watched(editor, Box::new(move |e| probe.watch(e)));
    for path in [level(), brush::extras::extras_path(&level())] {
        let _ = std::fs::remove_file(path);
    }
    result.expect("the editor runs");
    let seen = SEEN.lock().expect("not poisoned");
    let names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    assert_eq!(*seen, names, "every step arrived, in order");
    eprintln!("window test: {} steps passed", seen.len());
}
