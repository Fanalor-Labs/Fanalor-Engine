//! The game's cursor in the editor: what the playing game asks for, the
//! game view handing it over while the person has clicked it in, and the
//! game view given as the game's screen, where the cursor and the clicks
//! are the game's (`app/game_screen.rs`, `app/game_pointer.rs`).
//!
//! Unity's play mode: a game that locks the cursor has it once the Game
//! view is clicked, and Escape gives it back while the game keeps running.
//! The editor asks every frame the game view holds it, so a view that stops
//! asking — Escape, Pause, Stop, another view, the window losing the focus —
//! lets go at the end of that frame: a playing game can never keep the
//! editor's cursor.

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

    /// The game view covers `area` — points, at `pixels_per_point` — drawn
    /// on egui's `layer`, while the game plays: through the next frame's
    /// events and update it is the game's screen, as the window is
    /// standalone. The game reads its
    /// size, `area` at `pixels_per_point`, as the screen, and the cursor in
    /// its pixels — also while egui holds the pointer, and on no point of it
    /// off the view ([`CURSOR_OUTSIDE`](crate::CURSOR_OUTSIDE)); its HUD's
    /// controls run, laid out on it. A mouse button pressed or the wheel
    /// turned over it reaches the game's input, which egui would otherwise
    /// keep, as anything does while the game view holds the cursor. Not
    /// where egui draws anything above `layer` — a menu, a popup, a window:
    /// the pointer there is egui's alone. Asked every frame the game view
    /// plays; a frame that does not ask, or draws no UI, gives the game no
    /// screen: its cursor is on no point and its controls sit the frame out.
    pub fn give_game_screen(
        &mut self,
        area: egui::Rect,
        layer: egui::LayerId,
        pixels_per_point: f32,
    ) {
        self.game_pointer.give(area, layer, pixels_per_point);
    }
}
