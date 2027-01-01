//! The window test's steps, in order: what each sends with `xdotool`, and
//! how the editor shows that it arrived.

use std::path::PathBuf;

use brush::extras::brush_flags;
use edit::Adjustment;
use editor::{Editor, Flat, Mode, PANE_COUNT, Tab, Tool};

use super::{BOX_SIDE, BOX_SIDE_RIGHT, PANE, PANE_RIGHT, TAB, WINDOW};

/// The size the resize step changes the window to: small enough for CI's
/// 640×480 screen, so that the click after it lands inside the window.
const RESIZED: (u32, u32) = (600, 440);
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
/// The side of the box the selection steps pick, in units.
pub(super) const BOX_SIZE: f64 = 128.0;
/// How long `xdotool type` waits between keys, in milliseconds.
const TYPE_DELAY: &str = "20";
/// How long `xdotool key` waits between keys that each need a frame of
/// their own, such as Tab moving the focus, in milliseconds.
const KEY_DELAY: &str = "100";
/// How long a double click waits between its clicks, in milliseconds:
/// well inside egui's 0.3 s.
const CLICK_DELAY: &str = "80";
/// The texture offset the Face Attributes steps type.
const OFFSET: f64 = 8.0;

/// The level the file steps save and open again: a whole path, typed
/// into the dialog's name field.
pub(super) fn level() -> PathBuf {
    std::env::temp_dir().join(format!("editor-window-{}.map", std::process::id()))
}

/// `xdotool` arguments that type the level's path. `type` takes all the
/// arguments after it as text, so Enter is a step of its own.
fn type_level() -> String {
    format!("type --delay {TYPE_DELAY} {}", level().display())
}

/// One step: what to send, and how the editor shows that it arrived.
pub(super) struct Step {
    pub(super) name: &'static str,
    /// `xdotool` arguments.
    pub(super) send: fn() -> String,
    pub(super) arrived: fn(&Editor, &Before) -> bool,
}

/// What the editor showed when the step's input was sent.
pub(super) struct Before {
    /// The right edge of the top right pane, in points.
    pub(super) width: f32,
    /// The centre of the Top view.
    pub(super) top: [f64; 2],
    /// The camera's heading.
    pub(super) yaw: f64,
}

/// In order: each step starts from what the one before left.
pub(super) const STEPS: &[Step] = &[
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
        name: "M takes up the Move/Rotate tool",
        send: || "key m".to_owned(),
        arrived: |e, _| e.tool() == Some(Tool::MoveRotate),
    },
    Step {
        name: "a left drag moves the box",
        send: || drag(TOP_PANE, LEFT_BUTTON),
        arrived: |e, _| box_min_x(e) > 0.0,
    },
    Step {
        name: "Ctrl+Z moves it back",
        send: || "key ctrl+z".to_owned(),
        arrived: |e, _| box_min_x(e) == 0.0,
    },
    Step {
        name: "M puts the tool away",
        send: || "key m".to_owned(),
        arrived: |e, _| e.tool().is_none(),
    },
    // The box fills more than the Top pane since the window shrank:
    // zoom out, so that its sides are inside. The Top view is current
    // since the move's drag.
    Step {
        name: "number pad minus zooms the Top view out until the box fits",
        send: || "key KP_Subtract KP_Subtract KP_Subtract".to_owned(),
        arrived: |e, _| {
            let width = f64::from(e.pane_rects()[TOP_PANE].width());
            e.flat_view(Flat::Top).zoom * BOX_SIZE < width
        },
    },
    Step {
        name: "L takes up the Scale tool",
        send: || "key l".to_owned(),
        arrived: |e, _| e.tool() == Some(Tool::Scale),
    },
    Step {
        name: "a left drag on the box's right side widens it",
        send: || {
            format!(
                "mousemove --window {WINDOW} {BOX_SIDE}{TOP_PANE}}} mousedown {LEFT_BUTTON} \
                 sleep {PAUSE} mousemove --window {WINDOW} {BOX_SIDE_RIGHT}{TOP_PANE}}} \
                 sleep {PAUSE} mouseup {LEFT_BUTTON}"
            )
        },
        arrived: |e, _| box_max_x(e) > BOX_SIZE,
    },
    Step {
        name: "Ctrl+Z narrows it again",
        send: || "key ctrl+z".to_owned(),
        arrived: |e, _| box_max_x(e) == BOX_SIZE,
    },
    Step {
        name: "L puts the tool away",
        send: || "key l".to_owned(),
        arrived: |e, _| e.tool().is_none(),
    },
    Step {
        name: "Page Down switches to face adjustment",
        send: || "key Next".to_owned(),
        arrived: |e, _| e.document().settings().adjustment == Adjustment::Faces,
    },
    Step {
        name: "a double click in the 3D view opens Face Attributes",
        send: || double_click(VIEW_PANE),
        arrived: |e, _| e.is_asking() && e.document().selection().faces.len() == 1,
    },
    // The offset field has the focus: Ctrl+A selects its text.
    Step {
        name: "Ctrl+A, 8 and Enter set the face's offset",
        send: || format!("key --delay {KEY_DELAY} ctrl+a 8 Return"),
        arrived: |e, _| !e.is_asking() && offset(e) == OFFSET,
    },
    Step {
        name: "Page Down switches back to brush adjustment",
        send: || "key Next".to_owned(),
        arrived: |e, _| e.document().settings().adjustment == Adjustment::Brushes,
    },
    Step {
        name: "a double click in the Top view opens Brush Attributes",
        send: || double_click(TOP_PANE),
        arrived: |e, _| e.is_asking(),
    },
    // The name field has the focus; the second Tab reaches Clip.
    Step {
        name: "Tab, Tab, Space and Enter make the box a clip brush",
        send: || format!("key --delay {KEY_DELAY} Tab Tab space Return"),
        arrived: |e, _| !e.is_asking() && box_flags(e) == brush_flags::CLIP,
    },
    Step {
        name: "Ctrl+Z twice undoes the type and the offset",
        send: || format!("key --delay {KEY_DELAY} ctrl+z ctrl+z"),
        arrived: |e, _| box_flags(e) == brush_flags::SOLID && offset(e) == 0.0,
    },
    Step {
        name: "Ctrl+Y twice redoes them",
        send: || format!("key --delay {KEY_DELAY} ctrl+y ctrl+y"),
        arrived: |e, _| box_flags(e) == brush_flags::CLIP && offset(e) == OFFSET,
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
    Step {
        name: "the level opened keeps the type and the offset",
        send: || "sleep 0".to_owned(),
        arrived: |e, _| box_flags(e) == brush_flags::CLIP && offset(e) == OFFSET,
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

/// `xdotool` arguments that double-click the centre of `pane`.
fn double_click(pane: usize) -> String {
    format!(
        "mousemove --window {WINDOW} {PANE}{pane}}} click --repeat 2 --delay {CLICK_DELAY} \
         {LEFT_BUTTON}"
    )
}

/// The box's brush flags, or 0 without a box.
fn box_flags(editor: &Editor) -> u32 {
    let mut brushes = editor.document().content().brushes();
    brushes.next().map_or(0, |(_, b)| b.flags)
}

/// The largest texture offset X among the box's faces.
fn offset(editor: &Editor) -> f64 {
    let mut brushes = editor.document().content().brushes();
    brushes.next().map_or(f64::NAN, |(_, b)| {
        b.faces.iter().map(|f| f.map.shift[0]).fold(0.0, f64::max)
    })
}

/// The box's lower and upper corners, or NaN without a box.
fn box_bounds(editor: &Editor) -> ([f64; 3], [f64; 3]) {
    let mut brushes = editor.document().content().brushes();
    brushes
        .next()
        .and_then(|(_, b)| b.bounds())
        .unwrap_or(([f64::NAN; 3], [f64::NAN; 3]))
}

/// Where the box starts along X; it starts at 0.
fn box_min_x(editor: &Editor) -> f64 {
    box_bounds(editor).0[0]
}

/// Where the box ends along X; it ends at [`BOX_SIZE`].
fn box_max_x(editor: &Editor) -> f64 {
    box_bounds(editor).1[0]
}
