# A body is drawn between its last two ticks, and its transform keeps the tick (stage 150)

The overview's "Fixed-step pose interpolation, both dimensions" made
real, beside the 2D entry it builds on, *The game gets two ticks, and
they run before the steps*: bodies move in the fixed tick (60 Hz), a
frame is drawn at whatever rate the display runs, and at 144 Hz a body
drawn at its last tick's pose stands still for two or three frames and
then jumps a tick — a judder a following camera makes plain.

- **The setting**: `physics_interpolation: bool` in `default.render.ron`
  (`RenderSettings::physics_interpolation`, `#[serde(default)]`, off), so
  an off project draws as 0.4 did. Read when the window opens — a 2D
  game opens the file now, for this one field; the rest is still read by
  the first 3D frame — and again when the file changes.
  `App::set_physics_interpolation` turns it on or off from code (tests,
  a headless run, an options screen): a file that names the field wins,
  warned about when it replaces the code's choice; one that does not
  name it, or will not parse, leaves the code's choice, else off.
- **What is interpolated**: every entity with a transform and a
  `RigidBody2D`, a `CharacterBody2D` or a `RigidBody3D`, and any entity,
  2D or 3D, marked `InterpolatedPose` — a registered unit component
  (`InterpolatedPose::NAME`), shared by both dimensions as `Sensor` is,
  for what the fixed tick moves by hand (a platform, a projectile
  without a body, a child moved relative to its parent). The inspector
  offers it as a checkbox under the transform, except on a body or a
  character, which are interpolated anyway.
- **Two ends a tick, a blend a frame** (`fanalor_scene::physics_interpolation`):
  `begin_tick` before each fixed tick takes each interpolated entity's
  local transform as where the tick starts; `end_tick` after the tick's
  2D and 3D steps takes where it ends — both kept in `TickPoses<T>`, a
  runtime component never registered, saved, copied or replicated, gone
  with its entity. After the frame's steps (and the spawns they made),
  `blend` works out each one's drawn pose, `fraction` of the way between
  the two: the clock's banked time over a step
  (`PhysicsClock::fraction`, clamped to `0..=1`). Translation and scale
  by lerp, a 3D rotation by slerp, a 2D angle the short way — the
  `Interpolate` implementations replication already draws remote
  entities with (stage 134), exact when the two ends are equal. The
  start is taken afresh each tick rather than carried from the last
  end, so a move made between ticks (the per-frame tick, an editor drag)
  is where the next blend starts, not a slide from where the step left
  it.
- **A draw-time override, never a write.** The transform keeps the
  step's pose, so game code, physics, the network, the audio listener
  and the CPU picks read the true pose. What draws reads the override:
  `WorldTransforms2D::drawn` / `drawn_seen_from` /
  `recompose_drawn_seen_from` (the batch), `WorldTransforms3D::drawn`,
  and the single lookups `hierarchy::drawn_matrix_2d` / `_3d`. A child
  composes from its drawn parent, so it follows the blend (Godot reaches
  children by its tree, Unity's interpolated `Transform` by its
  hierarchy; ours by the composition every consumer already reads).
  The memoised pass (`compose.rs`) reads one more sparse set, only when
  asked for the drawn pose; with nothing interpolated that is one lookup
  and the same matrices bit for bit.
- **The override holds only while the transform is still the step's.**
  `TickPoses::drawn_over(pose)` answers the blend only if the component
  equals, exactly, what the last step left; anything that wrote it since
  — the per-frame tick, an animation clip, the editor, the network — is
  drawn where it wrote, never pulled back. `bevy_transform_interpolation`
  resets its easing on an outside change for the same reason.
- **When it runs**: while the setting is on and the world simulates —
  not authoring, paused or half way through a scene change. Otherwise
  (and on the editor's Stop, a reset) every `TickPoses` is removed, so
  what is drawn is the transform. A Step pressed while paused is drawn
  where it lands.
- **What draws through it**: the sprite batch (sprites, text, tiles,
  shapes, all of it), 2D lights and their occluders — a collider-shaped
  caster casts from where its body is drawn, by the pose its
  `WorldTransforms2D` was composed from (`is_drawn`), so it agrees with
  the polygons; the editor's outline of the selected caster
  (`outlines_of`) stays on the stored pose — skinned sprites and GPU
  emitters, the 2D camera's place and its own turn (`camera::placement`,
  so a camera riding a body is as smooth as the body), the 3D camera's
  view, the 3D draw list (and so its shadows and the editor's ID pass,
  which is a picture of the draw) and 3D lights.
- **Teleports**: `reset_interpolation(world, entity)` (Godot's
  `reset_physics_interpolation`) makes the entity and every interpolated
  entity under it start the blend where it is now. Called in the fixed
  tick after the move, the tick then moves on from where it landed.
- **A spawn starts unblended**: an entity first met at a tick's end has
  both ends the same; one spawned after the steps has nothing remembered
  and is drawn where it is.
- **Camera rigs read the drawn pose**: `CameraFollow2D` aims at its
  targets' drawn place (`camera_rig::drawn_position`) — its own place,
  which it writes, stays the true one. The rig runs before the frame's
  steps, so it reads the pose the last frame drew: a frame behind the
  drawn body, as it was a frame behind the tick before, and as evenly
  spaced as the body.

**What the engines do.** Godot 4.3: `physics/common/physics_interpolation`
is a project setting; nodes keep their physics-tick transforms and the
rendering server draws between the previous and current tick by
`Engine.get_physics_interpolation_fraction()`; `reset_physics_interpolation()`
for a teleport; nodes moved outside `_physics_process` should not be
interpolated, and cameras often need their own handling. Unity:
`Rigidbody.interpolation` per body (`None`, `Interpolate`, `Extrapolate`);
the engine writes the interpolated pose into the `Transform` each frame,
while `Rigidbody.position` holds the physics one — so a script reading
`transform.position` reads a pose up to a step behind the simulation, a
well-known trap. Bevy: `Time<Fixed>::overstep_fraction()`; no built-in
transform interpolation, and the community `bevy_transform_interpolation`
keeps `start`/`end` components set in `FixedFirst`/`FixedLast` and eases
`Transform` itself after the fixed loop, resetting on an outside change.

Our shape is Godot's — a project setting, a draw-time blend, the
components left at the tick, a reset for teleports — with Bevy's two
ends taken around each tick, and with Unity's per-body opt-in turned
into an opt-in mark for what is not a body. Unity's write into the
`Transform` is the shape rejected: every reader would have to know
which pose it is reading, and picking, physics and the network would
each need a way back to the true one. Godot's per-node mode (inherit,
on, off) is narrowed to bodies, characters and a mark: an entity moved
in the per-frame tick is drawn where it is, and opting it in would only
lag it.

Rejected:

- **Extrapolation** (Unity's `Extrapolate`): no tick of latency, but a
  body is drawn where it has not been, and through the wall it is about
  to hit.
- **A global `GlobalTransform` cache blended in place**: decision
  `d036` keeps composed matrices computed per frame; the override is
  read where they are composed.
- **Writing the blend into the transform for the draw and back after**:
  the editor's UI runs inside the draw and reads and writes transforms;
  a restore would undo its edits.

Pinned by `fanalor-core`'s `app/pose_interpolation/tests.rs`: a 60 Hz
tick drawn at 144 Hz spaces a 2D and a 3D body's drawn positions within
1 % of a frame's travel, where off they stand still on more than half
the frames and otherwise jump a tick; the transform is bit for bit the
off run's every frame, and a pick reads it; a teleport in the fixed tick
after `reset_interpolation` is never drawn in the gap, and without it
slides through it; a despawned body is dropped and a new one is drawn
where it is; a child of a body is spaced as evenly and sits at its
offset from the drawn body; a snapping `CameraFollow2D` follows as
evenly; off, or paused, draws the tick pose bit for bit, and a body
dragged while paused is drawn where it was put; a despawned body's slot,
reused with a new generation, starts unblended; the setting read from
`default.render.ron` and on change, a choice made in code standing unless
the file names the field (`setting_tests.rs`). `fanalor-scene`'s
`physics_interpolation/tests.rs`: a spawn unblended, a blend between the
ends with the component kept, an outside write winning, the 2D short way
and the 3D slerp, children in both dimensions, the reset reaching a
marked child, which entities are remembered, the drawn pass equal to the
stored one with nothing blended, a camera and a collider shadow placed
where the body is drawn, and a collider shadow placed by the stored pose
for occluders over stored transforms and for the editor's outline. `PhysicsClock::fraction`, the render settings'
field and the inspector's checkbox have their own. Every existing
screenshot test runs with the setting off and is unchanged.

**Not yet**:

- The `--3d` template turning it on (stage 159) and `CameraFollow3D`
  reading the drawn pose (152), with `CharacterBody3D` interpolated as
  `CharacterBody2D` is (152): it joins `Ticked for Transform3D`
  (`physics_interpolation/ticked.rs`), the inspector's body exclusion
  (`inspector/interpolated_pose.rs`) and the stamp's fingerprint.
- Camera rigs run before the frame's steps (`update_camera_rigs`), so a
  rig aims at the pose the last frame drew — a frame behind the drawn
  target. A follower is never interpolated itself, so its rig could run
  after `blend_poses` and aim at this frame's: for 152, with
  `CameraFollow3D`, as one change for both rigs.
- Trails (`Trail2D`) and CPU particle emission sample the true pose:
  they advance before the frame's steps, when its blend is not known.
- The editor's gizmos, selection outlines and collider overlays stay on
  the true pose (they edit it), up to a tick off a body drawn between
  ticks in play mode; the 2D pick reads the true pose while the 3D ID
  pass picks what is drawn.
- A per-entity opt-out for a body (Godot's mode `Off`).
- The audio listener rides the true pose of its entity.
- No benchmark suite: off costs a lookup per composition, and on, a copy
  of each interpolated transform twice a tick.
