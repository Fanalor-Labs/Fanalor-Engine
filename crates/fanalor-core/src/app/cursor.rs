//! The loop's side of the game's cursor and the mouse's raw motion: the
//! window's focus handed to the cursor as it changes, and the motion handed
//! to the game's input — in the editor only while the game view holds the
//! cursor, so moving the mouse over the editor never turns a playing game's
//! camera.

use winit::event::DeviceEvent;

use super::window_seam::WinitWindow;
use super::App;

impl App {
    /// The window gained or lost the focus: a held cursor is let go of at
    /// once, and asked for again on the way back.
    pub(super) fn on_window_focus(&mut self, focused: bool) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let mut seam = WinitWindow {
            window: &window,
            renderer: self.renderer.as_mut(),
        };
        self.game_window
            .on_focus(focused, self.ui.is_some(), &mut seam);
    }

    /// [`on_window_focus`](Self::on_window_focus) through any window.
    #[cfg(test)]
    pub(super) fn focus_cursor(
        &mut self,
        focused: bool,
        seam: &mut dyn crate::window::seam::WindowSeam,
    ) {
        self.game_window.on_focus(focused, self.ui.is_some(), seam);
    }

    /// A device's event: the mouse's raw motion, into the game's input —
    /// always in a game's own window, in the editor only while the game view
    /// holds the cursor.
    pub(super) fn on_device_event(&mut self, event: &DeviceEvent) {
        if self.ui.is_some() && !self.game_window.cursor_captured() {
            return;
        }
        self.input.process_device_event(event);
    }
}

#[cfg(test)]
mod tests;
