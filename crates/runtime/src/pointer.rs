//! Mouse look: hiding and capturing the pointer (requirement 9.2).
//!
//! Natively the pointer is captured as soon as the game asks. A browser
//! locks it only right after a click and may give it back at any time (on
//! Escape, or when the tab loses focus), so there the page's real lock
//! state is read each frame, and the lock is asked for in the frame of a
//! click.

use winit::window::Window;

use crate::app::Requests;

/// Whether the pointer is captured, and what the window saw since the
/// last frame.
#[derive(Debug, Default)]
pub(crate) struct Pointer {
    /// The pointer is captured now. In a browser: the page held the
    /// pointer lock when this frame began.
    looking: bool,
    /// A mouse button went down since the last frame.
    clicked: bool,
}

impl Pointer {
    /// A mouse button went down. Natively a game that wants mouse look gets
    /// the pointer back at once, after a capture failed or focus was lost.
    pub(crate) fn clicked(&mut self, window: &Window, requests: &Requests) {
        self.clicked = true;
        if !cfg!(target_arch = "wasm32") && requests.mouse_look && !self.looking {
            self.looking = capture(window, true);
        }
    }

    /// The window lost focus: the pointer is given back.
    pub(crate) fn release(&mut self, window: &Window) {
        if self.looking {
            self.looking = capture(window, false);
        }
    }

    /// Before the game's frame. Natively the capture follows the game's
    /// wish at once. In a browser this notices that the browser gave the
    /// pointer back, and turns mouse look off.
    pub(crate) fn before_frame(&mut self, window: &Window, requests: &mut Requests) {
        #[cfg(target_arch = "wasm32")]
        {
            let locked = crate::web::pointer_locked();
            if self.looking && !locked {
                requests.mouse_look = false;
            }
            self.looking = locked;
            if locked && !requests.mouse_look {
                self.looking = capture(window, false);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if requests.mouse_look != self.looking {
            self.looking = capture(window, requests.mouse_look);
        }
    }

    /// After the game's frame. In a browser, the lock is asked for when the
    /// game wants it and a click came in this frame, which the browser
    /// still counts as the click's answer. Natively, a pointer that is only
    /// confined is put back in the middle, away from the window's edges.
    pub(crate) fn after_frame(&mut self, window: &Window, requests: &Requests) {
        if cfg!(target_arch = "wasm32") {
            if requests.mouse_look && !self.looking && self.clicked {
                // The lock is granted later; the next frames read it.
                let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Locked);
            }
        } else if self.looking {
            let size = window.inner_size();
            let middle = winit::dpi::PhysicalPosition::new(size.width / 2, size.height / 2);
            let _ = window.set_cursor_position(middle);
        }
        self.clicked = false;
    }
}

/// Hides and captures the pointer, or gives it back. Returns whether it is
/// captured now. Locking keeps it still; where only confining works, the
/// frame loop puts it back in the middle.
fn capture(window: &Window, on: bool) -> bool {
    if on {
        let held = window
            .set_cursor_grab(winit::window::CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(winit::window::CursorGrabMode::Confined))
            .is_ok();
        window.set_cursor_visible(!held);
        held
    } else {
        let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
        window.set_cursor_visible(true);
        false
    }
}
