# A closed window gives the game one last frame

A game's request: closed by its cross or by Alt+F4, a game lost what it
had not written yet. The loop ended inside `CloseRequested`, so a game
that keeps its state every few seconds lost the last of them, and the one
warning there was (`UiFrame::close_requested`) is a UI's. d162 had left it
open: "the window's own close button would want it too". A patch (0.6.4):
every change is additive.

- **`tick.close_requested()`** (`app/closing.rs`): true in one frame, the
  game's last. The window then closes whatever the game did: there is
  nothing to answer, so a game that never heard of it closes as it always
  has, and none can trap its window.
- **The frame runs at once, inside the close's event, and is not drawn.**
  Asking for a redraw and waiting for it is the obvious shape and the
  wrong one: a minimised or covered window may be sent no
  `RedrawRequested` for as long as it stays so, and would not close.
  Drawing could wait the same way, in `present`, for a window the display
  shows nothing of; and nobody would see the picture. All else is a frame
  as ever: the devices polled, the ticks, the steps, the audio, the
  network's flush, the window requests carried out.
- **Then the end is `tick.quit()`'s** (d162), the same `exit()`: `run_app`
  returns, the app drops and the sound stops. The network session says
  goodbye — after what the last frame sent, already flushed — in
  `exiting`, before that: on a page left and on macOS's Quit nothing is
  ever dropped, and the peers waited for a timeout. No second shutdown
  path.
- **Once.** `Closing` goes Open → LastFrame → Over, and `window_event`
  returns at once when it is over: winit may still hand over what was
  queued (a second click on the cross, a redraw) before it ends the loop.
  A quit is not a close: a game that quits writes before it asks, and a
  close after it finds the loop over.
- **`ApplicationHandler::exiting` runs it too, if nothing did before**:
  the loop also ends with no `CloseRequested`. macOS's Quit (Cmd+Q) is
  `applicationWillTerminate`, which winit turns into `LoopExiting` alone;
  and winit's web backend does the same on the page's `pagehide`.
- **A browser.** What it gives is `pagehide`, handled synchronously, with
  room for a tick and for `localStorage`, where the saves are: a closed
  tab and a reload are told. What it does not give, and
  `Tick::close_requested` says so: a page put in the back/forward cache
  (`persisted`) is suspended, not closed — it may come back, so it is told
  nothing, nor later if the browser drops it. That is how a page is
  usually left by a link, a typed address or the back button (seen in
  Chromium with a WebGL2 context, sound and a WebSocket open); a phone may end a page in
  the background with no event at all. `beforeunload` is not used: it is
  for asking the player "leave?", and fires for a page that then stays.
- **A game that is not running.**
  - *Changing scene*: the ticks run through a change, so this is a frame
    like the others; the world is what is loaded so far.
  - *Paused* (`set_simulating(false)`): a game that had been running gets
    its per-frame turn, of no time, and no step. It still holds the
    progress to keep.
  - *Never had a turn* (closed before its first frame, or never
    simulated): none. It has nothing to keep, and one whose first turn
    came with the close would write a new game over the last run's save.
- **The editor and any UI** (`App::with_ui`): the window is the UI's, as
  for a quit. `with_close_guard` is asked first, as before; when it lets
  go, or there is no guard, or the device is lost and the UI cannot
  answer, the loop ends as it did and the game in Play is told nothing —
  Stop does not tell it either.
- **Headless**: `Headless::request_close()` makes the next frame stepped
  the last. That one frame is told, and the session goes on while its
  caller steps it, as it does after a quit. It answers `false` for a game
  a window would not tell.

**What the engines do.** Unity calls `OnApplicationQuit` on every script
as it closes, and `Application.wantsToQuit` before it may refuse. Godot
sends `NOTIFICATION_WM_CLOSE_REQUEST` to the tree and, with
`auto_accept_quit` on, quits after it. Bevy sends `WindowCloseRequested`,
an event any system reads, and exits once its window is gone. Ours is
Godot's default: told, then gone. A flag on the tick rather than a method
on `Game`: what a game needs there is what a tick has (`saves`, the world,
the network), a hook installed with `with_update` hears it too, and
`Game::update` is where the state already is.

**Patch-safe.** Added: `Tick::close_requested`, `Headless::request_close`.
`Tick` gained a private field and already had some. A game that does not
ask gets one frame more than it did, undrawn, as its window closes.

Rejected:

- **`Game::on_close`.** A second place for what `update` does, silent for
  a game built from hooks.
- **Telling the game on a hidden tab as well**, to cover the phones: it is
  not a close, and the game would be told one at each switch of tab.

**Not yet**:

- `tick.cancel_close()`, for a game that asks "leave without saving?"
  first: `with_close_guard` does it for a UI alone. The close would have
  to wait for an answer, which the one-frame rule never does.
- A process ended by a signal (`SIGTERM`, Ctrl+C) or by the session ending
  on Windows (`WM_ENDSESSION`, which winit 0.30 does not hand over).
- A dedicated server's `shut_down` tells its clients, not its game.
- A tick told that its page goes to the background.

**Pinned by**:

- `app/closing/tests.rs` (core): the last frame run with no redraw, window
  or renderer, told, and the loop marked over; a second close and the
  loop's own end running none; every hook of it told; a quit not told;
  under a UI with a guard nothing told, the guard asked first; a game with
  no turn given none; a paused one told in a turn of no time; one in the
  middle of a scene change told; a headless session told in one frame and
  going on.
- `tests/close_requested.rs` (core): a save written in the last frame read
  back by the next run; a message sent in it reaching the server before
  the goodbye, `Closed` and not a time-out.
- `app/closing/tests.rs` again: the goodbye said as the loop ends, the
  app still there.
- **Not by a test: the few lines of the event loop** that reach it. They
  were run by hand for this decision, with a small game that saves its
  frame count: on X11 (Xvfb, no window manager) `WM_DELETE_WINDOW` sent to
  a shown window, three times over, and to an unmapped one; in headless
  Chromium on WebGL2 a tab closed, a reload, and a link followed whose
  page that browser did not keep. Each saved once. Not tried: Windows,
  macOS (its Quit above is read from winit's source), Wayland, Safari,
  Firefox, a phone, a game kept in the back/forward cache.
