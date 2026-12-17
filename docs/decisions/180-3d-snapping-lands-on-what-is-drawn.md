# 3D snapping lands on what is drawn (stage 180)

"The editor in 3D", its "Gizmos" bullet. Stage 147 snapped a 3D drag to
the grid, by angles and by scale steps (`snap.rs`), and left "vertex or
surface snapping (Unity's V, Godot's snap to floor)" not yet; stage 145
left the grid on the ground in every view, so an orthographic side view
saw it edge-on, one line. This stage snaps a selection onto a surface,
down to a floor and vertex to vertex, and turns the grid to face an
orthographic axis view.

**What the others do.** Unity: V held puts the move handle on the
selection's vertex nearest the cursor and drags it onto another mesh's
vertex; Shift+Ctrl while moving snaps the pivot onto the collider under
the cursor (the shortcuts have moved between versions). Unreal: End
drops the selection onto what is below (Alt+End by its pivot), and
surface snapping places on the surface under the cursor, optionally
rotated to its normal. Godot: Snap Object to Floor (PageDown) casts a
physics ray down from each node — a floor without collision is not
found. Blender: snapping to face or vertex, optionally aligned to the
face. We take Unity's V and its Ctrl+Shift, Unreal's End and its
rotation to the normal, and land on what is drawn — the meshes the view
shows, as its click picks (146) — not on colliders, which a level being
blocked out may not have yet (Godot's floor needs them).

## Rays and sweeps against a mesh's triangles

`fanalor-scene` `mesh_ray.rs`, over a `MeshData3D` placed by a model
matrix (`PlacedMesh3D`): no new dependency, the rest of the engine's
geometry in parry3d stays in physics3d.

- **`ray`**: the nearest triangle a ray crosses within a reach, either
  face — the box first (a slab test, so a ray that misses it costs
  nothing), then every triangle (Möller–Trumbore), no BVH. The ray is
  brought into the mesh's space through the inverse model rather than
  every vertex out, so a distance there is a distance in the world; the
  normal goes back through the inverse transpose (a squashed mesh's
  slopes steepen as its triangles do) and is turned to face the ray.
  The point met is rebuilt from where on the triangle it fell
  (`a + u·ab + v·ac`, then out through the model), not `origin + t·d`:
  an orthographic view's eye is some 5 km back, and that far out `f32`
  puts the point up to a millimetre off the plane — enough to sink what
  a surface snap sets there past the 0.1 mm a floor drop counts as
  touching. A model is collapsed when its determinant is under 10⁻⁶ of
  its three axes' lengths multiplied, not under a fixed 10⁻¹², so a mesh
  scaled to a tenth of a millimetre is still met.
- **`sweep`**: how far a box goes along a direction before it first
  touches a triangle — the moving separating-axis test (Ericson,
  *Real-Time Collision Detection* §5.5.8): the box's three axes, the
  triangle's normal and the nine edge pairs, each axis giving the time
  interval the two overlap on it, the first touch the latest of their
  starts when it comes before the earliest of their ends. Exact for a box
  and a triangle, which are convex. A triangle the box already cuts
  into is not in the way (its first touch is behind it), so a box half
  sunk in a floor falls to the next one below; 0.1 mm of reach into a
  triangle still counts as touching it, so a box resting on a floor goes
  nowhere. Nor is a triangle whose plane runs along the motion (within
  some 0.06°) and through the box: a box straddling a wall slides down
  it rather than catching on the diagonal between the wall's two
  triangles, which it is not yet in and enters as it slides. Only along
  the motion: a first version skipped every triangle whose infinite
  plane cut the box, and a crate over a roof's ridge or a ramp's top
  edge, both faces' planes reaching up through it, fell to the ground.
- **`nearest_vertex`**: the vertex landing nearest a screen point within
  a reach, through a projection the caller gives (the editor's view);
  ties — a cube's front and back corners in an orthographic view along
  it — go to the nearer the eye.

A skinned mesh is met in its bind pose; a mesh the store has not read is
met as the magenta cube it is drawn as.

## The three snaps

`fanalor-editor` `snap3d/`. What is placed — the selection's tops
([`Selection::tops`]) and everything under them — is left out of what it
lands on (`snap3d::drawn`, `Among::Outside`); its box is every drawn box
under the tops, corner by corner, where the drag found them
(`group_corners`), so a model's root with no mesh of its own is boxed by
its parts. Where the drag found them is each one's world *matrix*
(`Held3D::starts`), not its transform: a child turned under a parent
scaled unevenly is sheared, which a translation, rotation and scale
cannot hold, and its box would not be the drawn one. It rests by that
box — the world box round what it draws — not by its mesh.

- **Surface** (`snap3d/surface.rs`): Ctrl+Shift while dragging the move
  gizmo's centre. Each frame the pointer's ray meets the drawn meshes,
  nearest first; the group's box is set on the hit point — its side
  facing the surface (its bottom on a floor) on the surface's plane, its
  middle over the point. **Align to normal** (Edit ▸ the snap menu, the
  bridge's `snap` `align`) first turns it about its middle so the
  primary's up is the normal (Unreal's "rotate to surface normal"). A new
  `Change3D::Place { pivot, turn, to }` carries it, written in each
  entity's parent space as a turn is, so a parented entity keeps its
  scale. Off the meshes, or with the keys let go, the drag's view plane
  moves it again — snapped to the grid as the menu says: Ctrl held for
  the surface snap is not Ctrl's grid flip. **On the CPU, not through the ID pass** the spec named:
  a pick answers a frame or two later, so a drag that moved only when the
  answer came would trail the pointer and flicker between the view plane
  and the surface; the normal needs the CPU ray on the hit triangle
  anyway; and Unity, Unreal, Godot and Blender all snap by a synchronous
  ray. What the ID pass sees and this does not: alpha-masked holes and a
  skin's pose.
- **Floor** (`snap3d/floor.rs`): End over the 3D view. Each top's world
  box is swept straight down against every drawn mesh under its
  footprint until it first touches one, within 10 km — a box, not a ray
  from its middle, so a cube over a ramp rests on its lowest corner where
  one ray would land its middle and sink its downhill side. Every fall is
  found before any is written, so the tops do not land on each other —
  a selected stack drops into a heap. One undo entry ("Snap to floor");
  one with nothing below stays, one under a parent scaled to nothing
  cannot be moved and stays too, and one log line says which — the
  Console, the editor having no status bar (the spec's "status line"), a
  warning when something could not be moved. While playing it drops in
  the play world, with no undo, as a drag there moves.
- **Vertex** (`snap3d/vertex.rs`): V held. A press within 12 points of one
  of the selection's vertices grabs that vertex before any gizmo handle;
  the drag then carries the selection by where that anchor goes — onto
  the nearest vertex of another drawn mesh within 12 points of the
  pointer exactly, else — or once V is let go, until it is held again —
  across the view's plane through it (the centre's plane, Ctrl's grid
  flip applying). The vertex the press would grab, and
  the target landed on, are marked by a ring in the gizmo's hot colour. A
  mesh whose projected box lands wholly further than the reach is not
  looked into. One undo entry ("Snap to vertex").
- **The grid on the view's plane** (`view3d/grid.rs`, render's
  `GridPlane3D`): an orthographic view looking along Z draws the grid on
  z = 0, along X on x = 0 — the top and bottom views and every
  perspective one keep the ground. `Grid3D` names its plane; the shader
  places its quad on the plane's two axes and colours each world axis's
  line as itself (X red, Y green, Z blue).

The bridge's **`snap_3d`** (`mode`: `floor`, `surface`, `vertex`; an
`entity`, `from`, `to` in metres) runs the same code by named points,
projected through the 3D view's camera onto a nominal 1280 × 720 view;
`floor` with no entity drops the selection. A mode it does not know is
refused first, and so is a named entity with no `Transform3D`; its undo
entry is named as the bridge's edits are ("AI: snap").

## Tests

- `mesh_ray/tests.rs`: 10 000 seeded rays meet `builtin:cube` on its face
  planes within 1e-5 m, their normals within 1e-5; 10 000 meet a 64 × 32
  UV sphere of radius 1 no deeper than its facets' sagitta — **1 −
  cos(√2·π/64)**, not the spec's 1 − cos(π/64): that is the sagitta
  along one side of a facet, and a facet sinks most at its middle, half
  a diagonal from its corners (6 in 10 of the rays land deeper than the
  spec's bound); a stretched, turned cube met through its model; a plane tilted 45°
  and then stretched twice as wide whose normal is (−1, 2, 0)/√5 within
  1e-5 — the inverse transpose's; the model matrix's (−2, 1, 0)/√5
  fails it; a cube scaled to 1e-4 met on its top; 1000 rays from an
  orthographic eye 5000 m back meeting a 30° ramp within 1e-5 m of its
  plane (`origin + t·d` is 9e-4 m off); a cube swept down lands on a
  plane (1e-4 m) and a 30° ramp by its lowest corner (1e-3 m, no corner
  below); a box half a metre over a 45° gable's ridge and over a ramp's
  top edge falls 0.5 ± 1e-4 m onto them though their planes reach up
  through it; nothing off the edge, the other way or out of reach; a box
  straddling a wall slides past it, one resting on a floor goes 0; the
  nearest vertex and its depth tie.
- `snap3d/tests.rs`: a cube dropped onto a plane (bottom at 0 ± 1e-4)
  and a 30° ramp (lowest corner within 1e-3 m, none below); nothing
  below — unchanged, one line; under a parent scaled to nothing, said
  as could not be moved, not as nothing below; three selected dropped as
  one undo entry
  that puts all three back; a cube dragged over a wall sits with its
  facing side on it (1e-3 m), aligned stands up along the normal (1e-3
  rad) with its bottom on it; a V drag lands cube A's corner on cube B's
  (1e-5 m), and with V let go it does not snap; what is drawn leaves the
  group out and a mesh not loaded is its cube; set on a 30° ramp from an
  orthographic eye 5000 m back, End then moves it no more than 1e-4 m
  (five places); a child turned 30° under a parent scaled (2, 0.1, 1) is
  boxed where it is drawn (1e-5 m) and dropped by its lowest drawn
  corner to 0 ± 1e-4.
- `view3d/grid.rs`: the front and back views draw on the front plane,
  right and left on the side plane, the rest on the ground; render's
  `headless_grid3d.rs`: from the front, the front plane's grid lights
  every one of 64 columns where the ground's is a single row, its lines
  where the spacing says and its axes red and green.
- `tests/snap3d.rs` (ignored, Xvfb): through the bridge, a cube dropped
  from y = 5 onto a floor to 0.5 ± 1e-4, its entry "AI: snap", and one
  undo putting it back; an unknown mode refused; a
  cube over nothing unchanged with exactly one Console line; a surface
  snap aligned onto a wall at (2.5, 1.5, 0.3) ± 1e-3 m, its up within
  1e-3 rad of −X; a vertex snap meeting corner on corner within 1e-5 m;
  and the front orthographic view's screenshot with more than 10 pixel
  columns of vertical grid line across its middle (20 lit; 0 with
  the grid kept on the ground). Over the preview sky the grid is faint —
  3 to 9 levels summed over the channels — so the test counts any step
  against a row the sky keeps constant.
- `mesh_ray/100k-triangles` (`fanalor-bench`): one ray through the box of
  a 100 000-triangle heightfield.

## Not yet

- Posed skinned meshes: a skin is met in its bind pose.
- A BVH for big meshes: every triangle of a mesh whose box the ray
  crosses is tested.
- Snapping to edges, or to an edge's or a face's middle (Blender).
- A surface snap of the rotate or scale tools, or of a handle other than
  the centre.
- Alpha-masked holes and billboards in what a snap meets (the ID pass
  sees them).
- An MCP tool for `snap_3d` (the bridge takes it; 147's split of the MCP
  server's editor tools comes first).
- A status bar: what the floor snap says is a Console line.
