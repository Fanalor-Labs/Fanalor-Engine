# A material moves its vertices by an offset in the world, in every pass, within a margin it names

Issue #259, from the game Feudo: trees, grass and banners that sway in the
wind, hundreds in sight, at no CPU cost. Stage 138 left "materials writing
the vertex stage (wind, displacement)" as a Not yet: a custom surface
material wrote only `fn surface(in: SurfaceInput) -> Surface`, the
fragment side, and the vertex stage was the engine's in every pass — so
nothing a game wrote could move a vertex, and the alternatives (a
skeleton, or a `Transform3D` written per tree per frame) cost CPU work a
frame and turned the tree's collider with it. A patch (0.6.2): every change
is additive (decision 173b).

- **The hook** (`render3d/surface/vertex_offset.rs`): beside `surface()`
  the material's `.wgsl` may define

  ```wgsl
  fn vertex_offset(in: VertexInput) -> vec3<f32> {
      return vec3(sin(in.time + in.world.x) * 0.05 * in.world.y, 0.0, 0.0);
  }
  ```

  — an **offset in the world, in metres**, added to the vertex after its
  model (and, when skinned, its skin) places it and before the view sees
  it. `VertexInput` (in the prelude, `shaders/surface3d.wgsl`) holds
  `world` (where the vertex is, before the offset), `local` (where it is
  in the mesh — posed when skinned, as Godot's `VERTEX` is), `normal` (in
  the world, unit length), `uv`, `origin` (the instance's origin in the
  world: its entity's place, Unreal's *Object Position*, so each tree can
  sway out of step), `tint` (the instance's colour) and `time` — the same
  clock `SurfaceInput::time` reads, `Frame3D`'s `ambient.w`, wrapped at an
  hour; every pass's frame carries it (`FrameUniform3D::shadow` and the ID
  pass's frame included), so a vertex at a given time is in one place in
  all of them. It is `surface()`'s clock in every way, pause included;
  the editor's previews and thumbnails are drawn at time 0.
- **One vertex stage, so every pass moves alike.** The prelude's
  `vertex_out` is what every vertex entry runs — `vs_main`, `vs_shadow`
  (each cascade), `vs_id` (the pick and the selection outline) and their
  `_skinned` twins — and it now adds `vertex_offset_of(vertex, instance,
  placed, normal)` to the placed point. The composer writes that glue after
  the prelude: for a material defining `vertex_offset` it builds the
  `VertexInput` and calls the hook; for any other it **returns 0**, and
  `placed + 0.0` is the point exactly. So the colour, the shadow map and
  the ID pass cannot disagree (no peter-panning, acne or z-fighting from a
  mismatch), and a material without the hook draws the same bytes as
  before: the standard and every existing custom surface, before and after
  this change, compared on lavapipe byte for byte (the shadow, surface
  and custom tests' frames, a lit, shadowed, masked and MSAA scene) — none
  differed. Wanting it to be found in only some passes would be a bug, not
  a feature, so there is no per-pass switch. There is no depth prepass,
  and no point-light shadow, to miss: the main pass, the cascades and the
  ID pass are every pass that rasterizes a mesh.
- **Found by its declaration, not by a parse.** WGSL has no strings, no
  macros and declares functions only at module scope, so the source holds
  `fn` then `vertex_offset` — with blank space and comments between,
  outside a comment — exactly when it declares the hook. The scan skips
  comments as naga's lexer does (`//` to the line's end, `/* */` nested)
  and is cheap enough for the editor's draft, which composes every frame
  and checks only on change. (A combining mark inside an identifier would
  cut a word short; WGSL sources do not have them in practice.)
- **Its errors are said at its own line.** The material's text comes
  first, so naga reports an error inside the hook at the `.wgsl`'s line,
  as for `surface()`. A hook of the wrong shape — another return type,
  another argument — would be refused by naga at the engine's call in the
  glue, a line the author never wrote; `SurfaceShader::new` checks the
  shape after parsing and says `wgsl:4: \`vertex_offset\` takes (…) and
  returns …; the hook is \`fn vertex_offset(in: VertexInput) ->
  vec3<f32>\``. A `textureSample` in it is naga's error (no derivatives in
  a vertex stage); `textureSampleLevel` is the way. A broken hook is a
  broken material: its meshes draw its standard block, the error logged
  once and shown in the inspector, as stage 138's.
- **What the vertex stage may read.** Group 1's sampler (binding 1), the
  material's uniform block (7) and its four textures (8–11) are now
  visible to the vertex stage too (`SurfaceLayouts`), so a hook reads
  `material.<name>` — the wind's strength — and may sample a noise texture
  with `textureSampleLevel`. The vertex stage then sees four sampled
  textures and three uniform blocks (the frame, the material's, a skin's
  palette), within WebGPU's and WebGL2's per-stage limits; the fragment
  stage's count is unchanged (12 of 16). The pipeline layout is one for
  all materials, so the change is the same for each.
- **The margin is a uniform: `vertex_offset_max`** (fanalor-assets
  `material/custom.rs`, `VERTEX_OFFSET_MAX`). Culling is on the CPU
  against the mesh's box (stage 135) — the view's frustum, and each
  shadow cascade's `may_shadow` (140) — and a moved vertex can leave it,
  so a swayed treetop would vanish at the screen's edge, or its shadow
  with it. `"vertex_offset_max": Float(0.3)` in the file's `uniforms`
  grows each instance's **world** box by 0.3 m on every side
  (`Aabb3::grown`, in fanalor-scene's `draw3d/cull.rs`) — in the world,
  since the offset is in metres whatever the model's scale — and that
  grown box is what the frustum, the cascades, the light choice (139) and
  `gathered_bounds` read. It counts only when the shader has the hook
  (`CustomSurfaceSource::vertex_offset_max`, `SurfaceShader::
  moves_vertices`). A margin that is no `Float` of 0 or more is the
  material's error; one that is not finite is read as 0 and said, by
  stage 83's rule for every uniform; a hook with no margin named is
  warned about once a read ("culled at their own bounds"), and drawn.
  **Why a uniform and not a field of its own**: the task asked for a
  material-file field, but `MaterialFile` and `StandardFile` are public
  structs with every field public and not `#[non_exhaustive]` — a new
  field breaks every struct literal of them, which a patch may not
  (173b, as d159 put the HUD scale in a second file). A uniform is a
  file entry already: left out it is 0, it is not written when absent,
  old files load, the inspector shows and edits it with no new UI, and
  the shader reads the same number — the shipped sway clamps its offset
  to it, so the bound and the motion cannot drift apart. Unity names its
  material properties the same way (`_MainTex`, `_Cutoff`); in 0.7 the
  margin can become a field of its own if a name in the uniforms' space
  proves awkward.
- **Normals are left as they were.** The hook moves the position only;
  the normal and tangent stay the mesh's, which is right for a sway of a
  few degrees and wrong for a large bend (Unreal's World Position Offset
  is the same; a material that bends far computes its own normal in
  `surface()` from `in.world`). An optional `vertex_normal` hook is **Not
  yet**.
- **Skinned and instanced.** A skinned mesh is posed first, then placed,
  then offset: `vs_main_skinned` hands `vertex_out` the posed vertex, so
  the hook sees the posed point (`world`, `local`). An instanced draw
  runs the hook per instance with its own `origin` and `tint`. Both are
  the one `vertex_out`, so no case is missed.
- **Motion vectors**: the engine has none (no TAA, no motion blur), so
  there is no previous frame's offset to keep. When they come, the
  previous position needs the hook run at the previous frame's time
  (Unreal's "Output Velocity" with WPO), as a skinned mesh needs the
  previous palette.
- **What does not follow the offset**: colliders and every CPU query —
  physics, `mesh_ray`, `Pickable`'s ray, the editor's snapping and its
  marquee's boxes — use the mesh as stored, as Unreal's traces ignore
  World Position Offset. The GPU pick (146) does follow it: a click picks
  the tree where it is drawn.
- **WebGPU and WebGL2**: the glue is plain WGSL; `shader_check::webgl2`
  writes every vertex entry as GLSL ES 300 at load, so a hook WebGL2
  cannot run is refused on every platform, as before. A vertex stage has
  no uniformity rule for Tint to refuse. The layouts' new vertex
  visibility — four sampled textures, one sampler, three uniform blocks
  in the vertex stage — is within `downlevel_webgl2_defaults` (16, 16,
  11). Not run in a browser in this change: the web tests need one, and
  this container has none.
- **What the engines do**: Unreal's *World Position Offset* — an offset in
  the world added in every pass's vertex factory, with *Max World Position
  Offset Displacement* growing the bounds for culling — is the shape, the
  margin included. Godot's spatial shader writes `VERTEX` in model space in
  its `vertex()` function, and its bounds margin is the node's
  `extra_cull_margin`, per instance; a world-space offset is what wind is
  written in (it sways along the world's wind, not the mesh's axes), and
  per instance would mean a field on `MeshInstance3D`, which a patch
  cannot add either. Unity's Shader Graph *Vertex Position* node sets the
  object-space position; its bounds are the renderer's. Bevy's
  `MaterialExtension::vertex_shader` replaces the whole vertex stage,
  which would put each pass's clip space, skinning and the ID output in
  the game's hands — the mismatch this avoids. Ours is Unreal's: an
  offset, not a vertex stage, so the engine keeps placing, skinning and
  projecting, and every pass agrees.
- **The shipped sway** (`assets/materials/sway.wgsl`, `sway.material.ron`):
  green, double-sided, pushed along `wind` (x, z) by `sin(time · speed +
  where its origin is)` times `bend` metres a metre above its origin,
  clamped to `vertex_offset_max` (0.4 m); the user guide's example. Not
  placed in a scene: `scenes/custom3d.ron`'s frames are pinned natively
  and on the web.
- **Tests**: `fanalor-render/tests/headless_vertex_offset.rs` — a cube
  placed at −1 and moved +1 by a uniform draws the frame of a cube at 0
  byte for byte, its shadow included (a shadow left behind differs by
  thousands of pixels); a hook of zero and no hook draw the standard's
  frame exactly; the hook reads the time (half a metre a second: 2 m at
  4 s and at 3604 s), a uniform, `world − origin` (doubled about the
  origin, wherever it stands), `local`, `normal` and `uv`; a custom data
  texture sampled with `textureSampleLevel` in the vertex stage; the ID
  pass picks a cube moved 3 m into the view's middle.
  `render3d/surface/vertex_offset.rs` — the declaration found and not
  (comments, nesting, a call, a longer name, a field); a hook reading
  every input validates and `moves_vertices`, none and the standard do
  not; an error inside it at its own line (`wgsl:6:`), four wrong shapes
  each said at `wgsl:4:` with the hook's shape, `textureSample` refused and
  `textureSampleLevel` taken. `render3d/bounds.rs` — `grown` by a positive
  margin, and by 0, a negative, NaN or ∞ not at all. fanalor-assets'
  `materials/vertex_offset_tests.rs` — the margin read, 0 without the
  hook, a hook without one warned and drawn, a negative or `Vec2` margin
  the standard block with its error, NaN read as 0, a broken hook at its
  line, the shipped sway loaded with its margin, the hook written into
  and out of the `.wgsl` and reloaded under one handle. fanalor-scene's
  `draw3d/margin_tests.rs` — a cube just past the view's edge drawn by its
  margin, the standard, a margin without the hook and a hook without a
  margin culled; its grown box its gathered bounds; a cube just out of a
  cascade cast into it by its margin.
- **Not yet**: a normal hook; per-instance values for the hook (as for
  `surface()`, stage 138's Not yet) and a per-instance margin; motion
  vectors (none in the engine); the editor's preview sphere animating (a
  swaying material's preview is drawn at time 0, as a scrolling one's);
  CPU queries that follow the offset.
