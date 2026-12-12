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
  that is under one. Everything that measured the UI in points takes that
  number: the layout (the size over it), the HUD's batch, the text's
  raster size (`text::prepare`), the cursor and fingers divided into
  points (`pointer_of`), the IME's rect. So a click lands on what is
  drawn under it at any size: the scale is computed from the same pixels
  in the draw and in `update_ui_controls` — the window's surface
  standalone, the game view's size in the editor (167's `GameArea`), the
  `with_screen` size headless at a scale factor of one, and a headless
  screenshot's size.
- **Shorter side, shrink only, 540 by default.** A 960 × 540 window or
  larger is drawn as before; 700 × 390 at 0.72, 360 × 203 at 0.38. A
  game asks for another length, `0` for none, or `grow: true` for a HUD
  that grows on a big screen too — `ui_scaling: (shorter_side: 540,
  grow: false)` in `default.render.ron` (Project Settings validates it),
  or `App::set_ui_scaling` from code, the file winning when it names the
  field, as `physics_interpolation` does.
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

**What the engines do.** Unity's `CanvasScaler` "Scale With Screen
Size" scales a canvas by a reference resolution, matching width, height
or a log-blend of both, up and down. Godot's `canvas_items` stretch
scales the whole 2D canvas by a base size, its `aspect` choosing how the
other axis is kept, also up and down. Both pick by a resolution, which
is the right answer for a game shipped in one orientation and the wrong
one for a phone turned on its side: a 1280 × 720 reference shrinks a
portrait screen by its width and a landscape one by its height, by
different amounts. The shorter side is the one number that reads the
same both ways, and the length a HUD in a corner runs out of first. Both
engines grow by default; we do not, because the engine's HUDs are
authored at the desktop's size and a bigger monitor is for more world,
not bigger digits — `grow` is there for a game that wants it.

Rejected:

- **A scale component on a canvas entity** (Unity's shape). Our UI has
  no canvas: its root is the screen (d054). A per-project setting is
  what Godot does and what the editor, the player and the web build all
  read the same way.
- **Shrinking text less than boxes** (a floor on the text size). A box
  that shrinks around text that does not overflows it; a game that finds
  its words too small on a phone sets a smaller `shorter_side`, which
  shrinks everything less.
- **Scaling the HUD's pixels after drawing** (a render-target stretch).
  Text would be rasterized at one size and resampled to another, blurred;
  laying out at the scale keeps glyphs one texel a pixel (d054).

**Pinned by**:

- `ui/scaling.rs` (scene): 1280 × 720 and 960 × 540 keep the scale
  factor; 360 × 203 CSS pixels at 3 device pixels each lay out 540
  points tall; portrait shrinks by its width; `grow` doubles 1920 × 1080;
  `OFF` and broken sizes or scale factors fall back.
- `app/ui_scaling.rs` (core): the file names it, else code, else the
  default.
- `tests/ui_scaling.rs` (core): a 200-point box in the corner is laid out
  200 pixels wide at 1280 × 720 and 75 at 360 × 203; a button there is
  clicked through the scaled cursor and missed where the unscaled one
  would have hit it.
