### Added
- **A model's nodes collide by their names.** Godot's suffixes, in any
  case after `-`, `_` or `$` — `Wall-col` (drawn, its triangles collide),
  `Rock-convcol` (drawn, its hull), `Floor-colonly`, `Hull-convcolonly`
  (not drawn) — and Unreal's prefixes, in capitals — `UCX_` a hull,
  `UBX_` a box, `USP_` a sphere, `UCP_` a capsule along y, each fitted to
  the node's mesh and never drawn. The entity is named without the suffix
  or prefix. A `UCP_` node lying along x or z collides as its hull, said
  once. See the guide's chapter 14, "Colliders by name".
- **`ModelImport::collision_names`**, true by default and not written
  then: `collision_names: false` in a `.glb.import.ron` reads every node
  name as a plain node. The inspector's import settings show the switch
  and how many colliders the names make.
- **`PrimitiveOutline::bounds`** in `fanalor-gltf`: a primitive's box as
  its `POSITION` accessor declares it, read without a buffer.
- **The courtyard's level collides by its own meshes**: its ground is
  `-col`, its walls, tower, flights and TV `UBX_` boxes, its basin a
  `UCX_Basin` hull, and its scene places no level collider.

### Changed
- **A model whose node names end in `-col`, `-convcol`, `-colonly` or
  `-convcolonly`, or start with `UCX_`, `UBX_`, `USP_` or `UCP_`, now
  collides by them**, and its `-colonly`, `-convcolonly` and prefixed
  nodes are no longer drawn. To keep such a model as it was, write
  `collision_names: false` in its `.import.ron`.
- **Breaking, `fanalor-gltf`: `PrimitiveOutline` has a third field,
  `bounds`, and it and `MeshOutline` are no longer `Eq`** (they hold
  floats). A struct literal adds `bounds: None` (or the box); code that
  needs `Eq` compares with `==`, which `PartialEq` still gives.
