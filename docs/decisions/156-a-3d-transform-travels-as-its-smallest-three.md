# A 3D transform travels as its smallest three, and a 3D shot is rewound with its compound (stage 156)

The overview's "Animation, prefabs and replication over both transforms",
carried to the wire and to lag compensation. Stage 134 made `Transform3D`
replicate, interpolate, predict and place for interest. It travelled as
plain postcard, ten raw floats, and nothing could shoot at it in the
past. This stage gives it a wire form of its own, through a registry
call any component can use. It rewinds 3D colliders as stage 128 rewinds
2D ones, and fixes a predicted character's contact across a correction
in both dimensions (found at 152's review). Nothing in 2D was widened:
the wire form is per type, the history is a twin, and the contact fix is
one function in each physics crate.

## A wire form is per type

- **`replicate_as::<T, W>()`** and `replicate_interpolated_as`
  (`format/registry/replicate.rs`, `replicate/fns.rs`), with the builder
  twins `Registration::replicated_as` / `replicated_interpolated_as`:
  `T` travels as `W`, made `From<&T>` on the way out and turned back into
  `T` with `From<W>` on the way in. The scene file is unchanged; only
  what travels changes. Replication's delta already compares encoded
  bytes, so a `W` that writes one value one way (canonical) is resent
  only when it changes.
- **Interpolated, it rounds once.** A remote copy is drawn between two
  decoded `T`s and inserted as it is (`apply_lerped_replicated`), not
  re-encoded and decoded again on every frame, so the rotation is
  quantised once, on the wire.
- **A wire form changes the session**, so registering one in the engine
  is a `REPLICATION_WIRE_VERSION` bump (now **6**). The version is part
  of the handshake, so a version-5 peer is refused instead of misreading
  23 bytes as 40. In a game, adding a wire form is a protocol change.

## `Transform3DWire`

`fanalor-scene/src/transform3d/wire.rs` and `wire/rotation.rs`:

- **Translation**: three `f32`s, exact. A bounded, bit-packed position
  needs a world size the engine does not know (**Not yet**).
- **Rotation**: the **smallest three** (`SmallestThree`), from Gaffer On
  Games' "Snapshot Compression". A unit quaternion's largest component
  follows from the other three, and those three lie within ±1/√2. So the
  largest one's index goes in 2 bits and the others in 15 bits each:
  47 bits, big-endian in 6 bytes, with the top bit spare and required
  to be 0.
  - The levels are symmetric (−16 383..16 383), so zero is exact: the
    identity and a turn about one axis carry no error in their other
    components.
  - **Canonical**: the largest component is made positive before it is
    dropped, a tie goes to the lower index, and `±0.0` are one level. So
    `q` and `−q` encode to the same bytes, and a solver handing back the
    same turn with the opposite sign is not resent.
  - **Error**: ≤ 1.5 × 10⁻⁴ rad (0.0086°); worst found 1.498 × 10⁻⁴.
    To first order the worst is √12 levels, 1.4951 × 10⁻⁴, where all
    four components are ½ and the three sent are each half a level off
    the same way, so the rebuilt largest is off by three times as much.
    `f32` rounding in the encoder can send a component a hair under a
    half level to the farther one, which lifts the worst found, at
    `(0.49995548, 0.49995548, 0.49969652, 0.50039226)`, to
    1.4980 × 10⁻⁴: within the spec's 1.5 × 10⁻⁴, measured rather than
    proven (`rotation.rs` gives the working). A random sweep and an
    axis–angle grid peak at 1.38 × 10⁻⁴ and miss that corner, so the
    test pins it.
  - 16 bits a component (7 bytes, under 10⁻⁴) was not worth a byte for a
    drawn pose.
- **Scale**: one `f32` when the three axes are equal, as almost every
  replicated entity's are, else three (`WireScale`).
- **23 bytes** for a uniformly scaled transform and 31 for one that is
  not, where plain postcard took 40.
- **Bad values**:
  - A zero or non-finite rotation is sent as the identity, warned once.
  - A received non-finite translation or scale is repaired (zero, one),
    warned once.
  - Six bytes the encoder could not have written (the spare bit set, a
    level past the last) do not decode, and replication drops that value.

The bench, release, a thousand moved transforms diffed against the acked
snapshot (`replication3d/…/1k-transforms`):

| | bytes a snapshot | encode + diff |
| --- | --- | --- |
| `Transform3DWire` | 23 000 | 109.6 µs |
| plain postcard | 40 000 | 98.0 µs |

The wire form costs about 12 % more CPU for 42.5 % fewer bytes. Bytes
are what the budget per snapshot spends.

## 3D lag compensation

- **`PoseHistory3D`** (`fanalor-physics3d/src/rewind.rs`): the twin of
  `PoseHistory2D`, a ring of ticks. Each tick holds
  `(entity, Collider3D, composed world Transform3D)`, sorted by entity.
  - **Which colliders**: every `Collider3D` on a `LagCompensated`
    entity *or under one*, at most `MAX_DEPTH` links down, as a collider
    finds its body. So a body's compound (a character's limbs) is
    rewound with the body, each piece at its own pose. 2D has no
    compounds.
  - Found from each marked entity down, not from every collider up: a
    level of ten thousand colliders and two marked players walks the
    players. The record and every rewind do this; so does interest's
    hiding, from each unsent replicated entity down. Until 0.6.6 each of
    them first read every parent link of the world, which in a town of
    some thousand parented entities was most of what they cost (issue
    #290); now each keeps the children from one look to the next
    (`fanalor_scene::hierarchy::KeptChildren`) and reads only the links
    written since, by the ECS's log of writes (decision d165).
  - The collider's shape is recorded with its pose, so a crouch is
    tested at the capsule it had. One unchanged since the tick before
    shares that tick's copy (`Arc`), so a convex hull is not cloned
    every tick, nor on every rewind.
  - A game with nothing marked pays one count a tick.
- **`Rewound3D`** (`rewind/rewound.rs`): `ray`, `shape_cast` and
  `overlap`, the same answers `query3d` gives.
  - It holds a table of past poses (`Poses3D`), which the collider walk
    (`query3d::gather_among`) reads in place of the world's. Nothing in
    the world moves.
  - A collider spawned after the moment is absent. One despawned since
    is absent. A hidden one is found by none of the queries.
- **Interpolated per collider, in world space.** Between two ticks a
  pose is lerped and slerped, as a client draws a `Transform3D`.
  - A piece is moved straight between its two world poses, where the
    client swings it on an arc under its body. For a body turning a
    full turn a second, a piece a metre out is at most 1.4 mm off the
    arc, under a capsule's skin.
  - Composing pieces under a rewound body would cost a hierarchy walk
    per query for that millimetre.
- **Through `tick.net`** (`fanalor-core/src/app/tick_lag/three_d.rs`):
  `rewound_3d(world, physics, peer)`, `rewound_to_3d` and
  `pose_history_3d`, the 2D calls' twins.
  - The moment is the dimension-free `rewind_target`: the client's view
    time, held to its measured lag and to `max_rewind`. A game with
    both worlds rewinds both to the same tick.
  - Both histories are recorded after each fixed step, under one profile
    scope.
  - Interest hides a collider whose nearest replicated ancestor was not
    sent to the peer, so a compound is hidden with its root.

## A predicted character's contact across a correction

**The bug.** `move_and_slide` reads the last move's contact: whether it
may snap, and which floor carries it. A correction puts a predicted
character at the server's pose, with the contact a snapshot carries,
which is none. So the first replayed step did not snap. Walking down a
slope faster than gravity keeps up, each correction then put the
character 2 cm off the slope, and the server disagreed on every frame
(measured, in both dimensions).

**The fix.**
- **`refresh_contact(world, [physics,] entity)`** in both physics crates
  (`character/refresh.rs`): the contact of where the character is,
  without moving it, as Godot's `apply_floor_snap` does.
  - A floor within the skin below counts, or one the character overlaps,
    with that floor's pose now.
  - Nothing else counts: a move of nothing slides along no wall.
  - Nothing else hides a floor either. The cast meets only pieces that
    are a floor (in 3D, or a ledge's edge whose top is one): a crate
    pressed against the side, a wall or a ceiling in the skin is
    overlapped at once, and kept as the nearest hit it emptied the
    contact (found at 156's review). `query::cast_where` (2D) and
    `query3d::cast_where` (3D, piece by piece, so a mesh's wall does not
    hide its floor) take a predicate on each hit; the plain casts are
    them with one that takes everything.
  - The cast starts a skin above and ends a skin below. Starting it in
    the touch band let a normal measured a rounding off the surface
    decide, and on a 30° slope it missed some resting poses
    (`every_pose_resting_on_a_slope_stands_on_it`).
- **`Prediction::step_with(…, settle, simulate)`** runs `settle` after
  the server's state is applied and before the replay; `step` is
  `step_with` with nothing to settle.
- **`tick.predict`** settles with both dimensions' `refresh_contact`. On
  an entity with no character body, it does nothing.

## What the others do, and why this shape fits

- **Gaffer On Games** packs the smallest three in 9 to 10 bits each,
  for a physics demo whose rotations are corrected every frame. Ours
  are drawn, and held while a player watches them, so 15 bits keeps a
  turn steady within 0.0086°.
- **Unity**: Netcode for GameObjects' `NetworkTransform` offers
  quaternion compression (smallest three) and half floats as options.
  Netcode for Entities quantises each ghost field.
- **Unreal**: a struct's own `NetSerialize`, and replicated rotators
  sent as 16-bit shorts per Euler axis. Euler shorts quantise unevenly
  near the poles, which a quaternion's smallest three does not.
  `replicate_as` is the `NetSerialize` hook in our registry's shape:
  registered, not virtual.
- **bevy_replicon** also registers a component's serialisation
  functions with the app. A `From` pair is the shape a game's own type
  takes with the least code.
- **Valve's Source** (`StartLagCompensation` / `FinishLagCompensation`,
  `sv_maxunlag`) moves players' hitboxes back in place, runs the shot,
  and puts them back.
- **Unity Physics' `PhysicsWorldHistory`** keeps whole collision worlds
  for a number of ticks.
- **Our shape**: a table of past poses read in place of the world's.
  Nothing is moved and restored (Source's risk, with a physics world
  that steps on its own), and nothing is cloned but poses (Unity's
  cost). The geometry is the step's shape cache, as every query's is.

## Pinned by

- `fanalor-scene` `transform3d/wire/tests.rs`:
  - the worst rotation, the sweep's and the √12-level corner's, within
    1.5 × 10⁻⁴ rad;
  - near-equal quaternions and ties;
  - `q` and `−q` encode alike, ties and `±0` included;
  - the identity and bad input;
  - 23 and 31 bytes against 40;
  - junk bytes never panic.
- `fanalor-scene` `registry/replicate/tests.rs`: Transform3D's wire
  round trip and lerp, and a game type replicated as its wire form.
- `fanalor-physics3d` `rewind/tests.rs`:
  - a ray hits the past pose and misses the present one;
  - interpolation;
  - a compound piece by piece, the unmarked live;
  - spawned and despawned;
  - the oldest-tick clamp;
  - the recorded shape;
  - shape cast, overlap and hidden;
  - nothing marked;
  - pieces added to, taken from and two links under a marked body;
  - an unchanged collider kept once.
- `character/refresh.rs` in both physics crates' tests: a contact
  emptied by a rollback is re-derived and the snap holds; only a floor
  below counts; a crate, a wall or a ceiling in the skin does not hide
  it, and the walk down a slope from a refreshed contact beside a crate
  ends within 10⁻⁴ of the kept contact's. In 3D, every resting pose on a
  slope stands on it.
- `fanalor-core` tests:
  - `netplay3d.rs`: a headless server and two clients over a
    conditioned link (40 ms, 5 ms jitter, 1 % loss) draw a 3D mover
    smoothly and on its path. Each predicts its own 3D character with
    corrections under 10⁻⁴, and a server push of half a metre is
    corrected.
  - `sign_flip3d.rs`: a rotation that only changed sign is not resent.
  - `lag_compensation3d.rs`: a rewound ray hits a moving 3D body and
    the piece on its child where the client saw them, while the live
    world mostly misses. The rewind is clamped at `max_rewind`, and with
    no history it is live. A compound out of the client's interest,
    lag-compensated or not, is hidden with its pieces.
  - `predicted_contact.rs`: a predicted character walking down a slope
    in 2D and in 3D, on the floor after every correction, each within
    10⁻⁴ of the server.
  - `interpolation3d.rs`, with its tolerances moved to the wire form's.
- `fanalor-editor`: the counts by dimension, the map seen from above,
  and an ignored bridge test playing a 2D box and a 3D cube with two
  clients.
- `fanalor-bench` `suite/replication3d.rs`: 23 000 bytes against
  40 000, and nothing sent when nothing moved.

## Not yet

- Bounded, bit-packed translations; a transform resent whole when only
  one of its parts changed.
- `refresh_contact` re-derives the floor only. A wall or ceiling contact
  after a correction comes from the replayed move, as before.
- A client's own 3D view in the editor: each client is still a map.
