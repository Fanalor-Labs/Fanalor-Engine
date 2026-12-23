### Added
- **A material can move its mesh's vertices**: a custom surface
  material's `.wgsl` may define `fn vertex_offset(in: VertexInput) ->
  vec3<f32>` beside `surface()`, an offset in the world in metres, for
  trees, grass and banners swaying in the wind at no CPU cost. It applies
  in every pass that draws the mesh — the picture, its shadow, the
  editor's picking — and is handed the vertex's place in the world and in
  the mesh, its normal, its UV, its entity's position, its tint and the
  time. A `vertex_offset_max` uniform grows the mesh's bounds by that
  many metres so a moved mesh is not culled at the edge of the view or
  of a shadow; the material's uniforms and textures, and its `standard`
  block and textures, can be read in the hook. `assets/materials/sway.material.ron` is an example; the user
  guide's "Moving vertices" shows it. A material without the hook draws
  exactly as before (#259).
