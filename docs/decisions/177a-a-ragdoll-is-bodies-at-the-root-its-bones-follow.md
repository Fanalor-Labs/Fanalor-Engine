# A ragdoll is bodies at the root; its bones follow (stage 177a)

A character knocked down falls as a body does — limbs swinging within a
shoulder's, an elbow's, a knee's range — and gets up again into its clips.
0.5 had 3D bodies (148), bodies under a model as compounds (149) and
joints with cone, twist and hinge limits (153), and a skin's joints are
entities its clips pose (155); "ragdoll tooling" was in 3d-overview's
"Not in 0.5". What was missing is the link: a joint that a body moves.

## Prior art

- **Godot 4.6**: a `PhysicalBoneSimulator3D` over `PhysicalBone3D` nodes
  (the editor's Create Physical Skeleton makes one per bone, with a shape
  and an unconstrained pin joint); `physical_bones_start_simulation`,
  optionally for some bones, and the simulator writes each bone's pose
  back onto the skeleton.
- **Unity**: a `Rigidbody`, a collider and a `CharacterJoint` on each bone
  transform itself, made by the Ragdoll Wizard from 13 humanoid bones;
  switched on by turning `isKinematic` off.
- **Unreal**: a Physics Asset per skeletal mesh — bodies and constraints
  as data every copy shares, generated and edited in its own editor —
  "simulate physics" on the mesh or below a bone, and Physical Animation
  to blend the simulation with the clip.
- **Bevy**: none built in.

## Chosen

**Unreal's description, Godot's switch and write-back; the bodies are not
the bones.** `fanalor_scene::ragdoll3d`.

- **`Ragdoll3D { bones, active, root, layers, max_start_speed }`** on a
  model's root (or a
  skin's): what the model falls as, as data every prefab copy shares —
  Unreal's Physics Asset. Registered, with a template; `#[serde(default)]`
  throughout, so a scene of 0.5 needs no migration. `root` counts parents
  up from the entity, as `Skin3D`'s and 176's IK paths do, so with 0 a
  bone names its joint as the model's clips do (`Import/Hips/Spine`).
  `max_start_speed` (50 m/s): see Spawned.
- **`RagdollBone3D { joint, shape, offset, rotation, mass, link, rest }`**:
  the joint it drives, by path; a `ColliderShape3D` placed in the joint's
  space (a capsule half way down a forearm); its mass; how it is held to
  the nearest bone above it — **`RagdollLink3D::{Ball, Hinge, Fixed}`**,
  the axis in the parent bone's joint's space, the angles measured from
  `rest` (the joint's rotation in its parent's frame at which the link
  stands at zero; identity, and not written, for a skeleton authored
  unturned, as the courtyard's is). The default bone is a 10 cm, 1 kg ball
  held by Unity's wizard's shoulder: a 45° cone and 30° of twist. A link
  written by hand may leave out its axis (a ball's down, a hinge's across,
  +X) and its limits (free).
- **The bodies are not the bones** (Godot's and Unity's choice is the
  opposite). A body is a root of the hierarchy (`hierarchy::must_be_root`,
  148) because the solver writes its `Transform3D` as world space, and the
  joints hang under the model. Turning the joints into bodies would mean
  lifting them out of the model — breaking every clip's path, the skin and
  the prefab — and putting them back. So a part is a **runtime entity at
  the root**: a fresh `SceneId` (so a `Joint3D` can name it), a dynamic
  `RigidBody3D`, a `Collider3D` on the ragdoll's `layers`, a
  **`RagdollPart3D { owner, joint, offset, rotation, local }`**, and a
  `Joint3D` to its parent bone's part (`collide_connected: false`; anchors
  at the joint's world origin; `reference` the parent's and this bone's
  placements undone around `rest`). Named `"{joint} (ragdoll)"` for a log.
- **Spawned** (`ragdoll3d::spawn`) by the frame's turn after the game's
  tick, before the clips and the steps, the frame `active` turns on —
  parents first — at each joint's **drawn** pose, moving as it moved:
  `Ragdolls3D` keeps every inactive ragdoll's drawn joint poses at each
  frame's turn, and a part starts with the difference over the last
  frame's delta (the shortest arc for its spin). So a character running
  at 5 m/s falls forward at 5 m/s; one that was not seen last frame starts
  at rest, and so does one with a part that would start faster than
  `max_start_speed` — its joint was teleported between the two frames,
  not run. A part's `local` (what release puts back) is the joint's local
  transform before last frame's IK turned it (`Ik3D::unturned`): the
  spawn runs before IK's put-back, and a bend kept as the joint's own
  would stay on it after the fall. The joints' entities are kept by the samples and found again
  only when the root, a path or a joint changes (`keyframes::target`'s
  resolve walks the children: O(n) a segment).
- **Driven** (`ragdoll3d::drive`) after the steps and the pose blend,
  before the game's `late_update` and IK — the slot 176 left empty in
  `update.rs`: each joint's world pose is set to its part's **drawn**
  pose with the bone's placement undone (`RagdollPart3D::joint_pose`),
  parents first, through `set_drawn_world_transform_3d` — so with
  interpolation on a joint is drawn exactly where its part is, between
  two ticks as well. Joints between bones (a hand under a forearm) follow
  their parents. Every frame, also paused, as IK's put-back is not: a
  paused ragdoll stays where it lay.
- **Released** (`ragdoll3d::release`) by the frame's turn when `active`
  turns off, the `Ragdoll3D` is removed, its owner despawned, or **one of
  its joints despawned** (a game cutting off a limb, a reload dropping a
  node): then the whole ragdoll goes, not that part alone — a chain with a
  link gone is no body, and the parts below the gap would hang from
  nothing. It falls again whole, at rest, as soon as every bone's path
  resolves (a bone list without the lost joint, a reload putting it back);
  until then `NoJoint` is logged once. The parts
  are despawned and each joint's local transform put back to what it was
  before the part first drove it (`local`) — what a clip that keys only
  rotations does not write again. The clips pose the joints the same
  frame: **a snap**, blending back is Not yet.
- **What a part is kept out of.** `RagdollPart3D` is never registered and
  never `Replicated`. `format::to_scene_file` skips it, so a save, the
  editor's play snapshot and its undo (both are saves) never hold one;
  `hierarchy::roots` and the editor tree's orphan list leave it out. A
  scene change and Stop despawn every `SceneId` root, parts included.
- **What a part does not touch** (`fanalor-physics3d/src/ragdoll.rs`).
  A part's **owner set** is every collider at or under its owner (the
  model's own) and the nearest `CharacterBody3D` or `RigidBody3D` at or
  above the owner with its colliders (the character the model hangs
  under) — not the hierarchy's top, so a floor under the same grouping
  root as the model still holds its parts. The step drops every pair of a
  part and its owner set, so a part spawned inside its own capsule is not
  thrown out of it; the continuous sweep (149) passes the same set, so a
  fast part is not stopped on its owner's capsule either. A character's casts (`move_and_slide`, the floor refresh) never
  see a part: a ragdoll is cosmetic, a server never spawns a client's,
  and a predicted player that met one would move where its server's did
  not. A camera's spring arm (`query3d::arm`) passes parts as well: a body
  falling past a shoulder camera does not pull it in. A part still lies
  on the level, and another character's capsule — an obstacle to the
  bodies the step moves — still shoves it. To 178's pick rays a part is a
  solid collider like any other: a fallen ragdoll blocks a click on what
  lies behind it. Accepted: it is drawn there, and a game that wants
  clicks through puts its parts on a layer its pointer leaves out
  (`layers`).
- **Held while active** (`ragdoll3d::held`): 176's IK skips a limb whose
  base, middle or tip, and a look whose joint, a part drives (decision
  176's first Not yet); a clip player on the ragdoll's path root (the
  owner, or `root` parents up: the model whose players pose the joints)
  or under it fires no events (`held::quiet` after the clips advance: decision 175's Not yet) —
  its clips still run underneath, so switching off lands in the pose the
  clock reached.
- **Only while the world simulates**: the turn runs only then, so an
  editor authoring a scene never spawns parts; a side world (181) is
  never run, so it spawns none.
- **A ragdoll that cannot fall says why** (`ragdoll3d::problem`,
  `RagdollProblem3D::{NoBones, NoRoot, NoJoint, SameJoint}`,
  `#[non_exhaustive]`): in the inspector, and — while it is `active`, asked
  to fall — once in the log until it is fixed; nothing is spawned.
- **The editor** shows a Ragdoll 3D section — its switch, root (up to
  `hierarchy::MAX_DEPTH`), start-speed cap, bone count and problem line; bones are rows in 177b. The game library's
  fingerprint lists both components; `Game` did not change, so
  `game::stamp::ABI` stays 2.
- **Courtyard's character gets `HandL`/`HandR` tips**, re-digested, so a
  forearm has a child to size by (177b's Create ragdoll) as a shin has its
  foot.

## Rejected

- **Bones as bodies** (Godot's `PhysicalBone3D`, Unity's per-transform
  `Rigidbody`): breaks the root rule, every clip's path and the prefab's
  shape for the time a ragdoll is on, and needs the whole skeleton
  re-parented back.
- **Bodies as children of the model with the root rule relaxed**: the
  solver's world-space write is what the rule protects (148), and the
  model's own transform would then move the bodies.
- **A part in the scene file**: a save mid-fall would reload a ragdoll
  half fallen with its owner standing. The description is saved; the
  fall is not.

## Measured

`crates/fanalor-core/tests/ragdoll3d/` — the courtyard character with a
test-made ragdoll of 11 bones (pelvis and chest boxes, a head sphere, two
capsules an arm and a leg; balls at the spine, neck, shoulders and hips,
hinges at the elbows and knees) on a y = 0 floor, headless:

- **Switched on standing** at 60 Hz, after 3 s: the fastest part at
  **0.029 m/s** (< 0.1), the lowest point over the whole fall
  **−0.0027 m** (≥ −0.02), the worst joint over the whole fall
  **1.91°** past its limit, at an arm's impact (≤ 2°), **0.67°** at rest.
- **Driven** at 1/50 s frames with interpolation on, an IK on the left
  foot and a look on the head: every joint within **2.5e-7 m and
  5.2e-7 rad** of its part's drawn pose over 150 frames, 941 of them
  drawn between two ticks.
- **Switched on while running** at 5 m/s: the hips' part starts at
  **(0, −0.27, 5.000) m/s** — forward as the root ran, down as the run's
  own bob moved the hips.
- **Off**: 0 parts the frame it is switched off; the next frame every one
  of the model's 20 entities drawn **0.0** from a lockstep run that only
  played the clip. The owner despawned mid-fall: 0 parts, 0 warnings.
  100 on/off cycles: the entity count back to its start. Saved mid-fall:
  no part's id and no `Joint3D` in the file; `hierarchy::roots` lists none.
- **A joint despawned mid-fall** (the left forearm, its bone taken out
  of the list in the same tick): the 11 parts go, and the next frame 10
  fall again, none driving the lost joint.
- **The owner set** (`fanalor-physics3d/tests/ragdoll.rs`): a 3 cm part
  at 30 m/s is swept through its owner's capsule (ends past x = −3)
  where a stranger's capsule stops it; a part lands at y = 0.2 on a floor
  sharing its model's grouping root; a spring arm keeps its full 4 m past
  a part over its pivot.
- **While on**: 0 clip events in 120 frames of a run that said them
  before and after; the poses bit-equal to a lockstep fall whose IK was
  off (a foot's limb and a head's look), the IK reaching again once off.
- **A predicted client player** walking at 4 m/s through its own falling
  ragdoll (the server has none), passing 0.066 m from a part: 127
  reconciliations over the 120 ticks, the worst moving it **0 m**
  (`PredictionStats::max_error` 1.2e-7 m over the whole run). With the casts not
  leaving parts out, a correction moved it 1.63 m.
- **Two runs from one seed** (the frame it is switched on and a shove at
  the chest): bit-equal parts and joints after 300 steps; another seed
  differs.
- **`ragdoll3d/20-ragdolls`**: 220 bodies' first second of falling,
  **1.19 ms a frame** in release (the ragdolls' turn, the step, the
  drive). The 3D gate's pile: best of three interleaved, **4.85 ms**
  against **5.21 ms** with the step's ragdoll filter taken out, on the
  shared build machine (the filter answers at once in a world with no
  part).

## Not yet

1. **Blending back**: switching off snaps to the clip (Unreal's Physical
   Animation, a get-up clip from the fallen pose).
2. **Part of a body**: Godot's start-simulation for some bones — an arm
   hit while the legs walk.
3. **Powered ragdolls**: motors driving the parts towards the clip's pose.
4. **Mass from the shape's density** (a bone's mass is authored).
5. **The parts on the network**: a ragdoll is each end's own; replicating
   one so every client sees the same fall.
6. **A ragdoll's root bone pinned to its character** (a character body
   that follows the pelvis, so getting up starts where it lay).
7. **Making, seeing and playing one** — Create ragdoll, the bones'
   inspector rows, the 3D view's shapes and links, the courtyard's stun —
   are 177b's (built: *A ragdoll is made from its skin in the 3D view*). Create ragdoll must write each bone's `rest` from the
   model's authored local rotations: identity is right only for a
   skeleton authored unturned (the courtyard's), and wrong for most glTF
   and Mixamo rigs, whose joints carry a rest turn.
