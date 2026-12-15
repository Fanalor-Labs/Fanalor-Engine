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
  | `USP_Ball` | no | a `Sphere` round the bounds' corners (their half diagonal), about their centre |
  | `UCP_Pole` | no | a `Capsule` along y: half its height, the larger of its x and z half extents |

  A collider-only record has no `MeshInstance3D`, so it is never drawn,
  never in the ID pass and never in a thumbnail. The entity is named
  without the suffix or prefix (`Wall`, `Crate_01`); the record's id stays
  the node's path, so renaming a node is a new record, as before. A prefix
  is read before a suffix (`UBX_Wall-col` is a box named `Wall-col`).
  `model/collision_name.rs` reads a name, `model/node_names.rs` names
  each node among its siblings and pairs render meshes,
  `model/records/node/named.rs` plans its shape, `model/records/node.rs`
  writes the records.
- **Blender's numbering.** Digits, spaces, dots and underscores after a
  suffix are set aside before it is looked for and put back on the name
  left — `Wall-col.001`, `Wall-col1`, `Wall-col_2` are `Wall.001`,
  `Wall1`, `Wall_2`, each a `-col` — as Godot's `_teststr` and `_fixstr`
  do for a duplicate Blender numbered.
- **A name a sibling holds stays the file's.** `Wall-col` beside `Wall`,
  or `UCX_Crate` beside `Crate`, would make two siblings of one name, and
  a path (a clip's track, a joint) could find only the first. As Godot's
  importer skips a rename its parent has a child for, such a node keeps
  its file's name — `Wall-col` — and still makes its collider; so does
  the second of two that strip to one name (`Rock-col`, `Rock-convcol`).
- **Clips and joints find the renamed node.** An imported clip names its
  tracks, and a skin its joints, by the path of entity names
  (`keyframes/import/convert.rs`'s `node_paths`, `mesh_parts`); they read
  names through the same `NodeNames` as the records, with the same
  `collision_names`, so a clip on `Lift-col` moves the entity `Lift` and
  everything under it — Godot rewrites its track paths on the rename
  alike (`resource_importer_scene.cpp`, `r_node_renames`).
- **The case rule: UE5's Interchange importer.** Godot documents its
  suffixes as case-insensitive, after a `-`, `_` or `$`
  (`nodes/use_node_type_suffixes`, "Node type customization using name
  suffixes"); we read all three separators, in any case. Unreal has two
  importers that differ. The legacy FBX importer
  (`FbxMainImport.cpp`'s `FillCollisionModelList`) finds `"UCX"`,
  `"UBX"`, `"USP"`, `"UCP"` with `FbxString::Find` — case-sensitive, and
  anywhere in the name. UE5's current one, Interchange, tests a name with
  `StartsWith`, whose search case defaults to `ESearchCase::IgnoreCase`,
  and pairs a collision mesh with its render mesh by `FString`'s `==`,
  which ignores case too. We follow Interchange, the importer UE5 uses
  for FBX and glTF today and the one a current asset kit is checked
  against: prefixes in any case, at the start of the name only
  (`ubx_Box` is a box; `Crate_UCX_01` is plain). The review that read
  both importers' sources settled what this stage first left open.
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
  along y only, so a `UCP_` node wider in x or z than tall in y is its
  hull (`Mesh { convex: true }`), counted and warned once for the model.
  "Wider" is as the node's own scale leaves it, as the physics scales a
  capsule — its radius by the larger of x and z, its height by y — so a
  squat mesh stretched upright stands. A named node with no mesh makes
  nothing, said once. Unreal makes a capsule along the mesh's longest
  axis; ours would need a capsule turned in its collider, Not yet.
- **A flat `UBX_` mesh** (one quad) would be a box with no inside, which
  a body tunnels through: each half extent is at least 5 mm (a box 1 cm
  thick), said once.
- **No re-parenting.** Unreal pairs `UCX_<RenderMesh>` with its render
  mesh by name and merges them into one static mesh asset. Here a
  prefixed node stays where the file has it: a sibling or child joins the
  body above it by 149's rule, and moving it under `<RenderMesh>` would
  break 144's path identity (an override on it would no longer find it).
- **A render mesh's own collision replaces the generated.** A prefixed
  node whose name left is a plain mesh node's — `UCX_Arch` or
  `UCX_Arch_01` for `Arch`, in any case, anywhere in the model — is that
  render mesh's collision, and the render mesh takes no `colliders:`
  shape of its own: Unreal's custom collision replaces the generated one,
  so an arch its hulls leave open stays walkable. A prefixed node no
  render mesh pairs is where we leave Unreal: Interchange imports it as a
  drawn mesh and warns; here it stays a collider, never drawn — a level's
  boxes need no render twin to collide, and drawing a `UBX_` block would
  surprise whoever named it — and how many pair with nothing is said
  once, so a misspelt render mesh is seen.
- **`ModelImport::collision_names`**, default true and not written when
  true (Godot's default): named nodes take their own collider whatever
  `colliders:` says, and `colliders:` applies to the rest; `false` reads
  every name as a plain node, drawn. The inspector's import section shows
  the switch and "N colliders from names"
  (`fanalor_scene::model::colliders_from_names`, counting the scene's tree
  as the build does). A model in an existing project whose node names
  happen to match now collides by them, and a prefixed node is no longer
  drawn: the changelog marks it breaking and names `collision_names:
  false` as the way back.
- **The courtyard.** The generator writes the level's ground as
  `Paving-col` and `Garden-col` (the triangle mesh 172 tried), each wall,
  each of the tower's floors and walls and the TV's body a `UBX_Walls_NN`,
  `UBX_Tower_NN`, `UBX_TV_01` node of its box's eight corners, each flight
  a `UBX_Tower_12`–`15` box about its node turned up its slope, and the
  basin a `UCX_Fountain_01` 16-sided prism; each is named for the render
  mesh it collides for, so none is said to pair with nothing. The
  collision nodes carry no normals and no material. The scene drops its
  `Colliders` entity and all 25 level colliders it placed (20 boxes, 4
  flights, the basin's cylinder); crates, door, Mira, gems and players
  keep theirs. `level.glb` grew from 34 868 to 51 500 bytes, inside the
  96 KiB the assets test allows; the
  fountain test reads the basin's top from its hull's mesh. The drawn
  geometry is unchanged, so the first-frame reference still matches.

**Tests.** `crates/fanalor-scene/src/model/tests/collision_names.rs`:
the twelve-node file — 4 drawn, 8 collider-only, the box's half extents
and offset within 1e-5 m of its vertices' box, `UCP_Beam` a hull and 1
capsule warning (a second line says the box, ball, pole and beam pair
with no render mesh), `Wall`, `Floor`, `Crate_01` stripped;
`Rock-CONVCOL` a hull and `ubx_Box` a box; `collision_names: false` 0
colliders and 12 drawn; `colliders: Convex` taking `Plain` and not
`Crate`, whose `UCX_Crate_NN` hulls stand for it; a re-sync after turning
names off; a named node without a mesh. `collision_names/siblings.rs`:
Blender's `.001`, `1`, `_2` kept; a name a sibling holds kept as the
file's, the collider made; an arch's two hulls (one `ucx_ARCH_02`) and a
pillar's box standing for them under `colliders: Mesh`, an unpaired
`USP_Lone` said once; a flat `UBX_` 1 cm thick; a capsule lying or
standing by its scale; the count from names of the scene's tree only.
`keyframes/import/tests/renamed.rs`: a clip on `Lift-col` targets
`Import/Lift` and `Import/Lift/Rail` and moves both, and with names off
moves `Lift-col`. `model/collision_name.rs` pins the reading of names.
`crates/fanalor-core/tests/headless_mesh_colliders/named.rs`:
headless, 0.5 m balls dropped from 2 m rest at y = 0.5 ± 0.02 after 120
frames on a `Floor-colonly` and on a `UBX_` box's top, 0 "does not
collide" lines, and a `DrawList3D` of the world holding 0 collider-only
nodes (the one plain node drawn). The courtyard: `tests/assets/colliders.rs`
finds 0 colliders the scene places outside the crates, door, Mira and
gems, and the level's 23 boxes, 2 ground meshes and the hull, only the
ground drawn; `tower.rs` (the top floor at 16.2 m reached), `server.rs`,
`netplay.rs`, `touch.rs` and every other courtyard test pass with their
assertions unchanged (`server.rs`'s helpers moved to `tests/support/server.rs`);
`tests/level.rs` runs `courtyard-server` with two bot clients for 10 s in
CI: 0 players below y = −1, 0 "does not collide" lines (by hand, a minute
of it held the lowest player at y = 0.9 over 27 324 positions). Turning
the name reading off (a mutation) dropped the headless ball to
y = −17.7 and the tower's climber to −197 m; drawing collider-only nodes
failed the draw-list and the scene tests; building clip paths from the
file's names again failed `renamed.rs`.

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
- Interchange's drawing of a prefixed mesh no render mesh pairs (we keep
  it a collider and warn; above).
