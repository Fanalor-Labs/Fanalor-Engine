# 3D joints are 2D's solver with Jolt's angles, and a limit holds with its anchors (stage 153)

The 3D twin of *Joints are solved as Box2D v3 solves them, inside every
sub-step* (d087) and stage 122's mouse joint. `Joint3D` is a component
in `fanalor-scene`. `fanalor-physics3d` solves it in the same TGS Soft
sub-steps as its contacts (decision 148). The editor gets an inspector
section per kind, gizmos in the 3D view and a play-mode drag.

## What the engines do

- **Box2D v3** (2D only) settles the solver: soft constraints in every
  sub-step, warm started, relaxed after the positions move, joints before
  contacts. Limits are speculative inside their range and soft past it. A
  constraint force is the impulse over the sub-step. 2D already takes all
  of this, and 3D reuses it unchanged, so a joint tuned in one dimension
  behaves the same in the other.
- **Jolt** has the 3D vocabulary: `FixedConstraint`, `HingeConstraint`,
  `SwingTwistConstraint` (cone plus twist), `SliderConstraint`, and a
  `DistanceConstraint` with `min`/`max` and a spring that softens the
  limits. It splits a rotation into swing and twist and solves the
  anchors' three rows as one block. We take its kinds, its distance shape
  and its angles. We do not take its solver: Jolt runs sequential impulses
  with a separate position pass (Baumgarte-free, non-linear Gauss–Seidel),
  and pairing that with our soft contacts would give one world two
  stiffness models.
- **Rapier** has one `GenericJoint`: six locked/free/limited/motorised
  axes in a joint frame on each body. It is general, but every common case
  becomes a mask, an inspector of six axes and a frame per body. Rapier's
  own named builders (`RevoluteJoint`, `SphericalJoint`, …) are how it is
  usually used, so we use named kinds from the start. Like Rapier, we put
  the frame's rotation on the joint (`reference`).
- **Godot 3D** has one node per kind (`HingeJoint3D`, `ConeTwistJoint3D`,
  `SliderJoint3D`, `Generic6DOFJoint3D`, `PinJoint3D`). Each sits at a
  point between `node_a` and `node_b`, with the axis taken from the
  node's basis. We keep 2D's shape instead: one component, `a`/`b` by
  `SceneId`, anchors in each body's space. Our anchors do not move when a
  joint entity is re-parented, and the joint does not need to be a node
  of its own.

**Chosen**: 2D's component shape and solver; Jolt's kinds, swing–twist
angles and distance; one `reference` rotation, as Rapier's frame and 2D's
`reference_angle` are.

## The component

`Joint3D { a, b: Option<SceneId>, anchor_a, anchor_b: Vec3, reference:
Quat, collide_connected, kind: JointKind3D, break_force, break_torque,
impulses }`. It is registered with refs (so `a`/`b` remap in prefabs and
pastes) and has a template. `JointKind3D` has six kinds:

| Kind | Holds | Parts |
| --- | --- | --- |
| `Fixed` | anchors together, turn at the reference | — |
| `Hinge { axis }` | anchors together, turn about `axis` only | `limit`, `motor`, `spring` |
| `Ball { axis }` | anchors together | `cone_limit` about `axis`, `twist_limit` |
| `Prismatic { axis }` | `a`'s anchor on the line through `b`'s, turn held | `limit`, `LinearMotor`, `spring` |
| `Distance { min, max }` | anchors `min..max` apart | `spring` softens the limits |
| `Mouse { max_force, hertz, damping_ratio }` | `a`'s anchor pulled to `anchor_b` | — |

- **Axes are in `b`'s space**, as 2D's prismatic and wheel axes are.
  `reference` is `a`'s rotation in `b`'s frame where the joint stands at
  zero. A hinge's angle, a ball's cone and twist, and the turn a fixed
  joint or slider holds are all measured from it. It is one field at the
  top rather than one per kind, because four kinds read it.
- **The parts are 2D's types**: `AngleLimit`, `Motor`, `LinearMotor`,
  `RestSpring`, `Spring` and `TranslationLimit`. They are dimensionless
  scalars, so they were never 2D-shaped. Sharing them is not widening a
  2D type: their docs now name both dimensions' kinds.
- **Anchors are turned with the body, never scaled**
  (`Joint3D::anchor_in_world` / `anchor_on`), which is 2D's rule.
- `JointBroken` became **`JointBroken2D`** (a deprecated alias keeps the
  old name for 0.5), because its twin `JointBroken3D` now exists
  (3d-overview, *Naming*).

## The solver

`joint.rs` and `joint/` follow 2D's `solver/joint/` file for file where
the concept is the same.

- **Rows.** Every scalar part is a `Row`: a linear direction plus the turn
  it gives each body (`ra × d`, `rb × d`). A hinge's limit, a slider's
  travel, a rope's length, a motor and a spring are all rows. `limit.rs`
  holds 2D's one-sided limit: speculative inside the range (`c / h`), soft
  past it, and never pushing in the relax pass.
- **Blocks.** The anchors' three rows (`point.rs`), a held turn's three
  (`fixed.rs`) and a hinge's or slider's two held axes are each solved at
  once (`block.rs`). That is Box2D's point constraint in 3D, and Jolt's.
  `solve3` falls back to Jacobi when the 3×3 is singular relative to its
  diagonal (two bodies with no inertia about an axis).
- **A limit, motor or spring on a hinge or ball holds with its anchors**
  (`Along::anchored`, a Schur complement: the row's effective mass is
  taken with the point constraint held, and the point's correction it
  implies is applied with it). Solved one after the other, the limit and
  the point constraint fought. A door swung into its stop at 3 rad/s
  rebounded at 0.41 rad/s, and moving the limit last made it worse
  (0.545). Solved together it stops dead at 90.000°. Box2D needs no such
  step: in 2D a revolute's limit is about the one axis and decouples from
  the anchors. Jolt's equivalent is its position pass. The anchors' push
  a row gives is added to the anchors' impulse (`linear`), which is then
  the whole force at the anchors; the row's warm start is its own impulse
  alone, the anchors' part going with `linear`. Kept per row instead, the
  break measure read a hinge resting on its limit as holding a quarter of
  its weight (24.6 N of 98.1).
- **Angles** (`angles.rs`). `r = q_b⁻¹ · q_a · R⁻¹`. A twist about an axis
  is `2·atan2(r.xyz·axis, r.w)`, wrapped to (−π, π]. A held turn's error
  is `r`'s axis-angle, the shorter way round. A ball's swing is the angle
  between `a`'s axis carried into the world and `b`'s. Hinge and twist
  angles are therefore within ±π: a limit range wider than a full turn
  cannot be written.
- **Order per sub-step**: warm start joints, warm start contacts, solve
  joints (bias), solve contacts (bias), integrate positions, relax joints,
  relax contacts. Restitution and storing come after the sub-steps. This
  is 3D's existing loop with the joint passes put in front, as Box2D
  does. `joint_softness(h)` is 2D's: `2·min(contact_hertz, 0.125/h)` Hz
  at `joint_damping_ratio` 2. With `warm_starting` off a joint starts
  each step from no impulse, as a contact does, and is still warm started
  in each sub-step with what the step has gathered so far; skipping that
  left an impulse accumulated but never applied, and a rod resting on a
  hinge's limit read 23 kN of its 98 N within a second. 2D had the same
  gap and the same fix.
- **Breaking** is 2D's. The load is impulse / `h`, linear parts together
  and angular parts together; the linear part is the anchors' whole
  impulse, a limit's, motor's or spring's push at them included. Past a threshold the component is removed
  and one `JointBroken3D { entity, a, b, force, torque }` is raised. It
  reaches the game as `Tick::broken_joints_3d`, gathered over a frame's
  steps by `PendingPhysics`, and also through
  `PhysicsWorld3D::broken_joints` and `App::broken_joints_3d`.
- **Joined bodies don't collide** unless `collide_connected` is set. The
  pair is dropped after the broad phase, before the narrow phase does any
  work. Sensor pairs are kept.
- **Sleep.** A joint links its bodies' islands, as a contact does. A
  driven joint (a motor, a mouse) wakes its bodies and keeps the island
  awake. A settling island remembers its joints, without their impulses,
  in `Rest.joints`, and its sleepers that joints hold are kept in
  `Sleep::held`. A joint that changes, goes or is added wakes them. A
  joint whose bodies are all asleep is not prepared; its impulses are
  kept on the component for when they wake.
- **Robustness.** A joint naming a missing body or one body twice, an
  entity despawned between steps, an end that is no body (a joint on a
  plain entity with `a: None`), a non-finite anchor or reference, a zero
  or non-finite axis, or a kind with a rest, limit, `min`/`max` or spring
  rate that is not finite (`joint/numbers.rs`) joins nothing and solves
  nothing. It never panics. Each is said once per joint entity, with the
  reason, through the step's `Warnings` (keyed by entity and component,
  so a body carrying a joint has the two said apart), and said again
  only if the reason changes or the joint was fixed in between. Before
  the review a NaN spring rest left a hinge's body NaN in half a second,
  and every refusal was silent. A motor's speed and the caps (motor
  torque or force, a mouse's force) stay guarded where they are used;
  an infinite cap never binds. 2D does the same (`solver/joint/
  refused.rs`), its warnings kept by `PhysicsWorld2D`.
- **No joints, no cost.** One empty query finds the ends. Every later
  pass checks an empty `Vec` (the pair filter, the island links, the
  sub-step passes, store and break). See *Measured*.

## The editor

- **Inspector**: a *Joint 3D* section beside the 3D body's
  (`panels/inspector/joint3d.rs`, `joint3d/{kinds,rows}.rs`). It shares
  2D's rows for degrees, numbers, toggles, thresholds, motors, slide
  limits and rest springs. Its own rows are:
  - an axis edited as three numbers and kept unit length, an edit to zero
    being refused;
  - the reference as YXZ Euler degrees, the transform's order;
  - a cone as a toggle plus degrees, which starts at 45° when switched on
    (0° would make the joint rigid).
- **Gizmos** (`view3d/joints.rs`), drawn for the selection from where the
  bodies stand now, in Godot's joint orange:
  - both anchors and the link between them;
  - the axis;
  - a hinge's limit arc and rays, plus a ray at its current angle;
  - a slider's travel with marks at each end;
  - a ball's cone;
  - a distance's `min` and `max` marks.
- **Play-mode drag** (`grab3d.rs`). This is stage 122's grab in 3D. A
  press on a dynamic body casts `query3d::ray` through
  `UiFrame::physics_3d`. A transient entity (no `SceneId`) gets a `Mouse`
  joint at the hit: `1000 · mass` N (the mass from `query3d::mass`, new
  in this stage, which sums a density over the compound), 5 Hz, 0.7. The
  target moves on the plane through it facing the view, which is how
  Jolt's samples drag. The joint is let go on release, Stop, leaving the
  3D view (for the 2D or game view) and when the body or joint is gone.
  While held, the box and the click leave the drag alone.

## Measured

Gate (`tests/gate.rs`, release): the 1000-body pile, which has no
joints, timed alternately on this tree and on 152's (15e04e4), on the
shared build machine:

| Round | Runs each | 152 (15e04e4) median | 153 median |
| --- | --- | --- | --- |
| 1 | 8 | 3.76 ms | 3.98 ms |
| 2 | 6 | 3.69 ms | 4.03 ms |
| 3 | 8 | 3.59 ms | 3.57 ms; 3.60 ms with the guard |
| 4 (with the guard) | 6 | 3.71 ms | 4.23 ms |
| 5 (with the guard) | 10 | 4.16 ms | 4.19 ms |

Each run's own median falls between 3.43 and 4.53 ms on both trees. The
host is shared, and its load moves both trees by half a millisecond
between rounds: in round 5 152's own tree is over 4 ms. Comparing each
run with the one beside it, the committed tree (the guard, which keeps a
world with no joint out of their passes) is 0.05 ms slower at the median
over 24 runs, about 1 %. Rounds 1, 2 and 4 show more than that, and
rounds 3 and 5 show none.

With no joint, the only work added per step is O(1): one empty query and
empty lists. So the gap is either noise or code layout, not joint work.
CI's `physics3d-gate` job on its runner is the number that counts, as at
148–152.

The spec tests (`tests/joints.rs`), each with its tolerance:

- A door on a hinge stops at its limit: within 1°, never past 91°, and
  at the lower limit too.
- A motorised hinge reaches its speed within 2 %.
- A six-link ball chain hangs and settles: tip under the anchor within 1 %
  of its length, every speed under 1 cm/s, every gap under 1 cm.
- A slider stops at each limit within 1 cm, off its line by under 1 cm and
  turned by under 1°.
- A rope holds its length within 1 % and goes slack.
- A joint breaks past its force once: 98.1 N measured against 50 N, the
  force read within 5 %. A light load holds.
- A hinge resting on its limit (at 0 and −1 rad) and a ball on its cone
  report their load within 5 %, force and torque, and break past it once
  (`joints/loads.rs`; 2D's revolute the same, `tests/joint_loads.rs`).
- An entity despawned between steps joins nothing.

`joints/holds.rs`, `collisions.rs` and `sleeping.rs` add cases:

- a fixed plank holds;
- cone and twist limits hold;
- a zero axis or a missing body solves nothing;
- each refusal is said once in sixty steps, with its reason, and a NaN
  in a kind never reaches the body (`joints/warnings.rs`);
- joined bodies pass through each other unless asked not to;
- a pendulum sleeps, a motorised wheel does not, and removing a joint
  wakes the body.

## Deviations from the plan

- **`Ball` has an `axis`.** The spec lists only `cone_limit` and
  `twist_limit`, but a cone needs a centre line. It defaults to −Y, so a
  pendulum hangs along it.
- **`Distance` is Jolt's `{ min, max, spring }`**, with no `length`. The
  spring softens the limits (a bungee) rather than pulling towards a
  length as 2D's does. `min == max` is a rod.
- **`reference: Quat` sits at the top of `Joint3D`** rather than inside
  each kind.
- **`Mouse` is a sixth kind**, as it is in 2D, rather than a separate
  type.
- **`JointBroken` is renamed `JointBroken2D`**, with a deprecated alias.

## Not yet

- A 3D *Join selection* (2D's Physics menu).
- Dragging anchors with the 3D gizmo; for now the inspector edits them.
- Godot's 6-DOF joint, Jolt's cone with separate swing limits (an
  ellipse), path and gear constraints, and a motor on a ball (a target
  orientation).
- A mouse joint's angular damping (2D leaves it out too).
- 3D joint replication, which has 2D's caveat (d087).
