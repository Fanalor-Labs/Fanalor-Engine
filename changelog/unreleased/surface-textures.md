### Added
- **A surface material may name eight textures of its own**, not four: a
  ground that blends several pictures by maps is one material, on the
  desktop and in a browser, on WebGPU and WebGL2 alike. They are read in `surface()`
  and in `vertex_offset()`, and the inspector adds and edits them. A
  material of four or fewer binds and draws exactly what it did. Eight is
  all there is: with the standard block's five and the engine's three they
  are the sixteen a shader may read in a browser, and a ninth is refused
  with that reason, on every platform (a game's request, decision d169).
- `fanalor-render`: `MAX_CUSTOM_TEXTURES`,
  `SurfaceMaterial3D::with_more`, `is_current_with_more` and `more_views`,
  and `Renderer::custom_surface_material_with_more`, for code that makes
  surface materials itself. `CUSTOM_TEXTURES` stays 4, the length of
  `SurfaceTextures::custom`.
