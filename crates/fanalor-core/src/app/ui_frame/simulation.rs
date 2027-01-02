//! What a panel steers of the simulation: the run switch, the game's code,
//! single steps and a reset.

use super::UiFrame;

impl UiFrame<'_> {
    /// Whether each frame runs the physics steps it owes.
    pub fn simulating(&self) -> bool {
        self.simulation.is_running()
    }

    /// Turns per-frame stepping on or off, from the next frame onwards.
    ///
    /// One frame of latency by construction: `App::update` runs before this
    /// callback, so a switch thrown here first applies on the next frame. At
    /// 60 Hz nobody can see it, and the alternative — the UI reaching back into
    /// the frame that already ran — is worse.
    pub fn set_simulating(&mut self, simulating: bool) {
        self.simulation.set_running(simulating);
    }

    /// Runs `game` from the next turn on, in place of whatever ran before,
    /// which is dropped here; `None` runs none. The game starts afresh: its
    /// [`start`](crate::Game::start) comes before its first turn.
    ///
    /// Registers nothing: a game loaded at run time has its components named
    /// in [`UiFrame::registry`] before any scene holding them is read, which
    /// is earlier than the play that runs it.
    ///
    /// What the game before asked of the cursor goes with it: the next Play
    /// holds nothing until its own game asks. So does the UI scale it set
    /// (`tick.ui.set_scale`) and the graphics quality it or its player chose
    /// (`tick.graphics.set_quality`): the HUD is drawn at one again, and 3D
    /// as this platform starts. A hot reload,
    /// the same session's game in new code, is
    /// [`reload_game`](Self::reload_game).
    ///
    /// A quit the game before asked for and the UI did not take
    /// ([`take_game_quit`](Self::take_game_quit)) goes with it too: it does
    /// not stop the next Play.
    pub fn set_game(&mut self, game: Option<Box<dyn crate::Game>>) {
        replace_game(
            self.game,
            self.game_window,
            self.ui_controls,
            (self.quit, self.graphics),
            game,
            Session::Ends,
        );
    }

    /// [`set_game`](Self::set_game) within one play session: a hot reload
    /// of the game's code, `None` ending the old game's turns before its
    /// types are written out, the new game (or the old one again, when the
    /// swap failed) after. The cursor is let go of as `set_game` does — the
    /// new game asks again — but the UI scale the session's game set stays:
    /// a HUD size the player chose and has not kept yet is not lost to a
    /// reload. Only Stop, `set_game`, puts it back to one. The graphics
    /// quality stays the same way.
    pub fn reload_game(&mut self, game: Option<Box<dyn crate::Game>>) {
        replace_game(
            self.game,
            self.game_window,
            self.ui_controls,
            (self.quit, self.graphics),
            game,
            Session::GoesOn,
        );
    }

    /// Whether a game is running its turns.
    pub fn has_game(&self) -> bool {
        self.game.is_some()
    }

    /// Whether the game asked to quit (`tick.quit()`) since this was last
    /// asked — answered by asking: the request is taken.
    ///
    /// With a UI the loop does not end for a game's quit — the window is
    /// the UI's — so the UI answers it: the editor stops its play, as its
    /// Stop button does. Asked in the frame the tick asked in, the ticks
    /// running before the layout; a request the UI never takes waits,
    /// until [`set_game`](Self::set_game) forgets it with its game.
    pub fn take_game_quit(&mut self) -> bool {
        self.quit.take()
    }

    /// Runs `count` fixed steps on the next frame regardless of the switch.
    ///
    /// Additive, so two requests in one frame run two steps.
    pub fn request_steps(&mut self, count: u32) {
        self.simulation.request_steps(count);
    }

    /// Forgets the accumulated impulses and the clock's banked time, before
    /// the next frame steps anything.
    ///
    /// For a world that is no longer the same world: an editor's Stop, which
    /// despawns and respawns every entity the scene holds.
    pub fn reset_physics(&mut self) {
        self.simulation.request_reset();
    }
}

/// Whether the play session the game ran in ends with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Session {
    /// Stop, or another game: what the game set of the UI goes too, and a
    /// quit it asked for.
    Ends,
    /// A hot reload: the UI's scale and the graphics quality stay.
    GoesOn,
}

/// [`UiFrame::set_game`]'s and [`UiFrame::reload_game`]'s work, on the
/// five things they touch.
pub(in crate::app) fn replace_game(
    running: &mut Option<crate::game::Running>,
    window: &mut crate::window::GameWindow,
    controls: &mut fanalor_scene::UiControls,
    (quit, graphics): (&mut crate::app::quit::QuitRequest, &mut crate::Graphics),
    game: Option<Box<dyn crate::Game>>,
    session: Session,
) {
    *running = game.map(crate::game::Running::new);
    window.forget_cursor();
    if session == Session::Ends {
        controls.set_scale(1.0);
        graphics.end_session();
        // The session's quit, not the next one's.
        quit.take();
    }
}
