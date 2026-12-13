### Added
- **A small screen shrinks the UI.** While the screen's shorter side is
  under 540 points (a logical or CSS pixel each) every UI point is made
  smaller by the same fraction, so a HUD authored on a desktop window
  keeps its proportions on a phone — down to half, past which text stops
  being readable: a ~700 × 390 landscape phone draws it at 0.72, the web
  demos' ~360 × 203 letterboxed screen at 0.5 (0.38 would make 14-point
  text 5 pixels tall), a 960 × 540 window or larger as before. The scale
  is worked out once a frame from one size and used by layout, drawing,
  text raster size, clicks, taps and the IME rect alike, in the window,
  the editor's game view (and its HUD pick and the bridge's
  `game_view.hud_scale`) and headless runs and screenshots; touch zones,
  already in percent, are unchanged, and on a screen with no area (a
  headless 0 × 0 screen) the controls sit the frame out. `ui_scaling:
  (shorter_side: 540, min: 0.5, grow: false)` in `default.render.ron`
  changes it (`0` turns it off, `grow` grows a big screen's HUD too; a
  length over 16 384 or a floor outside (0, 1] is refused with why), or
  `App::set_ui_scaling`, the file winning when it names the field;
  `UiFrame::hud_scale` is the scale the viewport's HUD was drawn at
  (docs/decisions/d155-a-small-screen-shrinks-the-ui-by-its-shorter.md).

### Changed
- **The courtyard's reference screenshot is re-digested** on purpose: at
  640 × 360 its HUD is now drawn at 360 / 540 of a point a pixel.
- **Existing projects' HUDs shrink on small screens.** A screen or an
  editor game view under 540 points tall now draws the UI smaller (the
  courtyard's 640 × 360 at 0.67, a 1280 × 720 window as before); a
  project that wants the old size everywhere sets `ui_scaling:
  (shorter_side: 0)`.
- **Breaking, `fanalor-core`:** `RenderSettings` has a new public field,
  `ui_scaling`, and no longer derives `Eq` (the floor is an `f32`): code
  that builds one field by field adds it (or uses
  `..RenderSettings::default()`), and code that needs `Eq` compares with
  `==`.
- **Breaking, `fanalor-physics2d`:** `SolverParams` has a new public
  field, `touching_distance`, and `Overlaps` a new one, `near` (the solid
  pairs touching without overlapping, each with the normal its contact
  would have, which `Overlaps::pairs` now includes): code that builds
  either field by field adds it (or uses `..Default::default()`).

### Fixed
- **A 2D solid pair a hair apart now touches**, as in Box2D v3 and the
  3D world: a pair overlapping or apart by no more than
  `SolverParams::touching_distance` (0.02) is touching for collision
  events, so a fast body a speculative contact stops exactly at a face —
  then bounced back, or landed — is reported. Before, whether its hit was
  reported was a rounding error's coin toss: breakout's ball bounced off
  bricks without breaking them, 275 of the bounces
  `games/breakout/tests/bricks.rs` shoots at the wall; now none, and a
  fast landing begins once and does not end. Sensors still touch only
  what they overlap, and `contacts()` (`tick.contacts`) is still the
  overlaps the solver resolved. The pairs it adds cost a 210-box pile
  about 5% a settling step against a distance of 0 (closed-form near
  tests, sleeping near pairs kept), and a cheaper event diff makes it
  12% faster than 0.5.1 all the same (`physics/pile/settle-210`, 339 →
  297 µs). 3D never had the hole, and has a test saying so
  (docs/decisions/d091-a-fast-body-is-stopped-ahead-of-the-solve-and.md,
  amended).
- **The courtyard's footsteps are heard on a phone, over the fountain.**
  A footstep was a 45–120 Hz thump, −29.4 dB(A) at its loudest: what an
  ear and a phone's speaker barely hear, so the fountain (0.8) drowned
  it. It now starts with a heel's tap, noise at ~1–4 kHz decaying over
  ~23 ms (−15.1 dB(A) at its loudest, same peak level), and the fountain
  is at 0.2: with the camera over the water and the feet its whole arm
  away (6 m from the feet), the loop sits 3.4 dB under a footstep, which
  `games/courtyard/tests/fountain.rs` pins.
- **A sleeping 2D body given another collider wakes.** Sleep compared
  only a sleeper's transform, so a ball shrunk while it slept on the floor
  kept the contact it went to sleep with; a changed collider now wakes it,
  as Box2D wakes a body whose shape changes.
