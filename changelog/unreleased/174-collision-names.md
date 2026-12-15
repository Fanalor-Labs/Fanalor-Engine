### Added
- **A model's nodes collide by their names.** Godot's suffixes, in any
  case after `-`, `_` or `$` — `Wall-col` (drawn, its triangles collide),
  `Rock-convcol` (drawn, its hull), `Floor-colonly`, `Hull-convcolonly`
  (not drawn), Blender's `.001` after them kept — and Unreal's prefixes,
  at the start in any case, as UE5's Interchange importer reads them —
  `UCX_` a hull, `UBX_` a box, `USP_` a sphere round the mesh's corners,
  `UCP_` a capsule along y, each fitted to the node's mesh and never
  drawn. The entity is named without the suffix or prefix unless a
  sibling has that name, and imported clips and skins find it by that
  name. A mesh with its own `UCX_<Mesh>[_NN]` (or `UBX_`, `USP_`, `UCP_`)
  meshes collides by them alone. A `UCP_` node wider than tall collides
  as its hull, a flat `UBX_` box is 1 cm thick, and prefixed nodes that
  name no mesh of the model are counted: each said once. See the guide's
  chapter 14, "Colliders by name".
- **`ModelImport::collision_names`**, true by default and not written
  then: `collision_names: false` in a `.glb.import.ron` reads every node
  name as a plain node. The inspector's import settings show the switch
  and how many colliders the names make.
- **`PrimitiveOutline::bounds`** in `fanalor-gltf`: a primitive's box as
  its `POSITION` accessor declares it, read without a buffer.
- **The courtyard's level collides by its own meshes**: its ground is
  `-col`, its walls, tower, flights and TV `UBX_` boxes, its basin a
  `UCX_Fountain_01` hull, and its scene places no level collider.

### Changed
- **Breaking, `fanalor-scene`: a model whose node names end in `-col`,
  `-convcol`, `-colonly` or `-convcolonly`, or start with `UCX_`, `UBX_`,
  `USP_` or `UCP_` (any case), now collides by them**: its `-colonly`,
  `-convcolonly` and prefixed nodes are no longer drawn, such nodes'
  entities lose the suffix or prefix from their names (a script or clip
  naming `Wall-col` now finds `Wall`), and a mesh with its own `UCX_`
  meshes no longer takes the `colliders:` shape. To keep such a model as
  it was, write `collision_names: false` in its `.glb.import.ron` (or
  untick "Collision names" in the inspector's import settings and save).
- **Breaking, `fanalor-gltf`: `PrimitiveOutline` has a third field,
  `bounds`, and it and `MeshOutline` are no longer `Eq`** (they hold
  floats). A struct literal adds `bounds: None` (or the box); code that
  needs `Eq` compares with `==`, which `PartialEq` still gives.
