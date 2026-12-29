//! The game's last frame, once its window is asked to close:
//! `tick.close_requested()`.
//!
//! The close waits for nothing: the frame runs inside the close's own
//! event, not at the next redraw, which a minimised or covered window may
//! never be sent; nothing of it is drawn, for nobody would see it, and a
//! hidden window's `present` can wait for ever. The loop then ends as it
//! does after `tick.quit()` (`quit.rs`). See
//! docs/decisions/d170-a-closed-window-gives-the-game-one-last-frame.md.

use super::tick::Tick;
use super::App;

/// How far the loop's end has gone, and whether the game has a say in it.
#[derive(Debug, Default)]
pub(super) struct Closing {
    stage: Stage,
    /// Whether the game has had a turn: one that has not has nothing to
    /// keep, and one told of the close before it had read its last run's
    /// save would write an empty one over it.
    ticked: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Nobody asked to close.
    #[default]
    Open,
    /// The frame being run is the last, and its ticks say so.
    LastFrame,
    /// The loop was told to end: nothing more runs, whatever events it
    /// still hands over.
    Over,
}

impl Closing {
    /// The game had a turn.
    pub(super) fn note_tick(&mut self) {
        self.ticked = true;
    }

    /// Makes the next frame run the last. Answers whether there is one to
    /// run: not for a game that never had a turn, nor a second time.
    pub(super) fn begin(&mut self) -> bool {
        let begins = self.stage == Stage::Open && self.ticked;
        if begins {
            self.stage = Stage::LastFrame;
        }
        begins
    }

    /// Whether the ticks run now are the last frame's.
    pub(super) fn is_last_frame(&self) -> bool {
        self.stage == Stage::LastFrame
    }

    /// The loop was told to end.
    pub(super) fn end(&mut self) {
        self.stage = Stage::Over;
    }

    /// Whether the loop was told to end.
    pub(super) fn is_over(&self) -> bool {
        self.stage == Stage::Over
    }

    /// After a frame a headless session's caller stepped: the session goes
    /// on, for it ends when the caller drops it.
    pub(super) fn go_on(&mut self) {
        self.stage = Stage::Open;
    }
}

impl Tick<'_> {
    /// Whether the window was asked to close — its cross, Alt+F4, the task
    /// bar — and this is the game's last frame: the moment to write what
    /// the player should find again.
    ///
    /// ```ignore
    /// fn update(&mut self, tick: &mut Tick<'_>) {
    ///     if tick.close_requested() {
    ///         self.save(tick); // written before this returns
    ///     }
    /// }
    /// ```
    ///
    /// The window closes after this frame whatever the game does, the way
    /// it does after [`quit`](Self::quit): a network session tells its
    /// peers it left, with what this frame sent before it, and the sound
    /// stops. Nothing of the frame is drawn, and nothing asked for a later
    /// one (a scene, a timer) comes, so write on the spot, as
    /// [`saves`](Self::saves) does. True in every hook of that frame, but
    /// only the per-frame one ([`Game::update`](crate::Game::update)) is
    /// sure to run: the frame may owe no fixed step.
    ///
    /// - **Minimised, covered, or changing scene**: told all the same.
    ///   While a scene changes, the world is what is loaded so far.
    /// - **A game's own [`quit`](Self::quit)** is not a close: false. A
    ///   game that quits saves before it asks.
    /// - **A browser**: told as its tab is closed or the page reloaded.
    ///   Not, as a rule, as the player leaves by a link, a typed address or
    ///   the back button: browsers keep such a page to come back to, and
    ///   may drop it later without a word, as a phone may a page in the
    ///   background. So in a browser keep saving as the game goes too.
    /// - **The editor**, and any host with a UI
    ///   ([`App::with_ui`]): the window is the UI's, not the game's, so
    ///   never.
    /// - **Headless**: in the frame after
    ///   [`Headless::request_close`](crate::Headless::request_close).
    ///
    /// A process ended from outside (a signal, the task manager, the power)
    /// gets no last frame.
    pub fn close_requested(&self) -> bool {
        self.last_frame
    }
}

impl App {
    /// Runs the game's last frame, once, and marks the loop over: from a
    /// close nobody has to answer, or from a loop that ends with no close
    /// asked first (macOS's Quit, a page left).
    ///
    /// A frame like another but for the draw. None with a UI, whose window
    /// it is, nor for a game that never had a turn.
    pub(super) fn last_frame(&mut self) {
        if self.ui.is_none() && self.closing.begin() {
            log::info!("the game's last frame");
            self.refresh_game_window_shown();
            self.update();
            self.apply_game_window();
            self.input.end_frame();
        }
        self.closing.end();
    }

    /// The loop has ended, whoever asked: the last frame, if none was run,
    /// and the goodbye to the network session's peers. Here and not as the
    /// app drops, for it may never: winit leaves a browser's page without
    /// dropping it, and macOS's Quit ends the process first.
    pub(super) fn loop_ended(&mut self) {
        self.last_frame();
        self.net.say_goodbye();
    }
}

#[cfg(test)]
mod tests;
