# Changelog

All notable changes, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/) — before 1.0, a minor version may
break the API.

## [Unreleased]

0.5 adds 3D beside 2D (`docs/superpowers/specs/0.5-3d.md`). Notes kept as
stages land, for the 0.5 entry.

### Breaking
- **3D exposure API** (stage 142): `Camera3D::look` takes the project's
  `LightUnits`; `Look3D` gains `exposure` and `eye` (a struct literal
  needs `..Look3D::NEUTRAL`); `PostPass::record_as` and `BloomPass::add`
  take an `Exposed` (`Exposed::SIMPLE` for what they did). No scene or
  file format changes.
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
- **`fanalor-physics` is `fanalor-physics2d`** (stage 148): the crate, its
  path and `fanalor_physics::` are renamed, and its dimensioned types end
  in `2D` — `PhysicsWorld2D`, `CollisionEvent2D`, `Contact2D`,
  `RayHit2D`, `ShapeHit2D`, `PoseHistory2D`, `Rewound2D`, `Slide2D`. The
  old type names compile for 0.5 with a deprecation warning, in
  `fanalor_physics2d` and in `fanalor_core`'s re-exports; a manifest
  naming `fanalor-physics` must name `fanalor-physics2d`.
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
- **3D animation** (stage 154): `Property` gains `Light3DColor`,
  `Light3DEnergy`, `Light3DRange` and `MeshColor` (an exhaustive match
  names them; clip files are unchanged). `RonAsset` gains `type Importer`
  (`NoImport` for a type read only from its own files), and
  `RonAssetError` gains `Imported` and `Import`. In `fanalor-gltf`,
  `Outline` gains `animations` and `Limits` `animations` and
  `animation_keys` (a struct literal names them), and `Ignored::Animations`
  is gone: a file's animations are read. `ModelImport` gains `looping`
  (files load unchanged).

- **3D joints** (stage 153): `fanalor_physics2d::JointBroken` is
  `JointBroken2D`; the old name compiles for 0.5, deprecated, and
  `fanalor_core` re-exports both. `Tick` gains `broken_joints_3d` and
  `UiFrame` `physics_3d()`. `fanalor_physics3d::step::Stepped` gains
  `broken`, `Settle` `driven` and `joints`, and `SolverParams` (3D)
  `joint_damping_ratio` (a struct literal names them). No scene or file
  format changes.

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

### Added
- **The courtyard networked** (stage 161): the lobby screen
  (`cargo run -p courtyard -- --lobby`), LAN discovery, join by address,
  a listen server (`-- --host`), the `courtyard-server` dedicated server
  on `fanalor-server`, and web clients over WebSocket (`?join=`,
  `?lobby`); alone by default. The server owns the crates, the door and
  the gems; players spawn per peer from `prefabs/player.prefab.ron`; a
  client predicts only its own `CharacterBody3D` and interpolates the
  rest, holding replicated dynamic bodies kinematic. A lag-compensated
  tag (`E`) — a ray tested over the 3D colliders at the shooter's view
  time — stuns a player for a moment, after every player's walk, so a
  player tagged as it fires still reloads. Interest at 14 m in space, and a
  switchback tower whose top floor is out of it from the yard by height.
  Tested by a headless server and two clients over a 60 ms, jittered,
  5 % lossy link, and by the server process over UDP.
- **Prediction tells a replay from a first pass** (stage 161):
  `fanalor_replication::Pass`, `Prediction::step_with_pass` and
  `Tick::predict_with_pass`, whose simulate closure is told which it is,
  so a replay can skip a side effect its first pass had (the courtyard's
  pushes). `step_with` and `predict` are unchanged.
- **`dist` packages a game's server** (stage 161): `build.ron`'s
  `game: (…, server: "BIN")` names a dedicated-server bin of the game's
  package, and `cargo xtask dist` (and `--web`) build it natively in
  release into `dist/<name>-server/` with its assets. `courtyard` and
  `arena` name theirs. `dist --web` builds only the game's bin to wasm
  (`--bin`, the package's name when the manifest names none).
- **`games/courtyard`** (stage 160), the 3D sample: walk a walled
  courtyard in the third person (`CameraFollow3D`, mouse look with cursor
  grab), push crates and swing a hinged door with a `CharacterBody3D`,
  take sensor gems, meet a `Sprite3D` NPC under a `UiFollow` name tag,
  read a top-down `Camera3D` minimap on the HUD and watch a TV play a 2D
  game, both through render textures; a skinned character blends idle,
  walk and run by speed; footsteps at the feet through `play_at`, a
  looping fountain, sun shadows and an HDR sky. Every asset is CC0 and
  generated by committed code, checked byte for byte. The plugin test
  walks it, a first frame is compared with a lavapipe reference, and
  `crates/fanalor-player/web/test/courtyard.mjs` opens its web build on
  WebGPU and WebGL2 in CI.
- **Headless GPU timing** (stage 160): `Headless::set_gpu_timing`,
  `gpu_timing_supported` and `gpu_timings` — the renderer's GPU timer
  for a run with no window, how long a screenshot's passes took on the
  GPU.
- **`courtyard_frame` benchmarks** (stage 160): a whole frame of the
  courtyard, tick and draw, on the wall clock
  (`courtyard_frame/headless/640x360`) and on the GPU timer
  (`courtyard_frame/gpu/640x360`).
- **One-shots at an entity** (stage 160): `TickAudio::play_at(world,
  entity, clip, range, params)` plays a clip once where an entity is,
  heard by its dimension's listener at the gains an `AudioSource` of that
  volume and range would get there (2D's or 3D's falloff and pan), and
  follows the entity while it sounds. Each call is its own voice, so a
  retrigger overlaps the last (stop its id to restart); an entity
  despawned mid-sound leaves it at its last place until the clip ends. No
  listener plays it unpositioned; a place that is not finite is silent,
  warned once per entity. A looping request plays once, warned.
- **`cargo xtask new-game --3d`** (stage 159): the same game crate from
  3D defaults — a first scene with a `CharacterBody3D` player (a capsule
  mesh as its model) on a floor with a static collider, a `Camera3D` on
  its shoulder through `CameraFollow3D` carrying the `AudioListener`, a
  `DirectionalLight3D` with shadows, an `Environment3D` sky and three
  `RigidBody3D` crates; an input map with `look_*` actions on the right
  stick, which the camera reads, and `mouse_look_*` on the mouse's motion
  (and `jump` off W and Up); a `lib.rs` walking the character where the
  camera looks, holding the cursor on a click and letting it go on
  `pause`, and turning the camera by the mouse only while it is held; `default.render.ron` with
  `physics_interpolation`, and `editor.ron` opening the 3D view. Nothing
  records the dimension: `build.ron` is the 2D game's, and either game
  adds scenes of the other. The 2D template is unchanged. CI makes and
  tests a `--3d` game beside the 2D one, and the guide builds it for the
  web.
- **3D audio** (stage 158): an `AudioSource` on a `Transform3D` entity
  is heard by the active `AudioListener` on a `Transform3D` entity —
  attenuated by 2D's curve over the 3D distance (silent at `range`) and
  panned at equal power from its direction in the listener's frame (right
  +X, forward −Z); a source behind is panned by its side. A 2D source
  ignores a 3D listener and the reverse; a source with no listener of its
  dimension plays unpositioned, and one with no transform is 2D at the
  origin, as a listener with none is. A listener or a positional source
  whose transform is not finite is heard silent and warned about once, in
  either dimension. `fanalor_audio::spatial3d`
  holds the arithmetic, `hierarchy::placed_in` names an entity's
  dimension, `audio_listener::{active_in, heard_in, ears_3d, Ears3D}` the
  listeners, and `Audio::feeding` hands an `Audio`'s commands to a mixer
  the caller runs (for tests). The 3D view gives a listener an ear icon
  and draws a selected one's facing.
- **2.5D** (stage 157): `Sprite3D`, a texture or atlas frame drawn as a
  quad in the 3D pass — `pixel_size` (0.01 m a texel), `billboard: None |
  Full | YAxis`, `alpha: Mask(cutoff) | Blend`, `shaded`, `double_sided`,
  `cast_shadows` — instanced through a surface material generated from
  its texture, frame and modes, so it is sorted by depth with the meshes,
  casts a cut-out shadow when masked, and picks by its opaque pixels;
  `SpriteAnimation` and the `SpriteColor`/`SpriteFrame` clip properties
  drive it. A surface material may name a `.rendertexture.ron`: a
  `Camera2D` drawing into it shows a 2D scene on a mesh, drawn before the
  3D camera showing it (`shown_by_3d`, `frame_shots_showing`); a camera
  leaves out the meshes and sprites showing its own texture. `UiFollow {
  target, offset, hide_offscreen }` keeps a `UiRect` over an entity's
  projected place, through the screen camera of its dimension, hidden
  behind the camera. `Camera3D::world_to_viewport` and `viewport_to_ray`
  (and `Ray3D`) are public. The inspector edits both components, the 3D
  create menu makes a sprite, and `scenes/sprites3d.ron` shows all three
  bridges.
- **Skeletal skinning** (stage 155): a glTF character's skin is imported
  — `JOINTS_0`/`WEIGHTS_0` and the inverse bind matrices — and its mesh
  bent on the GPU by up to 256 joints, four a vertex, on WebGPU and on
  WebGL2. Joints are entities: the model's own node entities, moved by
  its animation clips, the gizmo or a game. `Skin3D` on the mesh's entity
  names them by path from an ancestor (`root` parents up), so every
  instance binds its own; a joint path that names nothing holds its
  vertices with the mesh, said once, and more than 256 joints is refused
  with the reason and drawn unbent. Skinned meshes are drawn each on its
  own, culled by their posed joints, in the shadow, the ID pass (a click
  picks the posed mesh) and the outline. The inspector edits a skin's
  root and joint paths, found or not, and adds and removes joints with
  their inverse binds (a joint added binds at the identity); the 3D view
  draws the selected skin's bones. The
  `scenes/skinned3d.ron` sample walks `models/walker.gltf`'s leg.
- **3D joints** (stage 153): `Joint3D`, the component for a joint
  between 3D bodies. Kinds: `Fixed`, `Hinge` (limit, motor, spring),
  `Ball` (cone and twist limits), `Prismatic` (limit, `LinearMotor`,
  spring), `Distance` (`min`/`max`, a spring softening them) and `Mouse`.
  They are solved in every sub-step with the contacts.
  - `break_force` and `break_torque` remove the joint, and
    `Tick::broken_joints_3d` reports `JointBroken3D` once.
  - Joined bodies do not collide unless `collide_connected` is set.
  - Joints link sleeping islands; a motor or mouse keeps its bodies
    awake.
  - `query3d::mass` gives what a body weighs.
  - Editor: a Joint 3D inspector section per kind, gizmos for anchors,
    axes and limits in the 3D view, and a mouse-joint drag of a dynamic
    body while playing.
  - A world with no joints pays one empty query.
- **3D queries, fast bodies, characters and a third-person camera**
  (stage 152): `fanalor_physics3d::query3d::{ray, shape_cast, overlap}`
  answer `RayHit3D` / `ShapeHit3D` (collider, body, point, normal,
  distance) through the shared `QueryFilter`. Fast 3D bodies are caught
  before thin walls (on by default: a ball at 300 m/s stops at 5 cm).
  `CharacterBody3D` and `move_and_slide(world, physics, entity,
  velocity, delta)`: a convex collider cast and slid, with steps, snap,
  slopes (stop on, slide off, constant speed), pushing crates
  (`push_force`), carried and turned by a moving floor; a model's
  colliders under it are its own. `CameraFollow3D`: third person on a
  spring arm that comes in front of walls (`SpringArm`, the `ArmCast`
  trait) or first person, turned by look actions read per frame within
  pitch and yaw limits; `yaw()`, `flat_basis()` and `turn()` for the
  game. `Tick::physics_3d` and `Tick::gravity_3d`; `fanalor_core`
  re-exports `physics3d`, `query3d` and the 3D hit and slide types. The
  inspector edits
  both and offers "Make character" on a 3D collider and "Add follow" on
  a `Camera3D`.
- **3D networking** (stage 156):
  - `ComponentRegistry::replicate_as::<T, Wire>()` and
    `replicate_interpolated_as` (and `Registration::replicated_as` /
    `replicated_interpolated_as`) send a component as a smaller wire
    form made `From` it; the delta compares the wire bytes.
  - `Transform3DWire`: translation as three `f32`s, rotation as the
    smallest three in 6 bytes (`SmallestThree`, canonical, so `q` and
    `-q` encode alike and an unchanged rotation is not resent), scale as
    one `f32` when uniform. Interpolated values are inserted as they are,
    so a rotation is quantised once.
  - `fanalor_physics3d::PoseHistory3D` records every `Collider3D` on or
    under a `LagCompensated` entity (a body's compound pieces included);
    `Rewound3D` answers `ray`, `shape_cast` and `overlap` at a past tick.
    `tick.net.rewound_3d(world, physics, peer)`, `rewound_to_3d` and
    `pose_history_3d` are the 2D calls' twins, held to the same
    `max_rewind`; interest hides a compound with its replicated root.
    `ReplicationServer::replicated` names every entity with a net id.
  - `refresh_contact` in both physics crates: a character's contact
    re-derived where it stands, without moving it (Godot's
    `apply_floor_snap`); only a floor is cast for, so a crate, a wall or
    a ceiling in the skin does not hide it.
  - The editor's Network window draws a 3D map (from above) with 3D
    interest points, and counts each client's 2D and 3D entities; the
    bridge's `NetPlay` answer gains `replicated_2d` and `replicated_3d`.
  - Benchmarks `replication3d/encode-diff/1k-transforms` and
    `replication3d/encode-diff-postcard/1k-transforms`.
- **3D animation: authoring and imported clips** (stage 154): a glTF
  model's animations play as clips — `hero.glb#Animation0` by index or
  `hero.glb#Animation/Walk` by name, named by any `AnimationPlayer` or
  animator state, loaded by `AnimationClips` beside `.anim.ron` files —
  each node's translation, rotation and scale a track over its entity by
  path from the model's root, so every instance plays one clip and layer
  masks work as in 2D. `STEP` and `LINEAR` map key for key; `CUBICSPLINE`
  is cut into linear keys until within 10⁻⁴ of the spline. A model with
  animations gets a stopped player naming its first; looping is
  `looping: ["Walk"]` in its import settings (a box per animation in the
  inspector); its clips are read-only and reload with the model, a
  buffer it reads or its settings. A channel the engine cannot read
  (morph weights, an unknown target, times going back) is left out and
  said once per file. New clip properties `Light3DColor`,
  `Light3DEnergy`, `Light3DRange` (any 3D light) and `MeshColor`. The
  Timeline's record mode keys a 3D gizmo drag, and a rotation key is
  edited as Euler degrees kept as typed, stored as a quaternion; a
  model's clip is shown read-only. *Add animation player* on a 3D
  entity, and a menu of a model instance's animations.
- **Fixed-step pose interpolation, both dimensions** (stage 150):
  `physics_interpolation: true` in `default.render.ron` draws every
  body, character and `InterpolatedPose`-marked entity, 2D and 3D,
  between its last two fixed ticks by the frame's leftover fraction, so
  a 60 Hz simulation moves smoothly on a 144 Hz display. The transform
  keeps the tick's pose — game code, physics, picking and the network
  read it; what draws reads `WorldTransforms2D::drawn`,
  `WorldTransforms3D::drawn` or `hierarchy::drawn_matrix_2d`/`_3d`.
  Children, a camera riding a body and `CameraFollow2D`'s targets follow
  the drawn pose. `reset_interpolation(world, entity)` keeps a teleport
  from sliding; a spawn starts unblended; anything written since the
  last step is drawn where it was written. `App::set_physics_interpolation`,
  `PhysicsClock::fraction` / `PhysicsWorld2D::fraction`; the inspector's
  "interpolated pose" checkbox. Off by default: 0.4's draw, bit for bit.
- **Mouse look** (stage 151): `Input::mouse_motion` is the mouse's raw
  `DeviceEvent::MouseMotion` over the frame, apart from the cursor's
  `mouse_delta`. `Binding::MouseMotion { axis, direction, scale }` binds
  it to a look action beside the right stick, read as a rate in a stick's
  unit — one turn line runs alike from either at any frame rate — past no
  dead zone and uncapped; rebound with `assign` and kept by
  `save_controls`. `tick.window.set_cursor_grab(CursorGrab::Locked |
  Confined | None)` and `set_cursor_visible` are carried out between
  frames (X11's lock confines; macOS and the web have no confinement),
  let go of on focus loss and held again on focus; `cursor_grab()` and
  `cursor_grab_wanted()` read them back. On the web the lock is the
  canvas's pointer lock, asked for at the end of a frame with a gesture,
  and the browser letting go (Escape) is read back. In the editor's play
  mode the game view holds the cursor after a click and Escape gives it
  back while the game runs (`UiFrame::capture_game_cursor`,
  `game_wants_cursor`; Stop forgets the game's wish). `fanalor-core`'s `mouse_look` example and
  `mouse_look.build.ron`; `pointerlock.mjs` in the web tests.
- **3D compounds, sleeping, layers, sensors and events** (stage 149): a
  `Collider3D` on a body's descendant is part of that body — mass and
  inertia summed — and one with no body above it is static where the
  hierarchy puts it. Bodies at rest sleep by island (`can_sleep`,
  `SleepParams`) and wake when disturbed. `CollisionLayers` and `Sensor`
  filter 3D pairs as they do 2D's. `Tick::events_3d` hands games
  `CollisionEvent3D`s, once per begin and end, naming bodies, static
  colliders and sensors. A model's `colliders: Convex | Mesh` import
  setting gives each of its meshes a collider, loaded before the step
  that needs it. The editor inspects it all, draws the selection's
  colliders as wireframes in the 3D view, and play mode's Stop restores
  a simulated 3D compound.
- **glTF models** (stage 143): a new crate, `fanalor-gltf`, reads `.gltf`
  and `.glb` from bytes into engine-neutral model data — every accessor
  range checked, counts capped and every vertex, index, buffer byte and
  embedded image charged against a running total, URIs confined to the
  asset root, a file
  requiring Draco, meshopt, KTX2/BasisU or WebP refused by name, flat
  normals and MikkTSpace tangents made when missing. `fanalor-assets`
  gains `Models`: a model's primitives go into `Meshes`, its materials
  into `Materials` as surface materials and its images into `Textures`,
  each under a sub-asset path (`models/crate.glb#Mesh0/Primitive0`,
  `#Material0`, `#Image0`) a `MeshInstance3D` names; loaded on demand,
  natively and from the web build's pack, and hot reloaded under the
  handles they had (`.gltf`, `.glb` and `.bin` are watched).
  `Meshes::insert_file`/`remove_file`, `Materials::insert_surface`,
  `Textures::provide`; textures read JPEG as well as PNG
  (`fanalor_render::texture::decode_image`; the workspace `image` gains
  `jpeg`, and `TEXTURE_EXTENSIONS` lists `jpg` and `jpeg`). An image is
  refused from its header when a side is 0 or over the device's limit
  (`decode_image_within`, `TextureError::Size`), before its pixels are
  decoded. `fs::read_at_most` reads a file refused from its size first;
  `AssetWatcher::also_watch` passes on a file a model names whatever its
  extension. Guide chapter 14.
- **Models in scenes** (stage 144): a `.gltf`/`.glb` is a prefab the
  store generates from the file (`fanalor_scene::model`): a root named
  after the file, one entity per node with its `Name`, `Transform3D`,
  `MeshInstance3D` (a child per further primitive), `KHR_lights_punctual`
  light (through K) and camera (inactive); record ids from node paths
  (`Car/Wheel[1]`), instance ids `SceneId::derived` from the root. An
  instance follows re-imports keeping its overrides; a renamed node's
  lost overrides are reported (`SyncReport::lost`, `LostOverride`).
  Import settings beside the model (`fanalor_assets::ModelImport`,
  `crate.glb.import.ron`: `scale`, `materials` by name, `colliders`
  stored for stage 149) re-sync every instance when saved;
  `watch::is_model_import`. `fanalor_gltf::outline` reads a file's tree
  without its buffers; `fanalor_assets::read_outline`; `Models::unload`
  and `paths`, and a scene change lets go of models no instance names.
  `prefab::apply`/`write` refuse a model (`WriteError::Model`). Editor:
  `EntryKind::Model` and `ModelImport` in the asset browser, a model's
  tile drawn whole (`UiFrame::model_preview`), Instantiate at the
  origin, `t:model`, import settings in the inspector on an instance's
  root. `GltfBuilder::add_top_level_json` in the testkit. Hardened after
  review: record ids hash the parent's id and the segment
  (`record_path::child_id`, `root_id`, `import_id`), an empty name is
  `Node`, colliding records refuse the file; the import scale lives on
  an `Import` record (`model::IMPORT_NAME`) and scales light ranges and
  camera planes; `Limits::node_depth` (512) and `node_name_bytes` (1024);
  rotations made unit; `glb_json_range`, `GLB_HEAD_BYTES` and
  `fs::read_range`, so an outline reads a GLB's JSON chunk only;
  `model::write_import` (atomic) replaces `ModelImport::write`
  (`ModelImport::file_text`); `Models::dependencies_of`; a sync reports
  every lost override; thumbnails two a frame, redrawn per file, their
  models let go; the inspector's draft follows the disk, and a Save of
  import settings is not an undo entry.
- **The editor's 3D view** (stage 145): a `2D | 3D` switch in the
  toolbar, remembered per scene in `.fanalor/editor-state.ron` (with
  `editor.ron`'s `default_view`); a camera that flies, orbits, pans,
  dollies, frames with F, looks along an axis (numpad or the axis
  widget) and turns orthographic; a ground grid; a preview sun and sky
  where the scene has none, never saved; View ▸ Cascade debug view. The
  bridge gains `view_camera_3d` (MCP `editor_view_camera_3d`) and
  `status` a `view`. In `fanalor-render`, `Scene3D` gains `overlay`
  (`Overlay3D::NONE` for none: a grid, the cascade tint); in
  `fanalor-scene`, `lighting3d::gather_for` takes an optional camera and
  `Gathered3D::with_preview` adds the preview light; in `fanalor-core`,
  `UiFrame::show_view_3d` asks for the editor's view (`EditorView3D`).
- **Picking and placing in the 3D view** (stage 146): a click selects
  what is drawn under the pointer through a GPU ID pass (Ctrl toggles,
  Shift adds), lights, cameras and sound sources have clickable icons, a
  left drag draws a box that takes in what lies wholly inside it, a
  prefab or a glTF model (an instance, as 144's Instantiate makes) dropped
  from the browser lands on the surface under the pointer (or the ground), and the selection is outlined. In `fanalor-render`,
  `SurfacePass` gains `Id`, composed surface shaders `vs_id`, `fs_id` and
  `fs_id_cutout` (`SURFACE_ENTRIES` is seven), and `Renderer` gains
  `pick_3d`, `picked_3d` (a `PickLost` when a readback fails) and
  `outline_3d` (`render3d::pick`; `SurfaceBank::id` takes the target
  format); in `fanalor-scene`, `DrawList3D` gains `entities`; in
  `fanalor-assets`, `Meshes::bounds_of`; in `fanalor-core`,
  `EditorView3D` gains `picks` and `selection` (and is no longer
  `Copy`), and `UiFrame` `take_picked_3d` (every answer come back) and
  `mesh_bounds`.
- **Gizmos in the 3D view** (stage 147): move (an arrow per axis, a
  square per plane, a screen-plane centre), rotate (a ring per axis, a
  view ring, a free trackball inside) and scale (an arm per axis, a
  uniform centre), the same size on screen at any distance; an axis seen
  end-on fades and cannot be grabbed. Global/Local and Pivot/Centre in
  the toolbar; snapping as in 2D, Ctrl flipping it; a multi-selection
  moves as a group, children through their local values, one undo a
  drag; Escape mid-drag puts everything back (in the 2D view too). Selected cameras show their frustum, lights their range, cone or
  direction, sound sources their range; a selected `Camera3D` shows its
  picture in an inset. A turn shows its angles in the inspector as it
  goes, and the 3D lights' fields show a mixed selection. The bridge's
  `drag` takes 3D points with an `axis` and a `space`
  (`fanalor-bridge::DragPoint`), and `camera_inset` answers the inset's
  picture. In `fanalor-core`, `EditorView3D` gains `inset`
  (`CameraInset3D`) and `UiFrame` `view_3d_inset` and
  `capture_view_3d_inset`.
- The public site (`website/`): guide, changelog, roadmap, contributing, in
  English and Spanish, with `platformer`, `breakout` and `dodge` playable
  in the page; deployed to GitHub Pages at `fanalor.dev/Fanalor-Engine/`.
- The sample games restart: `R` in `platformer` (and a respawn after a
  fall), a new round in `dodge`, a new level in `breakout`, whose ball now
  waits on the paddle until launched.

### Changed
- Renamed the project from Voltra to Fanalor. Crates are `fanalor-*`,
  binaries follow them, and the public site is
  <https://fanalor-labs.github.io/Fanalor-Engine/>. Environment variables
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

[Unreleased]: https://github.com/Fanalor-Labs/Fanalor-Engine/compare/V0.4.0...HEAD
[0.4.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/V0.4.0
[0.3.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.3.0
[0.1.0]: https://github.com/Fanalor-Labs/Fanalor-Engine/releases/tag/v0.1.0
