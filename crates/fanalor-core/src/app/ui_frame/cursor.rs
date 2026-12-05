//! The game's cursor in the editor: what the playing game asks for, and the
//! game view handing it over while the person has clicked it in.
//!
//! Unity's play mode: a game that locks the cursor has it once the Game
//! view is clicked, and Escape gives it back while the game keeps running.
//! The editor asks every frame the game view holds it, so a view that stops
//! asking — Escape, Pause, Stop, another view, the window losing the focus —
//! lets go at the end of that frame: a playing game can never keep the
//! editor's cursor.

use super::UiFrame;
use crate::window::CursorGrab;

impl UiFrame<'_> {
    /// Whether the playing game wants the cursor — held, or hidden — this
    /// frame's request included: what the game view hands over on a click.
    pub fn game_wants_cursor(&self) -> bool {
        self.game_window.cursor_grab_wanted() != CursorGrab::None
            || !self.game_window.cursor_visible_wanted()
    }

    /// Whether the playing game wants the cursor shown, this frame's request
    /// included: while the game view holds it, a hidden one is the game
    /// view's to hide.
    pub fn game_cursor_visible(&self) -> bool {
        self.game_window.cursor_visible_wanted()
    }

    /// Hands the cursor to the game for this frame: held as it asks from the
    /// end of the frame, and the mouse's raw motion the game's. Asked every
    /// frame the game view holds it; the first frame it is not, the cursor
    /// is let go of. Hiding it is the caller's, through egui's cursor icon.
    pub fn capture_game_cursor(&mut self) {
        self.game_window.capture_cursor();
    }

    /// How the window holds the cursor now.
    pub fn cursor_grab(&self) -> CursorGrab {
        self.game_window.cursor_grab()
    }
}
