# The editor's game view is the game's screen (stage 167)

Amends *Buttons take the pointer and the focus, and the tick reads the
clicks* (d064), which ran the controls "only in a window with no editor
around it", and *Mouse look is a rate beside the stick* (151), whose game
view passed a playing game its buttons and wheel but not the cursor's
position. Decision 162 found the result: playing in the editor, a game
read no cursor (window pixels at best, nothing while a button was held,
since egui keeps the pointer's moves while it holds it), read the
editor's window as its screen, and its HUD was inert — the platformer's
Save and Fullscreen did nothing. While editing, a button drew its white
`Sprite2D`, its face written only by a running game.

- **One game screen, owned by core.** Standalone it is the window. In
  the editor it is the area the game view covers while the game plays:
  the editor names it every frame it plays
  (`UiFrame::give_game_screen`, renamed from `give_game_pointer`, which
  already named the same rect, layer and scale for the buttons and the
  wheel), and through the next frame's events and update core reads it
  as the screen (`app/game_screen.rs`, `GameArea`); the update forgets it
  (`GamePointer::forget`), so a frame whose UI is not drawn — its draw
  skipped, the device lost — leaves no stale screen. The editor says
  where; core decides what the game sees. Nothing in core knows about
  play, pause or views (d030): no area given is the editor's way of
  saying "not the game's".
- **The mapping**: the cursor's window pixels into egui's points, less the
  view's corner, times pixels-per-point into the pixels of the target the
  view shows; the screen's size is the view's points at that scale, whole
  pixels down, as the viewport sizes its target, and a view under a whole
  pixel either way is no screen. The view's right and bottom edges are
  the next panel's first pixels, not the view's (egui's `Rect::contains`
  takes them in), so the screen is 0..w × 0..h. Off the view — outside
  it, out of the window, or over a menu, popup or window egui draws above
  it (its topmost layer under the cursor, the test 162 used for clicks) —
  the cursor is on no point of the screen and reads `CURSOR_OUTSIDE`,
  (−1, −1): negative, so a hit test finds nothing and a game can tell.
  Coming back on is not movement (`Input::on_cursor_outside` forgets the
  last position). The cursor is read on one screen at a time: before each
  move, and at the frame's start (`set_game_screen`), it is placed on this
  frame's screen without movement (`place_game_cursor`,
  `Input::place_cursor`), so a view that appeared, moved or resized under
  a still cursor — Play starting under it — counts only the cursor's own
  move, never the jump from another screen's pixels. An editor that shows
  no game view gives the game no screen, and its cursor is on no point:
  `CURSOR_OUTSIDE`, not the editor window's pixels.
- **The cursor reaches the game though egui holds the pointer.** While an
  area is given, every `CursorMoved` and `CursorLeft` is the game's, read
  on the screen (`app/game_input.rs`, which now holds the whole routing of
  a window event into the game's input). The buttons and the wheel keep
  162's rule: over the view, or anywhere while it holds the cursor; a
  release wherever the game holds the button.
- **`Input::screen` is the game's screen** — the view's size while it
  plays — and touch zones divide it. `tick.window.size()` stays the
  window: in the editor the editor's, which the game cannot resize
  (d030, 151: its window requests are dropped), as Unity's `Screen` and
  its resolution calls differ in its editor.
- **The HUD's controls run on it.** `update_ui_controls` lays the controls
  out on the screen in points at the scale the HUD is drawn at there (the
  window's scale factor, as `redraw_with_ui` draws it), so a press and a
  release over a button on the game view click it once. *Amended by
  d155:* that scale is the window's scale factor shrunk on a small game
  view by the project's `UiScaling`, worked out once a frame from the
  game view's size (`HudScreen`) for both the draw and the controls, and
  read back by the HUD pick through `UiFrame::hud_scale`. With a UI and no
  area — editing, paused, the scene view — the controls sit the frame out
  (`UiControls::idle`): an authored HUD is selected by a click, not
  pressed; the last view frame's click is not read again by a game still
  ticking on the scene view; a press is let go of, so a slider held into
  a pause does not follow the cursor after it; a paused game keeps its
  faces and its focus. A cursor off the view is no pointer
  (`Pointer::position` `None`), so a slider dragged off the view holds.
  The IME stays egui's in the editor.
- **A button no update faced draws its face at rest.** `UiControls`
  remembers the buttons whose face its last update wrote
  (`wrote_face`); `ui::mesh::batch` takes the controls and draws any other
  button with its `Normal` face — colour, toggle tint, frame — on a copy
  of its sprite, the component untouched. It is a rule, not an editor
  mode: while editing no update runs, so every button rests; a paused
  game's buttons keep what was written; Stop respawns the scene (d030), so
  its buttons rest again; a button a tick spawns after this frame's
  update rests for that one frame. The alternative, a draw flag the editor
  sets while editing, needed core to tell editing from paused, which it
  does not know.
- **The bridge's `game_view`** shows the game view or the scene view, as
  the toolbar does, and answers where the viewport was last drawn in the
  window, its HUD scale and whether it was the game's screen: what a tool
  moving the real pointer aims with (the editor test below, by
  `xdotool`).

**What the engines do.** Unity's Game view is the game's `Screen`:
`Input.mousePosition` and `Screen.width/height` are in the view's pixels,
and the EventSystem drives the UI there in play mode only. Godot 4's
embedded game view runs the game as its own process in a window placed
over the editor's, so the game reads its own window's coordinates and
the editor maps nothing. Ours is Unity's shape — one process, the editor
naming the area — with Godot's result: the game cannot tell the view
from a window.

Rejected:

- **The cursor translated past the view's edge** (a window reports a
  cursor dragged past its edge that way): over the editor's other panels
  a HUD element bleeding past the screen's edge would be hovered from the
  inspector. Off the view is no point of the screen.
- **The scene view as a game screen while playing.** It is the editor
  looking at the scene, with its tools on the pointer; Unity sends it no
  game input either.
- **Play switching to the game view.** `view.rs` keeps that switch manual
  on purpose (a gizmo drag during play); the HUD runs once the person
  shows the game view.

**Pinned by**:

- `app/game_screen.rs` (core): the view at 100..500 × 25..300 points at
  2 px/pt maps window (500, 300) px to (300, 250) of an 800 × 550 screen,
  (200, 50) to (0, 0) and (999, 599) to (799, 549); the right and bottom
  edges, and four points off each side, are `None`; an empty, NaN or
  sub-pixel view is no screen and a broken scale is one.
- `app/game_input/tests.rs` (core), through the loop's own paths with
  every pointer event reported taken by egui: the tick reads cursor
  (300, 250) and screen (800, 550); with a button held the move to
  (520, 340) px reads (320, 290); off each side it reads `CURSOR_OUTSIDE`,
  and coming back is no movement; a view moved 10 points under a still
  cursor reads (280, 250) with no movement; a view appearing under a
  cursor at rest, then a 20-pixel move, counts 20 pixels, not the jump
  from window pixels; the scene view while playing reads
  `CURSOR_OUTSIDE` with no movement, and back on the view a move is only
  its own; an `update` forgets the view it read; standalone the window's
  pixels are the cursor's. `game_input/tests/hud.rs`: a HUD button under
  the cursor on the view is hovered
  (its `Sprite2D` the `hovered` colour) and a press and a release click it
  exactly once over 8 frames; editing — a UI, no view given, not
  simulating, the press let through to the input — 0 clicks and the
  `Sprite2D` unchanged over 10 frames; a click on the view's last frame
  is counted once over the 5 frames after it with no view; a slider
  pressed, paused and let go of keeps its value when play resumes; at 2
  pixels a point the HUD is laid out in points and clicked.
- `ui/controls/tests.rs` (scene): `idle` ends a click, unhovers and lets
  go, keeping the focus and the faces written.
- `ui/mesh/tests.rs` (scene): an unfaced button draws `normal` with its
  white sprite unwritten, `hovered` once an update wrote it, and a
  toggle's tint over `normal` at rest.
- `crates/fanalor-editor/tests/game_view.rs` (Xvfb, CI's bridge step):
  the platformer's first level; editing, the Save button's centre
  (label removed) is within 4/255 of a plain sprite of its `normal` colour
  drawn after (124, 129, 144 on lavapipe; its white sprite would be 255)
  and its `Sprite2D` still white; in play on the game view, the X pointer
  moved over it by `xdotool` turns its colour to `hovered` within 2 s
  (one 50 ms poll here).
- By hand, `cargo run -p fanalor-editor -- --game platformer.build.ron`
  under Xvfb, driven by `xdotool` and the bridge: hovered after one poll,
  the bridge's screenshot (149, 158, 177) for `hovered`; a click on Save
  saved the game, a click on Fullscreen asked and was dropped (the
  editor keeps its window).

## Not yet

- **Touch on the game view**: a finger is still read in the window's
  pixels in the editor; the controls' pointer prefers a finger.
- **Paused, or on the scene view**, the game has no screen, but
  `Input::screen` still answers one: the editor window's size, as before
  this stage. The cursor is on no point, so nothing is hit; a game
  dividing the screen by size (touch zones) reads the window's.
- **A game's saves in the editor** go to the editor's folder
  (`Fanalor Editor/saves`), not the game's.
