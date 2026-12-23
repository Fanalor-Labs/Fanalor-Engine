# A skinned mesh is bent by joint entities named by path, through a palette of 256 joints (stage 155)

The overview's "The 3D pass" (the attribute budget: `Vertex3D` 4 +
instance 8 + skin 2) and "Models: glTF" (its skins `Skin3D`), carried
out: a glTF character's skin is imported, its joints are the entities the
model prefab already makes for its nodes, stage 154's clips move them, and
the GPU blends each vertex's four joints. Nothing about the instance path,
the clip, the player or the animator was bent for it; 2D's skinned sprite
(d149) is untouched — it stores its mesh and weights in its component,
where a 3D mesh brings them in its file.

- **Joints are entities, named by path** (`fanalor-scene/src/skin3d.rs`).
  `Skin3D { root, joints, inverse_binds }` sits on the entity drawing the
  skinned `MeshInstance3D`. `root` counts parents up from that entity —
  0 is itself — and each joint is a path of names down from there, read
  by `keyframes::target::resolve`, the rule a clip's tracks bind by. A
  model's prefab counts up to the model's root (`root: 2` for a mesh node
  under the import record) and writes each joint as a clip names its node
  (`Import/Hip/Knee`), so every instance binds its own joints with nothing
  to remap. The paths only reach down, so the root is a count of parents,
  not a path — Godot's skeleton `NodePath` relative to the mesh (`..`) in
  the one shape our paths allow. `inverse_binds` are the file's, column
  major, one per joint (a joint past the list binds at the identity, a
  bind past the joints is unused).
- **The palette** (`skin3d/pose.rs`, `draw3d/skins.rs`): for joint `j`,
  `model⁻¹ · world(j) · inverse_bind(j)` — the joint's drawn world matrix
  undoes its bind, and the mesh's own placement is taken out because the
  instance's model matrix puts it back on the GPU, so a skinned mesh is
  drawn through the same instance path as a rigid one. glTF ignores a
  skinned node's own transform; taken out and put back, so does this. A
  joint no path reaches, or a root the hierarchy is not deep enough for,
  is the identity — its vertices held where the mesh is — and is warned
  **once per entity and path**. More than **256 joints is refused** with
  the reason (`SkinRefused::TooManyJoints`: 256 is what one 16 KiB WebGL2
  uniform block holds as 3 × 4 matrices) and the mesh drawn unbent, said
  once. A mesh with no weights ignores a `Skin3D`.
- **Joints are found once, not every frame** (0.6.2, #250;
  `draw3d/joints.rs`). The draw list keeps each skin's joints as
  entities, per world it draws, and walks the paths again only when the
  skin's `root` or `joints` changed or the hierarchy did: every entity
  with a `Parent`, its parent while that one lives, and its `Name` — all
  that finding a path or a root reads — are kept and compared whole each
  rebuild. A rename, a reparent, a despawn, a spawn under a parent, a
  slot reused under a new generation, another world drawn by the same
  list (a reload's) finds every skin's joints again. The world records no
  change, so a cheaper key is not certain: a joint's entity alive and
  named alike can still have lost its place to a sibling of the same name
  that sorts first. Unity's `SkinnedMeshRenderer.bones` and Bevy's
  `SkinnedMesh` keep entities the same way, told of changes instead. A
  hundred characters of six pieces on one 30-joint skeleton:
  `skinning3d/pose/100x6x30` 4.6 → 1.1 ms. The matrices are still made
  per skin and each frame. **The key's cost**: unchanged, a pass over the
  parented entities — a liveness check and a name looked up and compared
  each, no allocation, no map — O(parented entities), less than the
  `Children::of` index every frame built before. Changed, the kept links
  are rewritten in place (a name's storage reused) and every skin's
  joints are found again into the storage they were kept in. Counted by
  callgrind over the bench's rebuilds (3 700 parented entities): 64.5 M
  instructions a rebuild before; 12.7 M unchanged; 67.2 M when one entity
  is moved each frame (`skinning3d/pose-reparent/100x6x30`), 4 % over
  the old cost.
- **On the GPU** (`fanalor-render/src/render3d/skin/`, `shaders/skin3d.wgsl`;
  the formats and limits in `docs/api-notes/wgpu.md`): the skin is a **separate vertex
  stream**, `SkinVertex3D { joints: Uint16x4, weights: Unorm16x4 }` at
  locations 12–13, so `Vertex3D` and every rigid mesh are unchanged and
  the budget is 14 attributes (15 with the ID pass's id). Weights are
  normalised when the stream is made — scaled by the largest first so
  huge ones cannot overflow, quantised to sum to exactly 65 535, the
  remainder given to the largest; bad weights count as none, a vertex
  with none is rigid, a joint past 256 gives no weight. The blend is
  `Σ wᵢPᵢ + (1 − Σw)·I`; normals go through its cofactor, flipped (with
  the tangent's handedness) when it mirrors. Each palette is 12 288 bytes
  in **one uniform buffer at a dynamic offset** (group 2, aligned to
  `min_uniform_buffer_offset_alignment`), grown to a power of two and its
  bind group remade only when it grows; a window may run past its palette
  into the next, so the draw list pads each palette to the joints its
  mesh names. Plain and skinned entries share one module
  (`vs_main_skinned`, `vs_shadow_skinned`, `vs_id_skinned`); the pipeline
  key gains the vertex layout, so each surface bank holds two pipeline
  layouts. A material's own global at group 2 is refused by its name.
  The prelude's skinning names are prefixed (`skin3d_blend`,
  `Skin3DIn`, `skin3d_palette`, …), so a material's own `joint` or
  `SkinIn` composes; the entry is picked by the pass, every pair named,
  so a pass added fails at the match.
- **Never instanced together**: a skinned candidate's draw key carries its
  palette, so each is a draw of one instance; rigid instances of the same
  mesh still share one. The **shadow** pass draws casters with the
  palettes the view uploaded, the **ID pass and the outline** with the
  skinned entry — a click picks what is drawn, posed.
- **Culling by the posed joints** (`SkinBounds3D`): each joint's box
  around the vertices it gives weight to is kept with the mesh at load;
  posed, each box is moved by its joint's matrix and the rigid box joined
  in. Every posed vertex is a weighted average of where its joints take
  it, each inside that joint's moved box, so the union contains it — a
  leg bent out of its bind box is drawn, and lit by the lights near where
  it is.
- **glTF skins are imported** (`fanalor-gltf/src/parse/skin.rs`,
  `accessor/skin.rs`): `JOINTS_0` (unsigned bytes or shorts) and
  `WEIGHTS_0` (floats, or normalised bytes or shorts) as a pair — one
  without the other refuses the primitive — unwelded with the corners of
  a mesh lit flat; `JOINTS_1`/`WEIGHTS_1` and later are ignored and said
  (four influences, as every engine here). A skin with no joints, or
  inverse binds that are not `MAT4` floats, fewer than its joints or not
  finite, refuses the file. The outline stays JSON only; a model with a
  skinned node has its skins read with its buffers (`fanalor_gltf::skins`,
  `fanalor_assets::read_skins`), as 154 reads its animations. The
  buffers it named, read or missing, are recorded by the prefab store,
  so saving one reads the model's prefab again as its import settings do
  (`Prefabs::models_reading`), and hot reload goes on to swap its meshes
  from the same buffer.
- **The animator drives them** with stage 154's clips unchanged: the
  walker's `Walk` is a rotation track on `Import/Hip/Knee`.
- **The editor**: the inspector's `Skin3D` section edits the root (no
  upper bound: egui clamps a value merely shown to its range) and each
  joint's path, yellow when nothing answers to it; a row is added at the
  end or removed, under undo, with its inverse bind — a joint added binds
  at the identity, glTF's bind when a skin gives none, after the binds
  are made one per joint (a joint past them already bound at the
  identity and a bind past the joints was unused, so nothing drawn
  changes); one removed takes its bind, and the joints after it move up
  a place, as the vertices name them by place. The inverse binds are
  counted, and a file whose count differs from the joints' is said in
  yellow. A refusal is shown. The 3D view draws the selected skins'
  bones — joint to the nearest joint above it, and a cross at each — at
  their current pose (`view3d/bones.rs`). Both read the paths through
  one `Children` index of the hierarchy a frame, as the draw list does.
- **What the others do**:
  - **Godot**: bones are not nodes. A `Skeleton3D` node holds them as an
    indexed array with rest and pose; a `Skin` resource holds the bind
    poses, bound by bone name or index; a `MeshInstance3D` names its
    skeleton by a `NodePath` relative to itself. Clips key
    `Skeleton3D:bone_name`, and attaching a sword is a `BoneAttachment3D`.
  - **Unity**: bones are `Transform`s — GameObjects — and a
    `SkinnedMeshRenderer` holds direct references to them (`bones`,
    `rootBone`), the bind poses on the mesh. A prefab's references are
    remapped per instance by the serialiser.
  - **Bevy**: joints are entities; `SkinnedMesh { inverse_bindposes:
    Handle<…>, joints: Vec<Entity> }`, the entities remapped when a scene
    spawns, the bind poses a shared asset.
  - **Ours** is Unity's and Bevy's — a joint is an entity, so the gizmo
    moves it, a clip keys it as any entity (154, by name), and a sword is
    a child of a hand — bound the way Godot binds and our clips already
    do: by name path from a relative root, because our scene files and
    prefab copies have no reference remapping for a list of entities, and
    a name path needs none: a copy finds its own joints the way its clips
    find their targets. Godot's separate bone array would have needed a
    second hierarchy beside the world's, a second gizmo and a second clip
    target kind.
- **Bench**: `skinning3d/pose-upload/50x64` — fifty characters of 64
  joint entities posed into palettes by the draw list's rebuild (every
  path resolved, every joint's drawn matrix read, posed bounds culled) and
  uploaded in one buffer: **0.98 ms** in release here.

Pinned by `fanalor-render/tests/headless_skinned3d.rs` (a two-joint strip
drawn where the CPU reference bends it; two skins in one frame each
binding its own palette; the ID pass picking a skinned mesh by its posed
pixels; a skinned mesh casting its posed shadow), `render3d/skin/`'s unit
tests (the reference bending at known vertices to 10⁻⁴; weights normalised
to one exactly; the posed bounds containing the posed vertices; a vertex
held by nothing, or by a joint past the palette, staying with the mesh),
`fanalor-gltf/tests/skins.rs` (the walker's skin, inverse binds and
influences; each joint and weight type; unwelding; the refusals),
`skin3d/tests.rs` (the palette from joint entities against the reference
at the foot and the shared knee to 10⁻⁴; a missing joint held with the
mesh; 257 joints refused; the component through a scene file),
`draw3d/skins_tests.rs` (skinned instances of one mesh drawn apart while
rigid ones share a draw; culled by the posed joints and bounded by them;
a missing joint warned once; 257 drawn unbent), `model/tests/skins.rs`
(two instances of the walker each binding its own joints),
`fanalor-core/tests/skinned3d.rs` (the shipped walker played headless:
the knee a quarter turn, the foot where the CPU reference puts it to
10⁻⁴, and in pixels — the foot drawn where the knee carried it, nothing
where it stood), the editor's `view3d/bones.rs` and `inspector/skin3d` tests (a skin
shown edits nothing, however deep its root; a joint added binds at the
identity, one removed takes its bind; binds out of step brought in step),
and on the web
`skinned3d.mjs` (the leg drawn bent on WebGPU and on WebGL2).

## Not yet

- More than four influences a vertex (`JOINTS_1`/`WEIGHTS_1`); dual
  quaternion skinning (a twisted forearm pinches, as linear blending
  does everywhere); morph targets.
- Inverse binds shared as an asset: each instance's `Skin3D` carries its
  own, so a scene file holds them once per placed character.
- The glTF skin's `skeleton` node is read and unused; a joint named as
  its sibling is, or with a `/`, cannot be named (the model prefab's
  rule) and is held with the mesh, said once.
- Posing only the skins in view or in a cascade, and caching a palette
  that did not move: every skinned mesh is posed every frame.
- One palette for the skins that share a root, joints, inverse binds and
  mesh placement — a character's pieces of equipment — posed and
  uploaded once (#250's second idea). Each piece still makes its own;
  with the joints found once, that is what is left of the 1.1 ms above.
- Finding again only the skins under what changed: any change to the
  hierarchy finds every skin's joints again, for that frame as before.
- Picking and dragging a bone in the 3D view (the bones are drawn; select
  the joint in the hierarchy); 3D inverse kinematics; retargeting a clip
  to another skeleton; root motion.
- A skinned model's thumbnail is drawn in its bind pose.
