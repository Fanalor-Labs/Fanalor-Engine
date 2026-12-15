### Added
- **`fanalor-core`: side worlds** (stage 181): a scene or prefab
  spawned into a `World` of its own beside the app's
  (`SideWorldSource::{Loaded, Prefab}`), resolved through the
  app's textures, materials, meshes and models, and never ticked,
  stepped, heard or replicated. `UiFrame::open_side_world` answers a
  `SideWorldId` or a `SideWorldError`; `UiFrame::drop_side_world`
  despawns it, and the models only it named go before the next draw.
  Drawn alone, framed whole and transparent around it — a 3D shot, or
  a 2D view fitted to its sprites — by `Headless::side_world_screenshot` (with
  `Headless::open_side_world` and `drop_side_world`); or merged into
  the editor's 3D view at a linear tint and a placement
  (`EditorView3D::merged`, `MergedWorld3D::at_strength`,
  `with_placement`), lit by the view's lights, drawn as nothing in its
  pick and never outlined, so a click on it selects nothing. The
  pictures drawn alone are premultiplied alpha. `SideWorldSource`,
  `SideWorldError` and `MergedWorld3D` are `#[non_exhaustive]`.
- **`fanalor-scene`: a draw list of several worlds**:
  `DrawList3D::rebuild_merged` gathers other worlds (`Merged3D::new`:
  a world and a key, `with_tint`, `with_placement`; `#[non_exhaustive]`)
  into one list with its own, culled, sorted and shadowed together,
  `DrawList3D::merged` marking each instance not of its own world, what
  it says about each world's broken entities kept by the world's key;
  `DrawList3D::gathered_bounds` is the bounds of all it gathered, seen
  or not.
- **`fanalor-render`: `View2D::framing`**, a 2D view of a half-height
  at any size, not held to the zoom range `View2D::new` clamps to.
- **`fanalor-assets`: `Meshes::len` and `is_empty`**.

### Changed
- **Breaking, `fanalor-core`: `EditorView3D` has a `merged` field**
  (stage 181), the side worlds drawn among the 3D view. Code building an
  `EditorView3D` field by field adds `merged: Vec::new()` to draw none.
- `fanalor-core`: a scene change no longer lets go of a model an open
  side world still names.
