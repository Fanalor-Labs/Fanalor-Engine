### Added
- **`fanalor-scene`: a UI panel in the 3D world** (stage 179a):
  `UiPanel3D { size, pixels_per_metre, double_sided, unlit, alpha }` on
  an entity with a `Transform3D` — a quad `size` metres across facing its
  +Z, the `UiRect`s under it laid out on its own points
  (`size × pixels_per_metre`; the screen's shrink and HUD scale leave
  them alone) by `UiLayout::panel`, its picture
  (`UiPanel3D::picture` → `PanelPicture`) at most
  `UiPanel3D::MAX_PIXELS` (2048) a side. Written `"UiPanel3D": ()` at
  its defaults (1 × 0.5 m, 400 px/m, one-sided, unlit, blended).
  `ui::root::{root_of, on_screen, has_panels}` and `UiRoot` say what an
  element is laid out on (`PanelPicture` and `UiRoot` are
  `#[non_exhaustive]`); `text::prepare_panels` rasterizes a panel's
  texts, its open lists' and tooltips' included, at its scale; `ui::panel3d::digest` hashes a batch.
  `draw3d::PanelPictures3D` and `Stores3D::panels` put each panel's
  texture on its quad, as a `Sprite3D` is drawn: sorted, lit or unlit,
  picked in the editor's ID pass.
- **`fanalor-core`: panels drawn when they change**: every frame, before
  the shots, each panel's UI is batched and hashed with the revisions of
  the textures it names, and drawn into a texture the engine made for it
  only when that moved; past 2048 a side it is shrunk in step and said
  once. A despawned panel's texture is kept at 1 × 1 for the next. `Headless::ui_panel_draws` counts the draws.
- **`fanalor-render`: `Renderer::render_ui_texture`**, a screen-space UI
  drawn into a render target and left in straight alpha, its uncovered
  texels given their covered neighbours' colour at alpha 0, so a
  magnified panel's edges keep their colour.
- **`fanalor-assets`: textures the engine draws into**:
  `Textures::insert_target`, `resize_target` and `made_target` — a
  render target under a handle with no file, made again at its size after
  a lost device; `Textures::revision_of(handle)`, a count that moves when
  pixels change under a handle.
- **`fanalor-editor`**: Create ▸ 3D ▸ *UI Panel*, and its inspector
  section; a rect under a panel is anchored against the panel; F and the
  marquee box a panel by its quad.
- **Samples**: `scenes/ui_panel3d.ron` and `ui_panel3d.build.ron`, drawn
  by the web harness on WebGPU and WebGL2 (`ui_panel3d.mjs`).
- **Bench `ui/panels-20`**: 20 panels of 24 rects laid out, batched and
  hashed, as a frame does before drawing none (0.59 ms).

### Changed
- **Breaking, `fanalor-scene`: `Stores3D` has a `panels` field**
  (`Option<&dyn PanelPictures3D>`, `None` in `Stores3D::new`). Code
  writing a `Stores3D` field by field adds `panels: None` or ends with
  `..Stores3D::new(meshes, materials)`.
- **`fanalor-scene`: `UiLayout::from_world` lays out the screen's
  elements only**: a `UiRect` under a `UiPanel3D` is the panel's, laid
  out by `UiLayout::panel`, and the HUD's hit-test, focus, navigation and
  batch leave it out. A world with no panel is laid out as before.
