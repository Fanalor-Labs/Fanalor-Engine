# A model's collision meshes are named `-col` and `UCX_`; the courtyard's level collides by them (stage 174)

0.6's first 3D stage, in "Models: glTF": a model's nodes say by their
names which of them collide and how, and the courtyard's level collides
by its own meshes — the plan stage 172 tried on a copy and found to hold
on a dedicated server.

- **Both sets of names, read by default.** Godot's suffixes are what a
  Blender user writes, Unreal's prefixes what most asset kits ship
  (decided with the user, item 11):

  | Name | Drawn | Collides as |
  | --- | --- | --- |
  | `Wall-col` | yes | its triangles, `Mesh { convex: false }` beside its `MeshInstance3D` |
  | `Rock-convcol` | yes | its hull, `Mesh { convex: true }` beside it |
  | `Floor-colonly` | no | its triangles |
  | `Hull-convcolonly`, `UCX_Crate_01` | no | its hull |
  | `UBX_Box` | no | a `Box` fitted to its mesh's bounds, their centre the offset |
  | `USP_Ball` | no | a `Sphere`, the bounds' largest half extent, about their centre |
  | `UCP_Pole` | no | a `Capsule` along y: half its height, the larger of its x and z half extents |

  A collider-only record has no `MeshInstance3D`, so it is never drawn,
  never in the ID pass and never in a thumbnail. The entity is named
  without the suffix or prefix (`Wall`, `Crate_01`); the record's id stays
  the node's path, so renaming a node is a new record, as before. A prefix
  is read before a suffix (`UBX_Wall-col` is a box named `Wall-col`).
  `model/collision_name.rs` reads a name, `model/records/node/named.rs`
  plans its shape, `model/records/node.rs` writes the records.
- **The case rule.** Godot documents its suffixes as case-insensitive,
  after a `-`, `_` or `$` (`nodes/use_node_type_suffixes`, "Node type
  customization using name suffixes"); we read all three separators, in
  any case. For Unreal the stage looked for the importer's rule: Epic's
  FBX Static Mesh Pipeline and Interchange Import Reference pages give the
  prefixes in capitals and say nothing of case; the engine's source
  (`FbxMainImport.cpp`'s `FillCollisionModelList`, which finds `"UCX"`,
  `"UBX"`, `"USP"`, `"UCP"` in a node's name with `FbxString::Find`, a
  case-sensitive search, and upper-cases only the render mesh's name
  after it) is on Epic's private GitHub, which this session could not
  open, so that reading is from the source as remembered, agreeing with
  what users report on Epic's forums ("case is sensitive with the UCX
  format") and the docs' spelling. Unreal's rule differs from Godot's, so
  the prefixes are matched in capitals only and pinned by a test:
  `ubx_Box` is a plain node, drawn. A reviewer with access to the source
  should confirm it.
- **Bounds without vertices.** A model's prefab is generated from its
  outline, which reads no buffer (stage 144), so the fitted shapes are
  sized from the `min` and `max` every `POSITION` accessor must declare
  (glTF 2.0's meshes; the `gltf` crate's validation refuses a file
  without them): `PrimitiveOutline::bounds`, a normalized integer
  accessor's scaled as its elements are. The test compares them with the
  box of the vertices a full read gives (within 1e-5 m). A file whose
  declared bounds lie gets a shape of what it declared, as Godot and the
  glTF validator take them; one with no usable bounds collides as its hull
  instead, said once. A node's several primitives make one fitted shape
  round all of them.
- **What does not fit is said once and made a hull.** Our capsule stands
  along y only, so a `UCP_` node longer in x or z than in y is its hull
  (`Mesh { convex: true }`), counted and warned once for the model; a
  named node with no mesh makes nothing, said once. Unreal makes a
  capsule along the mesh's longest axis; ours would need a capsule turned
  in its collider, Not yet.
- **No re-parenting.** Unreal pairs `UCX_<RenderMesh>` with its render
  mesh by name and merges them into one static mesh asset. Here a
  prefixed node stays where the file has it: a sibling or child joins the
  body above it by 149's rule, and moving it under `<RenderMesh>` would
  break 144's path identity (an override on it would no longer find it).
  The render-mesh name in a prefix is not checked.
- **`ModelImport::collision_names`**, default true and not written when
  true (Godot's default): named nodes take their own collider whatever
  `colliders:` says, and `colliders:` applies to the rest; `false` reads
  every name as a plain node, drawn. The inspector's import section shows
  the switch and "N colliders from names"
  (`fanalor_scene::model::colliders_from_names`). A model in an existing
  project whose node names happen to match now collides by them: a
  changelog line says so.
- **The courtyard.** The generator writes the level's ground as
  `Paving-col` and `Garden-col` (the triangle mesh 172 tried), each wall,
  each of the tower's floors and walls and the TV's body a `UBX_Walls_NN`,
  `UBX_Tower_NN`, `UBX_TV_01` node of its box's eight corners, each flight
  a `UBX_Flight_NN` box about its node turned up its slope, and the basin
  a `UCX_Basin` 16-sided prism; the collision nodes carry no normals and
  no material. The scene drops its `Colliders` entity and all 25 level
  colliders it placed (20 boxes, 4 flights, the basin's cylinder); crates,
  door, Mira, gems and players keep theirs. `level.glb` grew from 34 868
  to 51 496 bytes, inside the 96 KiB the assets test allows; the
  fountain test reads the basin's top from its hull's mesh. The drawn
  geometry is unchanged, so the first-frame reference still matches.

**Tests.** `crates/fanalor-scene/src/model/tests/collision_names.rs`:
the twelve-node file — 4 drawn, 8 collider-only, the box's half extents
and offset within 1e-5 m of its vertices' box, `UCP_Beam` a hull and 1
warning, `Wall`, `Floor`, `Crate_01` stripped; `Rock-CONVCOL` a hull and
`ubx_Box` a plain drawn node; `collision_names: false` 0 colliders and 12
drawn; `colliders: Convex` taking only the plain nodes; a re-sync after
turning names off; a named node without a mesh. `model/collision_name.rs`
pins the reading of names. `crates/fanalor-core/tests/headless_mesh_colliders/named.rs`:
headless, 0.5 m balls dropped from 2 m rest at y = 0.5 ± 0.02 after 120
frames on a `Floor-colonly` and on a `UBX_` box's top, 0 "does not
collide" lines, and a `DrawList3D` of the world holding 0 collider-only
nodes (the one plain node drawn). The courtyard: `tests/assets/colliders.rs`
finds 0 colliders the scene places outside the crates, door, Mira and
gems, and the level's 23 boxes, 2 ground meshes and the hull, only the
ground drawn; `tower.rs` (the top floor at 16.2 m reached), `server.rs`,
`netplay.rs`, `touch.rs` and every other courtyard test pass with their
assertions unchanged (`server.rs`'s helpers moved to `tests/support/server.rs`);
`tests/level.rs`, `#[ignore]`d for its minute, ran `courtyard-server` with
two bot clients for 60 s: the lowest player seen at y = 0.9 (standing;
0 below −1) over 27 324 positions, 3 gems taken, 80 tags, 0 "does not
collide" lines. Turning the name reading off (a mutation) dropped the
headless ball to y = −17.7 and the tower's climber to −197 m; drawing
collider-only nodes failed the draw-list and the scene tests.

**Measured.** `courtyard_frame`, best of three runs each, the bench built
in the dev profile (dependencies at `opt-level` 3; `fanalor-bench
compare` refuses an unoptimized build, so compared by hand; no release
build was made on the shared container), the same binary on 0.5.3's
level and scene and on these, lavapipe: headless 145.5 → 137.5 ms, GPU
timer 127.5 → 129.7 ms, both inside the ±13 % noise of a run and far
inside the 65 % threshold. CI's bench job, base against head in release,
is the number that counts.

**What the engines do.** Godot: the suffixes above, case-insensitive, a
`-col` making a `StaticBody3D` child with a trimesh shape,
`-convcolonly` a convex decomposition; `-rigid`, `-navmesh`, `-noimp`
besides; `nodes/use_node_type_suffixes` turns them off. Unreal (FBX and
Interchange): `UCX_`/`UBX_`/`USP_`/`UCP_<RenderMesh>_##` under "Import
Collision According to Mesh Name", merged into the render mesh's static
mesh asset, its shapes fitted to the collision mesh's vertices. Unity: no
convention — a `MeshCollider` by hand or "Generate Colliders" for every
mesh (our `colliders:`). Bevy: none (glTF extras read by community
crates). Ours is Godot's shape — names read on import, on by default,
one switch — with Unreal's prefixes for the shapes Godot reads only from
Collada empties, kept on the node the file has rather than merged.

**Not yet**:

- A capsule along x or z (a turned capsule in `Collider3D`); a `UCP_`
  lying down is a hull.
- Godot's other suffixes (`-rigid`, `-navmesh`, `-noimp`, `-vcol`,
  `-loop`), Unreal's legacy `MCDCX_`, a `-convcolonly` decomposed into
  several hulls (V-HACD), and Godot's empties with a draw type as shapes.
- A `UCX_` node with several primitives is a hull per primitive, not one
  round them all.
- Colliders from glTF's physics extensions (`OMI_physics_shape`,
  Khronos' draft): names first, as every DCC can write them.
- A check that a `UCX_<RenderMesh>` names a mesh the file has.
- Confirming Unreal's case rule against its source (above).
