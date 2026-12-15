### Added
- **`fanalor-core`: side worlds** (stage 181): a scene or prefab
  spawned into a `World` of its own beside the app's
  (`SideWorldSource::{Loaded, Prefab, Scene}`), resolved through the
  app's textures, materials, meshes and models, and never ticked,
  stepped, heard or replicated. `UiFrame::open_side_world` answers a
  `SideWorldId` or a `SideWorldError`; `UiFrame::drop_side_world`
  despawns it and lets go of the models only it named. Drawn alone,
  framed whole and transparent around it — a 3D shot, or a 2D view
  fitted to its sprites — by `Headless::side_world_screenshot` (with
  `Headless::open_side_world` and `drop_side_world`); or merged into
  the editor's 3D view at a tint (`EditorView3D::merged`,
  `MergedWorld3D::at_strength`), lit by the view's lights and drawn as
  nothing in its pick, so a click on it selects nothing.
- **`fanalor-scene`: a draw list of several worlds**:
  `DrawList3D::rebuild_merged` gathers other worlds (`Merged3D`: a
  world and a tint) into one list with its own, culled, sorted and
  shadowed together, `DrawList3D::merged` marking each instance not of
  its own world; `DrawList3D::gathered_bounds` is the bounds of all it
  gathered, seen or not.

### Changed
- **Breaking, `fanalor-core`: `EditorView3D` has a `merged` field**
  (stage 181), the side worlds drawn among the 3D view. Code building an
  `EditorView3D` field by field adds `merged: Vec::new()` to draw none.
- `fanalor-core`: a scene change no longer lets go of a model an open
  side world still names.
