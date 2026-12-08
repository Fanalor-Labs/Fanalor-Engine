//! The game's cursor in the editor: what the playing game asks for, the
//! game view handing it over while the person has clicked it in, and the
//! clicks over the game view that are the game's (`app/game_pointer.rs`).
//!
//! Unity's play mode: a game that locks the cursor has it once the Game
//! view is clicked, and Escape gives it back while the game keeps running.
//! The editor asks every frame the game view holds it, so a view that stops
//! asking — Escape, Pause, Stop, another view, the window losing the focus —
//! lets go at the end of that frame: a playing game can never keep the
//! editor's cursor.

use fanalor_render::glam::Vec2;

use super::UiFrame;

impl UiFrame<'_> {
    /// Whether the playing game wants the cursor — held, or hidden — this
    /// frame's request included: what the game view hands over on a click.
    pub fn game_wants_cursor(&self) -> bool {
        self.game_window.wants_cursor()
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

    /// The game view covers `area` — points, at `pixels_per_point` — while
    /// the game plays: until the next frame, a mouse button pressed or the
    /// wheel turned over it reaches the game's input, which egui would
    /// otherwise keep, as anything does while the game view holds the
    /// cursor. Asked every frame the game view plays; a frame that does not
    /// ask gives the game no button.
    pub fn give_game_pointer(&mut self, area: egui::Rect, pixels_per_point: f32) {
        let scale = if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
            pixels_per_point
        } else {
            1.0
        };
        let corner = |at: egui::Pos2| Vec2::new(at.x, at.y) * scale;
        self.game_pointer.give(corner(area.min), corner(area.max));
    }
}
