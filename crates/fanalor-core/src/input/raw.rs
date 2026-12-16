//! The raw reads: a key, a button, the cursor and the wheel, as the frame
//! left them — what an editor shortcut reads rather than an action.

use std::collections::HashSet;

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

    /// The buttons that went down this frame, `Other` ones included, in a
    /// fixed order (`in_order`).
    pub(crate) fn mouse_buttons_pressed(&self) -> Vec<MouseButton> {
        in_order(&self.buttons_pressed)
    }

    /// The buttons that went up this frame, as
    /// [`mouse_buttons_pressed`](Self::mouse_buttons_pressed) lists them.
    pub(crate) fn mouse_buttons_released(&self) -> Vec<MouseButton> {
        in_order(&self.buttons_released)
    }

    /// Cursor position in physical pixels, origin at the top-left of the
    /// game's screen ([`screen`](Self::screen)): the window, or in the
    /// editor the game view while it plays — where, off the view or with
    /// no game view shown, it reads [`CURSOR_OUTSIDE`](super::CURSOR_OUTSIDE).
    pub fn cursor_position(&self) -> Vec2 {
        self.cursor
    }

    /// The cursor, in [`cursor_position`](Self::cursor_position)'s pixels,
    /// while it is on a point of the game's screen: seen since it last
    /// left it, and inside it. `None` before the mouse is first seen, off
    /// the screen, and on a screen of no size — so a server, or a phone
    /// that has had no mouse, has no cursor to point with.
    pub(crate) fn cursor_on_screen(&self) -> Option<Vec2> {
        let at = self.cursor;
        let inside = at.cmpge(Vec2::ZERO).all() && at.cmplt(self.screen).all();
        (self.last_cursor.is_some() && inside).then_some(at)
    }

    /// Whether the window does not have the focus: the mouse points at
    /// nothing then.
    pub(crate) fn is_unfocused(&self) -> bool {
        self.unfocused
    }

    /// Whether the focus went this frame: the buttons it let go of were
    /// taken away, not released, and click nothing.
    pub(crate) fn lost_focus(&self) -> bool {
        self.focus_lost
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

/// `buttons` in a fixed order, so a frame's events do not follow a hash:
/// left, right, middle, back, forward, then the others by number.
fn in_order(buttons: &HashSet<MouseButton>) -> Vec<MouseButton> {
    let mut list: Vec<MouseButton> = buttons.iter().copied().collect();
    list.sort_by_key(|&button| button_order(button));
    list
}

/// Where `button` comes in [`in_order`].
fn button_order(button: MouseButton) -> u32 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::Back => 3,
        MouseButton::Forward => 4,
        MouseButton::Other(number) => 5 + u32::from(number),
    }
}
