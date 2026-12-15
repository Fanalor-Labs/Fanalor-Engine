# The 0.4 names go; the options are one file (stage 173a)

The first stage of 0.6, a minor before 1.0 whose breaking changes the
spec allows. It removes what 0.5 kept for one release, and folds in the
one breaking cleanup a decision's *Not yet* asked a minor for (d159).

- **The 0.4 names are removed.** 22 `#[deprecated]` items, each noted
  "removed in 0.6": `fanalor_scene::renamed` (the aliases `Transform`,
  `Camera`, `Sprite`, `RigidBody`, `Collider`, `CharacterContact`,
  `WorldTransforms` and the wrappers `world_matrix`, `parent_matrix`,
  `world_transform`, `set_world_transform`) with its re-exports at the
  crate root and on 0.4's module paths (`transform`, `camera`, `sprite`,
  `body`, `collider`, `hierarchy`, `hierarchy::world_transform`);
  `fanalor-physics2d`'s nine (`CollisionEvent`, `Contact`, `JointBroken`,
  `PhysicsWorld`, `PoseHistory`, `RayHit`, `Rewound`, `ShapeHit`,
  `Slide`) and `fanalor-core`'s re-export of seven of them;
  `fanalor_render::{Vertex, Mesh}`. With them go the two tests that
  existed only for them (`fanalor-scene`'s `tests/renamed.rs`,
  `fanalor-core`'s `tests/deprecated_physics_names.rs`) and every
  `#[allow(deprecated)]` outside `xtask`'s conventions fixture: 14 of
  them — the spec counted 12, the two tests' inner `#![allow]`s aside.
  The scene loader's renames (`format/migrate.rs`, version 1 → 2) are
  data, not API, and stay: `OLDEST` is still 1, and `format_v1.rs` and
  `shipped_files.rs` pass unchanged. `hierarchy::world_transform`
  re-exporting `WorldTransforms2D` is a path, not an alias, and stays.
  Guide chapter 3 says the names were removed; 3d-overview's "Naming"
  and "The migration", and decisions 132, 148 and 153, say so too.
- **`Settings` holds the HUD size the player chose, or none.**
  `options::Settings` gains `ui_scale: Option<f32>`
  (`#[serde(default, skip_serializing_if = "Option::is_none")]`, written
  `ui_scale: Some(1.15)`), the multiplier `tick.ui.set_scale` takes;
  `VERSION` is 2. `UiSettings`, `UI_OPTIONS_FILE` and
  `UiSettings::apply_saved` are gone. `None` means the player never chose
  a HUD size, and the game's own scale stands: `Settings::apply` sets
  the scale only for `Some`, so `..Settings::default()` resets nothing,
  and `Settings::current` answers `None` whatever the UI's scale is, so
  a game's own options screen built from it never saves the game's
  scale. `Settings::apply_saved` answers what it applied, its `ui_scale`
  — when one was kept — the scale the UI has after: the kept one, or,
  when `check_scale` refuses it (a file edited by hand), the one it
  already had, the refusal said once (d159's rule,
  `UiControls::set_scale`). It logs the scale it applied, which the web
  test reads from the page's console. A game may set its own scale
  before or after `apply_saved`.
  - **The spec said `ui_scale: f32`, default 1; the review changed it.**
    With `f32` every save holds a scale, which loses d159's promise that
    a scale the game set is not overwritten: a game that sets 1.25
    before `apply_saved` would be forced to 1 at its next start once the
    player saved any option — a volume — and a 0.5 player with a
    version 1 options file and no `ui.settings.ron` would have the
    game's scale dropped to 1 by the upgrade. "Robust by default"
    (CLAUDE.md) decided `Option`.
- **0.5's pair is read once as one, and replaced only after a save.**
  `options/settings/v1.rs`: a version 1 `options.settings.ron` is read
  with the `ui.settings.ron` beside it — through `Saves`, so on the web
  both `localStorage` keys — as one version 2 value; a version 1 file
  alone has no scale of its own (`None`), and a `ui.settings.ron` that
  will not read, or of another version, is said and is `None` (the
  display and volumes beside it are still the player's). A version 2
  file is read alone, whatever is beside it. Reading changes nothing on
  disk. `Settings::save` writes version 2 and, only once that write
  succeeded, removes `ui.settings.ron`; a write that fails leaves both
  files byte for byte. A removal that fails is said, and harmless: a
  version 2 file never reads the old one, and the next save tries again.
- **A `ui.settings.ron` kept alone is applied, as 0.5 did.** With no
  options file, or one that will not read, `Settings::kept_ui_scale`
  answers the scale a readable `ui.settings.ron` holds:
  `apply_saved` applies it (answering `None`, as no display was), and
  the options screen carries it as `Some` into its next save, which
  removes the file. Said once a run, not on every load. Its scale alone
  is not a `Settings`: a default display applied with it would override
  the game's.
- **The screen keeps the HUD size in the one file.** `OptionsScreen`
  starts its `Settings` from `current` with the kept file's `ui_scale`
  (or the one kept alone, else `None`), sets `Some` when the player
  chooses a size on the row, and saves once on close (a held drag let
  go of first). d159's rule stands: a scale the game set itself is not
  the player's and is not written.
- **Windowed while windowed asks nothing of the window.** The web test
  found what 0.5 had too: a kept `Settings` applied at start asks for
  windowed, winit's web backend answers with `document.exitFullscreen()`
  whatever the page is, and Chromium rejects that with nothing
  fullscreen — an uncaught page error on every start with kept options.
  `app/window_seam.rs` skips the call on the web while winit says the
  page is not fullscreen (docs/api-notes/winit.md). Natively the call
  always goes through: winit's `fullscreen()` can lag the window — on
  Wayland until the compositor's configure — and a skipped request
  there would be a lost one.

**What the engines do.** Godot keeps a project's player settings in one
`ConfigFile` per user (`user://settings.cfg`) with sections, and Unity's
`PlayerPrefs` is one store of keys; neither splits a setting into a
second file because a type could not grow. Unreal's
`UGameUserSettings` is one class saved to one `GameUserSettings.ini`,
with a version number it checks on load. One file, one version, one
migration step is the common shape; ours had a second only because
`Settings` could not grow in a patch.

Rejected:

- **Keeping `UiSettings` as a deprecated alias** for 0.6. 0.6 is the
  release that removes deprecated items (`rg '#\[deprecated'` finds 0);
  one more would be the next stage's to delete.
- **Migrating the files at load.** Writing at start would write a file
  the player never saved, from a game that may not even open the
  options screen, and a write failing at start has no one to tell. The
  next save is when the player's choices are written anyway.
- **`ui_scale: f32` with a default of 1**, the spec's: `None` and `1`
  do not draw the same HUD — `None` is the game's scale, which may be
  1.25 — so an `f32` overwrites what the game set (above).
- **Accepting a bare number in the file** (`ui_scale: 1.15`) as well as
  `Some(1.15)`: the engine writes the file, and RON's own `Option` form
  needs no reader of ours.

**Not yet**:

- `Settings` still has public fields and no `#[non_exhaustive]`, so a
  field more is still a break: 173b's API policy marks it, with a
  constructor.
- The version 1 reader stays for as long as `OLDEST = 1` does for scenes;
  when 0.5's files stop being read is a later release's decision.

**Pinned by**:

- `options/settings/tests.rs` (core): version 2 round-trips with
  `ui_scale` 0.75 and version 7 is refused; `(version: 2)` reads at
  vsync on, music 1 and no scale; a version 1 file of
  `fullscreen: Borderless, vsync: false, volumes: {"music": 0.4}` beside
  a `ui.settings.ron` of `scale: 1.25` loads as one `Settings` holding
  all four, reading removes nothing, saved it is `version: 2` with
  `ui_scale: Some(1.25)` and `ui.settings.ron` is gone; a save blocked
  by a folder at `options.settings.ron.tmp` fails and leaves both files
  byte for byte; a version 1 file alone has no scale; a corrupt
  `ui.settings.ron`, and one of version 7, beside a version 1 file is
  said once and read as `None`, music 0.4 still read; a version 2 file
  beside a stale `ui.settings.ron` of 1.25 reads no scale, and its save
  removes the stale file; a removal blocked by a folder is said and the
  save still reads back.
- `options/settings/tests/apply.rs` (core): a version 2 file of 4.5
  applied three frames running is drawn at 1, answered 1 each time, and
  said once; a game's 1.25 stands beside a kept file with no scale, and
  `Settings::default().apply` leaves it; a 0.5 options file alone keeps
  the game's 1.25; a `ui.settings.ron` of 1.25 alone — no options file,
  or one that will not read — is applied, answered `None`, two frames.
- `options/screen/tests/hud_size.rs` (core): three steps to 1.15 and
  Back write `version: 2` with `ui_scale: Some(1.15)`, and the next run's
  `Settings::apply_saved` answers and applies 1.15; a kept 40 is refused
  and answered 1; a game's 2.0 is not kept (the file has no scale); a
  0.5 pair at 1.25 left untouched by Back is one version 2 file at 1.25,
  and `ui.settings.ron` is gone; a `ui.settings.ron` of 1.25 alone is
  carried into the file by Back; a game's 1.25 survives a volume-only
  save (no scale written) and a restart that sets it before
  `apply_saved`.
- `games/platformer/tests/options.rs`: the platformer's HUD size at 1.15,
  chosen from its pause menu's options, is the next session's through
  the version 2 file; a 0.5 pair at 1.15 is applied at start, written as
  one file by Back, and applied again from it alone. (The spec named
  `fanalor-core`'s `tests/ui_options.rs`; that file is about the UI
  controls and cannot link the platformer, so the game's own test holds
  it.)
- `crates/fanalor-player/web/test/options.mjs`: the platformer for the
  web with 0.5's two `localStorage` keys at 1.15 says it applied 1.15 at
  start; the options screen opened and left writes one version 2 key
  holding it and the music volume and removes the second; reloaded, 1.15
  is applied from that key alone, and the page logs no error — before
  the window seam's fix, two uncaught `exitFullscreen` rejections. On
  WebGPU and WebGL2.
- `rg '#\[deprecated' crates games` finds nothing;
  `#[allow(deprecated)]` appears only in `xtask`'s conventions fixture.
