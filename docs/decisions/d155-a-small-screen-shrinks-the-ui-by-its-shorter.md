# A small screen shrinks the UI by its shorter side

Amends *Screen-space UI is a `UiRect`, drawn in a second pass in pixels*
(d054), whose point was "physical pixels / window scale factor", and
*The editor's game view is the game's screen* (167), whose HUD scale was
the window's. Found on a real phone: the web demos' game screen is about
360 × 203 CSS pixels in portrait (the 16:9 canvas letterboxed) and about
700 × 390 in landscape, and HUDs authored on a 1280 × 720 window covered
half of it — the courtyard's 200-point minimap, its 34-point gem count,
the platformer's and breakout's lines.

- **One number per screen: physical pixels per UI point.** It was the
  scale factor; it is now `UiScaling::pixels_per_point(pixels,
  scale_factor)` (`fanalor-scene`, `ui/scaling.rs`): the scale factor,
  times the screen's shorter side in points over `shorter_side` while
  that is under one, but not under `min`. Everything that measured the UI
  in points takes that number: the layout (the size over it), the HUD's
  batch, the text's raster size (`text::prepare`), the cursor and fingers
  divided into points (`pointer_of`), the IME's rect.
- **Worked out once a frame, from one size.** `set_game_screen`, which
  already named the game's screen before anything reads input, makes the
  frame's `HudScreen` (`app/hud_screen.rs`) from one size: the editor's
  game view while it plays (167's `GameArea`, the size its target is
  made), else the editor's viewport (the size its next draw makes it),
  standalone the window's surface (its inner size before there is one),
  else a headless run's `with_screen` — at the window's scale factor, one
  headless. The controls' hit test and every draw of the HUD that frame
  read it, so a click lands on what is drawn under it at any size, and a
  resize or a new scale factor is taken the next frame by both at once. A
  headless screenshot makes it from its own size the same way. A screen
  with no area (a headless 0 × 0 screen) has no point to press: the
  controls sit the frame out. A minimised window is not one: standalone
  reads the surface's configuration, which keeps its last size while the
  window is 0 × 0, and the editor's game view has no area to give then.
- **Shorter side, shrink only, 540 by default, never under half.** A
  960 × 540 window or larger is drawn as before; 700 × 390 at 0.72; 360 ×
  203 would be 0.38, where 14-point text is about 5 CSS pixels tall, and
  stops at `min`, 0.5 by default — a 7-pixel line, and the HUD takes more
  of the screen instead. A game asks for another length, `0` for none,
  another floor (`min: 1` never shrinks), or `grow: true` for a HUD that
  grows on a big screen too — `ui_scaling: (shorter_side: 540, min: 0.5,
  grow: false)` in `default.render.ron`, or `App::set_ui_scaling` from
  code, the file winning when it names the field, as
  `physics_interpolation` does. `UiScaling::check` refuses a
  `shorter_side` over 16 384 points (no GPU draws a screen that wide) or
  a `min` outside (0, 1], with the reason: the engine reading the file
  keeps the defaults and says why, Project Settings will not save it, as
  for an MSAA of 8, and `set_ui_scaling` says so and draws a bad floor
  as the default one.
- **The editor reads the scale it drew with.** `UiFrame::hud_scale` is
  the scale the HUD over the viewport was drawn at this frame; the HUD
  pick (`picking.rs`), the inspector's parent rect and the bridge's
  `game_view.hud_scale` read it, so a small editor viewport shrinks the
  HUD exactly as a small window does — Unity's Game view and its
  `CanvasScaler` behave the same — and its picks still land.
- **What does not change.** Touch zones are percent of the screen
  (170a): they divide `Input::screen`, in pixels, and stay where they
  were. A render texture keeps its texel size; the `UiRect` showing it —
  the courtyard's minimap — is in points and shrinks with the rest.
  World-space text, sprites and cameras are not UI and are untouched.

**What the engines do.** Unity's `CanvasScaler` defaults to Constant
Pixel Size — a point is a pixel times the canvas's scale factor, on every
screen; its Scale With Screen Size mode scales by a reference
resolution, by width, height or a log-blend of the two (Match Width Or
Height), or by the smaller of the two ratios (Expand: the reference area
always fits) or the larger (Shrink: it always fills), up and down.
Godot's stretch mode defaults to disabled — a pixel is a pixel — and its
`canvas_items` mode scales the 2D canvas by a base size, `aspect`
choosing how the other axis is kept, also up and down. Ours scales by
default, because the phone the bug was found on is what a web demo is
opened on, and the rule is Unity's Expand with a square reference
(`shorter_side` × `shorter_side`): the smaller ratio, which is the
shorter side's, the same in portrait and landscape — where a 1280 × 720
reference shrinks a portrait screen by its width and a landscape one by
its height, by different amounts. Shrink only, unless `grow` asks: the
engine's HUDs are authored at the desktop's size, and a bigger monitor is
for more world, not bigger digits.

Rejected:

- **A scale component on a canvas entity** (Unity's shape). Our UI has
  no canvas: its root is the screen (d054). A per-project setting is
  what Godot does and what the editor, the player and the web build all
  read the same way.
- **A floor on the text alone** (text shrinking less than its boxes). A
  box that shrinks around text that does not overflows it; the floor,
  `min`, stops everything shrinking at once, so the HUD keeps its
  proportions and takes more of a tiny screen instead.
- **Scaling the HUD's pixels after drawing** (a render-target stretch).
  Text would be rasterized at one size and resampled to another, blurred;
  laying out at the scale keeps glyphs one texel a pixel (d054).
- **Each reader working the scale out for itself.** It was, at first:
  the draw from the surface or the viewport's target, the hit test from
  the window's inner size or the game view's rectangle — the same pixels
  most frames, different ones across a resize, so a click could miss what
  was drawn under it. One `HudScreen` a frame makes that impossible.

**Not yet**: nothing left. Changing the scale from a game's tick while
it runs (a "HUD size" option in a menu), which `App::set_ui_scaling`
could not, is d159's: `tick.ui.set_scale`, a multiplier on top of this
rule, taken by the next frame's `HudScreen` and kept by the options
screen
(`docs/decisions/d159-a-game-scales-the-ui-from-its-tick-on-top-of.md`).

**Pinned by**:

- `ui/scaling.rs` (scene): 1280 × 720 and 960 × 540 keep the scale
  factor; 700 × 390 CSS pixels at 3 device pixels each lay out 540
  points tall; portrait shrinks by its width; 360 × 203 stops at the
  floor, and a lower floor lets it go to 0.38; `grow` doubles 1920 ×
  1080; `OFF` and broken sizes or scale factors fall back; `check`
  refuses a long side and a floor that is no share, which draw at the
  default floor.
- `app/hud_screen.rs`, `app/ui_input/scale_tests.rs` (core): points are
  pixels over the scale; a scale factor that changes while the game runs
  moves the hit test with it; a screen with no area, or not a number,
  presses nothing and takes clicks again once it has a size.
- `app/ui_scaling.rs`, `draw/render_settings/tests.rs` (core): the file
  names it, else code, else the default; a long side or a bad floor in
  the file is refused with why.
- `tests/ui_scaling.rs` (core): a 200-point button in the corner is
  clicked at its far corner and missed a pixel past it at 1280 × 720, at
  0.72 a point on a landscape phone, at the floor on a letterboxed one;
  a screen that changes size takes the new scale; and on a screenshot at
  0.72, a click on the middle of the first and last lit pixels of the
  button's row lands and one on the dark pixels beside them does not.
- `game_input/tests/hud.rs` (core): the editor's game view shrinks the
  HUD and a click on its scaled middle still lands.
