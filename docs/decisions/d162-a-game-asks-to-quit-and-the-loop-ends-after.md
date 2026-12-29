# A game asks to quit, and the loop ends after the frame, as a closed window ends it

Issue #257, from a game in full screen: there is no window frame to
click, so an options screen needs a "Leave the game" button, and a tick
had nothing to ask with. The window's close could be answered only from
an `EguiLayer` (`UiFrame::close`), which a shipped game has none of;
`std::process::exit` would skip the leave that tells the server. A patch
(0.6.2): every change is additive.

- **`tick.quit()`** (`app/quit.rs`): asks for the game to end once the
  frame is over. Asking again — the same hook, another hook of the same
  frame, a later frame — is the same request, logged once; nothing takes
  it back.
- **After the frame, through the close button's path.** The window's
  loop (`app/handler.rs`) asks `App::exit_after_frame` at the end of
  every redraw: a close the UI agreed to, else the game's quit. So the
  frame the tick asked in finishes — its steps, its draw and present,
  its window requests carried out — and then `event_loop.exit()` runs,
  the call the close button's `CloseRequested` makes. From there the
  path is the one closing the window always took: `run_app` returns and
  the app drops — the network session's `Endpoint` says goodbye to every
  peer (a client leaves, a server tells its clients it shut down), the
  audio stream stops, the game is dropped last (its library with it) —
  and the binary's `main` returns, closing the log. Nothing is flushed
  that was not already: saves, `save_controls` and the options screen's
  Back write on the spot. No second shutdown path, so none to drift.
- **The app's, not the window's.** The issue proposed
  `tick.window.close()`. Rejected: `tick.window`'s requests are dropped
  in the editor (d121), where a quit must stop the play instead; a
  dedicated server has no window to close; a browser cannot close the
  page. What a quit means differs by where the game runs, and none of
  the four is the window's. Unity's `Application.Quit`, Godot's
  `get_tree().quit()` (the scene tree's, not the window's) and Bevy's
  `AppExit` (an app-level message any system writes, answered by the
  runner after the update) are all the app's; ours is Bevy's shape and
  Godot's timing — Godot quits at the end of the iteration, as this does.
  A method on `Tick` beside `load_scene` (d059), the other request a
  tick makes of the loop to be carried out after the frame.
- **Where it runs**:
  - **A window** (the player, a game's own binary): it closes.
  - **A browser**: the same `exit()`. winit 0.30's web runner then sends
    `LoopExiting`, drops the app — the WebSocket closes with its goodbye,
    the `AudioContext`'s stream with the mixer — and removes the canvas's
    listeners; the page stays, the canvas keeping its last frame. A page
    cannot close the tab that opened it. Godot's web export likewise
    ends its main loop and leaves the page to its host. A game that
    would rather not offer Quit in a browser hides it with
    `cfg!(target_arch = "wasm32")`. Ignoring the request there instead
    would be a silent failure, and would leave the session open.
  - **The editor**: a UI runs, so `exit_after_frame` never ends the loop
    for a game's quit — the editor's window is not the game's. The
    request waits for the UI: `UiFrame::take_game_quit` (new) answers
    and takes it, and the editor's frame begins with it (`Editor::ui`):
    Play stops as its Stop button stops it, the snapshot put back.
    The ticks run before the layout, so it is taken in the frame it was
    asked in. A request the UI never takes is forgotten with its game:
    `set_game` (Stop, or another game) forgets it, so it cannot stop the
    next Play; `reload_game`, a hot reload within the session, keeps it.
    Any other host with a UI (`App::with_ui`) is in the editor's place:
    the request is held for it, the log says so ("held for the UI to
    answer"), and a UI that never calls `take_game_quit` leaves it
    unanswered — `with_ui`'s and `Tick::quit`'s documentation say so.
    An in-editor network client (d140) whose game quits is dropped from
    the session — its goodbye sent, the host's game hearing its leave —
    as its own window would close; the rest play on. The Network window
    says how many quit and names each client by its peer id, so one that
    left leaves a gap rather than renaming the rest; the bridge's status
    has `clients_quit`. A hot reload of the game's code mid-play starts
    network play again with the clients the session was asked for
    (`begin_again`, d140): every client joins anew, those that quit
    among them — the reload is a new session for the clients, as it is
    for those that stayed.
  - **Headless** (`Headless`): no loop of its own; its caller's steps are
    its frames. The request is recorded and `Headless::quit_requested`
    (new) says so; `step` does not stop for it — a test or the MCP run
    keeps the frames it asked for, the log saying the game asked.
    Dropping the session is the window's close.
  - **A dedicated server** (`fanalor-server`): `Server::run` returns
    after the tick the game asked in, as it does when its `keep_going`
    says stop, and the binary goes on to `shut_down` — the clients told
    the server shut down, one more tick for the game to hear it — as at
    the end of a `--seconds` run. A game's server deciding the match is
    over and the process should end is the case.

**Patch-safe.** Added: `Tick::quit`, `UiFrame::take_game_quit`,
`Headless::quit_requested`, all new methods. `Tick` and `UiFrame` gained
a private field each, and both already had private fields, so neither
could be built outside the crate. `Server::run` stops earlier only for a
game calling the new method.

Rejected:

- **`std::process::exit` behind `quit`.** It skips every destructor:
  the peers wait out a timeout, a stream transport's last bytes are
  lost.
- **Quitting at once, inside the tick.** The tick holds borrows of the
  world and the session; the frame would end half-run, its window
  requests and the network's flush skipped.
- **A `Game` hook on the way out** (`on_quit`, Unity's
  `OnApplicationQuit`). Nothing needs one yet: what a game keeps it
  writes when the player chooses it, and a quit the game asked for is
  one it can prepare for before asking. The window's own close button
  would want it too, and that is a larger question than the issue's
  (answered in 0.6.4 by a flag on the tick, not a hook: d170).
- **Making headless `step` stop after a quit.** Its caller owns the
  loop; a session that refused frames could not let the game hear a
  server's goodbye in `shut_down`'s last tick.

**Not yet**:

- The engine's options screen has no Quit row: whether a game shows one,
  and where, is the game's (and on the web it should not). The issue's
  game adds its own button.
- No test runs the editor's half end to end — a game library built,
  played under the bridge, quitting. The core tests pin the request
  kept for the UI and forgotten by Stop; the two lines in `Editor::ui`
  that answer it with `stop_play`, and `netplay::step`'s drop of a
  client that quit, are not run by a test.
- No way to cancel the window's close from a tick (a "save before
  quitting?" prompt) without an egui UI: `with_close_guard` answers only
  through `UiFrame`.

**Pinned by**:

- `app/quit/tests.rs` (core): a game asking on its third frame — three
  times in its tick, and again from its fixed hook once asked — ends
  the loop after that frame and not before, its tick having run on past
  the request and its fullscreen request carried out first; a UI's
  close still answers first; with a UI the loop never ends for it, the
  request kept for the UI and taken once, kept by a hot reload's
  replace and forgotten by Stop's. A quit asked first from the fixed
  hook (about two steps a frame, on its third) and one asked from the
  late hook (on its second frame) each end the loop after the frame
  they were asked in, as the per-frame hook's does.
- `tests/quit.rs` (core): a client game quitting once joined, headless:
  still stepping while its caller steps it, and once dropped the server
  hears it leave (`Closed`), not time out.
- `tests/quit.rs` (fanalor-server): over UDP, a joined client; the game
  asks at its next tick and a run that would last a minute stops after
  exactly that tick, still hosting; `shut_down` then tells the client
  the server shut down.
- `app/cursor/tests.rs` (core): the Stop and hot-reload replaces as
  before, now handed the request.
