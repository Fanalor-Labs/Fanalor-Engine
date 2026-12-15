# A game scales the UI from its tick, on top of the screen's rule

Takes up *A small screen shrinks the UI by its shorter side* (d155),
whose Not yet was "changing the scale from a game's tick while it runs (a
'HUD size' option in a menu): `App::set_ui_scaling` is for start-up, and
the tick has no handle on it." A patch (0.5.3): every change is additive.
(d157 and d158 are taken by a branch in flight; this is d159.)

- **A multiplier, set from the tick.** `tick.ui.set_scale(scale)` and
  `tick.ui.scale()` (`UiControls`, `fanalor-scene`,
  `ui/controls/scale.rs`): every UI point is `scale` times as big, on top
  of what the project's `UiScaling` makes of the screen —
  `HudScreen::new` (`app/hud_screen.rs`) multiplies
  `UiScaling::pixels_per_point` by it. 1280 × 720 at one pixel a logical
  one is not shrunk, so 0.75 lays the HUD out on 1706.7 × 960 points and
  1.5 on 853.3 × 480; a phone's 700 × 390 points at two pixels each
  shrinks to 2 × 390 / 540 and 1.25 times that is 432 points tall. `1`
  until set.
- **Taken the next frame, by every reader at once.** The frame's
  `HudScreen` is made once, by `set_game_screen`, before input is read
  (d155); it reads the scale there. A tick runs after, so a scale set in
  a tick is the next frame's — its layout, its drawing, its text's raster
  size, the pointer's hit test and the IME's rect all from the same
  number, never one frame's scale for drawing and another's for input.
  A resize or a new scale factor is still taken the next frame, under
  the multiplier. A headless screenshot draws at the frame's own
  `HudScreen` (`App::hud`), not at the scale as it is now: a shot taken
  after the frame whose tick set a new scale shows that frame as drawn
  and hit-tested, at the old one (`HudScreen::sized` lays out a shot of
  another size by the same rule and the frame's multiplier).
- **Refused like `UiScaling::check`.** `UiControls::check_scale` takes a
  number from `MIN_SCALE` 0.25 to `MAX_SCALE` 4 and says why not
  otherwise; `set_scale` says so with a warning and keeps the scale it
  had — not a number, zero, negative or past either end never reaches a
  draw. The warning is said once per refused value: a game's own slider
  past the range, asking every frame, does not fill the log. A quarter
  at a small screen's default floor is an eighth of the scale factor,
  14-point text under two pixels; four times makes a 200-point panel
  800 pixels, past a 720-pixel window. The floor (`min`)
  bounds the screen's shrinking, not the player's choice: 0.75 on a
  phone already at the floor goes under it, as the player asked.
- **The play session's, not the editor's.** The editor's Stop runs
  `UiFrame::set_game(None)`, which puts the scale back to 1, as it lets
  go of the cursor the game asked for: the HUD authored over the
  viewport is drawn at the project's rule again, and the next Play
  starts from 1 until its own game sets one. A hot reload of the game's
  code while it plays is the same session: the editor swaps the game
  with the new `UiFrame::reload_game` (`fanalor-editor`, `game.rs`, a
  failed swap's old game too), which lets go of the cursor but keeps the
  scale, so a HUD size the player chose and has not kept yet survives
  it.
- **Kept with the options, in a file of its own.** `UiSettings`
  (`options/ui_settings.rs`) holds `scale` in `ui.settings.ron`, beside
  `options.settings.ron`, in the player's folder (`localStorage` on the
  web); `Settings::apply_saved`, which a game already calls at start,
  applies it first. Not a field of `Settings`: that struct has public
  fields and no `#[non_exhaustive]`, so a game may build it field by
  field, and a field more breaks that build — not in a patch.
  `UiSettings` is `#[non_exhaustive]`, so it can grow. Same `VERSION`
  as `Settings`: the options' format moves as one. A kept scale
  `check_scale` refuses (a file edited by hand) is said, the UI is drawn
  as authored, and `UiSettings::apply_saved` answers `None`: it answers
  what was applied. `Settings::apply_saved` keeps answering for the
  display and volumes only — `None` when none were kept, even if the
  HUD size was applied — as its documentation now says; the signature
  stays.
  **Superseded by 173a** (0.6): the scale is `Settings::ui_scale`, an
  `Option` (`None` keeps the game's scale), in the one options file,
  version 2; 0.5's `ui.settings.ron` is read and then removed.
- **The options screen has the row.** The engine's
  `assets/prefabs/options.prefab.ron` gains a **HUD size** slider on its
  Display tab, 0.5 to 1.15 in steps of 0.05 (the prefab's range: a game
  restyles it), its value the scale (`screen/hud_size.rs`). A game whose
  own copy of the prefab has no part named `HUD size` simply has no row.
  The platformer opens the engine's screen from its pause menu, so it
  has the option with no code of its own; the arena keeps its older copy
  of the prefab, without it.
  - **Up to 1.15**, the largest step at which the 520 × 620-point panel
    fits a 1280 × 720 window: 598 × 713 pixels. At 1.2 it is 744 pixels
    tall, its tabs and Back off the window, and a touch screen has no
    Escape to back out by.
  - **A step applies at once, a drag on release.** A step of the
    keyboard or a pad is the scale from the next frame. A drag only
    points at a value while the pointer holds it (`UiControls::held`,
    new) — the slider and its label follow, the scale stays — and the
    value applies when the pointer lets go, or when the screen closes
    under it. Applied as it moved, each frame's value grew the panel
    around the screen's middle, the held pointer then sat over another
    value, and at about 30 of the track's 488 pixels the two values
    alternated every frame for as long as the button was held.
    Hit-testing the drag against the layout taken at the press would
    have stopped that too, but in the engine's controls for every
    slider, and the track would have kept moving away from the pointer
    that drags its handle; on release the handle stays under the
    pointer, and only this row changes.
  - **Back keeps only what the player chose.** A scale the game set
    itself is not written to `ui.settings.ron` unless the player moved
    the row; one past the slider's range shows as the slider's end, the
    label saying the slider's value, so the two never disagree. A chosen
    value is rounded to a ten-thousandth, so a step's float error
    (`1.1500001`) is kept as `1.15`.

**What the engines do.** Godot's `Window.content_scale_factor` is a
float multiplied into the window's stretch, set from a script at run
time — the shape of a "HUD size" option, though in `canvas_items` mode
it scales the 2D world with the GUI. Unity's `CanvasScaler.scaleFactor`
is set at run time in Constant Pixel Size mode; in Scale With Screen
Size mode the scaler writes it every frame, so a game scales its
reference resolution instead — two owners of one number. Bevy's
`UiScale` is a resource, a multiplier on the window's scale factor for
all UI, changed by any system and taken by the next layout. Ours is
Bevy's: one multiplier for all the UI, apart from the project's rule
(`UiScaling`, Godot's stretch and Unity's Scale With Screen Size), so the
project owns how a screen shrinks the HUD and the player owns how big
they want it, and neither overwrites the other.

Rejected:

- **Changing `UiScaling` from the tick.** Its fields are the screen's
  rule: a "HUD size" made of `shorter_side` moves nothing on a screen
  the rule does not shrink (1280 × 720 with `grow` off), and
  `default.render.ron` names it — a hot reload of that file would
  replace the player's choice with the project's.
- **On `tick.window`**, where Godot keeps it. A window's requests are
  dropped in the editor, where the game view must show the HUD size the
  game sets; and the scale is the UI's — the 2D world and its cameras
  keep theirs. `tick.ui` already carries the other game-wide look a tick
  sets, the theme.
- **Taken in the frame it is set.** The frame's HUD screen is fixed
  before input so drawing and hit-testing cannot disagree (d155); a
  scale changed mid-frame would draw at one and have hit-tested at the
  other.
- **A scale per element or per screen** (Unity's per-canvas scaler).
  Our UI has one root, the screen (d054), and one scale; a menu that
  should not grow with the HUD is a game's own layout choice.

**Not yet**:

- **A panel that fits any screen.** The slider stops at 1.15 for a
  1280 × 720 window; the panel itself does not shrink or scroll to the
  screen. A game that sets a bigger scale itself, a smaller window, or a
  phone overflows it — a phone's 540-point landscape screen does at 1.0
  already, before this decision. Fitting it means the screen knowing
  the frame's points, which the tick is not handed yet.
- `UiSettings` is a second file because `Settings` cannot grow in a
  patch; folding it into `Settings` is a breaking change for a minor
  release, with a row in its migration. **Done in 0.6** (stage 173a):
  `Settings::ui_scale`, options format version 2.

**Pinned by**:

- `ui/controls/scale.rs` (scene): `1` until set; 0, negative, 0.2, 4.5,
  not a number and infinity are refused with the range and keep the
  last; 0.25 and 4 are taken; the same refused value asked again is
  remembered, not said again, until another is refused or one taken.
- `app/hud_screen.rs` (core): 1280 × 720 at 0.75 is 1706.7 × 960
  points, at 1.5 853.3 × 480; a phone's 1400 × 780 pixels at two a
  logical one and 1.25 is 432 points tall; a multiplier `check_scale`
  refuses is one.
- `app/hud_screen.rs` (core): a shot of the frame's size is the frame's
  `HudScreen`; one of 700 × 390 keeps its 1.5 times 390 / 540.
- `app/ui_input/scale_tests.rs` (core): a scale set between frames is
  the next frame's layout and hit test — 853.3 × 480 points, the
  button's drawn middle at 174 pixels lands and 330 does not; a refused
  one keeps 1.5; at 1.5 a resize to 700 × 390 recomputes 1.5 × 390 /
  540 and a click past the new edge misses.
- `tests/ui_scaling.rs` (core): through a real tick, the button's drawn
  middle lands at 116, 174 and 87 pixels at 1, 1.5 and 0.75, and the
  edges move with it; out-of-range scales from the tick hold the last;
  on a phone the multiplier times the shrink, and a resize takes both;
  on a screenshot at 1.5 the first and last lit pixels of the button's
  row land and the dark ones beside them do not; in the frame whose tick
  sets 1.5, a click 20 pixels in is hit-tested at 1 and a shot of that
  frame draws the button from pixel 16, the next frame's from 24, where
  20 misses.
- `options/screen/tests/hud_size.rs` (core): a step right is 1.05 at
  once, more stop at exactly 1.15, "HUD size 115%", the panel, Back and
  the tabs inside the window; Back writes `scale: 1.15` and the next
  run's `Settings::apply_saved` answers `None` (no display kept) but
  puts the HUD size back; a kept 40 is refused and answered `None`; with
  the button held over every pixel of the track for three frames each
  the scale stays 1 and the label follows the slider, and let go 90 %
  along it is 1.1 and holds; a game's 2.0 shows the slider and label at
  115 % and leaving the screen keeps nothing.
- `options/ui_settings.rs` (core): the file round-trips, another version
  is refused, one without `scale` reads as 1.
- Superseded by 173a: `UiSettings` and its file are gone; its decision's
  *Pinned by* lists what holds the HUD size now.
- `app/cursor/tests.rs` (core): Stop puts a game's 1.5 back to 1, with
  the cursor it asked for; a reload's end and start keep 1.25, and Stop
  after it puts back 1.
