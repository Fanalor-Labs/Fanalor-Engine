//! A game asking to end: `tick.quit()`, carried out once the frame is over.
//!
//! The request is the app's, not the window's: a dedicated server has no
//! window to close, the editor stops its play and keeps its own, and a
//! browser cannot close the page. Unity's `Application.Quit`, Godot's
//! `get_tree().quit()` and Bevy's `AppExit` are the app's for the same
//! reason. Deferred like a scene change (d059) and the window's requests
//! (d121): the frame the tick asked in is finished, drawn and presented,
//! and the loop then ends the way the window's close button ends it — the
//! app dropped, its network session saying goodbye, its sound stopped. See
//! docs/decisions/d162-a-game-asks-to-quit-and-the-loop-ends-after.md.

use super::tick::Tick;
use super::App;

/// Whether the game asked to quit, and has not been answered yet.
#[derive(Debug, Default)]
pub(super) struct QuitRequest {
    asked: bool,
    /// Who answers it: what the log says when it is asked.
    answers: Answerer,
}

/// Who carries out a game's quit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answerer {
    /// The window's loop, after the frame.
    #[default]
    Loop,
    /// A UI ([`App::with_ui`]), through `UiFrame::take_game_quit`.
    Ui,
    /// Whoever steps a headless session.
    Caller,
}

impl QuitRequest {
    /// From now on `answers` carries the request out.
    pub(super) fn answered_by(&mut self, answers: Answerer) {
        self.answers = answers;
    }

    /// The game asks; asking again is the same request, said once.
    pub(super) fn ask(&mut self) {
        if !self.asked {
            match self.answers {
                Answerer::Loop => log::info!("the game asked to quit; done after this frame"),
                Answerer::Ui => log::info!(
                    "the game asked to quit; held for the UI to answer (the editor stops play)"
                ),
                Answerer::Caller => {
                    log::info!("the game asked to quit; its steps go on until their caller stops")
                }
            }
        }
        self.asked = true;
    }

    /// Whether a request waits.
    pub(super) fn is_asked(&self) -> bool {
        self.asked
    }

    /// The request, answered: whether there was one.
    pub(super) fn take(&mut self) -> bool {
        std::mem::take(&mut self.asked)
    }
}

impl Tick<'_> {
    /// Asks for the game to end once this frame is over: a menu's Quit, a
    /// "Leave the game" button — in full screen there is no window frame to
    /// close it by.
    ///
    /// The frame finishes, and the loop then ends as it does when the
    /// window's close button is clicked: the app is dropped, so a network
    /// session tells its peers it left (a server, that it shut down) and
    /// the sound stops, and [`App::run`] returns. What the game keeps is
    /// written when the game writes it — a save slot, `save_controls`, the
    /// options screen's Back — not here.
    ///
    /// - **A window** (the player, a game's own binary): it closes.
    /// - **A browser**: the loop stops and the page stays as it is, the
    ///   canvas showing the last frame — a page cannot close its own tab. A
    ///   game hides its Quit there (`cfg!(target_arch = "wasm32")`).
    /// - **The editor**: Play stops, as its Stop button does; the editor
    ///   stays. Any other host with a UI ([`App::with_ui`]) answers it the
    ///   same way, through
    ///   [`UiFrame::take_game_quit`](crate::UiFrame::take_game_quit), or
    ///   not at all: the loop does not end for it, and a UI that never
    ///   takes it leaves it unanswered.
    /// - **Headless** ([`Headless`](crate::Headless)): the session keeps
    ///   stepping while its caller steps it;
    ///   [`quit_requested`](crate::Headless::quit_requested) says the game
    ///   asked. A dedicated server (`fanalor-server`) stops ticking and
    ///   shuts down, as at the end of its run.
    ///
    /// Asking again, in this hook or another of the same frame, is the same
    /// request. There is no taking it back.
    pub fn quit(&mut self) {
        self.quit.ask();
    }
}

impl App {
    /// Whether the window's loop ends after this frame, and why: a close
    /// the UI agreed to or asked for itself, or the game's quit — unless a
    /// UI runs, which answers that itself (the editor's Stop; see
    /// [`UiFrame::take_game_quit`](crate::UiFrame::take_game_quit)).
    pub(super) fn exit_after_frame(&self) -> Option<&'static str> {
        if self.window_requests.should_exit() {
            Some("as the UI asked")
        } else if self.ui.is_none() && self.quit.is_asked() {
            Some("as the game asked")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
