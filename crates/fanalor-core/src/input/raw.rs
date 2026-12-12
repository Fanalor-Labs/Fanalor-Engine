//! The raw reads: a key, a button, the cursor and the wheel, as the frame
//! left them — what an editor shortcut reads rather than an action.

use fanalor_render::glam::Vec2;
use winit::keyboard::KeyCode;

use super::{Input, MouseButton};

impl Input {
    /// Whether `code` is held.
    pub fn is_key_down(&self, code: KeyCode) -> bool {
        self.keys_held.contains(&code)
    }

    /// Whether `code` went down this frame; key repeat does not count.
    pub fn was_key_pressed(&self, code: KeyCode) -> bool {
        self.keys_pressed.contains(&code)
    }

    /// Whether `code` went up this frame.
    pub fn was_key_released(&self, code: KeyCode) -> bool {
        self.keys_released.contains(&code)
    }

    /// Whether `button` is held.
    pub fn is_mouse_button_down(&self, button: MouseButton) -> bool {
        self.buttons_held.contains(&button)
    }

    /// Whether `button` went down this frame.
    pub fn was_mouse_button_pressed(&self, button: MouseButton) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// Whether `button` went up this frame.
    pub fn was_mouse_button_released(&self, button: MouseButton) -> bool {
        self.buttons_released.contains(&button)
    }

    /// Cursor position in physical pixels, origin at the top-left of the
    /// game's screen ([`screen`](Self::screen)): the window, or in the
    /// editor the game view while it plays — where, off the view or with
    /// no game view shown, it reads [`CURSOR_OUTSIDE`](super::CURSOR_OUTSIDE).
    pub fn cursor_position(&self) -> Vec2 {
        self.cursor
    }

    /// Cursor movement accumulated since the last [`Input::end_frame`].
    pub fn mouse_delta(&self) -> Vec2 {
        self.mouse_delta
    }

    /// Scroll accumulated since the last [`Input::end_frame`], in lines.
    pub fn scroll_delta(&self) -> f32 {
        self.scroll_delta
    }

    /// `+1` while `positive` is held, `-1` while `negative` is held, `0` when
    /// neither or both are. Saves every caller writing the same branch.
    pub fn axis(&self, negative: KeyCode, positive: KeyCode) -> f32 {
        f32::from(self.is_key_down(positive)) - f32::from(self.is_key_down(negative))
    }

    /// Whether a key other than Escape, a mouse button or a finger went
    /// down this frame: the gesture a browser asks for before it locks the
    /// pointer. Escape is not one — the HTML spec leaves it out of the
    /// events that activate a page, and it is the key a browser lets go of
    /// the lock on, which must not ask for it again.
    pub fn saw_gesture(&self) -> bool {
        self.keys_pressed.iter().any(|key| *key != KeyCode::Escape)
            || !self.buttons_pressed.is_empty()
            || self.touches().iter().any(|touch| touch.began)
    }
}
