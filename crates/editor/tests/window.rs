//! Opens the editor's real window and drives it with real input on
//! whatever X display there is (Xvfb in CI): keys and clicks go through
//! winit and egui to the editor. Input comes from `xdotool`, through the
//! X test extension.
//!
//! A window needs the main thread, so this test has its own `main`
//! (`harness = false`). Without a display or `xdotool` it is skipped,
//! unless `RUNTIME_TESTS_REQUIRE_WINDOW` is set, as in CI.

use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use editor::{Editor, PANE_COUNT, run_watched};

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
/// Stands for the centre of the last pane, in pixels from the window's
/// top left.
const LAST_PANE: &str = "{last pane}";
/// X's number for the left mouse button.
const LEFT_BUTTON: u8 = 1;

/// One step: what to send, and how the editor shows that it arrived.
struct Step {
    name: &'static str,
    /// `xdotool` arguments.
    send: fn() -> String,
    arrived: fn(&Editor, &Before) -> bool,
}

/// What the editor showed when the step's input was sent: the right
/// edge of the top right pane, in points.
struct Before {
    width: f32,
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
        send: || format!("mousemove --window {WINDOW} {LAST_PANE} click {LEFT_BUTTON}"),
        arrived: |e, _| e.current() == PANE_COUNT - 1,
    },
];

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
    sent: Option<(Instant, f32)>,
    window: Option<String>,
}

impl Probe {
    /// Watches one frame; `false` once every step has arrived.
    fn watch(&mut self, editor: &Editor) -> bool {
        let Some(step) = STEPS.get(self.step) else {
            return false;
        };
        let Some((sent, width)) = self.sent else {
            self.send(step, editor);
            return true;
        };
        if (step.arrived)(editor, &Before { width }) {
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
        let centre = rects[PANE_COUNT - 1].center();
        let pane = format!("{} {}", centre.x as i32, centre.y as i32);
        let send = (step.send)().replace(LAST_PANE, &pane);
        let args: Vec<&str> = send
            .split_whitespace()
            .map(|a| if a == WINDOW { window.as_str() } else { a })
            .collect();
        xdotool(&args);
        self.sent = Some((Instant::now(), rects[1].max.x));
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
    let mut probe = Probe::default();
    run_watched(Editor::new(), Box::new(move |e| probe.watch(e))).expect("the editor runs");
    let seen = SEEN.lock().expect("not poisoned");
    let names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    assert_eq!(*seen, names, "every step arrived, in order");
    eprintln!("window test: {} steps passed", seen.len());
}
