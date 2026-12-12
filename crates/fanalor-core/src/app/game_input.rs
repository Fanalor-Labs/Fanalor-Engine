//! A window event into the game's input: whatever egui leaves, the mouse's
//! buttons and wheel over the editor's game view though egui takes them
//! (`game_pointer.rs`), and — while the editor gives the game a screen —
//! the cursor wherever it is, read on that screen (`game_screen.rs`).
//!
//! egui keeps the cursor's moves while it holds the pointer (a button held
//! on the game view is one), so without this a game playing in the editor
//! lost the cursor as soon as a button went down, and read it in the
//! window's pixels the rest of the time.

use winit::event::WindowEvent;

use super::App;
use crate::input::CURSOR_OUTSIDE;

impl App {
    /// Folds `event` into the game's input. `consumed`: egui took it.
    pub(super) fn feed_game_input(&mut self, event: &WindowEvent, consumed: bool) {
        self.game_pointer.track(event);
        let layer_at = self.layer_at_cursor();
        if matches!(
            event,
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. }
        ) {
            if let Some(at) = self.game_pointer.screen_cursor(layer_at) {
                match at {
                    Some(at) => self.input.on_cursor_moved(at),
                    None => self.input.on_cursor_outside(),
                }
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

    /// The game's screen for this frame, before anything reads the input:
    /// the editor's game view while it plays, else the window, else a
    /// headless run's. On the game view the cursor is placed where it is
    /// now, without counting it as movement: Play started, or the view
    /// moved, under a still cursor.
    pub(super) fn set_game_screen(&mut self) {
        if let Some(area) = self.game_pointer.area() {
            self.input.set_screen(area.size());
            let layer_at = self.layer_at_cursor();
            match self.game_pointer.screen_cursor(layer_at).flatten() {
                Some(at) if at != self.input.cursor_position() => self.input.place_cursor(at),
                Some(_) => {}
                None if self.input.cursor_position() != CURSOR_OUTSIDE => {
                    self.input.on_cursor_outside();
                }
                None => {}
            }
        } else if let Some(window) = self.window.as_ref() {
            let size = window.inner_size();
            self.input.set_screen(fanalor_render::glam::Vec2::new(
                size.width as f32,
                size.height as f32,
            ));
        } else if let Some(screen) = self.headless_screen {
            self.input.set_screen(screen);
        }
    }

    /// egui's topmost layer under the cursor, while there is a game view
    /// to be over; with no egui at all, nothing is drawn above the view.
    fn layer_at_cursor(&self) -> Option<egui::LayerId> {
        let at = self.game_pointer.cursor_in_points()?;
        match self.egui.as_ref() {
            Some(egui) => egui.context().layer_id_at(at),
            None => self.game_pointer.area().map(|area| area.layer()),
        }
    }
}

#[cfg(test)]
mod tests;
