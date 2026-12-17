### Added
- **Editor: 3D snapping to what is drawn** (stage 180). A Ctrl+Shift
  drag of the move gizmo's centre sets the selection on the mesh under
  the pointer, the side facing the surface on it; with Edit ▸ **Align to
  normal** it also stands up along the surface's normal. End drops the
  selection straight down until its world box touches a mesh, one undo
  entry for all of it, and says in the Console what had nothing below or
  could not be moved. V held
  drags the selection by its vertex nearest the pointer, marked by a
  ring, onto another mesh's vertex. All of it lands on the meshes the
  view draws, colliders or none.
- **Editor: an orthographic front or side view's grid faces the view**,
  standing in the XY or ZY plane instead of edge-on on the ground.
- **`fanalor-scene`: `mesh_ray`**, rays and moving boxes against a
  placed mesh's triangles: `PlacedMesh3D` (a `MeshData3D`, its
  bounds and a model matrix), `mesh_ray::ray` answering a `MeshHit3D`
  (distance, point, normal through the inverse transpose, triangle),
  `mesh_ray::sweep` (how far a box moves along a direction before it
  touches the mesh; it lands on a ridge or a ramp's top edge, and slides
  past a wall it straddles) and `mesh_ray::nearest_vertex`.
- **`fanalor-render`: `GridPlane3D`** (`Ground`, `Front`, `Side`), the
  plane the 3D grid stands in.
- **`fanalor-bridge`: `snap_3d`** (`Command::Snap3D`): `floor`,
  `surface` and `vertex` snaps by points in the world, one undo entry
  each; `snap` takes and answers `align`.
- **`fanalor-bench`: `mesh_ray/100k-triangles`**.

### Changed
- **Breaking, `fanalor-render`: `Grid3D` gains `plane: GridPlane3D`**,
  and its `center` is now the point the grid fades around in that
  plane's two axes (X and Z on the ground, as before; X and Y for
  `Front`; Z and Y for `Side`). A `Grid3D` written as a literal adds
  `plane: GridPlane3D::Ground` to keep drawing on the ground.
- **Breaking, `fanalor-bridge`: `Command::Snap` gains `align:
  Option<bool>`**. A `Command::Snap` written as a literal in Rust adds
  `align: None`; the JSON protocol is unchanged for a client that leaves
  it out.
