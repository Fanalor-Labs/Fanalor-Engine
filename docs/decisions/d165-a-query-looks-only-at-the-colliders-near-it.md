# A 3D query looks only at the colliders near it, and at what was written since the last one

Issue #271, from a game whose server moves 20 players and some 90
creatures: `move_and_slide` gathered what it could reach by walking every
`Collider3D` of the world, finding each one's owner, composing its pose,
comparing its component with the one its shape was built from and working
out its bounds, and only then leaving it out for being far. So did
`query3d::{ray, shape_cast, overlap}`, the spring arm, the rewound queries
and, over the whole world with no bounds at all, a push and
`query3d::mass`.

**What could not change.** A query answers for the colliders **where they
are now**, not where the last step left them (152): a platform the tick
just moved, a crate spawned a line above, a lift whose riders hang two
links under it. And its answers feed prediction, so they had to stay the
same to the last bit, ties included: of two surfaces equally near, a query
answers the one met first, so the *order* the colliders are looked at in
is part of the answer.

## What is built

- **A tree of bounds beside the shapes** (`fanalor-physics3d`
  `colliders/nearby.rs`, `colliders/tree.rs`): parry's `Bvh`, a dependency
  already, kept in the `ShapeCache` between queries. A leaf is a quarter
  metre larger than its collider, so a walker's leaf is moved every few
  ticks rather than every one (Box2D's fat boxes). A box past a million
  metres, or with no end, is kept beside the tree and answered to every
  query: the tree weighs branches by volume, which overflows out there.
- **The tree only chooses who is looked at.** Each collider it names is
  then read from the world and placed exactly as before
  (`query3d/candidates.rs`, `placed`): owner, layers, sensor, pose, shape,
  exact bounds. What a query depends on besides bounds — layers, bodies,
  sensors, materials — is therefore never kept, and cannot be stale. The
  colliders found are put in the order the world stores them
  (`SparseSet::position`) before anything looks at them.
- **The query brings the tree up to date itself**, from what was written
  since the last one. A collider's bounds are made of four things, and
  each says so: its `Collider3D`; its `Transform3D` and every one above it
  (a map from each ancestor to the colliders under it finds them); its
  `Parent` and every one above it; and its geometry in the cache, which
  a step builds, or since d172 the query itself for a mesh no step has.
  Nothing written, nothing to do; written a thousand times, looked at
  once.
- **Much moved at once is refitted, not put back.** Past an eighth of the
  tree (and 32 boxes), the leaves that still touch where they were are
  moved in place, the branches fitted to them in one pass, and a part of
  the tree improved: Rapier's update of its own broad phase, a tenth of
  taking each leaf out and putting it back. A box that jumped clear of its
  old place is still put back, since its branch would reach across the
  level. Which way is taken changes what a query costs, never what it
  answers.
- **A pass over every collider or link, or another world, measures all of
  them again** against the tree there is: what did not move keeps its
  leaf.
- **`fanalor-ecs` keeps a log of writes, for who asks**
  (`changes.rs`). `SparseSet::changes(&mut ChangeCursor)` answers the
  entities whose component was inserted, removed or *lent mutably* since
  that cursor last asked, or that it cannot say. It errs one way: a
  `get_mut` that wrote nothing counts. It cannot miss, because every write
  goes through the storage and a `&mut` borrow ends before anyone can hold
  the `&World` a query needs. `iter_mut` (`World::query_mut`) counts as a
  write of all of them. The log starts the first time someone asks, so
  every other storage pays one short call per write; it drops its older half
  past twice the storage's size, and a reader left behind is told so. A
  cursor knows its log by the address of an `Arc` it keeps alive, so a
  query about another world, or the same one after `World::clear`, starts
  again — and not by a counter in a `static`, which a game library the
  editor loads would have a second copy of.
- **A push and `mass` look at the body's own compound**: the colliders on
  it and under it, from the same map.
- **A `Mutex`, uncontended**, around the tree: a query has `&PhysicsWorld3D`,
  which was `Sync` and stays so (a `RefCell` would have been a breaking
  change). A query that panicked half way leaves a tree that is thrown
  away.

## What the others do

- **Unity, Unreal, Godot, Jolt and Rapier** answer casts from a tree of
  bounds, their broad phase's. It learns of a move from the call that made
  it (Jolt's `BodyInterface`, Godot's physics server) or from a refresh
  the game asks for (Unity's `Physics.SyncTransforms`, Rapier's update of
  its queries), and answers stale until then. The tree is taken from them.
  The rest is ours because here no one is told: a game writes a
  `Transform3D` in the world, and the next query has to know.
- **Bevy** stamps each component with the tick it was written in, and a
  reader scans the stamps. Right for systems that visit everything anyway;
  here every one of 110 moves in a tick would scan every transform in the
  world, bones and lamps included. A log costs a reader what changed.

## What was weighed instead

- **Bounds beside each shape, tested first** (the issue's second idea).
  To know a kept bound is good its transform has to be compared, and for a
  parented collider the chain composed: still a walk of the world, a few
  times cheaper. It is what a pass of `query_mut` falls back to here.
- **One gather for all the slides of a move**: already so since 152.
- **Taking what the step placed**: stale by contract.
- **Changing 2D as well.** It has the same problem, as large: a 2D
  collider is cheaper to place, but every *cast* of a move walks them all
  again, so 800 far boxes make a 2D move 41 µs against 0.4 alone. It is
  not the same small fix. 2D's queries take `&World` and nothing else, so
  there is nowhere to keep a tree without another signature, and a patch
  adds none. **Not yet**: the log of writes is the half of this design
  that serves 2D unchanged, when a minor gives its queries a place to
  keep the other.

## Measured

Release, on the shared four-core build machine, before and after run in
turn, the best run of each; the issue's scene (one character to and fro,
the boxes 20 m away and more):

| Far boxes | A move, 0.6.2 | now | on a layer it does not look at, 0.6.2 | now |
| --- | --- | --- | --- | --- |
| 0 | 1.6 µs | 1.7 | 1.6 µs | 1.7 |
| 100 | 7.6 µs | 1.7 | 3.0 µs | 1.7 |
| 200 | 13.7 µs | 1.7 | 4.5 µs | 1.8 |
| 400 | 25.5 µs | 1.7 | 7.3 µs | 1.8 |
| 800 | 49.1 µs | 1.7 | 13.0 µs | 1.7 |
| 3200 | 195 µs | 1.8 | 48.9 µs | 1.7 |

- A ray among the 800: 48 µs before, 0.25 now; an overlap 48 and 0.28.
- **A zone**: 110 characters moving each tick among 600 colliders, a
  third of them under one parent, 20 loose crates, a step a tick: the
  moves of a tick 8.3 ms before, 0.34 now (each side's quietest run, its median).
- **Alone** a move costs 0.15 µs more, for the lock, the log and the
  tree.
- **The step** does the same work: over 60 steps, instructions 5 % up
  with 800 still colliders, 1 % up with 3200 and 1.5 % down with 60 loose
  crates among 800; quickest steps of 123 µs before and 133 now, 1.00 ms
  and 1.00, 168 and 149.
- **Where it loses.** What was written since the last query is measured
  again by the next one, so a pass over everything between two queries
  costs about what the old walk did, up to three times it where the
  colliders jumped past their own size, and that before *every* move if a
  game makes one before every move. One query among 800 colliders after
  each change, in µs, with no parent and with all of them under one root:

  | Between two queries | no parent, 0.6.2 | now | one root, 0.6.2 | now |
  | --- | --- | --- | --- | --- |
  | nothing | 45 | 0.1 | 144 | 0.1 |
  | the root moved a millimetre | – | – | 144 | 149 |
  | the root moved a metre | – | – | 144 | 166 |
  | the root moved three metres | – | – | 143 | 360 |
  | the root written 700 times | – | – | 145 | 151 |
  | a quarter of them moved a metre | 45 | 24 | 144 | 49 |
  | each moved a metre | 45 | 67 | 144 | 168 |
  | `query_mut::<Transform3D>`, nothing moved | 45 | 6 | 144 | 148 |
  | the same, each and the root moved a metre | 45 | 70 | 143 | 317 |
  | `query_mut::<Collider3D>` | 45 | 50 | 143 | 148 |
  | `query_mut::<Parent>` | 45 | 50 | 143 | 148 |
  | another world asked about | 45 | 50 | – | – |

  The dear ones are the colliders going past their own size in a tick,
  as under a root that is teleported: every one jumps, and is taken out
  and put back.
- **One `PhysicsWorld3D` asked about two worlds in turn** measures every
  collider again at each switch, the last row: a world of its own for each
  keeps both.
- **A write** of a component a query follows costs some 4 ns more (800
  `get_mut` 2.9 µs before, 5.9 now), of any other a call that finds no
  log: the keyframe benchmarks, which write little else than transforms,
  run 0.6 % more instructions and take the same time.
- **The web player's wasm** grows by 17 kB gzipped with Rust 1.101, CI's:
  6 818 025 bytes to 6 835 098, 28 409 under the budget (docs/WEB.md).
  It is parry's insert, removal and refit, the record of what a box is
  made from, and a call to the log in each component type's own `insert`,
  `get_mut` and `remove`. Rust 1.97 makes both sides some 45 kB larger,
  and this one goes past the budget there.

`fanalor-bench` keeps `character3d/move/800-far` and
`character3d/crowd/100-moves-800-far` (47 µs before, 2.0 now, and 5.3 ms
before, 0.20 now, in the bench profile), each failing 15 % past its base,
the threshold `fanalor-bench noise` suggests.

## Pinned by

`query3d/candidates/tests.rs` plays random games — everything a game can do
to a collider between a step and a query, a mesh reloaded, a world cleared
and two worlds and two physics swapped among it, and every kind of query,
moves, pushes and rewinds included — twice each, on the tree and on the old walk
kept word for word in the test, and compares every answer as printed, to
the bit. `tests/query_now.rs` has each way a collider's place can change on
its own, and the unit tests of `colliders/nearby.rs` count the work a write
makes, not its time. Each way a query learns of a change was cut in turn —
the writes of each component, a pass over them, the geometry a step
builds, what hangs under what, the refit — and seen to fail a test.
