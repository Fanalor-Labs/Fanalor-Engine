# A ragdoll is made from its skin in the 3D view (stage 177b)

177a made a `Ragdoll3D` fall: bodies at the root, each driving a joint.
What it left was writing one — every bone a path, a shape placed in its
joint, a mass, a link and a rest, by hand in the scene file — and seeing
and playing one: the inspector showed a bone count, the 3D view nothing,
and no game switched one on. This stage makes a ragdoll from a model's
skeleton in one click, edits it bone by bone, draws it where it will
fall, and knocks the courtyard's tagged players down with it.

## Prior art

- **Unity's Ragdoll Wizard**: 13 humanoid bones picked by hand (pelvis,
  hips, knees, feet, arms, elbows, middle spine, head) and a total mass;
  capsules along the limbs sized from the bone lengths, boxes for the
  pelvis and chest, a sphere for the head, `CharacterJoint`s with fixed
  limits; the mass shared by a fixed table.
- **Unreal's Physics Asset editor**: generates a body per bone over a
  minimum size, from the skinned vertices weighted to it (capsule, box or
  sphere fitted to them), constraints of one preset between them, and
  turns off collision between each pair of bodies that overlap where they
  stand; the bodies and constraints drawn over the mesh in its viewport.
- **Godot 4's Create Physical Skeleton**: a `PhysicalBone3D` per bone, a
  capsule from the bone to its child, an unconstrained pin joint; drawn by
  the shapes' and joints' gizmos in the 3D view.
- **Bevy**: none.

## Chosen

**Godot's one click from the skeleton, Unity's shapes, Unreal's no
overlaps — fitted rather than switched off.** `fanalor_scene::ragdoll3d::create`
(`create.rs`, `create/size.rs`, `create/clear.rs`) is pure: it reads the
world and answers the `Ragdoll3D`; the editor inserts it as one undo
entry.

- **Where from.** On a `Skin3D`, its joints and `root`; on a model's
  root, every skin's joints under it, by paths from the root (`root` 0) —
  what the inspector's button and the bridge's `ragdoll_create` are
  given. Joints are read as authored (`world_matrix_3d`, never the
  drawn pose): each one's place, turn, largest scale and height in the
  root's up, its nearest joint above in the skeleton, its joint children
  and its first child node that is no joint (a hand under a forearm).
  Refused, with why, on no skin (`CreateRefused3D::NoSkin`), a skin
  root deeper than the hierarchy (`NoRoot`), no joint found
  (`NoJoints`), or a joint mirrored by a negative scale (`Mirrored`: its
  shapes would be read unsigned and spawned signed, every offset
  mirrored), `#[non_exhaustive]`.
- **What gets a bone** (`create/roles.rs`), by the skeleton's shape,
  not by names. A joint **branches** when two or more of its children
  have children of their own — a leaf (an eye, a `HeadTop_End`, an
  `ik_` helper with nothing under it) is no branch. The **chest** is the
  nearest branching joint below the highest joint — the one the neck and
  the arms leave from, found apart from the head, so eyes under a VRM
  head do not make the head a chest; the **pelvis** is the nearest
  branching joint below the chest — where the legs leave — so a root at
  the feet (the Unreal mannequin's) and the roots above the pelvis get
  no bone, nor anything that hangs from them and not from the pelvis
  (its `ik_` helpers). Without a chest the pelvis is the topmost joint.
  Both get a box round the joint and its bodied children's joints, each
  grown by that child's own radius, every half side at least 2 cm and a
  quarter of the largest. The **head**: when the highest joint is a leaf
  whose parent holds only leaves and is neither box (Mixamo's `Head` over
  its `HeadTop_End`), the parent gets a sphere spanning it to that end,
  half their distance across; else the highest joint, if it holds only
  leaves, gets a sphere a quarter of its bone across, sitting on the
  neck, or out to its first child node that is no joint. **Every other
  joint with a child** gets a capsule to its first child with children,
  else its first child, else its first other child node, a quarter of
  the length across, clamped to 2–15 cm. The other leaves get none.
  Unity's table, found from the skeleton instead of from 13 bones a
  person picks: a skeleton with fingers gets fingers (Not yet).
- **Linked is the spawn's link.** A bone's link (and the box's children,
  and the fit below) goes to its nearest joint above that has a bone —
  `spawn`'s rule — not to its joint parent, so a joint of no length, or a
  leaf, between two bones neither gets one nor unlinks them.
- **Two bones that are not linked are kept from overlapping where they
  stand** (`clear.rs`). Unreal turns such pairs' collision off; the parts
  of one ragdoll here collide with each other (177a), and a per-pair
  switch would be stored data and a filter in the step. Instead each
  pair of round bodies (capsules, spheres) is shrunk to half their cores'
  distance (segment to segment, Ericson's closest points), and a box is
  cut back from any unlinked round body's core it holds, sampled at nine
  points along that core, one side of the box moved on the axis the
  point is nearest to leaving by. It has floors: no radius under 2 cm and
  no box side under 4 cm (2 cm half), so two bones closer than those
  still touch; and a capsule's core is taken as its whole bone, caps
  included — a conservative cut, never an overlap left. Two thighs a
  quarter of their 42 cm across, 18 cm apart, would push each other out
  the frame the ragdoll falls; they get 9 cm each, and a forearm hanging
  15 cm from a thigh cuts it to 7.5 cm.
- **Each bone, in its joint's space** (`RagdollBone3D`): its shape
  scaled into the joint (a unit of its space is its largest world scale);
  `offset` and `rotation` placing it (a capsule laid along its bone with
  `from_rotation_arc`); its **mass** its shape's volume of water
  (1000 kg/m³: 105 kg for the courtyard's 1.8 m character); its **link**
  `RagdollLink3D::ball(axis)`, a 45° cone and ±30° of twist, the axis the
  bone's own line (the capsule's, else from the bone above's joint to
  this one) in the bone above's joint space; its **`rest`** the joint's
  authored turn in the bone above's — `parent⁻¹ × turn` from the world
  turns, so a rig whose joints carry a rest turn (most glTF and Mixamo
  rigs) spawns at rest inside its limits. The pelvis's link is unused and
  hangs down. Made again over one, a `Ragdoll3D`'s switch, layers and
  start-speed cap are kept; its bones and root are replaced.
- **The inspector** (`panels/inspector/ragdoll3d.rs`, `bones.rs`,
  `link.rs`): **Create ragdoll** on an entity with a skin on it or under
  it, and **Create ragdoll again** under one; then a row per bone,
  folded: its joint path, shape kind and sizes (the collider's own
  widgets), offset, turn, mass, link (ball, hinge or fixed; a cone,
  twist or hinge limit, and the line, kept across a change of kind) and
  rest; add and remove. Each is one undo entry; across a selection,
  Create is made for each.
- **The 3D view draws the selected ragdoll where it will fall**
  (`view3d/ragdolls.rs`): each bone's shape through 149's collider
  outlines (`fanalor_physics3d::outline::shape_edges`, uncached: no
  entity carries it yet) and each link through 153's joint gizmo
  (`view3d::joints::between`), both from the same layout the spawn uses
  (`ragdoll3d::layout`, which `spawn` now goes through), so what is drawn
  is what falls.
- **Only in play.** 177a's turn runs only while the world simulates. The
  bridge's `component_set` now also works while playing: it sets the
  component on the running world, outside undo, gone at Stop like the rest
  of play — how a tool switches a ragdoll on to watch it fall.
- **The courtyard** (`games/courtyard/src/fall.rs`, `layers.rs`): each
  player's model has a ragdoll made by Create at generation, on layer
  `RAGDOLLS`, looking at the level and at ragdolls only — players'
  capsules, the crates and the door are on `MOVERS`, which it does not
  look at, so no ragdoll pushes something the server decides, and a tag's
  ray looks past `RAGDOLLS`, so it meets what the server's meets. Every end
  but a server switches a player's ragdoll on while it is stunned, in the
  game's late turn — after the steps, so a predicting client switches by
  the stun it predicts and not by the older one a snapshot lands with —
  and knocks it backwards about its feet (`KNOCK`, 4 rad/s) the frame its
  parts appear — or, if the world was paused the frame after the switch
  and no part came, the first frame they do: let go standing, a ragdoll
  whose legs bend 45° at most only buckles (its hips 0.84 m at the
  lowest, from 0.96). A server never switches one on — **a listening
  host included**: its own screen never shows a fall (Not yet). A foot's
  ground ray looks past `RAGDOLLS` as a tag's does, so a standing
  player's foot never plants on a fallen one.

## Rejected

- **Bones a person picks** (Unity's 13): the skeleton already says
  which joint is the pelvis, the chest and the head for a biped; a
  person's pick is the fix for the rigs it does not (Not yet).
- **Shapes from the skinned vertices** (Unreal): the best fit, but a
  ragdoll made from a skeleton whose mesh has not loaded — a headless
  generator, a server — would differ from one made beside it; the bone
  lengths are always there.
- **Collision switched off between overlapping pairs** (Unreal): a
  stored pair list and a per-pair filter in the step; fitting the shapes
  keeps 177a's rule — every unlinked pair of one ragdoll collides.
- **The ragdoll on in the editor while editing** (Godot's simulate in the
  editor): 177a's turn is play's, and a fall written into the scene is
  what 177a refused to save.
- **Switching on `tick.update`**: a predicting client's own player reads
  its server's older stun there, between a snapshot landing and its replay
  — the ragdoll would stay on, flickering, for its round trip after the
  stun. (Since 0.6.4 the server's stun waits for the step too, d139; the
  late turn is still where this frame's own is known.)

## Measured

- **Create on the courtyard's character** (`ragdoll3d::create::tests`):
  11 bones — the pelvis's box (16.5 × 9.75 × 7.5 cm half sides, 9.7 kg),
  the chest's (17 × 27.5 × 11 cm, 41.1 kg), the head's 11 cm sphere
  (5.6 kg), capsules 14 cm half long and 7 cm across down each arm
  (3.6 kg), 21 cm and 7.5 cm down each thigh (6.5 kg), 24 cm and 9 cm
  down each shin (10.7 kg); no bone for the hands or feet; every rest
  identity on this unturned rig. No two unlinked bones overlap where
  they stand (over 30 pairs looked at, the shins' 12 cm cut to 9 cm, the
  chest's half width to 17 cm). A rig with every joint turned: each rest
  its authored local turn, and spawned, each link's reference at its rest
  and the bone's line on its ball's axis — inside its limits; 10 links.
- **Rigs it was not built on** (`create/rigs.rs`): a Mixamo-like rig
  at 0.01 scale with `HeadTop_End` — 20 bones, `Head`'s sphere spanning
  to its end (9 cm of radius, centred 9 cm up, so it ends where the skull
  does), the box at `Spine2` where the arms leave; a VRM-like rig with
  eyes under `Head` — the chest box at the upper chest, the head a
  sphere, no bone for the eyes; a rig rooted at the feet with `ik_`
  helpers under the root — 11 bones, the courtyard's shapes, none for
  the root or the helpers; a joint of no length in a chain — no bone,
  and the bones round it linked to each other; two skins over one
  skeleton — each bone once; a mirrored skeleton — refused, `Mirrored`.
- **The editor** (`crates/fanalor-editor/tests/ragdoll3d.rs`, Xvfb,
  lavapipe): `ragdoll_create` on the instanced character answers 11
  bones — 2 boxes, 1 sphere, 8 capsules in the RON; `undo` is
  `AI: create ragdoll`, one undo removes them and a redo brings them back;
  saved and opened again, the same RON; in play the bridge's
  `component_set` switches it on, the hips go down to **0.26 m** (from
  0.95) on the floor, and the screenshot differs from the standing one in
  **9.5 %** of its pixels (> 2 %); Stop brings every joint's
  `Transform3D` back as it stood. Played rather than stepped: a paused
  step runs the physics alone, and the ragdoll's turn is play's (177a).
- **The courtyard** (`games/courtyard/tests/stun.rs`, a dedicated server
  and two clients at 60 ms and 5 % loss): on both clients the tagged
  player's hips go under 0.4 m **21 frames (0.35 s)** into its stun (the
  shooter's sees 45 frames of it, the target's own predicting client 35),
  down to 0.095 m; one frame after it ends, 0 parts and the hips at
  0.950 and 0.952 m against 0.960 standing (the idle clip's phase). On the
  server, 0 parts and no ragdoll on in any of the 150 frames, its capsule
  moved **0.0 m** and the target's own predicted capsule **0.0 m**.
- The courtyard's other tests (tag, netplay, server, feet, footsteps,
  level, tower) pass unchanged with the players, crates and door on
  `MOVERS` and the regenerated prefab and scene.

## Not yet

1. **Bones a person picks**, or a humanoid map: a Mixamo rig gets a
   capsule per finger and toe joint; a skeleton whose highest joint is
   not its head (a raised hand in the bind pose) gets the hand's sphere;
   a chain with no branch (no arms) takes its end bone for the head, so
   the joint below it gets the sphere; helpers that hang from the pelvis
   or below it (Unreal's `ik_foot_*` under its pelvis, twist bones) get
   capsules like any bone — telling them apart needs the skin's weights
   or names, and neither rule is principled yet.
2. **Non-uniform joint scale** is read as its largest; a **mirrored
   joint** (a negative scale) is refused rather than handled.
3. **Several skeletons in one model**: only the pelvis's subtree gets
   bones; a second character's joints under the same root get none.
4. **Falls on a listening host**: the courtyard switches ragdolls on
   every end but a server, and a listening host is one, so its own
   screen never shows a tagged player fall.
5. **Shapes fitted to the skinned vertices** (Unreal's), and a mass by a
   total split by a table (Unity's) rather than by volume.
6. **Limits per joint by kind** — a hinge at the elbows and knees, as
   177a's hand-made test ragdoll has; Create makes every link a ball.
7. **Editing a bone in the 3D view** — dragging a shape's ends or a
   link's cone; picking a bone by clicking its shape.
8. **Simulating in the editor without play** (Godot's).
9. **The knock from the tag's direction**: the courtyard knocks a player
   backwards from where it faces, since a client does not know where the
   server's tag came from.
10. **177a's Not yet** stand: blending back to the clip, part of a
    body, powered ragdolls, replicated parts, a root bone pinned to its
    character.
