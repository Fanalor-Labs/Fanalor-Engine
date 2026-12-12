//! A window event into the game's input: whatever egui leaves, the mouse's
//! buttons and wheel over the editor's game view though egui takes them
//! (`game_pointer.rs`), and — while the editor gives the game a screen —
//! the cursor wherever it is, read on that screen (`game_screen.rs`). An
//! editor giving it none keeps the game's cursor on no point at all.
//!
//! egui keeps the cursor's moves while it holds the pointer (a button held
//! on the game view is one), so without this a game playing in the editor
//! lost the cursor as soon as a button went down, and read it in the
//! window's pixels the rest of the time.

use winit::event::WindowEvent;

use super::App;

impl App {
    /// Folds `event` into the game's input. `consumed`: egui took it.
    pub(super) fn feed_game_input(&mut self, event: &WindowEvent, consumed: bool) {
        if matches!(event, WindowEvent::Resized(_)) && self.game_pointer.area().is_some() {
            // The editor's window, not the game's screen: the view's size
            // reaches the input at the frame's start. Taken as the screen
            // here too, a resize would re-place every finger twice.
            return;
        }
        let cursor = matches!(
            event,
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. }
        );
        if cursor {
            // Where it was, on this frame's screen: a view that appeared,
            // moved or went since the last move is no movement.
            self.place_game_cursor();
        }
        self.game_pointer.track(event);
        let layer_at = self.layer_at_cursor();
        if cursor {
            if let Some(at) = self.game_pointer.screen_cursor(layer_at) {
                match at {
                    Some(at) => self.input.on_cursor_moved(at),
                    None => self.input.on_cursor_outside(),
                }
                return;
            }
            if self.ui.is_some() {
                // An editor giving the game no screen: its cursor is on
                // none, not on the editor's window.
                return;
            }
        }
        // Over the editor's game view, a playing game's buttons and wheel
        // are its own as well as egui's — unless egui draws something over
        // the view there, which its topmost layer under the cursor says.
        let games = consumed
            && self.game_pointer.is_games(
                event,
                self.game_window.cursor_captured(),
                &self.input,
                layer_at,
            );
        if !consumed || games {
            self.input.process_window_event(event);
        }
    }

    /// egui's topmost layer under the cursor, while there is a game view
    /// to be over; with no egui at all, nothing is drawn above the view.
    pub(super) fn layer_at_cursor(&self) -> Option<egui::LayerId> {
        let at = self.game_pointer.cursor_in_points()?;
        match self.egui.as_ref() {
            Some(egui) => egui.context().layer_id_at(at),
            None => self.game_pointer.area().map(|area| area.layer()),
        }
    }
}

#[cfg(test)]
mod tests;
