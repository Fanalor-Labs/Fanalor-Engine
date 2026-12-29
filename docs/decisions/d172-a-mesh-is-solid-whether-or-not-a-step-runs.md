# A mesh is solid whether or not a step runs: the query that meets it builds it

From a game with no 3D body in it: its characters are `CharacterBody3D`s
and nothing else moves. Its ground, a `Collider3D` of `Mesh`, stopped
nobody. A mesh's geometry was built by a 3D step alone, since only a step
was handed the `Meshes` its triangles are in, and a world with no body
takes no step. Every other shape a query builds from the collider itself.
Characters fell through, `ray` and `overlap` found nothing, and the log
said nothing. The same mesh was missing for one tick in any other world:
the first tick after it came, a level's first included, asks before the
step that built it.

**What could not change.** A world with nothing to move takes no step: it
would place every collider each tick (0.13 ms with 800 of them, d165) for
bodies that are not there. A query costs what is near it (d165). The
signatures: `query3d::ray(world, physics, …)` and `move_and_slide` take no
store, and a patch keeps them (173b).

## What is built

- **The physics holds the triangles, not the store.** `Meshes::snapshot()`
  answers a `MeshSnapshot`: every stored mesh by path, its triangles
  shared (`Arc`), as they are at that moment. The store writes a copy of
  the map when a mesh is stored or removed while someone holds one, so
  holding one costs no triangle, and "is it the one I have" is a pointer
  compared.
- **`PhysicsWorld3D::read_meshes(&meshes)` hands it over.** Nothing stored
  since: a comparison. Something was: the geometry read from a mesh that is
  not what it was is out of date, built again by whoever meets it next, and
  the queries' tree told whose (`Nearby::rebuilt`), so a hot-reloaded floor
  is met where it is now with no step and nothing of the world written. A
  step reads its own.
- **The query that finds a mesh collider new, or changed, builds it**
  (`colliders/unstepped.rs`), where d165's query already measures again
  what was written since the last one: a mesh put in, scaled (by itself or
  by something above it), swapped or hung elsewhere is met by the next
  query, as a box is. One only moved keeps its geometry — under a parent
  too, whose turning gives the scale back a few bits off each tick
  (`Transform3D::from_matrix`): a scale within 1e-5 of the one the shape was
  *built* at, axis by axis, is the same one, for a step as for a query. The
  one built at, so that a slow growth is still followed. What the queries
  built, a step takes over rather than building it again, and what a step
  built the queries read; so it does not matter whether there were bodies,
  are, or will be. A despawned collider's goes with it.
- **The app hands the meshes over before anyone asks**
  (`app/solid_meshes.rs`): at the top of a frame, once a scene to open is
  in; before the frame's steps; and after each fixed tick. The models of
  mesh colliders are loaded there too, when the storage's log of writes
  says a mesh collider is new, instead of by a walk over every collider
  in each frame that steps. That is the one loop the window, `Headless` and
  a dedicated server run, and a scene change, a scene beside, a streamed
  region and a spawn all arrive through it. A mesh whose model a tick is
  the first to name is solid from the next tick: a tick does not read
  files. Where the model was loaded already, a query later in the *same*
  tick meets it too. Count on the next tick, not on either.
- **What cannot be built is said once**, as a step says it: once a mesh for
  a model that is missing, once a collider for the rest, until its component
  or the reason is another (`colliders/said.rs`), not each time its scale
  is. The query that finds it only notes it, since a tick may ask before the
  frame has loaded the model; the next hand-over says it, if it is still so.

## What the others do

- **Unity** bakes a `MeshCollider` when it is enabled or its `sharedMesh`
  is set, on the spot, and **Godot** builds a `ConcavePolygonShape3D` when
  its faces are set; the physics server then has it, bodies or none, and
  whether anything simulates is never asked. **Bevy** with Rapier or Avian
  turns a mesh into a collider in a system that runs when it is added or
  changed. All three build on *the change*, which here is the log of
  writes; and here the first to read that log is the query. Building at
  the hand-over instead would have been their shape more closely, but it
  has to know which transforms scale a mesh collider, which the queries'
  tree works out already, and a world with bodies and no queries would
  have kept that tree for no one.
- **Unreal** cooks collision when the asset is saved. A file of ours can
  change while it plays, and a scale is part of the geometry here.

## What was weighed instead

- **A step whenever there is a mesh collider.** Simplest, and it costs a
  world of 800 still colliders a hundred times what its queries do.
- **A step's `place` alone, when a collider changed.** Every collider's
  geometry for one that changed, and it still has to be asked for after a
  scale, a reload, a link.
- **The `Meshes` in an `Arc<Mutex<…>>` both sides hold.** The store is lent
  mutably to the draw; a query would wait for it, and a game library asks
  from its own code.
- **Saying in the log that a mesh was asked for and has no shape.** True,
  and no floor.

## 2D has no such fault

A 2D collider is a box, a circle, a capsule or a polygon, and `query2d`
makes its hull from the component each time it asks; nothing is kept that a
step has to build. A tile layer's colliders are entities, made by
`tilemap::sync_colliders` before a frame's first step and after each fixed
tick whether anything moves or not, and the 2D world steps with no body in
it too. Nothing to change.

## Measured

d165's level (800 colliders far from everyone, 100 characters), in a test
build (engine at `opt-level = 1`, dependencies at 3) on a shared container;
the best of seven runs taken in turn, before and after:

| | before | after |
| --- | --- | --- |
| a frame's or a tick's hand-over, no 3D collider | – | 4 ns |
| the same, 800 colliders and nothing written | – | 15 ns |
| `read_meshes` alone, nothing stored since | – | 6 ns |
| one move, the 800 boxes / meshes | 2.07 / 2.07 µs | 2.06 / 2.06 µs |
| a tick of 100 moves, boxes / meshes | 209 / 208 µs | 205 / 206 µs |
| a step with nothing moving, boxes / meshes | 289 / 291 µs | 290 / 289 µs |
| a step with 60 loose boxes, boxes / meshes | 412 / 373 µs | 415 / 371 µs |
| the first move among 800 meshes no step has built | 0.14 ms (none met) | 3.9 ms |

The last is the meshes being built, 12 triangles each, once: what the first
step used to pay. All of them, not the ones near: where a mesh reaches is
read from its triangles. So the first query's cost grows with the triangles
of the level, all in one tick: a single mesh of 20 000 takes about 15 ms,
once. A level that minds asks one query behind its loading screen.

**Not yet**

- Two ends that first asked for a mesh under a turning or a scaled parent
  at different ticks built it at scales some bits apart, so a server's and
  a client's answers there may differ in those bits (0.2 mm at the worst,
  55 m from the pivot, in a character walking on one); the next snapshot
  corrects it. A mesh with no parent is the same on both to the last bit.
- A query of the past (`Rewound3D`) meets a mesh collider that has been
  scaled since only where a step built it at that scale: the geometry kept
  is the present's. Its pose is the past's, as before.
- A box or a hull that cannot be built (no size, a flat hull) is said by a
  step and by nothing else: a world with no body is silent about it, as it
  was. The inspector says it.

## Pinned by

`fanalor-physics3d` `tests/unstepped.rs`: every query and a move in a world
never stepped; a mesh under a mirrored parent that turns built once, by
queries and by steps, and again when it is scaled; a mesh put in, scaled,
moved, hung, swapped, taken off and despawned; one stored, replaced and
removed, with a step in between and a reset. d165's random games
(`query3d/candidates/tests.rs`) hand the meshes over on some ticks and step
on others, and the walk they are compared with
builds each mesh afresh, so there a scale is the same only to the last bit.
`fanalor-core` `tests/headless_mesh_colliders/bodiless.rs`: the first tick
of a level, the last body gone, a file saved again, a scene change, a scene
beside and its unload, a mesh a tick puts in, and the one line in the log,
whatever the scale does. `colliders/built.rs`: which scales are the same,
and one that creeps.