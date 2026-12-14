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
- **`Settings` holds the HUD size.** `options::Settings` gains
  `ui_scale: f32` (`#[serde(default = "one")]`), the multiplier
  `tick.ui.set_scale` takes; `VERSION` is 2. `UiSettings`,
  `UI_OPTIONS_FILE` and `UiSettings::apply_saved` are gone.
  `Settings::apply` sets the scale with the display and the volumes;
  `Settings::apply_saved` answers what it applied, its `ui_scale` the
  scale the UI has after — the one kept, or, when `check_scale` refuses
  it (a file edited by hand), the one it already had, the refusal said
  once (d159's rule, `UiControls::set_scale`). It logs the scale it
  applied, which the web test reads from the page's console.
- **0.5's pair is read once as one, and replaced only after a save.**
  `options/settings/v1.rs`: a version 1 `options.settings.ron` is read
  with the `ui.settings.ron` beside it — through `Saves`, so on the web
  both `localStorage` keys — as one version 2 value; a version 1 file
  alone is at a scale of 1, and a `ui.settings.ron` that will not read,
  or of another version, is said and is 1 (the display and volumes
  beside it are still the player's). Reading changes nothing on disk.
  `Settings::save` writes version 2 and, only once that write succeeded,
  removes `ui.settings.ron`; a write that fails leaves both files byte
  for byte. A removal that fails is said, and harmless: a version 2
  file never reads the old one, and the next save tries again. A
  `ui.settings.ron` with no options file beside it is said and not read:
  0.5's screen wrote the options first, so one alone is one whose
  options failed to write, and its scale alone is not a `Settings` —
  a default display applied with it would override the game's own.
- **The screen keeps the HUD size in the one file.** `OptionsScreen`
  starts its `Settings` from the kept file's `ui_scale` (1 with nothing
  kept), sets it when the player chooses a size on the row, and saves
  once on close (a held drag let go of first). d159's rule stands: a
  scale the game set itself is not the player's and is not written.
  What changed is that the one file always holds a scale: a game whose
  options were kept and which sets its own scale before
  `Settings::apply_saved` gets the kept one (1 if the player never
  chose), where 0.5 left it alone with no `ui.settings.ron`. A game
  sets its own after `apply_saved`, as the guide's order already says.
- **Windowed while windowed asks nothing of the window.** The web test
  found what 0.5 had too: a kept `Settings` applied at start asks for
  windowed, winit's web backend answers with `document.exitFullscreen()`
  whatever the page is, and Chromium rejects that with nothing
  fullscreen — an uncaught page error on every start with kept options.
  `app/window_seam.rs` skips the call while winit says the window is not
  fullscreen (docs/api-notes/winit.md).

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
- **`ui_scale: Option<f32>`**, to keep 0.5's "nothing kept, nothing
  applied" for the scale alone. The spec decided `f32` with a default of
  1; `None` and `1` draw the same HUD, and an `Option` would be one more
  case every reader handles.

**Not yet**:

- `Settings` still has public fields and no `#[non_exhaustive]`, so a
  field more is still a break: 173b's API policy marks it, with a
  constructor.
- The version 1 reader stays for as long as `OLDEST = 1` does for scenes;
  when 0.5's files stop being read is a later release's decision.

**Pinned by**:

- `options/settings/tests.rs` (core): version 2 round-trips with
  `ui_scale` 0.75 and version 7 is refused; `(version: 2)` reads at
  vsync on, music 1 and a scale of 1; a version 1 file of
  `fullscreen: Borderless, vsync: false, volumes: {"music": 0.4}` beside
  a `ui.settings.ron` of `scale: 1.25` loads as one `Settings` holding
  all four, reading removes nothing, saved it is `version: 2` with
  `ui_scale: 1.25` and `ui.settings.ron` is gone; a save blocked by a
  folder at `options.settings.ron.tmp` fails and leaves both files byte
  for byte; a version 1 file alone loads at 1.0; a version 2 file of 4.5
  applied three frames running is drawn at 1, answered 1 each time, and
  said once.
- `options/screen/tests/hud_size.rs` (core): three steps to 1.15 and
  Back write `version: 2` with `ui_scale: 1.15`, and the next run's
  `Settings::apply_saved` answers and applies 1.15; a kept 40 is refused
  and answered 1; a game's 2.0 is not kept (the file says 1); a 0.5 pair
  at 1.25 left untouched by Back is one version 2 file at 1.25, and
  `ui.settings.ron` is gone.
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
