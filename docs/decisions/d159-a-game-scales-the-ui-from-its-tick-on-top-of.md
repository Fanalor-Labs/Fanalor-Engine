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
  the multiplier. A headless screenshot multiplies the same way.
- **Refused like `UiScaling::check`.** `UiControls::check_scale` takes a
  number from `MIN_SCALE` 0.25 to `MAX_SCALE` 4 and says why not
  otherwise; `set_scale` says so with a warning and keeps the scale it
  had — not a number, zero, negative or past either end never reaches a
  draw. A quarter at a small screen's default floor is an eighth of the
  scale factor, 14-point text under two pixels; four times makes a
  200-point panel 800 pixels, past a 720-pixel window. The floor (`min`)
  bounds the screen's shrinking, not the player's choice: 0.75 on a
  phone already at the floor goes under it, as the player asked.
- **The game's, not the editor's.** The editor's Stop runs
  `UiFrame::set_game(None)`, which puts the scale back to 1, as it lets
  go of the cursor the game asked for: the HUD authored over the
  viewport is drawn at the project's rule again, and the next Play
  starts from 1 until its own game sets one.
- **Kept with the options, in a file of its own.** `UiSettings`
  (`options/ui_settings.rs`) holds `scale` in `ui.settings.ron`, beside
  `options.settings.ron`, in the player's folder (`localStorage` on the
  web); `Settings::apply_saved`, which a game already calls at start,
  applies it first. Not a field of `Settings`: that struct has public
  fields and no `#[non_exhaustive]`, so a game may build it field by
  field, and a field more breaks that build — not in a patch.
  `UiSettings` is `#[non_exhaustive]`, so it can grow. Same `VERSION`
  as `Settings`: the options' format moves as one. A kept scale
  `check_scale` refuses (a file edited by hand) is said and the UI is
  drawn as authored.
- **The options screen has the row.** The engine's
  `assets/prefabs/options.prefab.ron` gains a **HUD size** slider on its
  Display tab, 0.5 to 1.5 in steps of 0.05 (the prefab's range: a game
  restyles it), its value the scale. `OptionsScreen` applies it as it
  moves (`screen/hud_size.rs`) and keeps it on Back; a game whose own
  copy of the prefab has no part named `HUD size` simply has no row.
  The platformer opens the engine's screen from its pause menu, so it
  has the option with no code of its own; the arena keeps its older copy
  of the prefab, without it. Dragged, the panel grows around the
  screen's middle under the held pointer and the value settles: from
  80 % along the track, 1.3 lays it out to read 1 + 0.3 / 1.3, snapped
  to 1.25, which reads 1.24, snapped to 1.25 again. Toward 0.5 it
  settles more slowly, and the slider's own end holds it there.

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

- The options panel is 620 points tall: past a HUD size of about 1.16 it
  runs over a 720-pixel screen's top and bottom. The slider sits above
  the panel's middle, so it stays on screen up to the prefab's 1.5, and
  Escape, a pad's East and the keyboard's focus still reach Back; a
  panel that scrolls is not done.
- `UiSettings` is a second file because `Settings` cannot grow in a
  patch; folding it into `Settings` is a breaking change for a minor
  release, with a row in its migration.

**Pinned by**:

- `ui/controls/scale.rs` (scene): `1` until set; 0, negative, 0.2, 4.5,
  not a number and infinity are refused with the range and keep the
  last; 0.25 and 4 are taken.
- `app/hud_screen.rs` (core): 1280 × 720 at 0.75 is 1706.7 × 960
  points, at 1.5 853.3 × 480; a phone's 1400 × 780 pixels at two a
  logical one and 1.25 is 432 points tall; a multiplier `check_scale`
  refuses is one.
- `app/ui_input/scale_tests.rs` (core): a scale set in a frame leaves
  that frame's HUD screen and is the next frame's layout and hit test —
  853.3 × 480 points, the button's drawn middle at 174 pixels lands and
  330 does not; a refused one keeps 1.5; at 1.5 a resize to 700 × 390
  recomputes 1.5 × 390 / 540 and a click past the new edge misses.
- `tests/ui_scaling.rs` (core): through a real tick, the button's drawn
  middle lands at 116, 174 and 87 pixels at 1, 1.5 and 0.75, and the
  edges move with it; out-of-range scales from the tick hold the last;
  on a phone the multiplier times the shrink, and a resize takes both;
  on a screenshot at 1.5 the first and last lit pixels of the button's
  row land and the dark ones beside them do not.
- `options/screen/tests/hud_size.rs` (core): five steps right on the
  row are 1.25 and "HUD size 125%"; Back keeps it in `ui.settings.ron`
  and the next run's `Settings::apply_saved` puts it back with no
  `options.settings.ron`; a kept 40 is refused and the UI drawn at 1; a
  pointer held 80 % along the track settles at 1.25.
- `options/ui_settings.rs` (core): the file round-trips, another version
  is refused, one without `scale` reads as 1.
- `app/cursor/tests.rs` (core): Stop puts a game's 1.5 back to 1, with
  the cursor it asked for.
