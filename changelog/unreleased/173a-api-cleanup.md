### Changed
- **Breaking, `fanalor-scene`, `fanalor-physics2d`, `fanalor-render`,
  `fanalor-core`: the 0.4 names are removed** (stage 173a), as their
  deprecation notes said. Code still on one no longer compiles; rename it
  to the name its 0.5 warning gave: `Transform`, `Camera`, `Sprite`,
  `RigidBody`, `Collider`, `CharacterContact` and `WorldTransforms` →
  `Transform2D`, `Camera2D`, `Sprite2D`, `RigidBody2D`, `Collider2D`,
  `CharacterContact2D` and `WorldTransforms2D` (also off their 0.4
  module paths, `fanalor_scene::transform::Transform` and the rest); the
  hierarchy's `world_matrix`, `parent_matrix`, `world_transform` and
  `set_world_transform` → `…_2d`; `fanalor_render::{Vertex, Mesh}` →
  `Vertex2D`, `Mesh2D`; physics2d's (and `fanalor_core`'s re-exports of)
  `CollisionEvent`, `Contact`, `JointBroken`, `PhysicsWorld`,
  `PoseHistory`, `RayHit`, `Rewound`, `ShapeHit` and `Slide` → the same
  with `2D`. A game that built without deprecation warnings on 0.5 needs
  no edit. Scene, prefab and clip files are unaffected: a 0.4 file still
  loads, renamed as it is read.
- **Breaking, `fanalor-core`: the HUD size is part of `Settings`** (stage
  173a, d159's Not yet): `options::Settings` gains `ui_scale: f32` (`1`
  when a file has none), and the options file is version 2.
  `UiSettings`, `UI_OPTIONS_FILE` and `UiSettings::apply_saved` are
  removed: read and set `Settings::ui_scale` instead, and call
  `Settings::apply_saved` alone, which now also applies the scale and
  answers it (the scale the UI has after — the one kept, or the one it
  had when `UiControls::check_scale` refused it) with the display and
  volumes. Code building a `Settings` field by field adds `ui_scale` or
  ends with `..Settings::default()`. A player's 0.5 files keep working:
  a version 1 `options.settings.ron` is read with the `ui.settings.ron`
  beside it (both `localStorage` keys on the web) as one `Settings`, and
  the next save writes version 2 and only then removes
  `ui.settings.ron`; a save that fails leaves both as they were.

### Fixed
- **Kept options applied on the web no longer raise a page error**: a
  windowed `Settings` applied at start asked winit to leave fullscreen,
  which calls `document.exitFullscreen()` with nothing fullscreen, and
  Chromium's rejected promise went uncaught. Asking for windowed while
  windowed is now nothing to do, natively too.
