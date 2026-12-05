# A 3D character is cast and slid as 2D's, and camera rigs aim at this frame's drawn pose (stage 152)

The 3D twins of four 2D decisions: *Characters are cast and slid, not
simulated* (d089), *A fast body is stopped ahead of the solve, and swept
after it* (d091), *One-way colliders remember what they let through;
floors carry by pose* (d092) and *A camera rig is two components* (d093).
They are built on parry's casts. The stage settles four questions the
stages before it left open: who owns a model's colliders under a
character (149), whether rigs run before or after the pose blend (150),
where look is read (151), and what a query answers.

## Queries

`fanalor_physics3d::query3d::{ray, shape_cast, overlap}` answer
`RayHit3D` / `ShapeHit3D` / `Vec<Entity>`. A hit names both the collider
met and its `body` (the compound's owner, or itself when static).

- **One `QueryFilter` for both dimensions.** It lives in
  `fanalor-scene` (`query_filter.rs`): `mask`, `exclude` and `sensors`.
  `fanalor_physics2d::query::QueryFilter` re-exports it.
  `QueryFilter::admits` matches `exclude` against the collider *or its
  owner*, so excluding a body excludes its whole compound. This is
  Rapier's `exclude_rigid_body`.
- **Poses are live, geometry is kept.** A query reads each collider's pose
  from the `World` as it is now, so it meets a platform the tick just
  moved. It takes geometry from the step's `ShapeCache` (`lookup`), because
  a hull or a BVH costs too much to build per question. A primitive added
  since the last step is built on the spot (`shape::build_unstored`, with
  no mesh store involved). A model's mesh collider waits for its first
  step.
- **Touching is not hitting.** `cast_among` casts per convex piece, and
  per triangle of a mesh through its BVH. A shape that starts in contact
  counts as a hit only if the motion goes into that surface (`PARALLEL`).
  Otherwise parry's `cast_shapes` decides. One overlapping by more than
  `TOUCH` (0.1 mm) is a hit at distance zero, with its depth. This lets a
  character standing on a floor slide along it, while a wall made of the
  same mesh still stops it.
- **The normal at a touch is measured settled** (`cast::settled`). At a
  touch, GJK's normal for a rounded shape on a large flat face leans by
  up to 6°, which launched a character walking across a 100 m floor. A
  capsule's normal is therefore measured from its segment, a radius
  away. Any other shape is backed off 1 cm along the first estimate and
  measured again, which brings the noise down to 1e-5. The witness point
  is refined by `contact` at the impact pose, because GJK's witness
  wanders by millimetres across a face.

## Continuous collision

`SolverParams::continuous` (on by default) is the 2D design on parry's
nonlinear time of impact.

- `continuous::predict` runs before the narrow phase. A collider counts as
  fast when its predicted travel in one step exceeds its thinnest half
  extent; the travel is `|v + g·dt|·dt` plus spin times the bounding
  radius. A fast collider has its AABB swept and its `Placed::reach` set
  to the travel. The narrow phase widens the speculative margin by both
  colliders' reach, so the solver's rigid speculative contact stops it in
  the step it would have crossed.
- `continuous::sweep_after` runs after the solve. It sweeps each fast
  collider along its body's move, start pose to end pose, against static
  colliders it was not already touching, using `cast_shapes_nonlinear`. A
  kinematic collider is not static (it moves this step) and is left to
  the contacts. A hit puts the body back `HAIR` (1 mm) short of the wall,
  keeping its velocity, as Box2D does.
- Contacts that are only speculative are kept out of `Stepped::contacts`
  and the touching set, so a fast fall onto a floor reports one `Began`,
  on landing.
- **What it costs is paid by fast pairs only.** The narrow phase lists the
  contacts of pairs with a fast collider (`Collided::reaching`); only
  those can hold a speculative point past the margin, and only those are
  checked, dropped in place at the end and hashed for the sweep's touching
  set. `predict` works a body's move out once per run of its colliders,
  keeps a map of fast bodies only, and skips the sleep lookup while
  nothing sleeps. The first version copied every contact twice and hashed
  every reported pair once any body was fast (review, *Measured*).

## `CharacterBody3D`

`CharacterBody3D` (scene) and `move_and_slide(world, physics, entity,
velocity, delta) -> Option<Slide3D>` (physics3d) port the 2D algorithm.
Each move goes through these steps in order:

1. **Carry.** The character is carried by the floor it stood on, by that
   floor's composed pose (with its turn about `up` when `carry_rotation`
   is set). Because this reads the pose and not a velocity, a clip or a
   script moving the platform carries the character too.
2. **Gather.** The colliders within reach of the whole move are gathered
   once.
3. **Slide.** The cast-and-slide loop runs up to `max_slides` times. Each
   cast uses the collider grown by `skin`: a capsule or ball by its
   radius, a box, cylinder or hull by parry's round shapes, so the gap
   holds at any angle. Floor, wall and ceiling are told apart by the
   normal's angle from `up`, with `FLOOR_ANGLE_SLACK` (0.01 rad, Godot's
   `FLOOR_ANGLE_THRESHOLD`; `fanalor_scene::floor_angle`, shared with 2D)
   past `floor_max_angle`: a slope authored at exactly the limit measures
   a few millionths either side of it, and without the slack it was a wall
   at random. On the ground a leaning wall is treated as
   upright, and in the air it is slid down. Where two surfaces meet, the
   move runs along the crease.
4. **Step.** A wall met on the ground is first tried as a ledge: lift by
   `step_height`, move across, come down.
5. **Snap.** If the character was on a floor and is not moving up, it
   reaches down by `snap`.
6. **Constant speed.** With `constant_speed_on_slopes`, the walk across
   stays the same over any slope, measured across `up` as 2D's is. This
   is not Godot's speed along the slope.
7. **Push.** Each dynamic body walked into gets an impulse along the
   contact normal at the contact point. The impulse is just enough to
   bring that point up to the character's speed into it, capped at
   `push_force × delta`. The body's inverse mass and inertia are the
   solver's (`SolverBody::from_body`), so a heavier crate moves less.

**What counts as the character's.** The colliders under a character are
its own. `colliders/owner.rs` stops at a `CharacterBody3D`, just as it
stops at a `RigidBody3D`. To the step, the character is an immovable
owner. Its cast excludes everything that character owns, so a model's
generated colliders never block it. It is a root
(`hierarchy::must_be_root`) and is drawn interpolated
(`Ticked for Transform3D`), like `CharacterBody2D`.

**Ledge edges.** A rounded collider that comes down half over a step
touches its edge on its curve. The cast's normal there leans by how far
the collider is over the edge, so a character half over a 30 cm step
"lands" on a 60° slope. To decide, `character/ledge.rs` casts a short ray
down just inside the touch and uses the normal of the face the edge
belongs to. A ray that starts inside the solid is a touch on a face, not
an edge, and is refused.

- A step's landing must also be no higher than `step_height` above where
  the collider's lowest point started. Without that check, a capsule
  lifted 35 cm reaches over the edge of a 60 cm ledge and hangs on it.
- Unity's CharacterController stands on any touch below the capsule's
  centre. Rapier's autostep moves on by a `min_width` until the shape is
  over the top. Godot 4 has no step climbing and lets the capsule slide off.

**Facing.** The capsule never turns with the character. A game faces the
model under it (a non-physics child) in the per-frame tick, from
`CameraFollow3D::yaw()`. A write to the character's own transform every
frame would end the pose blend (150), which holds only while the
transform is still the one the last step left. The game's `update` runs
before `update_camera_rigs`, so a yaw read there is last frame's: the
model trails a look by one frame's turn. A game that minds turns the rig
itself from `update` (`look: None`, `CameraFollow3D::turn` with the
input) and reads the yaw after; guide 13 shows both. The rigs cannot move
ahead of the game's update: they follow the target's drawn pose, which
the fixed steps and the pose blend after the update decide.

## `CameraFollow3D` and `SpringArm`

- **One component, two modes** (`FollowMode3D`):
  - `ThirdPerson { distance, arm_radius }`: behind the pivot (target +
    `offset`) along the camera's +Z.
  - `FirstPerson`: at the pivot.

  The other fields are `pitch_limits`, optional `yaw_limits`, `smoothing`
  (the pivot's exponential ease), optional `LookActions` and
  `look_speed`. The first yaw and pitch come from where the camera was
  put, so an author aims it in the editor. `turn(yaw, pitch)` is the
  game's own look, held to the same limits.
- **The arm.** A ball of `arm_radius` is cast from the pivot. The cast is
  `ArmCast`, a trait in `fanalor-scene`, because the scene crate cannot
  see the 3D world. `fanalor_physics3d::SpringArm` implements it, ignoring
  the target's and the camera's own compounds and sensors.
  - Behind a wall the arm shortens on the same frame, so the camera is
    never inside the wall.
  - Once the wall is gone the arm lets out at the smoothing rate. This
    matches Cinemachine's damping: 0 into a collision, some out of it.
  - A pivot inside a wall brings the camera in to the pivot.
- **Look is read per frame**, as decision 151 requires. `update_3d` takes
  `look(negative, positive)` (core passes `Input::action_axis`) and turns
  by strength × `look_speed` × the frame's delta. One second of a held
  look turns the same angle at 60 Hz and at 144 Hz, to 1e-4.
- **A missing target** (despawned, never there, or the camera itself)
  holds the camera still and is said once. A respawn with the same
  `SceneId` is followed again.

## Rigs run after the pose blend, in both dimensions

Core's frame used to run `update_camera_rigs` beside the animations,
before the steps, so a rig aimed at the drawn pose of the frame before.
Now it runs right after `blend_poses`, for `CameraFollow2D`,
`CameraFollow3D` and `CameraShake` together, and `update_audio` follows
it so the ears ride on the camera where the rigs left it.

Nothing after the blend moves a follower: a follower is never
interpolated (a camera is not a body), and the draw reads its transform
as written. A follower parented under an interpolated body is placed
against its ancestors' *drawn* poses (`set_drawn_world_transform_3d`,
`drawn_parent_matrix_2d`), not their ticked ones: the draw composes the
blended parent, so a local written against the ticked one was drawn a
tick's blend away, jittering by a tick's travel every frame. This is Cinemachine's `LateUpdate` brain, Godot's camera
following `get_global_transform_interpolated()` in `_process`, and Bevy's
camera systems in `PostUpdate`.

## The tick

`Tick` gains `physics_3d: &PhysicsWorld3D`, for queries and
`move_and_slide`, and `gravity_3d`, to fall by. The game stamp's
fingerprint now hashes `Tick`'s layout, `CharacterBody3D`,
`CharacterContact3D`, `CameraFollow3D`, `QueryFilter`, `Slide3D`,
`RayHit3D` and `ShapeHit3D`.

## What the others do, and why this shape fits

- **Godot.**
  - Queries: `PhysicsDirectSpaceState3D`.
  - Continuous collision: `continuous_cd`, done by ray.
  - Character: `CharacterBody3D.move_and_slide` with `floor_snap_length`,
    `floor_stop_on_slope`, `floor_constant_speed`,
    `floor_block_on_wall`, and platform velocity. It has no step climbing.
  - Camera: `SpringArm3D` with a child `Camera3D`.

  We take its character API (a velocity in, contact flags and normals
  out) and its arm. We carry by pose rather than platform velocity, which
  a clip does not have, and we add steps.
- **Unity.**
  - Queries: `Physics.Raycast` / `SphereCast` / `OverlapBox` with layer
    masks.
  - Continuous collision: per-body Continuous / ContinuousDynamic /
    ContinuousSpeculative modes.
  - Character: `CharacterController` with `stepOffset`, `slopeLimit` and
    `skinWidth`. It is capsule-only, and pushing is left to
    `OnControllerColliderHit`.
  - Camera: Cinemachine's Third Person Follow with a camera radius and
    collision damping, run from `LateUpdate`.

  We take its step offset, its damping into and out of a collision, and
  its late update. We do not take its per-body continuous modes: ours is
  automatic, as 2D's is.
- **Bevy / Rapier.**
  - Queries: `QueryPipeline` with a `QueryFilter` that excludes a
    collider or a rigid body and sensors.
  - Continuous collision: soft CCD (a prediction distance) beside hard
    CCD (nonlinear time of impact).
  - Character: `KinematicCharacterController` with an offset, slide,
    autostep (`max_height`, `min_width`), slope angles, snap to ground,
    and impulses for dynamic bodies.
  - Camera: none built in.

  Our filter is Rapier's. Our continuous collision is its soft CCD
  (speculative contacts widened by `reach`) plus its hard CCD limited to
  static colliders. Our push is its character impulses, capped. Our
  ledge rule is a probe instead of its `min_width`, so a step does not
  teleport the character forward.

## Pinned by

**`fanalor-physics3d` integration tests:**

- `tests/character/`:
  - `ground.rs`: lands a skin above the floor; walks at 5 m/s within
    1 %; a wall takes the speed into it and a corner holds it; climbs a
    0.3 m step and not a 0.6 m one, and one exactly `step_height` tall
    and not one 2 cm taller; walking off a drop under `snap` stays on the
    floor every step and off a metre falls; a jump ends on a ceiling; the
    character's own model colliders never block it; a collider of
    triangle mesh is refused.
  - `slopes.rs`: stands on 40° (no millimetre down it in two seconds)
    and slides off 60°; 3 m/s up 25° keeps its horizontal speed within
    2 %; walking down 30° at 4 m/s stays on it with `snap` and leaves it
    with none; a slope at exactly the floor angle (and measured a hair
    steeper) is a floor and a degree more a wall, at 30°, 45° and 55°.
  - `push.rs`: 10 kg moves more than 2 m, 40 kg less than ¾ of that; no
    push force means a wall; a crate despawned mid-push is skipped.
  - `riding.rs`: rides a turning platform round its centre and turns
    with it about up only; a platform moved by hand carries the
    character, and one despawned carries nothing.
- `tests/continuous.rs`:
  - 300 m/s does not tunnel a 5 cm wall, and does with continuous
    collision off.
  - A fast fall reports one contact.
  - A wall on an unseen layer is passed.
  - A spinning bar is stopped short of a thin wall.
  - A kinematic wall moving away is not swept where it started.
- `tests/arm.rs`: the arm shortens behind a wall, through the target's
  model and a sensor, and recovers; a pivot inside a slab brings the
  camera in to it.
- `src/query3d/tests.rs`: the nearest ray hit, respecting layers.

**Unit tests:**

- `colliders/owner.rs`: a collider under a character is the character's.
- `camera_rig/follow3d/tests.rs`:
  - behind the pivot, looking where the camera was put;
  - the look rate at 60 and 144 Hz;
  - pitch and yaw limits;
  - first person;
  - the arm shortens and lets out;
  - a despawned target holds the camera and is followed again on
    respawn;
  - a parented camera;
  - a camera under its interpolated target is drawn where it was put
    (and `camera_rig/tests.rs`, the same in 2D);
  - limits written high to low hold as low to high.
- `floor_angle.rs`: the limit is a floor and a degree past it is not
  (fanalor-physics2d's `tests/character/slide.rs` pins it in 2D).
- `hierarchy/link/tests.rs`: a 3D character is a root, and its model may
  be under it.
- `physics_interpolation/tests.rs`: a 3D character is remembered in 3D
  only.

**Core:**

- `app/pose_interpolation/tests.rs`: a 2D camera is on the ball as drawn
  this frame.
- `app/pose_interpolation/character_tests.rs`:
  - a character the fixed tick walks is drawn evenly at 144 Hz;
  - a third-person camera is on its drawn pivot every frame.
- `app/tick/tests_3d.rs`: a fixed tick lands a character on a floor and
  casts a ray.

**Editor:** `inspector/character3d.rs` and `interpolated_pose.rs`.

**Measured.** Continuous collision, review and fix. The review measured
the first version on the gate's thousand-body pile (whose bodies start
free-falling off the floor's edge from step ~534) at +0.10–0.17 ms (3–4 %)
on steps with a fast body and +0.03–0.05 ms (~1 %) without. In-process
A/B after the fix: two identical piles, one with continuous on and one
off, stepped alternately (the order swapped each step), the per-step
difference's median, less that of an on/on control; three runs of four
900-step rounds each, before and after, at a load of about 1.5 on four
cores:

| | steps with a fast body | other steps |
| --- | --- | --- |
| before the fix, on − off | +0.18, +0.19, +0.22 ms | +0.04, +0.07, +0.06 ms |
| before, on − on (control) | +0.03, +0.05, +0.04 ms | +0.03, +0.04, +0.03 ms |
| after the fix, on − off | +0.05, +0.07, +0.04 ms | +0.03, +0.05, +0.02 ms |
| after, on − on (control) | +0.04, +0.00, +0.02 ms | +0.03, +0.02, +0.01 ms |

So about +0.15 ms before and +0.03 ms (around 1 % of a 4.5 ms step)
after on steps with a fast body, and at most +0.03 ms on the others, inside
the control's spread.

The release gate (`cargo test --release -p fanalor-physics3d --test gate
-- --include-ignored`), alternated three times against main's tree
(`907688b`) on a four-core machine another build was loading (load ~4.8):

| run | main: pile median | 152: pile median |
| --- | --- | --- |
| 1 | 4.738 ms | 4.423 ms |
| 2 | 4.502 ms | 4.937 ms |
| 3 | 4.681 ms | 5.032 ms |

Both trees miss the 4 ms assertion at that load; the stack holds in
every run (0.121 cm and 0.010° drift over 10 s). The machine's noise is
wider than the difference between the trees. CI's `physics3d-gate` job is
the number that counts.

## Not yet

- A fast body swept against another moving body. The sweep runs against
  static colliders only — not a kinematic body's, which moves this step
  and is left to the contacts — and 2D's `bullet` has no 3D twin yet.
- A predicted character rolled back keeps its contact.
  `CharacterBody3D::contact` is `#[serde(skip)]` but the next move reads
  it (snap, the floor it is carried by), so a rollback re-simulates its
  first tick as airborne. Stage 156 restores it (spec, "### 156").
- A 3D one-way collider.
- A character pushing a kinematic body or another character.
- A character's capsule turning with it (face its model instead).
- A carried turn other than the twist about `up`.
- An arm collision mask: the arm meets every layer.
- A 3D `CameraShake`: the shake moves a 2D view only.
- Target groups and look-ahead in 3D.
- Lock-on, and shoulder offset as its own field: `offset` is the pivot's.
- A query meeting a model's mesh collider before the first step that
  builds it.
- Heightfields.
