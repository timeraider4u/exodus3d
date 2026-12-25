//! Keyboard and mouse state (requirement 9.2).

use std::collections::HashSet;

use scene::glam::Vec2;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// The keyboard and mouse as the game sees them in one frame.
///
/// Keys are physical keys, named by their place on a US keyboard
/// ([`KeyCode::KeyW`] is the key left of E on any layout), so movement keys
/// stay in place on other layouts. What "pressed", "released", mouse
/// motion and the wheel count depends on where the game reads them: see
/// [`App::input`](crate::App::input).
#[derive(Debug, Default, Clone)]
pub struct Input {
    keys_down: HashSet<KeyCode>,
    keys_pressed: HashSet<KeyCode>,
    keys_released: HashSet<KeyCode>,
    buttons_down: HashSet<MouseButton>,
    buttons_pressed: HashSet<MouseButton>,
    buttons_released: HashSet<MouseButton>,
    cursor: Option<Vec2>,
    mouse_motion: Vec2,
    wheel: f32,
    interacted: bool,
}

impl Input {
    /// Whether the key is held down.
    pub fn key_down(&self, key: KeyCode) -> bool {
        self.keys_down.contains(&key)
    }

    /// Whether the key went down in this frame. Key repeat does not count.
    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.keys_pressed.contains(&key)
    }

    /// Whether the key came up in this frame.
    pub fn key_released(&self, key: KeyCode) -> bool {
        self.keys_released.contains(&key)
    }

    /// Every key held down, in no particular order.
    pub fn keys_down(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys_down.iter().copied()
    }

    /// Whether the mouse button is held down.
    pub fn button_down(&self, button: MouseButton) -> bool {
        self.buttons_down.contains(&button)
    }

    /// Whether the mouse button went down in this frame.
    pub fn button_pressed(&self, button: MouseButton) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// Whether the mouse button came up in this frame.
    pub fn button_released(&self, button: MouseButton) -> bool {
        self.buttons_released.contains(&button)
    }

    /// The pointer in window pixels from the top left, or `None` while it
    /// is outside the window.
    pub fn cursor(&self) -> Option<Vec2> {
        self.cursor
    }

    /// How far the mouse moved in this frame, in device units (about one
    /// per pixel), right and down positive. It keeps counting while mouse
    /// look holds the pointer still, so it is what mouse look reads.
    pub fn mouse_motion(&self) -> Vec2 {
        self.mouse_motion
    }

    /// Wheel movement in this frame, in lines; positive is away from the
    /// player.
    pub fn wheel(&self) -> f32 {
        self.wheel
    }

    /// Whether the player has pressed a key or a mouse button since the
    /// program started. Browsers allow sound only after that, so a game
    /// opens its audio once this is true.
    pub fn interacted(&self) -> bool {
        self.interacted
    }

    pub(crate) fn key(&mut self, key: KeyCode, down: bool, repeat: bool) {
        if down {
            self.interacted = true;
            if !repeat && self.keys_down.insert(key) {
                self.keys_pressed.insert(key);
            }
        } else if self.keys_down.remove(&key) {
            self.keys_released.insert(key);
        }
    }

    pub(crate) fn button(&mut self, button: MouseButton, down: bool) {
        if down {
            self.interacted = true;
            if self.buttons_down.insert(button) {
                self.buttons_pressed.insert(button);
            }
        } else if self.buttons_down.remove(&button) {
            self.buttons_released.insert(button);
        }
    }

    pub(crate) fn cursor_moved(&mut self, at: Option<Vec2>) {
        self.cursor = at;
    }

    pub(crate) fn motion(&mut self, delta: Vec2) {
        self.mouse_motion += delta;
    }

    pub(crate) fn scroll(&mut self, lines: f32) {
        self.wheel += lines;
    }

    /// The window lost focus: nothing is held any more, and what was held
    /// counts as released.
    pub(crate) fn release_all(&mut self) {
        self.keys_released.extend(self.keys_down.drain());
        self.buttons_released.extend(self.buttons_down.drain());
    }

    /// Clears what lasts only one frame.
    pub(crate) fn end_frame(&mut self) {
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.buttons_pressed.clear();
        self.buttons_released.clear();
        self.mouse_motion = Vec2::ZERO;
        self.wheel = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_down_pressed_and_released() {
        let mut input = Input::default();
        assert!(!input.interacted());
        input.key(KeyCode::KeyW, true, false);
        assert!(input.key_down(KeyCode::KeyW) && input.key_pressed(KeyCode::KeyW));
        assert!(input.interacted());
        input.end_frame();
        assert!(input.key_down(KeyCode::KeyW) && !input.key_pressed(KeyCode::KeyW));

        // Repeats and a second "down" do not press again.
        input.key(KeyCode::KeyW, true, true);
        input.key(KeyCode::KeyW, true, false);
        assert!(!input.key_pressed(KeyCode::KeyW));
        assert_eq!(input.keys_down().collect::<Vec<_>>(), vec![KeyCode::KeyW]);

        input.key(KeyCode::KeyW, false, false);
        assert!(!input.key_down(KeyCode::KeyW) && input.key_released(KeyCode::KeyW));
        input.end_frame();
        assert!(!input.key_released(KeyCode::KeyW));
        // Releasing a key that was not down is nothing.
        input.key(KeyCode::KeyQ, false, false);
        assert!(!input.key_released(KeyCode::KeyQ));
    }

    #[test]
    fn a_tap_within_one_frame_is_pressed_and_released() {
        let mut input = Input::default();
        input.key(KeyCode::Space, true, false);
        input.key(KeyCode::Space, false, false);
        assert!(input.key_pressed(KeyCode::Space) && input.key_released(KeyCode::Space));
        assert!(!input.key_down(KeyCode::Space));
    }

    #[test]
    fn mouse_buttons_motion_wheel_and_cursor() {
        let mut input = Input::default();
        input.button(MouseButton::Left, true);
        input.button(MouseButton::Left, true);
        assert!(input.button_down(MouseButton::Left) && input.button_pressed(MouseButton::Left));
        assert!(input.interacted());
        input.motion(Vec2::new(3.0, -1.0));
        input.motion(Vec2::new(2.0, 4.0));
        input.scroll(1.5);
        input.cursor_moved(Some(Vec2::new(10.0, 20.0)));
        assert_eq!(input.mouse_motion(), Vec2::new(5.0, 3.0));
        assert_eq!(input.wheel(), 1.5);
        assert_eq!(input.cursor(), Some(Vec2::new(10.0, 20.0)));

        input.end_frame();
        assert_eq!(input.mouse_motion(), Vec2::ZERO);
        assert_eq!(input.wheel(), 0.0);
        assert!(!input.button_pressed(MouseButton::Left));
        input.button(MouseButton::Left, false);
        input.button(MouseButton::Right, false);
        assert!(input.button_released(MouseButton::Left));
        assert!(!input.button_released(MouseButton::Right));
        input.cursor_moved(None);
        assert_eq!(input.cursor(), None);
    }

    #[test]
    fn losing_focus_releases_everything() {
        let mut input = Input::default();
        input.key(KeyCode::KeyA, true, false);
        input.button(MouseButton::Right, true);
        input.end_frame();
        input.release_all();
        assert!(!input.key_down(KeyCode::KeyA) && input.key_released(KeyCode::KeyA));
        assert!(!input.button_down(MouseButton::Right));
        assert!(input.button_released(MouseButton::Right));
    }
}
