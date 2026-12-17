//! The cursor: held by a click so the mouse turns the camera, let go by
//! Escape. The window losing the focus lets it go too, and the engine
//! holds it again when it comes back (stage 151).

use fanalor_core::{CursorGrab, KeyCode, MouseButton, Tick};

/// Holds the cursor on a click and lets it go on Escape. A press the UI
/// took — on a control of the HUD or of a panel in the yard, or one that
/// closed a list or ended typing — holds nothing: the cursor stays where
/// the next click is aimed.
pub fn grab_cursor(tick: &mut Tick<'_>) {
    if tick.input.was_mouse_button_pressed(MouseButton::Left)
        && !tick.ui.took_press()
        && tick.window.cursor_grab() == CursorGrab::None
    {
        tick.window.set_cursor_grab(CursorGrab::Locked);
        tick.window.set_cursor_visible(false);
    }
    if tick.input.was_key_pressed(KeyCode::Escape) {
        tick.window.set_cursor_grab(CursorGrab::None);
        tick.window.set_cursor_visible(true);
    }
}
