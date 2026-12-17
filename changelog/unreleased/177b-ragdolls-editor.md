### Added
- **Create ragdoll** (stage 177b, `fanalor_scene::ragdoll3d::create`):
  the `Ragdoll3D` a `Skin3D` or a model's root falls as, read from its
  skeleton as authored — a box for the pelvis (where the legs branch) and
  the chest (where the neck and arms do), a sphere for the head (spanning
  to its end bone when it has one), a capsule down every other bone a
  quarter of its length across (2–15 cm), no bone for the other leaves or
  for roots above the pelvis — with unlinked bodies kept from
  overlapping where they stand, each bone's mass its shape's
  volume of water, and a ball of 45° of cone and ±30° of twist
  (`RagdollLink3D::ball`) to the bone above, at rest at the joint's
  authored turn. A ragdoll already there keeps its switch, layers and
  start-speed cap. What has no skin, no joints, or a joint mirrored by a
  negative scale is refused, and says why (`CreateRefused3D`,
  `#[non_exhaustive]`).
- **`ragdoll3d::layout`** and **`Laid3D`** (`#[non_exhaustive]`): where
  each of a ragdoll's bones would spawn and how it would be linked,
  without spawning it — what the spawn and the editor's drawing share.
- **`fanalor_physics3d::outline::shape_edges`**: a shape's edges placed
  at a pose, for a shape no entity carries.
- **The editor**: a **Create ragdoll** button in the inspector on a skin
  or a model's root (one undo entry, each selected entity its own; why it
  made nothing shown under it; greyed while playing), and
  under a `Ragdoll3D` a row per bone — joint, shape, placement, mass,
  link and limits, rest — with add and remove, and a shape a dynamic part
  cannot take (a non-convex mesh) flagged; the selected ragdoll's
  bodies drawn in the 3D view through the collider outlines, and its
  links through the joint gizmos.
- **The bridge**: `ragdoll_create`, Create ragdoll on an entity, as one
  undo entry `AI: create ragdoll`.
- **`RagdollLink3D::ball(axis)`**: the link Create makes, a 45° cone and
  ±30° of twist about `axis` (`default()` is one about −Y).
- **The courtyard**: a tagged player falls as a ragdoll for its stun on
  every client, knocked backwards, and stands in its clip again the frame
  after; the server never drops one. `courtyard::layers` puts the
  players, crates and door on `MOVERS` and the ragdolls on `RAGDOLLS`,
  looking at the level and at ragdolls only; a tag's ray and a foot's
  ground ray pass through ragdolls. A listening host's own screen shows
  no fall (Not yet).

### Changed
- **The bridge's `component_set`** (and so `editor_component_set`) now
  sets the component on the running game while playing — no undo entry,
  gone at Stop, its asset paths looked up as after an edit — instead of
  being refused.
- The inspector's IK root field reaches `hierarchy::MAX_DEPTH` (256)
  parents up, as the ragdoll's does, rather than 64.
