//! The cursor: held by a click so the mouse turns the camera, let go by
//! Escape. The window losing the focus lets it go too, and the engine
//! holds it again when it comes back (stage 151).

use fanalor_core::{CursorGrab, KeyCode, MouseButton, Tick};

/// Holds the cursor on a click and lets it go on Escape. A press a UI
/// control took — on the HUD or on a panel in the yard — holds nothing:
/// the cursor stays where the next click on it is aimed.
pub fn grab_cursor(tick: &mut Tick<'_>) {
    let on_ui = tick.ui.roots().any(|root| tick.ui.held_on(root).is_some());
    if tick.input.was_mouse_button_pressed(MouseButton::Left)
        && !on_ui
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
