//! A game library held back while network play's session ends, and the
//! session started again once the library is swapped in.
//!
//! Ending first matters: the old game hears each peer leave and takes its
//! player away while it still knows whose is whose. `NetOwner` is a
//! session's, not a scene's, so the swap's round trip drops it, and a
//! session ended after the swap left every player orphaned beside the
//! ones the new session made (`games/arena/tests/reload_netplay.rs`).
//!
//! A game hears its peers come and go only in a frame it runs, so while
//! Play is paused nothing is ended: the library waits, parked, for Play to
//! resume, and so does the session's new start.

use fanalor_core::game::library::GameLibrary;
use fanalor_core::UiFrame;

use super::retired::Retired;
use crate::editor::Editor;
use crate::netplay::Again;
use crate::play::PlayState;

/// Frames a session told to end may still run before the editor says the
/// library waits for it: its goodbye takes one.
const OVERDUE: u32 = 10;

/// A library waiting for network play's session to end, then the session
/// waiting to start again.
pub(super) struct Waiting {
    /// The library to swap in and its copy's size, until it is tried.
    library: Option<(GameLibrary, u64)>,
    /// The clients of the session to start again, when one ran.
    clients: Option<usize>,
    phase: Phase,
    /// The game the session starts again on, once the swap was tried.
    on: Again,
}

/// Where a [`Waiting`] is.
enum Phase {
    /// Play is paused and the session runs: nothing ended yet.
    Parked,
    /// The session was told to end this many frames ago.
    Ending(u32),
    /// The swap was tried; the session starts again once Play runs.
    Restarting,
}

impl Waiting {
    /// Lets go of the library, if it is still held.
    pub(super) fn retire(self, retired: &mut Retired) {
        if let Some((library, bytes)) = self.library {
            retired.retire(library, bytes);
        }
    }
}

/// Holds `library`, its copy `bytes` long, until network play's session
/// has ended — a library held before it is let go, the newer wins — and
/// ends the session now unless Play is paused.
pub(super) fn hold(editor: &mut Editor, frame: &mut UiFrame<'_>, library: GameLibrary, bytes: u64) {
    log::info!(
        "{} is held until network play's session has ended",
        library.path().display()
    );
    let mut waiting = editor.game.waiting.take().unwrap_or(Waiting {
        library: None,
        clients: None,
        phase: Phase::Parked,
        on: Again::Rebuilt,
    });
    if let Some((earlier, earlier_bytes)) = waiting.library.take() {
        editor.game.retired.retire(earlier, earlier_bytes);
    }
    if matches!(waiting.phase, Phase::Restarting) {
        // The session is gone already: this one swaps in at once.
        waiting.phase = Phase::Ending(0);
    }
    waiting.library = Some((library, bytes));
    editor.game.waiting = Some(waiting);
    finish(editor, frame);
}

/// Once a frame, and when a library is held: ends a session running —
/// the one the library came during, or one Play started since — unless
/// Play is paused; swaps the library in once the session is gone; then
/// starts the session again once Play runs, on the rebuilt game or, when
/// that would not read the scene, the old one.
pub(crate) fn finish(editor: &mut Editor, frame: &mut UiFrame<'_>) {
    let Some(mut waiting) = editor.game.waiting.take() else {
        return;
    };
    let state = editor.play.state();
    if editor.netplay.is_running() {
        if state == PlayState::Playing {
            waiting.clients = crate::netplay::end(editor, frame).or(waiting.clients);
            waiting.phase = Phase::Ending(0);
            log::info!("network play: ending the session to swap the rebuilt game in");
        } else {
            if !matches!(waiting.phase, Phase::Parked) {
                log::info!("network play: the swap waits for Play to resume");
            }
            waiting.clients = editor.netplay.asked().or(waiting.clients);
            waiting.phase = Phase::Parked;
        }
        editor.game.waiting = Some(waiting);
        return;
    }
    if matches!(waiting.phase, Phase::Parked) {
        // Ended without us: Stop.
        waiting.phase = Phase::Ending(0);
    }
    if let Phase::Ending(frames) = &mut waiting.phase {
        if frame.net.is_active() {
            *frames += 1;
            if *frames == OVERDUE {
                overdue(editor, *frames);
            }
            editor.game.waiting = Some(waiting);
            return;
        }
        if let Some((library, bytes)) = waiting.library.take() {
            waiting.on = if super::swap_in(editor, frame, library, bytes) {
                Again::Rebuilt
            } else {
                let problem = editor.game.problem.clone().unwrap_or_default();
                editor.game.reload.not_loaded(problem);
                Again::Old
            };
        }
        waiting.phase = Phase::Restarting;
    }
    match (waiting.clients, state) {
        (Some(clients), PlayState::Playing) => {
            crate::netplay::begin_again(editor, frame, clients, waiting.on);
        }
        // A paused game would not hear its peers join.
        (Some(_), PlayState::Paused) => editor.game.waiting = Some(waiting),
        // Stopped: the next Play starts its own.
        _ => {}
    }
}

/// Says that a session told to end `frames` frames ago still runs. Not
/// ended again: one that runs on is the game's own — it hosts or joins by
/// itself, or started again on hearing its goodbye — and ending it again
/// could only chase it. The library swaps in once it ends, or at Stop.
fn overdue(editor: &mut Editor, frames: u32) {
    let details = format!(
        "network play's session was told to end {frames} frames ago and a network session \
         still runs: the game's own, which it keeps or started again. The rebuilt game is \
         swapped in once it ends, or at Stop."
    );
    log::warn!("{details}");
    editor.game.reload.waiting(details);
}
