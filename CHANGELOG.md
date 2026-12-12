# Changelog

All notable changes, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/) — before 1.0, a minor version may
break the API.

## [Unreleased]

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
- **A release checklist, so no release ships half-done.** A *Release
  checklist* issue template (`.github/ISSUE_TEMPLATE/release.md`), opened
  once per release, holds every step as a box — before the release PR,
  the PR, after the merge (the tag, short Spanish notes) and after the
  release (the real phone, every sample, the editor, merged branches);
  `docs/RELEASE.md` says what each means. `cargo xtask release-check
  [--version X.Y.Z]` checks the mechanical ones, each `pass` or `FAIL`
  with its file and line: the workspace version and the lockfile; the
  changelog's dated heading under an empty `[Unreleased]`, its links and a
  breaking patch release saying so; every spot that names the current
  release (every site page's footer in both languages, the home and
  roadmap pages, the README's status, the bug template); no older
  version left on the site but its history pages and the places the
  rules allow (CSS, the home page's cards, a library's version); the same
  pages in every language and `website/check.py`; STATUS.md, the spec
  and plans deleted, each stage row's decision, the decisions' index;
  and no tag on origin yet (`--offline`: the local tags). Its rules are
  data (`docs/release-check.ron`); CI runs it on pull requests from
  `release/*` branches, for the version the branch names.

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
- **Breaking, `fanalor-physics2d`:** `SolverParams` has a new public field,
  `touching_distance`, and `Overlaps` a new one, `near` (the solid pairs
  touching without overlapping, each with the normal its contact would
  have, which `Overlaps::pairs` now includes):
  code that builds either field by field adds it (or uses
  `..Default::default()`).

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
- **The site's game pages fit a phone.** The game's box had a 240px
  minimum height, which its 16:9 shape turned into a 427px minimum width:
  wider than a 360px phone in portrait, cutting off its right side
  (courtyard's minimap, breakout's right wall). In landscape nothing held
  it under the screen's height, so the sticky header covered its top. The
  box is now never wider than its column nor taller than the visible
  screen (`svh`, `vh` where there is none) less the header, whose height
  `site.js` measures since it wraps on a phone; held by the height, it
  stays 16:9 and centred, and never narrower than 320px or its column. A
  Fullscreen button under each box (Fullscreen API, with Safari's
  `webkit` names) puts the game on the screen with an exit button inside;
  it is hidden where the browser has no element fullscreen, as on an
  iPhone. Fullscreen asks a phone for landscape
  (`screen.orientation.lock`), as a video player does, keeps it through
  the game's own fullscreen, and lets it go on the way out.
  `website/test/phone.mjs` checks the four pages in both languages at
  360×780 and 780×360, rotated and in fullscreen, and a 1280×200 window,
  on every pull request.
- Every site page's footer, in English and Spanish, says "Fanalor Engine
  0.5.1", not 0.5 (22 pages).

## [0.5.1] — 2026-12-12

0.5.1 pays the debt 0.5.0 left, stage by stage (164–172), with no new
subsystem: CI's software GPU is trusted again (Mesa 26.3), a readback that
fails is an error instead of a black picture, a lost GPU device stops the
drawing and says so instead of panicking, a headless server builds a
model's mesh colliders, the editor's game view is the playing game's
screen (cursor, size and a live HUD), touch zones are rectangles a finger
keeps for its life with a drag to look, both `cargo xtask new-game`
templates jump and play by touch (not yet tried on a real phone), the
courtyard plays by touch, and `new-game` refuses a name the workspace
already uses.

**This patch release breaks APIs**, against the rule at the top of this
file that before 1.0 only a minor version may: each such change is an
entry under Changed that starts with **Breaking** and says what to edit.
Scene files are unchanged (format version 2). Every stage is a row in the
README's roadmap, and every stage but 168 (the editor's leftovers, small
fixes described in its row) a decision in `docs/decisions/`; stage 172
played everything together before the release (decision 172).

### Added
- **The public site plays `courtyard`**, the 3D sample, alone in the page
  beside `platformer`, `breakout` and `dodge`
  ([fanalor.dev/Fanalor-Engine/courtyard.html](https://fanalor.dev/Fanalor-Engine/courtyard.html)).
  It plays by keyboard and mouse or a gamepad, and has new touch controls
  not yet tried on a real phone; its networked game needs a server, so
  only the solo game is hosted.
- **The web build has a size budget.** CI's web job holds the sandbox
  player's `release` wasm, gzipped at level 9, to
  `crates/fanalor-player/web/size-budget.txt` (6 863 507 bytes, today's
  size plus 5 %) and fails past it naming both; `cargo xtask web-size
  --budget FILE WASM` is the check, and `docs/WEB.md` says how to raise
  it on purpose
  (docs/decisions/164-ci-s-software-gpu-trusted-a-readback-fails.md).
- **A failed GPU test leaves its evidence**: the courtyard's frame tests
  print the adapter and driver that drew them and the engine's log, and
  write their shots as PNGs under `FANALOR_TEST_ARTIFACTS`, which CI
  uploads from a failed job. `fanalor_core::logging::init_captured` (the
  engine's logger writing only into the ring `logging::capture` reads),
  `Headless::adapter` and `fanalor_testkit::Evidence` are what they are
  made of.
- **A GPU soak workflow** (`.github/workflows/gpu-soak.yml`, by hand or on
  a push to `ci/gpu-soak*`): the courtyard's frame tests 30 times with
  lavapipe's defaults and 30 with `LP_NUM_THREADS=1`, every failure
  counted. A crash in it or in the bench job is backtraced, with Mesa's
  debug symbols when a package carrying the driver's build ID is found
  (none was for the runner's build yet). Three soaks on Mesa 26.2.4 put
  lavapipe's corrupted frames at 7 of 90 runs by default and 1 of 90
  with one rasterizer thread; the cause, a Mesa fault fixed in 26.3, is
  under Changed (decision 164).
- **`fanalor_render::upload_buffer`** makes a buffer with its contents
  unmapped and writes them through the queue, padded to 4 bytes; it
  replaces `create_buffer_init`, which a workspace `clippy.toml` now
  disallows (stage 165).
- **`GpuContext::poll`** polls the device, or answers
  `PollError::DeviceLost` without polling once it is lost; `clippy.toml`
  disallows `wgpu::Device::poll` elsewhere, and
  `fanalor_testkit::wait_idle` polls a test's bare device.
- **`fanalor_render::DeviceLoss`** (`reason`, `message`), from
  `GpuContext::loss`, with `is_lost` and `take_unsaid_loss`.
- **`App::with_device_lost(hook)`** runs once on the frame the GPU
  device's loss is noticed, with the world. The editor uses it to write
  the open scene's unsaved changes to `<scene>.recovered.ron` beside it.
- **`Headless::gpu()`**, the run's `GpuContext` once a screenshot made
  it.
- **`Headless::meshes()`** and **`Headless::models()`**: the 3D meshes and
  the glTF models a headless run has loaded — without a renderer, only
  the models a mesh collider names; **`Models::awaits_images(path)`**
  says whether a model's images still wait for a device (stage 166).
- **`Net::who(peer)`** names a peer as this end's session sees it:
  `PeerId::SERVER` is "the player" alone, "the host" on a listen server,
  "the server" on a dedicated server and to a client (which cannot yet
  tell that its server plays); any other peer is "peer n" on every end. The courtyard and the arena log players through
  it, so a game alone no longer says "the server plays"
  (docs/decisions/169-a-new-game-refuses-a-name-the-workspace-uses.md).
- **The Scene menu spawns 3D too**: Scene ▸ Spawn 3D is the hierarchy's
  Create ▸ 3D list — an empty, a camera, the three lights, the
  environment, a sprite and the five built-in meshes — read from one
  table, so the two menus cannot drift apart.
- **The bridge's `game_view`** shows the editor's game view or scene view
  and answers where the viewport is in the window, its HUD scale and
  whether it is the game's screen (`Command::GameView`).
- **`fanalor_core::CURSOR_OUTSIDE`**, (−1, −1), the cursor off the
  editor's game view; `Input::place_cursor` sets the cursor without
  counting movement, and `Input::on_cursor_outside` puts it off the
  screen.
- **`UiControls::wrote_face(button)`**: whether the controls' last update
  wrote the button's face.
- **`UiControls::idle()`** ends a frame the controls do not run: no
  click, change, submit or cancel, nothing hovered or held; faces, focus,
  an open list and the theme are kept.
- **`TouchZone::Area { left, top, width, height }`**, an on-screen
  button or any part of the screen as a rectangle in whole percent:
  `Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)`. One
  empty or past an edge is refused when a map is read or written
  (`MapError::BadTouchArea`); `TouchZone::is_valid` and `area` (square
  percent) say why
  (docs/decisions/170a-touch-zones-in-percent-a-finger-is-its-smallest-zones.md).
- **`Binding::TouchDrag { zone, axis, direction, scale }`**, a finger's
  look: the twin of `MouseMotion`, its drag this frame as a share of the
  screen's shorter side, per second, times `scale` — on 1200 × 600 a
  100 px drag in a 1/60 s frame reads 10 at scale 1 — a rate past no dead
  zone that turns alike at any frame rate. A bad scale is
  `BadMotionScale`, as the mouse's.
- **`Touch::previous`** (where the finger was when the frame began) and
  **`Touch::moved()`**; `Binding::touch_zone()` and
  `ActionMap::touch_zones()`.
- **`BindingKind::TouchDrag`**: a look's drag is its own kind in a
  rebinding row, so assigning a touch stick or button keeps it.
- **The templates jump, and the 3D one plays by touch** (not yet tried
  on a real phone). A new game's
  `Player` has a `jump_speed` — 6 units a second in 2D, which rises
  1.885 units, and 4.5 m/s in 3D, about a metre — and jumps off the
  floor when jump is pressed — asked
  for in `update`, done in the next physics step, never in the air. The
  `--3d` template's map looks by a finger dragged on the right half
  (`TouchDrag` on the camera's look actions) and jumps by a button low in
  it, `Touch(Area(left: 75, top: 55, width: 20, height: 35), Hold)`, which
  does not also look
  (docs/decisions/170b-the-templates-play-on-a-phone-and-jump-off-the-floor.md).
- **The courtyard has touch controls** (tested headless and in headless
  Chromium, not yet on a real phone). Its map walks by a thumb slid in
  the bottom-left corner — run held from the same dead zone, so the push
  is the speed, a full one a run — looks by a finger dragged on the right
  half (`TouchDrag` on the camera's look actions) and tags by a button
  low in it, `Touch(Area(left: 75, top: 55, width: 20, height: 35),
  Hold)`, which does not also look. The HUD's controls line names the
  touch screen from the first finger and the keys again from the next
  key or pad button (`courtyard::controls`). Networked, a client's finger
  becomes the same input a key does
  (docs/decisions/171-the-courtyard-plays-on-a-phone-its-stick-is-its-speed.md).

### Changed
- **CI's lavapipe is Mesa 26.3** (kisak-mesa PPA, through
  `.github/scripts/mesa.sh`, which refuses an older driver). Mesa
  26.2.4's llvmpipe wrote through a texture's freed sample-function
  table on its queue thread while a sampler was made: the crashes in
  CI's courtyard tests and benches, and probably their corrupted frames.
  Mesa 26.3.0 fixed it; `LP_NUM_THREADS=1` is dropped (decision 164).
- **Breaking, `fanalor-render`:** constructors that made a buffer with
  contents take the queue after the device — `Mesh2D::new`/`indexed`/
  `batch`, `Mesh3D::new`, `SkinnedMesh::new`, `SurfaceMaterial3D::new`,
  `PostPass::new`, `BloomPass::new`, `AutoExposurePass::new`,
  `LineBatch::upload`, `LayerPass::record`, `LightPass::add` and
  `FrameBuffers::create`, and in other crates `SpriteBatch::upload` and
  `Meshes::upload`. `read_rgba8`, `GpuTimer::collect`,
  `AdaptedExposure3D::readout`/`read_now` and `PickPass3D::collect` take
  the `GpuContext` in place of the device (and queue). `ReadbackError`
  and `ScreenshotError` have a new `DeviceLost` variant: code matching
  either exhaustively needs the arm.
- **A readback that fails is an error, not a black picture.**
  `fanalor_render::read_rgba8` returns `Result<Vec<u8>, ReadbackError>`;
  `Headless::screenshot` answers the new `ScreenshotError::Readback`;
  `UiFrame::capture_viewport` returns a `Result` and
  `capture_view_3d_inset` an `Option<Result<…>>`. Code matching
  `ScreenshotError` exhaustively needs the new arm.
- **`cargo xtask dist` builds with the `dist` profile**: fat LTO, one
  codegen unit. The shipped wasm is ~7 % smaller gzipped and ~7 % faster,
  the native binary ~16 % smaller; a shipped build's link takes minutes.
  `--release` (benchmarks, everyday builds) is unchanged, and
  `FANALOR_DIST_PROFILE=release` makes `dist` build with it (CI's web
  tests do)
  (docs/decisions/d154-shipped-builds-use-a-dist-profile-and-release.md).
- **Breaking, `fanalor-assets`: `ModelSinks`'s `textures`, `device` and
  `queue` moved into `images: Option<ImageSink>`**, so a model can load
  without a device (`None`: its images wait for
  `Models::install_images`). Code building a `ModelSinks` wraps the three
  in `Some(ImageSink { textures, device, queue })`.
- **Breaking, `fanalor-core`: `UiFrame::give_game_pointer` is
  `give_game_screen`**, same arguments: the area it names is now the
  game's screen while the game plays, not only where its buttons and
  wheel are read.
- **Breaking, `fanalor-scene`: `ui::mesh::batch` takes the
  `&UiControls`** after the scale, to draw unfaced buttons at rest; pass
  `&UiControls::default()` where no controls run.
- **In editor play, `Input::screen` is the game view's size** and the
  cursor is in its pixels; `tick.window.size()` stays the window's
  (docs/decisions/167-the-editors-game-view-is-the-games-screen.md).
- **A finger belongs to the smallest zone the map binds that it went
  down in, for its life**, so a jump button inside a look half does not
  also look; before, it drove every bound zone it was in. A zone the map
  does not bind (a raw "tap anywhere" read) still sees every finger in
  it. No shipped map nests zones, and every one reads as before. A finger
  on a screen of no size is in no zone until there is one.
- **`cargo xtask new-game`'s 2D game is a side-view character** (decided
  with the user): a `CharacterBody2D` with a box collider standing on a
  floor, walking left and right, falling by `tick.gravity` and jumping
  off the floor, as Godot's `CharacterBody2D` script does, instead of
  0.4's sprite moved in four directions. On a touch screen it walks by
  the bottom-left thumb and jumps by the bottom-right. Its scene, game
  and test are new; a game made before keeps its own. Guide chapter 3
  follows.
- **Arena's touch stick moves up and down** too.
- **The engine's input map walks up and down by the touch stick**:
  `move_up`/`move_down` bind `Touch(BottomLeft, Up/Down)`, so the
  platformer's ladders climb on a phone; the 3D template's map follows.
- **Breaking, `fanalor-core`:** `TouchZone` and `Binding` have a new
  variant each, `BindingKind` gains `TouchDrag` and `MapError`
  `BadTouchArea`, so an exhaustive
  `match` on them needs an arm; `Touch` has private fields and is no
  longer built by hand; `BadMotionScale` now says "a motion (the mouse's,
  or a finger's drag)".

### Fixed
- **The bones sample's knees bend.** Its walk clip keyed the shins as
  `shin_l` and `shin_r`, but a track names its entity by the path from
  the player and each shin hangs under its thigh, so the knees never
  moved and the player warned "nothing to animate" once; the tracks are
  `thigh_l/shin_l` and `thigh_r/shin_r` (stage 172's pass, decision
  172).
- **A touch starts the sound in a browser.** The web player spent its
  one ask on a touch's first contact, which the HTML standard (and
  Safari) does not count as activating the page, and ignored the lift
  that does: a touch-only player heard nothing. Every key down, both ends
  of a click and of a touch now ask until the page's `AudioContext`
  reports running; `fanalor_audio::Audio::is_running` (and
  `Output::is_running`) says whether it does (decision 171).
- **`cargo xtask new-game` refuses a name the workspace uses** before
  writing anything: a member package, library or binary (read from
  `cargo metadata`), a package in `Cargo.lock`, or a dependency the
  template gives every game; and a name cargo forbids a binary (`deps`,
  `build`, `examples`, `incremental`) or Windows a folder (`con`, `nul`,
  `com1`, …). `fanalor-platformer`, `xtask`, `log` and `deps` broke the
  workspace's build, `courtyard-server` overwrote the courtyard's server
  binary, `glam` made `cargo run -p glam` ambiguous. The error names what
  uses the name (decision 169).
- **A model's mesh colliders collide on a headless server.** A world
  with no renderer loads the models its mesh colliders name, without
  their images, so a ball on a `colliders: Mesh` floor rests on it
  instead of falling through; a renderer arriving later uploads the
  images and leaves the meshes alone
  (docs/decisions/166-a-model-loads-without-a-device-its-images-wait.md).
- **A lost GPU device stops the drawing**, natively and on WebGPU (where
  Chromium's ANGLE GL path destroys the device itself), instead of
  panicking in the paths stage 165's tests run: a buffer made with its
  contents, the next frame's uploads and passes, a poll. The game keeps
  running, its undrawn frames paced at 60 a second natively; the loss is
  logged once and, in the browser, the page's status line says "the GPU
  stopped; reload the page". A guarded close (the editor's "save
  changes?") goes at once, since the UI no longer runs. Only a
  destroy-style loss is tested; the poll that first meets a driver's own
  loss can still panic inside wgpu, and a lost WebGL2 context is not
  handled (docs/decisions/165-a-lost-device-stops-the-drawing.md).
- The editor's hierarchy no longer makes egui warn "changed id between
  passes" (and outline a row in red in a debug build) after a spawn, a
  despawn or a reparent: a row's ids follow its place in the tree, not
  the entity it shows.
- **A game playing in the editor reads the cursor and its HUD answers.**
  The cursor was in the editor window's pixels, lost while a mouse button
  was held, and the HUD's buttons, toggles and sliders never ran: the
  platformer's Save and Fullscreen did nothing. On the game view the
  cursor is in the view's pixels, the screen is the view, and the
  controls run on it (decision 167). Off it, and in an editor showing no
  game view, the cursor reads `CURSOR_OUTSIDE`; a view appearing or moving
  under the cursor is no movement; with no view the controls sit the
  frame out, so a click is not read again and a slider is not held over a
  pause.
- **A touch is not lost or doubled by the platform's quirks**: a
  finger whose lift was lost is ended when its id goes down again rather
  than held for ever; a cancelled finger ends where it last was, not at
  the cancel's position; a screen resized or turned under a finger is
  not read as a stick push or a drag; an action held through a touch
  binding (`HeldActions`, the bridge, `Headless::press`) holds one finger
  per zone and direction, placed already slid and lifted where it is,
  instead of one more finger with a shared id each frame — two touch
  actions held at once no longer fight over one finger, a held stick
  stays full when the screen grows, and a drag on its zone reads no
  move; a touch action pressed before a headless session's first step
  is pressed on its screen. A pixel exactly on an area's edge is on its
  side at any screen size.
- **An authored HUD shows its rest colours while editing**: a button no
  update has faced draws its `Normal` face, not its bare white sprite;
  the component is not written.

## [0.5.0] — 2026-12-09

0.5 adds 3D, stage by stage (132–162), as a second subsystem beside 2D in
the same engine and the same `World` — Godot's shape: its own transform,
cameras, depth-tested pass, materials, lights and physics, with the ECS,
scenes and prefabs, assets, the editor shell, audio, input, networking and
UI shared. With it a game is started with `cargo xtask new-game --3d`,
given glTF models, physics, mouse look and a third-person camera, lit,
animated, heard in 3D, played over a LAN or a dedicated server and shipped
to the web; `games/courtyard` does all of it. 2D draws as it did, but its
types are now named for their dimension and scene files are format
version 2 (see "Migrating from 0.4"). Every stage is a row in the README's
roadmap and a decision in `docs/decisions/` (the design is
`docs/decisions/3d-overview.md`); the guide (`docs/guide/`) covers each
from a user's side.

### Migrating from 0.4

0.5 renames the project, then the 2D types that now have a 3D twin. Old
scene files keep loading, and the renamed 2D types keep compiling with a
deprecation warning until 0.6; the project's rename has no aliases, and
the other breaking changes below need edits where a game uses them.

1. **Voltra is Fanalor.** 0.4 shipped as Voltra; nothing of the old names
   is kept as an alias.
   - Every `voltra-*` dependency is `fanalor-*` (`voltra-core` →
     `fanalor-core`, …), and `voltra_*::` paths are `fanalor_*::`.
     `voltra-physics` is `fanalor-physics2d` (the 2D crate, renamed for
     its 3D twin in the same release), so `voltra_physics::` is
     `fanalor_physics2d::`.
   - The binaries follow their crates: `fanalor-editor`, `fanalor-player`,
     `fanalor-server`, `fanalor-mcp` (an MCP client's configuration names
     the new one).
   - Environment variables: `VOLTRA_ASSET_ROOT`, `VOLTRA_SAVE_DIR`,
     `VOLTRA_KEEP_SCRATCH` and `VOLTRA_BLESS` are `FANALOR_ASSET_ROOT`,
     `FANALOR_SAVE_DIR`, `FANALOR_KEEP_SCRATCH` and `FANALOR_BLESS`; the
     old ones are no longer read. A game with no name saves under a
     `Fanalor` folder where it used `Voltra`.
2. **Code.** Build with warnings on and follow each deprecation note:

   | 0.4 (crates as renamed in step 1) | 0.5 |
   | --- | --- |
   | `Transform`, `Camera`, `Sprite`, `RigidBody`, `Collider` (`fanalor-scene`) | `Transform2D`, `Camera2D`, `Sprite2D`, `RigidBody2D`, `Collider2D` |
   | `WorldTransforms`, `world_matrix`, `world_transform`, `set_world_transform`, `parent_matrix` | `WorldTransforms2D`, `world_matrix_2d`, `world_transform_2d`, `set_world_transform_2d`, `parent_matrix_2d` |
   | `Camera2D`, `Vertex`, `Mesh` (`fanalor-render`) | `View2D` (no alias: it would collide with the scene's `Camera2D`), `Vertex2D`, `Mesh2D` |
   | `PhysicsWorld`, `CollisionEvent`, `Contact`, `RayHit`, `ShapeHit`, `PoseHistory`, `Rewound`, `Slide`, `JointBroken` (`fanalor-physics2d`, and `fanalor-core`'s re-exports) | the same names ending in `2D` |
   | `CharacterContact` | `CharacterContact2D` |
   | Clip properties `Translation`, `Rotation`, `Scale`, `LightColor`, `LightIntensity`, `LightRadius` | `Translation2D`, `Rotation2D`, `Scale2D`, `PointLight2DColor`, `PointLight2DIntensity`, `PointLight2DRadius` (the old names still read) |

3. **Files.** A version 1 scene, prefab or clip loads, renamed as it is
   read (`Transform` → `Transform2D`, `Camera` → `Camera2D`, `Sprite` →
   `Sprite2D`, `RigidBody` → `RigidBody2D`, `Collider` → `Collider2D`,
   overrides and variants included; the table is
   `crates/fanalor-scene/src/format/migrate.rs`), and the editor says once
   that the next save writes version 2. `cargo xtask migrate [FOLDER]...`
   rewrites every scene, prefab and clip under the given folders (by
   default each `build.ron`'s asset root) as an editor save would, and
   `cargo xtask migrate --check` lists what is out of date and fails — a
   line for CI. A 0.4 file holding a game's own component under a name 0.5
   gives the engine (`Sprite2D`, …) is refused with a message to rename it
   first.
4. **Networking.** The replication wire is version 6: every end of a game
   is rebuilt with 0.5, and a 0.4 peer is refused at the handshake.
5. **Next.** The deprecated Rust aliases are removed in 0.6, as each
   note says; a game that builds without deprecation warnings and passes
   `cargo xtask migrate --check` is ready for it.

The other breaking changes are below, each with what a caller changes.

### Breaking
- **Paired names** (stage 132): `Transform`, the scene's `Camera`,
  `Sprite`, `RigidBody`, `Collider` and `WorldTransforms` are
  `Transform2D`, `Camera2D`, `Sprite2D`, `RigidBody2D`, `Collider2D` and
  `WorldTransforms2D`; the hierarchy's `world_matrix`, `world_transform`,
  `set_world_transform` and `parent_matrix` end in `_2d`; in
  `fanalor-render`, `Camera2D` is `View2D`, `Vertex` `Vertex2D`, `Mesh`
  `Mesh2D`. The old names compile for 0.5 with a deprecation warning
  (`View2D`'s excepted) and go in 0.6. Clip properties
  `Translation2D`/`Rotation2D`/`Scale2D` and
  `PointLight2DColor`/`Intensity`/`Radius` read their old names too.
- **Scene format version 2**: components under their new names. A
  version 1 scene, prefab or clip still loads, renamed as it is read
  (overrides included); `cargo xtask migrate [--check]` rewrites a project.
  A 0.4 file holding a game's own component under a name 0.5 gives the
  engine (`Sprite2D`, …) is refused with a message to rename it.
- **Replication wire version 4**: the schema sends the new names, so a 0.4
  peer is refused at the handshake instead of connecting and matching no
  transform.
- **Replication wire version 5** (stage 134): `Transform3D` replicates,
  interpolated, by default, so a peer of the version before is refused
  rather than leaving every 3D entity where it spawned.
  `set_interest_points` takes any iterator of `Vec2`s, `Vec3`s or
  `InterestPoint`s — a non-empty `vec![Vec2]` compiles as before, but an
  empty `vec![]` no longer infers a type: call `clear_interest_points`.
  `interest_points` answers `InterestPoint`s; `InterestGrid::relevant`
  takes `InterestPoint`s.
- **A component name registered twice is refused**: the first type keeps
  it, the second is not registered, an error is logged, and
  `ComponentRegistry::refused` lists it.
- **A material file has a domain** (stage 137): `MaterialFile` gains
  `domain` (`Sprite`, the default, or `Surface`) and `standard`, and its
  `shader` may be empty; `Material` gains `domain` and `surface`. Every
  `.material.ron` written before still loads as the sprite material it
  was; code building a `MaterialFile` or `Material` field by field names
  the new fields (`MaterialFile::surface` makes a surface material).
- **Custom surface materials** (stage 138): `MaterialFile` gains
  `textures` and `lighting`, and a surface material may name a `shader`;
  `SurfaceSource` and `SurfaceTexturePaths` gain `custom`;
  `Material::build_surface` takes the shader's path and text;
  `Material::surface` answers a broken custom surface's standard block
  (its `error` still set). `SurfaceMaterial3D::new` and `is_current` take
  the custom shading (`None` for a standard surface),
  `SurfaceTextures` gains `custom`, `SurfaceKey` gains `shader` and
  `vertex`, `Scene3D` gains `time` and `FrameUniform3D::new` takes it.
  The file watch now reports `.wgsl` files, so editing a sprite or
  surface material's shader on disk reloads it.
- **GPU errors no scope catches are logged, not a panic** (stage 138
  review): `GpuContext::uncaptured_errors` counts them. A custom surface
  shader the GPU refuses draws its material's standard block.
  `SurfaceBank::prepare` takes the shader's `Arc`, and the bank keeps a
  custom shader while a material holds it. `CustomTexturePath::path` is
  an `Option` (a texture named with no image yet). A sprite material's
  uniform struct is declared 16-byte aligned, so one of a single `f32` or
  `vec2` runs on WebGL2.
- **A sprite material the GPU refuses draws plainly** (stage 138
  review): its pipelines are made in a validation scope, so a shader
  WebGPU's compiler refuses no longer invalidates the sprite pass.
  `material::validate` also refuses an `override` and what WebGL2 cannot
  run. `MaterialBank::is_refused` says which.
- **A headless device in a debug build panics on an uncaptured GPU
  error** after logging it (stage 138 re-review), so an engine bug fails
  its test; windowed and release, it is logged and counted. Distinct
  messages said are capped at 64.
- **Point and spot lights, several suns, sky and fog** (stage 139):
  every `DirectionalLight3D` now lights (up to four a view), not only the
  lowest entity's; `PointLight3D` and `SpotLight3D` are new, each mesh lit
  by the eight that matter most to it; every light has `layers` and
  `MeshInstance3D` `light_layers`. `Environment3D` gains `ambient_energy`,
  `background` (`Clear`, `Color`, `Gradient`) and `fog`. In
  `fanalor-render`, `Lighting3D::directional` is a `Vec` and gains
  `punctual`, `sky` and `fog`; `Instance3D` gains `lights` (a `Uint32x3`
  attribute at location 11); the frame's lights are a second uniform,
  `LightsUniform3D`, at group 0 binding 1, and `FrameUniform3D::new` takes
  the clear colour. `lighting3d::gather` answers a
  `Gathered3D`, and `DrawList3D::light` gives each instance its list.
- **Directional shadows, cascaded** (stage 140): `DirectionalLight3D`
  gains `shadows: Option<Shadows3D>` and `MeshInstance3D` `cast_shadows`
  and `receive_shadows` (true), so a struct literal of either needs the
  new fields; `default.render.ron` gains `shadow_resolution` (2048). In
  `fanalor-render`, `Lighting3D` gains `shadow` (`ShadowCascades3D`) and
  `Scene3D` `casters` (`ShadowCasters3D::NONE` for none); group 0 of the
  surface pipelines gains the shadow map and its comparison sampler
  (bindings 2 and 3), `LightsUniform3D` the cascades (6 624 bytes);
  `SurfacePass` gains `Shadow`; the third word of `Instance3D::lights`
  carries `RECEIVES_SHADOWS` above the directional bits.
  `Gathered3D` gains `shadow`, `unshadowed` and `shadow_problems`, and
  `DrawList3D` the casters.
- **Image-based light from an HDR sky** (stage 141): `Environment3D`'s
  `background` gains `Panorama(path: Path(...))`, an equirectangular Radiance
  `.hdr` drawn as the sky, and its `ambient` is an `Ambient3D` —
  `Color((r, g, b))`, written as the bare tuple every older file has, or
  `FromSky`, which lights by the background: a panorama's or gradient's
  irradiance (nine SH coefficients) and reflections (a GGX-prefiltered
  cube and a split-sum table), so metals reflect the sky. Read with the
  first frame that names it and on hot reload; missing or unreadable, the
  daylight gradient stands in, said once. `Environment3D` and
  `Background3D` are no longer `Copy`; `Environment3D::ambient_light`
  answers an `Option`. `default.render.ron` gains `radiance_size`
  (256 natively, 128 on WebGL2 when left out). In `fanalor-render`,
  `Lighting3D` gains `sky_light` and `Sky3D::Panorama`, `Scene3D`
  `environment` (`Renderer::environment_map` makes one); group 0 gains
  the cube, the BRDF table and their sampler, the light block the SH
  (6 784 bytes). `fanalor-assets` gains `Panoramas`; `Gathered3D` gains
  `sky_ambient`. The workspace `image` gains `hdr`.
- **3D exposure API** (stage 142): `Camera3D::look` takes the project's
  `LightUnits`; `Look3D` gains `exposure` and `eye` (a struct literal
  needs `..Look3D::NEUTRAL`); `PostPass::record_as` and `BloomPass::add`
  take an `Exposed` (`Exposed::SIMPLE` for what they did). No scene or
  file format changes.
- **Physical light units and exposure** (stage 142): `default.render.ron`
  gains `light_units: Simple | Physical` (Simple by default). It changes
  only how lights are shown and typed — a light, environment or material
  still stores `energy`, the photometric value over K = 1.2 · 2¹⁵ — so no
  scene is migrated and switching changes no pixel. Under Physical the
  inspector shows lux, lumens and candela, nits, and reads
  `Camera3D::exposure`: `Manual { ev100 }` (15 by default, unwritten) or
  `Auto { min_ev100, max_ev100, compensation, speed_up, speed_down }`,
  metered and adapted on the GPU — black left out of the meter, bloom's
  threshold following the exposure, EV100 held in −20..40, a field left
  out of an `Auto` read as its default. Project Settings ▸ Render has the
  switch; the game view shows the EV100; the MCP's `scene_read` answers
  `light_units` and each light's `photometric` value. In `fanalor-render`,
  `Look3D` gains `exposure` and `eye`, `PostPass::record_as` an
  `Exposed`, and the renderer `set_exposure_seconds`, `reset_exposure`,
  `exposure_readout`, `read_exposure_now` and `auto_exposure_falls_back`;
  `Camera3D::look` takes the project's `LightUnits`; core exports
  `read_render_settings`. Simple units draw every shipped 3D scene byte
  for byte as 141 did. `scenes/lights3d.ron` and `shadows3d.ron` are
  rewritten as `cargo xtask migrate` writes them (numbers only).
- **`voltra-physics` is `fanalor-physics2d`** (stage 148; it was
  `fanalor-physics` on `main` between the project's rename and 148): the
  crate, its path and `voltra_physics::` are renamed, and its dimensioned
  types end in `2D` — `PhysicsWorld2D`, `CollisionEvent2D`, `Contact2D`,
  `RayHit2D`, `ShapeHit2D`, `PoseHistory2D`, `Rewound2D`, `Slide2D`. The
  old type names compile for 0.5 with a deprecation warning, in
  `fanalor_physics2d` and in `fanalor_core`'s re-exports; a manifest
  naming `voltra-physics` must name `fanalor-physics2d`.
- **3D rigid bodies** (stage 148): `RigidBody3D` and `Collider3D` (sphere,
  box, capsule, cylinder, convex hull, triangle mesh) in `fanalor-scene`,
  registered, inspected and saved; the new `fanalor-physics3d` steps them
  in core's fixed tick after 2D, only while a 3D body exists, with
  `PhysicsMaterial`'s friction and restitution. `App` gains `gravity_3d`,
  `physics_3d` and `physics_3d_mut`. A body — 2D or 3D — may now have
  children that take no part in physics (they follow it); a body or a
  collider is still refused as a child, and `HierarchyError::PhysicsBody`
  says "a body or a collider cannot be a child".
  `PhysicsWorld3D::step_on` steps on a caller's job pool (core hands it
  the 3D draw list's), `steps()` counts steps since the last reset, and
  `Headless::physics_3d` reads the world. An entity whose transform cannot
  be a world pose (parented, missing, non-finite, a zero rotation) is left
  out with one warning; a non-finite velocity starts from rest.
- **3D compounds, sleep and events** (stage 149):
  `ColliderShape3D::Mesh` gains `convex` (serde default false: files
  load unchanged; a struct literal or pattern names it).
  `hierarchy::takes_part_in_physics` is `must_be_root` and lets a
  `Collider3D` be a child; `HierarchyError::PhysicsBody` says "a body, or
  a 2D collider, cannot be a child". `Touch` lives in `fanalor-scene`
  (`fanalor_physics2d::Touch` and `fanalor_core::Touch` still name it),
  and so does `SleepParams` (`fanalor_physics2d::SleepParams` and
  `fanalor_physics3d::SleepParams` still name it).
  In `fanalor-physics3d`: `step` returns `Stepped`, `Narrow::collide`
  `Collided`, `SolverBodies::gather` and `mass::of` take the step's sleep
  and a body's colliders, `Placed` loses `offset` for `owner`, `frame`,
  `local`, `sensor`, `layers` and `material`, `Contact3D` gains `body_a`,
  `body_b`, `friction` and `restitution`, and `ShapeError::MeshFile` is
  `NotLoaded`. `UiFrame::mesh_bounds` is `UiFrame::meshes()`.
- **Pose interpolation** (stage 150): `RenderSettings` gains
  `physics_interpolation` (a struct literal names it; files load
  unchanged, off). `WorldTransforms2D::recompose_seen_from` is
  `recompose_drawn_seen_from` and composes the drawn pose; `seen_from`
  and `from_world` stay the stored one. `camera::placement`, and so a
  camera's view, place a camera where it is drawn.
- **Mouse look** (stage 151): `Binding` gains `MouseMotion { axis,
  direction, scale }` and `BindingKind` `MouseMotion` (an exhaustive
  match names them); `Binding`'s `PartialEq`/`Eq`/`Hash` are written by
  hand (the scale compared by its bits). `window::Abilities` gains
  `lock_needs_gesture` (a struct literal names it). An input map with a
  motion scale that is not a number above zero is refused when read and
  when saved (`MapError::BadMotionScale`). `rebind`, `conflicts`, `bind`
  and `unbind` treat a mouse axis at another scale as the same control
  (`bind` replaces it). `Input::saw_gesture` no longer counts Escape.
  `drive_action` and `UiFrame::hold_action`
  drive an action's first binding that can be held, skipping the mouse's
  motion. Input map files are otherwise unchanged (still version 1).
- **3D characters and queries** (stage 152): `CharacterContact` is
  `CharacterContact2D` (the old name compiles, deprecated). The 2D
  queries' `QueryFilter` is `fanalor_scene::QueryFilter`, shared with 3D
  and re-exported where it was, unchanged for 2D (in 3D its `exclude`
  also matches a collider's owner, so excluding a body excludes its
  compound).
  `SolverParams` (3D) gains `continuous` and `Placed` gains `reach` (a
  struct literal names them); `ShapeCache::lookup` and
  `shape::build_unstored` are new, and `colliders::poses` is a free
  function. Camera rigs and the audio now run after the frame's steps
  and the pose blend, not before them: a rig aims at this frame's drawn
  pose, a frame sooner than it did, and a rig under an interpolated
  parent is placed against the parent's drawn pose. A slope at exactly
  `floor_max_angle` is a floor in both dimensions (0.01 rad of slack,
  `fanalor_scene::floor_angle`); camera pitch and yaw limits written high
  to low hold as written low to high. `continuous::predict` answers a
  `Predicted` and `Collided` gains `reaching`. No scene or file format
  changes.
- **3D joints** (stage 153): `fanalor_physics2d::JointBroken` is
  `JointBroken2D`; the old name compiles for 0.5, deprecated, and
  `fanalor_core` re-exports both. `Tick` gains `broken_joints_3d` and
  `UiFrame` `physics_3d()`. `fanalor_physics3d::step::Stepped` gains
  `broken`, `Settle` `driven` and `joints`, and `SolverParams` (3D)
  `joint_damping_ratio` (a struct literal names them). No scene or file
  format changes.
- **3D animation** (stage 154): `Property` gains `Light3DColor`,
  `Light3DEnergy`, `Light3DRange` and `MeshColor` (an exhaustive match
  names them; clip files are unchanged). `RonAsset` gains `type Importer`
  (`NoImport` for a type read only from its own files), and
  `RonAssetError` gains `Imported` and `Import`. In `fanalor-gltf`,
  `Outline` gains `animations` and `Limits` `animations` and
  `animation_keys` (a struct literal names them), and `Ignored::Animations`
  is gone: a file's animations are read. `ModelImport` gains `looping`
  (files load unchanged).
- **Skeletal skinning** (stage 155): in `fanalor-render`, `MeshData3D`
  gains `skin` (`Vec::new()` for a rigid mesh), `MeshDraw3D` `skin` and
  `Scene3D`/`IdScene3D` `skins` (`None` and `&[]` draw as before), and
  `MeshDataError` `SkinLength`. In `fanalor-gltf`, `Node` gains `skin`,
  `Primitive` `joints` and `weights`, `Model` `skins` and `GltfError`
  `Skin`; `Ignored::Skins` is gone: a file's skins are read. In
  `fanalor-scene`, `Draw3D` gains `skin`, `DrawList3D` `skins`, and
  `model::scene_file` takes the model's skins. A struct literal names
  the new fields; scene files are unchanged (`Skin3D` is new, nothing is
  renamed).
- **Replication wire version 6** (stage 156): `Transform3D` travels as
  `Transform3DWire` (23 bytes where it was 40), so a peer of version 5 is
  refused at the handshake. A rotation arrives within 1.5 × 10⁻⁴ rad of
  the one sent, not bit for bit; translation and a uniform scale are
  exact. `Prediction::step` is `step_with` with no settle step;
  `tick.predict` now re-derives a predicted `CharacterBody2D`'s or
  `CharacterBody3D`'s contact after a correction and before the replay
  (`refresh_contact`), so a game predicting a character moved by
  `move_and_slide` snaps on a slope as the server did. No scene or file
  format changes.
- **2.5D** (stage 157): `Draw3D::material` is a `DrawSurface3D`
  (`Default`, `Material(handle)` or `Sprite(SpriteSurface3D)`; `.material()`
  gives the handle it held). `DrawList3D::rebuild_from` takes `Stores3D`
  (`rebuild` is unchanged). `mesh_instance3d::resolve_world` loses its
  `warned` set: a render texture named as a surface's image is loaded and
  drawn rather than left empty and warned about. The editor's `Ray3D` is
  `fanalor_scene::camera3d::Ray3D`. Scene files are unchanged (`Sprite3D`
  and `UiFollow` are new).
- **3D audio** (stage 158): `audio_listener::position` is the *2D*
  listener's point — the first active listener placed in 2D, or with no
  transform — so a scene whose only listener is 3D gives it `None`
  (`active` still names the first of either). The missing-listener line
  is said per dimension, and only when a positional source of that
  dimension sounds. No scene or file format changes.

### 3D rendering
- **The depth pass** (135): `Camera3D` and `MeshInstance3D` draw through a
  reversed-Z `Depth32Float` pass with an infinite far plane, culled on the
  CPU and instanced by mesh and material; built-in meshes (`builtin:cube`,
  `sphere`, `plane`, `capsule`, `cylinder`), a missing mesh drawn as a
  magenta cube and warned once.
- **One frame, both worlds** (136): 2D and 3D cameras draw by priority,
  3D before 2D at a tie; a shot over one of the other dimension is an
  overlay that clears transparent; the HUD once, last. A 3D shot is HDR
  (`Rgba16Float`), multisampled (`msaa` in `default.render.ron`, 4 by
  default) and tone mapped (AgX, or `Reinhard`, `Aces`, `None`); a 3D
  camera can draw into a render texture.
- **Surface materials** (137–138): one `.material.ron` format with a
  `domain`; `Surface` is glTF's metallic-roughness standard — base colour,
  metallic, roughness, normal, occlusion and emissive maps, alpha mask or
  blend, double-sided, unlit, a UV transform — lit by Filament's BRDF. A
  custom surface writes a WGSL `surface()` that may start from the
  standard, with its uniforms and up to four named textures, lit or
  unlit; checked with naga when it loads, drawn as its standard block
  with the error shown when broken, and hot reloaded with its `.wgsl`.
  Every pass — main, shadow, ID — runs the material, so a cut-out casts
  and picks as it is drawn. The inspector edits a material's file, with
  a live lit preview.
- **Lights and the environment** (137, 139): `DirectionalLight3D` (up to
  four a view), `PointLight3D` and `SpotLight3D` with light layers, each
  mesh lit by the eight that matter most to it — the forward model WebGL2
  can run; `Environment3D` with an ambient, a colour or gradient sky and
  height fog.
- **Cascaded shadows** (140): one sun a view casts shadows through 1–4
  cascades, fitted to spheres and snapped to texels, filtered by PCF;
  `cast_shadows`/`receive_shadows` per mesh, cut-out shadows, the
  project's `shadow_resolution`.
- **Image-based light** (141): an equirectangular `.hdr` panorama drawn as
  the sky and, with `ambient: FromSky`, lighting by nine SH coefficients
  and a GGX-prefiltered cube, so metals reflect the sky; made by fragment
  passes (no compute), reloaded with the file.
- **Physical light units and exposure** (142): `light_units: Simple |
  Physical` changes how lights are shown and typed — lux, lumens and
  candela, nits — never what a file stores; `Camera3D::exposure` by EV100,
  manual or adapted on the GPU; the editor's switch, unit fields and EV100
  readout.

### Models
- **glTF** (143): the new `fanalor-gltf` reads `.gltf` and `.glb` from
  bytes — every accessor checked, counts and bytes capped, URIs confined to
  the asset root, Draco, meshopt, KTX2 and WebP refused by name, MikkTSpace
  tangents made when missing. `fanalor-assets`' `Models` stores a model's
  primitives, surface materials and PNG or JPEG images under sub-asset
  paths (`models/crate.glb#Mesh0/Primitive0`), loaded on demand, natively
  and from the web pack, and hot reloaded under the handles they had.
- **A model is a prefab its file generates** (144): one entity per node
  (`Transform3D`, a `MeshInstance3D` per primitive, `KHR_lights_punctual`
  lights, inactive cameras), its records named by node paths so an
  instance follows a re-export keeping its overrides, and a lost override
  is reported. Import settings beside the file (`crate.glb.import.ron`:
  `scale`, materials by name, `colliders`, `looping`) re-sync every
  instance when saved. The asset browser draws a model's tile and
  instantiates it.
- **Animations** (154): a model's animations play as clips
  (`hero.glb#Animation0`, `hero.glb#Animation/Walk`) over its entities by
  path, through any `AnimationPlayer` or animator state — `CUBICSPLINE`
  cut into linear keys within 10⁻⁴ —, read-only and reloaded with the
  model; a channel the engine cannot read is said once. The inspector's
  *Add animation player* on a 3D entity, and a menu of a model instance's
  animations.
- **Skeletal skinning** (155): a glTF skin is imported and its mesh bent
  on the GPU by up to 256 joints, four a vertex, on WebGPU and WebGL2.
  Joints are the model's own entities, named by `Skin3D` by path, so every
  instance binds its own and clips, the gizmo or a game move them; a
  skinned mesh is culled by its posed joints, casts its shadow and picks as
  drawn, and the 3D view shows the selected skin's bones;
  `scenes/skinned3d.ron` walks `models/walker.gltf`'s leg.

### Physics
- **3D rigid bodies** (148–149): the new `fanalor-physics3d` over `parry3d`
  geometry steps `RigidBody3D` and `Collider3D` (sphere, box, capsule,
  cylinder, convex hull, triangle mesh) with 2D's TGS Soft solver, after
  2D in core's fixed tick and only while a 3D body exists. A `Collider3D`
  under a body joins its compound, one under none is static; bodies sleep
  by island; `CollisionLayers` and `Sensor` work as in 2D;
  `Tick::events_3d` hands out `CollisionEvent3D`s once per begin and end.
  A model's import settings give its meshes colliders, and play mode's
  Stop restores a simulated 3D compound. CI's
  `physics3d-gate` holds a ten-box stack and a 1000-body pile to their
  numbers.
- **Queries, characters and the camera rig** (152): `query3d::{ray,
  shape_cast, overlap}` through the `QueryFilter` 2D shares; fast bodies
  stopped before thin walls; `CharacterBody3D` cast and slid by
  `move_and_slide` — steps, snap, slopes at constant speed, pushing crates,
  carried by a moving floor; `CameraFollow3D` in the third person on a
  spring arm that comes in front of walls, or the first person, turned by
  look actions (`yaw()`, `flat_basis()` and `turn()` for a game).
  `Tick::physics_3d` and `Tick::gravity_3d`; `fanalor_core` re-exports
  `physics3d` and `query3d`. The inspector offers "Make character" on a 3D
  collider and "Add follow" on a `Camera3D`.
- **Joints** (153): `Joint3D` — fixed, hinge, ball (cone and twist),
  prismatic, distance and mouse — solved in every sub-step with limits,
  motors and springs, a hinge's limit held with its anchors so a door stops
  dead; breaking raises `JointBroken3D` once (`Tick::broken_joints_3d`);
  joined bodies collide only with `collide_connected`; `query3d::mass`
  gives what a body weighs.
  The editor has an inspector per kind, gizmos for anchors, axes and
  limits, and a play-mode drag.
- **Both dimensions**: a 2D or 3D body may have children that take no part
  in physics (148); with `physics_interpolation: true` in
  `default.render.ron` (150) every body, character and `InterpolatedPose`
  entity is drawn between its last two ticks, so a 60 Hz simulation moves
  smoothly on a 144 Hz display, while game code, physics and the network
  read the tick's pose (`reset_interpolation` for a teleport); what draws
  reads `WorldTransforms2D::drawn` or `WorldTransforms3D::drawn`;
  `App::set_physics_interpolation` and the inspector's "interpolated pose"
  checkbox; camera rigs of both dimensions aim at this frame's drawn pose
  (152).

### Input, animation and 2.5D
- **`Transform3D`** (133): translation, a quaternion and a scale, shown as
  Euler degrees kept as typed; the hierarchy composes either transform,
  and a prefab instance is placed by whichever its root has (`Placement`).
- **Mouse look** (151): `Input::mouse_motion`, the mouse's raw motion,
  bound as `Binding::MouseMotion` to look actions beside the right stick
  and read at the stick's rate at any frame rate; `set_cursor_grab`
  (`Locked`, `Confined`) and `set_cursor_visible` from a tick, let go of on
  focus loss; the browser's pointer lock after a click; in the editor the
  game view holds the cursor after a click and Escape gives it back.
  `fanalor-core`'s `mouse_look` example (`mouse_look.build.ron`).
- **3D animation** (134, 154): `Translation3D`, `Rotation3D` and
  `Scale3D` keys, mixed the short way in crossfades, trees and layers;
  `Light3DColor`, `Light3DEnergy`, `Light3DRange` and `MeshColor`; the
  Timeline's record mode keys a 3D gizmo drag.
- **2.5D** (157): `Sprite3D` — a texture or atlas frame as a quad in the 3D
  pass, billboarded `Full` or `YAxis`, alpha mask or blend, shaded or
  unlit, casting a cut-out shadow, picked by its pixels, animated as
  `Sprite2D`; a surface material showing a `.rendertexture.ron`, so a 2D
  scene plays on a 3D screen; `UiFollow` keeping a `UiRect` over an
  entity, a name tag hidden behind the camera;
  `Camera3D::world_to_viewport` and `viewport_to_ray`;
  `scenes/sprites3d.ron` shows all three.

### The editor in 3D
- **The 3D view** (145–147): a `2D | 3D` switch remembered per scene
  (`editor.ron`'s `default_view` for a new one); a camera that flies,
  orbits, pans, frames with F, looks along an axis and turns orthographic;
  a fading ground grid; a preview sun and sky where the scene has none,
  never saved; View ▸ Cascade debug view; a click picks what is drawn
  through a GPU ID pass, a box selects what lies inside it, a prefab or
  model dropped from the browser lands on the surface under the pointer,
  the selection outlined; move, rotate and scale gizmos at a constant
  screen size with Local/Global, Pivot/Centre and snapping, Escape
  mid-drag putting everything back (in the 2D view too); frustum, light,
  cone and sound overlays, and a selected camera's picture in an inset.
- **Every 3D component** is inspected, saved and reachable through the
  registry, so the MCP server and the bridge see it; Project Settings ▸
  Render edits `default.render.ron`. The bridge gains `view_camera_3d`, a
  3D `drag`, `camera_inset`, `instantiate` and `prefab_create` (MCP
  `editor_view_camera_3d`, `editor_instantiate`), and CI drives the
  editor's 3D view through it (`tests/place3d.rs`).

### Audio and networking
- **3D audio** (158): an `AudioSource` on a 3D entity is heard by the 3D
  listener — 2D's falloff over the distance in metres and an equal-power
  pan from its direction, so a sound on the right stays in the right ear
  however the camera turns; 2D and 3D each have their own listener.
  `TickAudio::play_at` (160) plays a one-shot where an entity is, in either
  dimension.
- **3D replication** (134, 156): `Transform3D` replicates, interpolated,
  by default; interest places a 3D entity on the ground plane and tests a
  3D distance (`InterestPoint`). `replicate_as::<T, Wire>()` gives a
  component a smaller wire form: `Transform3DWire` takes 23 bytes where it
  took 40, its rotation as the smallest three within 1.5 × 10⁻⁴ rad.
  `PoseHistory3D` and `tick.net.rewound_3d` test a shot where its shooter
  saw the target, a body's compound included. A predicted character's
  contact is re-derived before a replay, in both dimensions
  (`refresh_contact`), and the prediction tells a replay from a first pass
  (`Pass`, `Tick::predict_with_pass`, 161). `ReplicationServer::replicated`
  names every entity with a net id. The editor's Network window draws a 3D
  map from above with 3D interest points and counts each client's 2D and
  3D entities; the bridge's `net_play` answer gains `replicated_2d` and
  `replicated_3d`.

### Games and tools
- **`cargo xtask migrate [FOLDER]... [--check]`** (132): scenes, prefabs
  and clips rewritten in the current format, or listed and failed; CI runs
  the check over `assets/` and `games/`.
- **`cargo xtask new-game --3d`** (159): the same game crate from 3D
  defaults — a `CharacterBody3D` walked where its `CameraFollow3D` camera
  looks, the listener on the camera, a shadowed sun, a sky, crates, mouse
  look while a click holds the cursor, `physics_interpolation` on and the
  editor in its 3D view. Nothing records the dimension; the 2D template is
  unchanged.
- **`games/courtyard`** (160–161), the 3D sample: walk a walled courtyard
  in the third person with mouse look, push crates, swing a hinged door,
  take gems; a skinned character blends idle, walk and run, a `Sprite3D`
  NPC wears a `UiFollow` tag, a minimap and a TV's 2D game draw through
  render textures, footsteps and a fountain are heard in 3D. Every asset is
  generated by committed code (CC0). It plays alone, hosted, through its
  lobby with LAN discovery, on its `courtyard-server` and in the browser
  over WebSocket; the server owns the crates, door and gems, a client
  predicts its own character, and a lag-compensated tag stuns.
- **`dist` packages a game's server** (161): `build.ron`'s `game: (…,
  server: "BIN")` builds a dedicated server into `dist/<name>-server/`;
  courtyard and arena name theirs. `dist --web` builds only the game's
  bin to wasm (`--bin`).
- **Benchmarks**: `courtyard_frame` (a whole frame, on the wall clock and
  the GPU timer), `draw3d`,
  `lights3d`, `shadows3d`, `skinning3d`, `physics3d` and `replication3d`.
  `Headless::set_gpu_timing`, `gpu_timing_supported` and `gpu_timings`
  time a windowless run's passes on the GPU (160).
- **The public site** (`website/`): guide, changelog, roadmap and
  contributing, in English and Spanish, with `platformer`, `breakout` and
  `dodge` playable in the page, at
  [fanalor.dev/Fanalor-Engine](https://fanalor.dev/Fanalor-Engine/).
- The sample games restart: `R` in `platformer` (and a respawn after a
  fall), a new round in `dodge`, a new level in `breakout`, whose ball now
  waits on the paddle until launched.

### Changed
- Renamed the project from Voltra to Fanalor (breaking, with no aliases:
  "Migrating from 0.4", step 1). Crates are `fanalor-*`,
  binaries follow them, and the public site is
  <https://fanalor.dev/Fanalor-Engine/>. Environment variables
  are `FANALOR_ASSET_ROOT`, `FANALOR_SAVE_DIR`, `FANALOR_KEEP_SCRATCH` and
  `FANALOR_BLESS`. The git tag `v0-cpp-final` is unchanged, and LAN
  discovery packets still start with the magic `VLDS`.
- `docs/ARCHITECTURE.md` is split: it keeps the principles, layers and
  frame and indexes `docs/decisions/` (one decision per file, the 3D design
  in `3d-overview.md`) and `docs/api-notes/` (one file per library).

### Fixed
- The web player focuses its canvas on a click, and the arrow keys and
  Space no longer scroll the page around it.
- A client's interpolation clock no longer runs past the newest snapshot
  it holds when the server stalls or falls behind real time. It drew
  nothing there, and the view time its inputs carried named a tick the
  server had not reached, so lag compensation tested those shots at the
  present, unrewound (the arena match test's rare "rewound 0.0 ticks").
- `cargo xtask dist` refused to repackage a game's server over a previous
  build that a CI cache had stripped of its files (its empty asset
  folders left, its `build.ron` gone): a folder holding no file at all
  counts as empty now. A file anywhere in it still refuses.

Found by the dogfood pass on the editor (stage 162):
- A game played in the editor's game view never got a mouse click or the
  wheel: egui kept them. Mouse look could not take the cursor and a click
  to fire did nothing. Presses and the wheel over the game view, and every
  release of a button the game holds, now reach it — not a click on a
  menu, popup or window egui draws over the view.
- Cutting a prefab from a selection that holds an instance (a glTF model
  on a cart, say) left that instance one in its own right. The next sync,
  on opening the scene, gave the cart a second copy of the model and
  warned that "an instance's root names a record its prefab no longer
  has".
- A glTF model could not be dragged from the asset browser, only
  double-clicked; it now drops into the 3D view where the pointer meets
  the ground. The 2D view refuses a model, and both views a material,
  with a line saying where it goes, instead of reading it as a prefab.
- A double-click on a folder in the asset browser acted on the tile that
  took its place under the pointer: it instantiated a model, opened a
  scene, entered a prefab or opened the folder under it.
- The editor opened the engine's 2D demo scene, its sprites without their
  texture, when started on a game's own project with no scene given. It
  now opens an empty scene there, in the project's default view.
- `prefab_instantiate` (MCP) placed every prefab at a 2D point, so a 3D
  prefab or a model stayed where its file put it. It takes `z` for one
  now, and refuses a point of the other dimension.
- The bridge could not place a model or cut a prefab, so the 0.5 editor
  script could not be driven by a tool: `instantiate` and `prefab_create`
  now do (MCP: `editor_instantiate`), each one undo entry.

Found by the dogfood pass over the games, the web builds and the
benchmarks (stage 162):
- A client's copy of a replicated prefab lost its children: the root
  took the server's id, its children still named the id the spawn gave
  it, and the next pass over the parents cut them loose. Every courtyard
  player's model and feet were drawn under the yard's floor on a client
  (only the host or a player alone saw them). The prefab's own links now
  follow the root to the server's id.
- The courtyard's door and crates were replicated within the 14 m
  interest, and the door is 21 m from the spawn: every client took it out
  of its world and the doorway stood open until its player came near.
  The level's bodies are always relevant now, as the gems are.
- The `character` example's clips scaled its body, so its collider grew
  into the crate it pushed: it lost the floor and replayed the landing
  squash every few steps of a push, sunk 6 cm. The clips squash a `Look`
  child now, pivoted at its feet, and the body keeps one size.
- Every game logged a warning at start, `no strings for en`: none ships
  a string table. The starting language of a game with no `locale/`
  folder is logged as information now; a language the game sets with
  `set_language`, a translated game's starting language with no table,
  and a table that will not read still warn.

Found by a pass on Windows with a real GPU (stage 131a):
- A process opening wgpu devices from several threads could deadlock in
  NVIDIA's drivers; devices now open one at a time.
- `Game::start` in a game's own binary ran before its starting scene was
  loaded; the scene now opens before the first tick.
- The editor's hierarchy, and deleting or copying a parent, were quadratic
  in its children (7 s a frame for a parent of 100k).
- RON files saved on Windows had CRLF line ends.
- Seven editor icons showed as empty boxes.
- The web page logged a `favicon.ico` 404 in desktop browsers.
- `cargo xtask guide` ran WSL's bash on Windows.

## [0.4.0] — 2026-11-27

0.4 closes, stage by stage (119–131), the gaps the decisions
(`docs/decisions/`) listed under each subsystem's "Not yet" that a game author hits first.
Every stage is a row in the README's roadmap and a decision in
`docs/decisions/`; the guide (`docs/guide/`) covers each from a
user's side. 3D is not part of it: it comes next, with a plan of its own.

### 2D
- **Animation:** animator transitions crossfade over a `duration`, an
  interrupted fade fading on from what shows, and `exit_time` counts
  loops; blend trees (`Blend1D`, `Blend2D` simple directional) whose
  clips play in step; animator layers with masks, a weight a game can
  change, and override or additive blending. Clips are sampled apart
  from writing, so every mix goes through one N-input blend.
- **Timeline:** record mode keys what is edited under the previewing
  player; keys copied, cut and pasted at the playhead; the clip's own
  undo history.
- **Physics:** wheel, prismatic and mouse joints, a revolute's return
  spring, and `break_force` / `break_torque` on every joint, reported
  once through `Tick::broken_joints`. In play the editor drags bodies
  with a mouse joint. Characters push dynamic bodies (`push_force`),
  keep their speed on slopes, and turn with a turning floor;
  `Tick::gravity` for games moving them.
- **Camera:** the view turns with its camera's entity — culling,
  picking, parallax and the editor's viewport included; `CameraShake`
  turns too (`max_angle`) and moves only the view; `CameraFollow2D`
  frames several targets and zooms to fit them, its dead zone and bounds
  drawn in the viewport.
- **Editor:** the inspector edits the fields a selection shares, a field
  that differs shown mixed and an edit writing only that field, as one
  undo step; duplicates and pastes are numbered `Name (1)`, `Name (2)`.
- **Prefabs:** variants (a prefab that is another with overrides,
  "Create variant" in the asset browser); a prefab inside another follows
  its own file without the outer one being saved again; a prefab that
  would hold itself is refused before saving.
- `games/platformer`'s walker is a `CharacterBody2D` that pushes crates
  and climbs a hill; the `character` example blends idle, walk and run
  by speed with a landing squash on an additive layer.

### Networking
- **Interest management:** each client is sent what is within a radius
  of what it watches (its own entities, or points the game sets),
  answered by a grid rebuilt each tick, with hysteresis; always-relevant
  entities and a radius per entity. The Network window shows each
  client's relevant entities.
- **Lag compensation:** `LagCompensated` colliders' poses are kept for a
  second; `tick.net.rewound` answers ray, cast, point and overlap queries
  as the shooter saw them, bounded by that player's measured lag and
  `LagCompensation::max_rewind`. The arena's zap uses it.
- **Lobby and LAN discovery:** a server-held lobby (names, slots, ready,
  a host who starts, late joiners refused or let in), its own channel,
  replication only to its players; LAN servers found by a UDP probe
  (native only — the web joins by address). A lobby screen prefab in
  every `cargo xtask new-game`; the arena readies up in it before its
  match; `fanalor-server` gains `--lobby` and the discovery flags.
- **Wire:** the replication wire is versioned in the handshake
  (`REPLICATION_WIRE_VERSION` 3); a 0.3 peer is refused with
  `ProtocolMismatch` at connect.

### Fixed
- A networked build opened its level — first or changed to, with
  `load_scene` or `change_scene` — under fresh ids, so no client entity
  was the server's: the arena's coin had no sprite and its bot stood
  still. With replication on, the level keeps its file's ids; a client
  sets the level's replicated records aside — on `load_scene` as on
  `change_scene` — and spawns the server's copy of each from them when it
  arrives, so a coin keeps its sprite and one the server no longer has
  (taken) stays gone. A copy a change swept early is asked for again
  until it arrives — once a round trip, so a lost ask is not the end of
  it — and the server answers an ask for one it no longer has with a
  despawn.
  `ReplicaStats::level_waiting` counts what is set aside apart from
  `out_of_interest`.
- A level reloaded under its ids no longer spawns a twin of a
  `Persistent` entity it holds.
- A region unloading on a replication client let go of every entity the
  first snapshot swept, not only its own; a region now notes its
  replicated ids as each spawns, and a scene replaced lets go of the old
  level's unsent entries.
- The MCP `run_scene` screenshot drew HUD buttons unlaid out; the run now
  lays the HUD out on the shot's size, or on `WindowConfig::default()`'s.
- Test scratch folders are removed when their test ends, and those of
  ended processes swept — never one under a minute old
  (`FANALOR_KEEP_SCRATCH` keeps them).
- The new microsecond benchmarks (`keyframes/sample`, `keyframes/blend`,
  `lag/*`, `interest/grid`) take three times the samples
  (`Config::steady`) and keep their limits; only
  `interest/server-frame-without` went from 15 to 20 %.

## [0.3.0] — 2026-11-24

The plan split this into 0.2 (2D polish, stages 88–110) and 0.3
(networking, 111–118); both landed together, so they ship as one release.
Every stage is a row in the README's roadmap and a decision in
`docs/decisions/`; the guide (`docs/guide/`) covers each from a
user's side.

### 2D polish
- **Options and windows:** rebound controls saved on every platform, the
  web included; fullscreen, window size, vsync and monitor modes from a
  tick; a reusable options screen (display, audio, rebinding) that new
  games get from `cargo xtask new-game`.
- **Text:** shaped with HarfBuzz (`rustybuzz`) — ligatures, Arabic,
  Devanagari — with a fallback font chain per language, bidirectional
  order, Unicode line breaking, and rich text markup (`[b]`, `[color]`,
  `[size]`, `[font]`, `[icon]`).
- **UI:** dropdowns, tooltips, tabs, and themes (`.theme.ron`) swapped at
  run time.
- **Assets and levels:** a texture packer (`cargo xtask pack-atlas`, also in
  the editor) with trimmed regions and pivots; an atlas editor; a tile
  palette with stamps, rotation, flood fill and an eyedropper; per-tile
  collision shapes (slopes, halves, polygons) and custom data.
- **Effects and animation:** particles with curves, gradients, emitter
  shapes, spin and flipbooks on CPU and GPU, edited live; `Line2D`,
  `Polygon2D` and `Trail2D`; 2D bones with two-bone IK; skinned sprite
  meshes with painted weights.
- **Audio:** streamed clips with loop points, equal-power music
  crossfades, and bus effects — filters, delay, reverb, ducking — laid out
  in `default.buses.ron`.
- **Editor:** prefab edit mode, and search in the hierarchy and assets
  with Unity's `t:` syntax.
- **Scale:** a benchmark suite (`fanalor-bench`, `cargo xtask bench`) with a
  regression check in CI, the optimisations it pointed at, and big worlds
  streamed by region around anchors, with loading screens.

### Networking
- **`fanalor-net`:** UDP and WebSocket transports (the browser included),
  connections with a version handshake, reliable and unreliable channels,
  fragmentation, typed messages; untrusted input bounded throughout.
- **`fanalor-server`:** a headless authoritative server; host, join and
  listen servers from a tick.
- **`fanalor-replication`:** replicated components with snapshots, deltas
  and a per-client byte budget; interpolation through a jitter buffer;
  prediction and reconciliation of the local player.
- **Editor:** play with up to three clients, link conditions changed live,
  net counters in the profiler.
- **`games/arena`:** a networked sample for two to four players, native and
  on the web, played end to end in CI.

## [0.1.0] — 2026-11-24

The first release: a 2D engine an outsider can make and
ship a game with. The README's roadmap lists every stage; in short:

### Rendering
- Batched sprites with atlases, flips and frame animation; tilemaps with
  layers, animated tiles and auto-tiling (16-frame and 47-tile blob).
- Sorting layers and painter's-order drawing; parallax layers, repeating
  backgrounds; per-quad and per-chunk culling.
- 2D lights: point, spot and global lights, shadows from colliders, polygons
  or sprite silhouettes, normal maps, light layers and cookies.
- A render graph for post-processing (grading, bloom); CPU and GPU particles
  with collisions.
- Sprite materials: a game's own WGSL fragment with uniforms.
- Several cameras: split screen, render textures, pixel-perfect views.
- Runs on Vulkan, Metal, DirectX 12, OpenGL, WebGPU and WebGL2.

### Gameplay
- An in-house ECS; RON scenes, prefabs with overrides, additive scene loads,
  `Persistent` entities, save slots.
- Physics: box, circle, capsule and convex polygon bodies, layers, sensors,
  collision events, ray/shape/point queries, joints, continuous collision,
  sleeping islands, `CharacterBody2D` with slopes and steps, one-way
  platforms.
- Input actions from a map file: keys, pads, analog dead zones, rebinding,
  touch (fingers as pointers, virtual sticks and buttons).
- Audio: a mixer with buses, sources with distance, one-shots, WAV, OGG,
  FLAC and MP3.
- Property animation clips, state machines, tweens and timers; a camera rig
  with follow and shake; grid navigation with A*.
- Screen-space UI: text with wrapping and string tables per language,
  images and 9-slice panels, rows and columns, buttons, toggles, sliders,
  text fields with IME, scrolling lists — one focus for mouse, keys, pads
  and touch.

### Games and tools
- A game is a crate: the editor loads its library, plays it, and hot
  reloads it mid-play; `cargo xtask new-game` makes one.
- The editor: hierarchy, inspector, asset browser, gizmos with grid
  snapping, multi-selection, copy and paste, undo, a timeline, a profiler
  with GPU pass times, a console and project settings.
- The player binary; `cargo xtask dist` for native builds and
  `cargo xtask dist --web` for a static folder any host serves.
- An MCP server (`fanalor-mcp`) and a live editor bridge for AI clients.
- A user guide (`docs/guide/`), checked by CI; three sample games:
  `platformer`, `breakout` and `dodge`; every public item documented.

[Unreleased]: https://github.com/Fanalor-Labs/Fanalor-Engine/compare/v0.5.1...HEAD
[0.5.1]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.5.1
[0.5.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.5.0
[0.4.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/V0.4.0
[0.3.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.3.0
[0.1.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.1.0
