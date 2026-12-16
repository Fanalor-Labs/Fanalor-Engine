# A 3D limb reaches by two bones and a pole; a joint looks within a cone (stage 176)

A foot stands on the step under it, a hand takes the rail, a head turns
to whoever walks up. 0.5 had IK in 2D only (`TwoBoneIk` on a `Bone2D`,
d148); "3D inverse kinematics" was in 3d-overview's "Not in 0.5". The
courtyard's character stood on a 34° flight with one foot in the air.

## Prior art

- **Godot 4.6**: `IKModifier3D` with `TwoBoneIK3D` and the chains
  (`SplineIK3D`; `IterateIK3D` → `FABRIK3D`, `CCDIK3D`), and
  `LookAtModifier3D` (4.4), all `SkeletonModifier3D`s run after the
  animation, which put the pose back before the next frame's. Two-bone
  and spline are deterministic; the iterated ones depend on their options.
- **Unity Animation Rigging**: `TwoBoneIKConstraint` (root, mid, tip,
  target, hint, a weight each), `MultiAimConstraint`,
  `ChainIKConstraint`; the Animator's `OnAnimatorIK` is where a game sets
  the goals once the clips have posed the body.
- **Unreal**: Two Bone IK (effector and joint target), Look At, FABRIK,
  CCDIK, Full Body IK in Control Rig. Its foot-placement sample, like
  Unity's, lowers the pelvis by the lower foot's drop before the legs'
  IK, so the lower leg can reach.
- **Bevy**: none built in.

## Chosen

The two every engine has, analytic so a server and a predicting client
agree: a two-bone limb with a pole, and a look-at. Each is a component on
the joint the solve ends at — 2D's shape — with Unity's weight, so a game
fades IK in and out. `fanalor_scene::ik3d`.

- **`TwoBoneIk3D { target, pole: Option<String>, root: u32, weight,
  align_tip, enabled }`** on the tip joint (`ik3d/two_bone.rs`): its
  parent is the middle joint, its grandparent the root joint; `target` and
  `pole` are paths from an ancestor `root` parents up, as `Skin3D`'s
  joints are, so each prefab copy reaches for its own. Solved in Unity's
  and Unreal's order: the **middle joint bends about its own hinge** (the
  axis across the two bones as the clip poses them) to the angle the
  reach needs; the root joint turns the tip onto the target; then the
  root joint **swings the limb about the root–target line** until the
  middle joint is on the pole's side, in the plane of the root, the
  target and the pole. So a knee only ever bends as a knee does, and a
  pole off the clip's bend turns the hip, not the knee. With no pole, the
  plane the limb bends in now. Lengths are read from the pose as drawn
  (`bend_two_bone`, public for a game that wants the answer without the
  turn; a target on the root gives a folded limb, never NaN). Out of
  reach the limb is straight at the target. `align_tip` gives the tip the
  target's world rotation. `two_bone::Limb` (the joints a component
  names) is `#[non_exhaustive]`: read, not built.
  Defaults: target `"target"`, no pole, root 3 (up past the middle and
  root joints to the rig that holds them), weight 1, enabled.
- **`LookAt3D { target, root, forward, limit_degrees, weight, enabled }`**
  (`ik3d/look_at.rs`): turns the joint so `forward` — in the joint's own
  space, −Z by default as cameras and lights look; +Z for a glTF
  character's face — points at the target, at most `limit_degrees` from
  where the clip points it (a cone, Godot's and Unreal's limit; 180, the
  default, is none). The turn is the shortest arc, then a twist about
  the new forward that **brings the joint's up back** to where it was,
  so a target swept round behind and above does not roll the head; a
  target straight behind turns it about its up.
- **Each joint is turned by the shortest arc**, worked out in its drawn
  parent's frame and multiplied onto its local rotation, so its twist is
  kept and a parent scaled 2× or mirrored in x is solved exactly
  (`turn_towards`). A weight below one slerps each joint's local rotation
  from the clip's to the solved one; 0, a negative number or NaN turns
  nothing, so the pose is the clip's bit for bit.
- **When** (`fanalor-core`'s `update.rs`): after the clips, the physics
  steps and the pose blend; after the slot stage 177a's ragdoll drive will
  fill; after a new game turn, **`Game::late_update`**; then IK
  (`App::solve_ik_3d`), then the camera rigs. Targets are read through the
  drawn poses (`drawn_matrix_3d`), so a target a falling body carries is
  reached in the frame the body is drawn there, not the next. Only while
  the world simulates: d148's rejection of IK while authoring stands. 2D's
  IK stays in `advance_animations`.
- **Put back, Godot's way** (`Ik3D`): the pass records each joint's
  rotation before and after it turned it, and before the next frame's
  clips puts back every one still at its `after`. A joint a clip keys is
  written again by the clip anyway; one no clip keys starts each frame
  from its own pose, so a weight of 0.5 stays halfway rather than creeping
  to the target frame by frame.
- **Order**: limbs and looks are solved shallowest top joint first, so a
  spine's look is done before a head's under it; ties by entity.
- **Problems**: `IkProblem3D` (`#[non_exhaustive]`, 173b's policy, a
  compile_fail doctest pinning it): no 3D parent or grandparent, no
  ancestor at `root`, no target, no pole, a target or pole that moves
  with the joints it would move, a look whose `forward` has no length or
  is not finite (`NoForward`). The inspector shows the
  reason; the pass logs it once per entity and problem while it lasts and
  moves nothing.
- **`Game::late_update(tick)`** is new: once a frame, after the clips,
  the steps and the blend, before IK and the camera rigs — where a game
  reads the drawn pose and places IK targets from it (Unity's
  `OnAnimatorIK`). `update` runs before the clips, which write the hips
  over anything a game put there. It is handed no collision, broken-joint
  or clip events (those are `update`'s); the contacts and `physics_3d`
  are there to read, as the step left them. It runs only while the world
  simulates. A default method: a game that does not need it writes
  nothing; `App::with_late_update` is the same hook for an app with no
  `Game`. A trait's shape is the game library's ABI, so
  **`game::stamp::ABI` is 2**: a library built for 1 is refused, and
  every game library is rebuilt. The fingerprint lists `TwoBoneIk3D` and
  `LookAt3D`.

### The rename

`TwoBoneIk` became **`TwoBoneIk2D`** and `IkProblem` **`IkProblem2D`**
(3d-overview "Naming", rule 2: a twin landed). Scene format **version
3**: `RENAMES` row `(2, [("TwoBoneIk", "TwoBoneIk2D")])`, every shipped
scene and prefab written as version 3 by `cargo xtask migrate`, the v2
fixtures kept and a v3 twin of each beside them, and a v2 2D limb pinned
loading as `TwoBoneIk2D`. No Rust alias: 0.6 is where 173a removed the
last ones.

### The editor

The inspector shows both components with a "not solving: …" line from
`IkProblem3D::describe`. The 3D view draws a selected limb's chain (root
joint, middle, tip), a cross on its target with a line from the tip, a
cross on its pole with a line from the middle joint, and a look's forward
and target (`view3d/limbs.rs`), at the drawn pose.

### The courtyard

- The character's generator adds **`FootL`/`FootR`**: nodes under the
  shins at the soles, in no skin and keyed by no clip
  (`tests/assets/character.rs`, `TIPS`).
- The player prefab puts a `TwoBoneIk3D` on each foot (root 6: the
  `Model`), its target and its knee's pole children of `Model`, the poles
  2 m ahead; and a `LookAt3D` on `Head` (forward +Z, 60°, root 5). All
  weights 0 in the file; the game sets them.
- **`src/feet.rs`**, in `late_update`, on every end that draws players
  (not a dedicated server): a ray down from each foot from 0.5 m above
  the model's floor (its origin, less the `CharacterBody3D`'s skin). The
  ray starts inside the capsule's column (the foot's x and z pulled in to
  its radius), so it never starts inside a wall a toe pokes into; what it
  meets is ground only if met from outside, no steeper than the body's
  `floor_max_angle`, and a static or kinematic body — not a crate it
  pushes nor another player (`feet/ground.rs`). Each leg's target is the
  foot's clip position moved by its ground's height, weighted 1 when the
  clip has the foot planted down to 0 at 0.1 m up; no ground, or in the
  air, weight 0. A foot asks the hips down for its ground weighted by
  that contact and **keeps asking while it swings**, so a foot swung over
  a drop lowers nothing and one walking along a kerb's low side holds the
  hips down through its swing; the hips ease to the most any foot asks,
  at most `MAX_DROP` 0.35 m, at `HIPS_RATE` 12/s (and are put back next
  frame if no clip wrote them). On the flat every ground is at the floor
  and the feet are the clip's.
- **`src/gaze.rs`**: a head's target eased onto the nearest other
  player's head within 4 m at `AIM_RATE` 8/s — round the head, its
  direction turned and its distance changed, so a change of nearest
  player turns the head rather than snapping it — and its weight eased in
  and out at rate 5/s.

## Measured

- `ik3d/tests` (scene): a 0.45/0.42 m limb reaches **1000** seeded targets
  in [|l1 − l2| + 0.02, l1 + l2 − 0.02] m within **1e-4 m**, its middle in
  the root–target–pole plane within **1e-3 rad**; out of reach it is
  straight, the tip **0.87 m** along the line. Weight 0.5: each joint the
  slerp halfway within 1e-4 rad; weight 0: the clip bit for bit; 60
  frames at 0.5 leave each joint within 1e-5 rad of the first frame's. Under a root scaled 2× or mirrored in x the
  tip within 1e-4 m. A pole 60° off the clip's bend, 200 seeded cases:
  the knee's hinge kept within **3.5e-4 rad**, the tip within 3.7e-6 m,
  the knee in the pole's plane within 5.8e-6 rad. A look within 1e-3 rad
  inside its limit; 90° off with a 60° limit, 60° ± 0.1°; a target swept
  round behind and above turns the head at most 0.11° a step, its up's y
  never below 0.989.
- `fanalor-core/tests/ik3d.rs`: a hand reaches a falling ball, at 50 Hz
  ticks drawn interpolated, within **1e-4 m** in the frame the ball is
  drawn there; moving IK before the steps puts it 0.037 m behind. Four
  limbs that cannot solve log **1** line each over **600** frames and move
  nothing. `tests/bones.rs` unchanged.
- `games/courtyard/tests/feet.rs`, against the same match run with the
  legs' IK taken off: on the flat both feet, the knees and the hips **0 m** from the
  clip's (< 1e-3); standing across the tower's first flight (34.0°) both
  soles **0.008 m** above it (< 0.03; the clip alone leaves one 0.112 m
  up), the hips lowered **0.125 m** (≤ 0.35). `tests/feet_kept.rs`:
  walked into a crate, pushing it 5.8 m, no foot raised over the clip's
  (6e-6 m; < 1e-3); into a wall, the feet the clip's within 1e-6 m;
  walked 5.9 m along a 0.3 m kerb's edge, the hips lowered
  **0.29999 m** throughout (bob 1e-7 m, < 0.03; weighting by contact
  without holding bobs 0.006..0.288 m).
- `ik3d/100-limbs`: **0.20 ms** a frame in release (2 µs a limb, path
  resolution and drawn matrices included).

## Not yet

1. **Smoothing a foot** between frames (the hips ease; a foot's target
   moves to a new step's height in one frame).
2. **A foot's angle** to the ground's normal (`align_tip` with a target
   turned by the hit's normal), and toes.
3. **Chains**: FABRIK, CCD, a spline — Godot's `ChainIK3D`, Unity's
   `ChainIKConstraint`.
4. **Twist limits and joint limits** on a limb; a look's limit as an
   ellipse rather than a cone.
5. **Non-uniform scale** above a limb: solved as the drawn matrix says,
   not exactly.
6. **Hands on things**: the courtyard's arms have tips since 177a
   (`HandL`, `HandR`), but nothing reaches with them.
7. **IK in the editor's preview** while authoring (d148's rejection
   stands for now).
8. **Replicating weights**: each end computes its own from the same
   pose, which agrees only as far as the poses do.
9. **A Rust alias** for `TwoBoneIk`: none (0.6 removes aliases, 173a).

A ragdolled joint skipped by IK, with stage 177a's drive in its slot, was
this list's first item: **done in stage 177a** (decision 177a).
