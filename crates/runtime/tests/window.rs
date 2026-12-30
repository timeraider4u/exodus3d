//! Opens a real window and drives it with real input: the window, the
//! game loop, input events and mouse look, on whatever X display there is
//! (Xvfb in CI). Input comes from `xdotool`, through the X test extension.
//!
//! A window needs the main thread, so this test has its own `main`
//! (`harness = false`). Without a display or `xdotool` it is skipped,
//! unless `RUNTIME_TESTS_REQUIRE_WINDOW` is set, as in CI.

use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use runtime::glam::Vec2;
use runtime::{App, Config, Game, KeyCode, MouseButton, run};

/// The window title. `xdotool` finds the window by it, as a pattern that
/// also matches the title the game sets.
const TITLE: &str = "exodus3d window test";
/// The title the game sets while it runs.
const NEW_TITLE: &str = "exodus3d window test, running";
/// A small window: the size does not matter here.
const SIZE: (u32, u32) = (160, 120);
/// The size the resize step changes the window to.
const RESIZED: (u32, u32) = (200, 150);
/// How long one step may wait for its input to arrive.
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
/// Set in CI: a missing display or `xdotool` fails instead of skipping.
const REQUIRE: &str = "RUNTIME_TESTS_REQUIRE_WINDOW";
/// Stands for the game window's id in a step's `xdotool` arguments.
const WINDOW: &str = "{window}";
/// Stands for the root window's id.
const ROOT: &str = "{root}";
/// Where the cursor is put in the window, in pixels from its top left.
const CURSOR: Vec2 = Vec2::new(40.0, 30.0);
/// How far, in pixels, the cursor the game reports may be from [`CURSOR`].
const CURSOR_TOLERANCE: f32 = 1.0;
/// A point on the screen, in pixels, outside the resized window.
const OUTSIDE: (u32, u32) = (400, 400);
/// How far one mouse-look move goes, in pixels.
const LOOK_MOVE: (i32, i32) = (25, 25);
/// X's number for the left mouse button.
const LEFT_BUTTON: u8 = 1;
/// X's number for one notch of the wheel up.
const WHEEL_UP: u8 = 4;

/// One step: what to send, and how the game sees that it arrived.
struct Step {
    name: &'static str,
    /// Mouse look on during this step.
    look: bool,
    /// `xdotool` arguments.
    send: fn() -> String,
    /// Whether the game shows the step's effect.
    arrived: fn(&App) -> bool,
}

/// The cursor is where the cursor step put it.
fn at_inside(app: &App) -> bool {
    app.input()
        .cursor()
        .is_some_and(|c| c.distance(CURSOR) < CURSOR_TOLERANCE)
}

/// In order: each step starts from what the one before left.
const STEPS: &[Step] = &[
    // Without a window manager, nothing else gives the window the focus.
    Step {
        name: "focus",
        look: false,
        send: || format!("windowfocus --sync {WINDOW}"),
        arrived: |_| true,
    },
    Step {
        name: "resize",
        look: false,
        send: || format!("windowsize --sync {WINDOW} {} {}", RESIZED.0, RESIZED.1),
        arrived: |a| a.size() == RESIZED,
    },
    Step {
        name: "cursor",
        look: false,
        send: || format!("mousemove --window {WINDOW} {} {}", CURSOR.x, CURSOR.y),
        arrived: at_inside,
    },
    Step {
        name: "button down",
        look: false,
        send: || format!("mousedown {LEFT_BUTTON}"),
        arrived: |a| a.input().button_down(MouseButton::Left),
    },
    Step {
        name: "button up",
        look: false,
        send: || format!("mouseup {LEFT_BUTTON}"),
        arrived: |a| !a.input().button_down(MouseButton::Left),
    },
    Step {
        name: "key down",
        look: false,
        send: || "keydown a".to_owned(),
        arrived: |a| a.input().key_down(KeyCode::KeyA),
    },
    Step {
        name: "key up",
        look: false,
        send: || "keyup a".to_owned(),
        arrived: |a| !a.input().key_down(KeyCode::KeyA),
    },
    Step {
        name: "wheel",
        look: false,
        send: || format!("click {WHEEL_UP}"),
        arrived: |a| a.input().wheel() > 0.0,
    },
    Step {
        name: "cursor left",
        look: false,
        send: || format!("mousemove {} {}", OUTSIDE.0, OUTSIDE.1),
        arrived: |a| a.input().cursor().is_none(),
    },
    Step {
        name: "look",
        look: true,
        send: || format!("mousemove_relative -- {} {}", LOOK_MOVE.0, LOOK_MOVE.1),
        arrived: |a| a.input().mouse_motion() != Vec2::ZERO,
    },
    Step {
        name: "held key",
        look: true,
        send: || "keydown b".to_owned(),
        arrived: |a| a.input().key_down(KeyCode::KeyB),
    },
    // The focus goes to the root window: whatever was held is let go.
    Step {
        name: "focus lost",
        look: true,
        send: || format!("windowfocus {ROOT}"),
        arrived: |a| !a.input().key_down(KeyCode::KeyB),
    },
    Step {
        name: "key up again",
        look: true,
        send: || "keyup b".to_owned(),
        arrived: |a| !a.input().key_down(KeyCode::KeyB),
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

/// What the game saw, read after the loop has ended.
static SEEN: Mutex<Vec<&str>> = Mutex::new(Vec::new());

#[derive(Default)]
struct Probe {
    /// The step under way, and when its input was sent.
    step: usize,
    sent: Option<Instant>,
    /// The game window's and the root window's ids.
    ids: Option<(String, String)>,
}

impl Probe {
    fn send(&mut self, step: &Step) {
        let (window, root) = self.ids.get_or_insert_with(|| {
            (
                xdotool(&["search", "--name", TITLE]),
                xdotool(&["search", "--maxdepth", "0", "--name", ""]),
            )
        });
        let send = (step.send)();
        let args: Vec<&str> = send
            .split_whitespace()
            .map(|a| match a {
                WINDOW => window.as_str(),
                ROOT => root.as_str(),
                a => a,
            })
            .collect();
        xdotool(&args);
        self.sent = Some(Instant::now());
    }
}

impl Game for Probe {
    fn init(&mut self, app: &mut App) {
        app.set_title(NEW_TITLE);
    }

    fn draw(&mut self, app: &mut App) {
        let Some(step) = STEPS.get(self.step) else {
            eprintln!("window test: drawn with {:?}", app.backend());
            app.exit();
            return;
        };
        if app.mouse_look() != step.look {
            app.set_mouse_look(step.look);
            return;
        }
        match self.sent {
            None => self.send(step),
            Some(_) if (step.arrived)(app) => {
                SEEN.lock().unwrap().push(step.name);
                self.step += 1;
                self.sent = None;
            }
            Some(at) => assert!(
                at.elapsed() < STEP_TIMEOUT,
                "step {:?}: no input arrived",
                step.name
            ),
        }
    }
}

fn main() {
    let display = std::env::var_os("DISPLAY").is_some();
    let tool = Command::new("xdotool").arg("version").output().is_ok();
    if !(display && tool) {
        assert!(
            std::env::var_os(REQUIRE).is_none(),
            "{REQUIRE} is set, but display: {display}, xdotool: {tool}"
        );
        eprintln!("window test skipped: display: {display}, xdotool: {tool}");
        return;
    }
    let config = Config {
        title: TITLE.to_owned(),
        size: SIZE,
        ..Config::default()
    };
    run(config, Probe::default()).expect("the window runs and exits");
    let seen = SEEN.lock().unwrap();
    assert_eq!(*seen, STEPS.iter().map(|s| s.name).collect::<Vec<_>>());
    eprintln!("window test: {} steps of input arrived", seen.len());
}
