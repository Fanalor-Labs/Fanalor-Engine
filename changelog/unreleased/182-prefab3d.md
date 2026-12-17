### Added
- **A model's variant** (stage 182): **Create variant** on a glTF model's
  tile in the asset browser and on a model instance's root in the
  inspector writes `<name> Variant.prefab.ron` beside it — a prefab whose
  root is the model's instance, where colliders, `Pickable`, a ragdoll, IK
  and children are added in prefab mode. It follows every re-export of
  the model, keeping what it adds and overrides; Apply from its instances
  writes the variant, never the glTF. `prefab::variant_name` names a
  model's after its file (`crate.glb` → `crate Variant`).
- **Prefab mode in context** (stage 182): **Open in context** on a 3D
  instance's inspector opens its prefab with the scene drawn around it at
  half strength, where the instance stood — a side world (stage 181),
  never picked, outlined, given a gizmo or saved into the prefab — the 3D
  view's camera carried so the scene is seen as it was, a prefab saved
  turned or scaled included; opened while playing, play stops first;
  **In context** in prefab mode's bar turns it off and on; Back drops it.
- **`fanalor-bridge`: `PrefabOpenInContext`, `PrefabContext`,
  `PrefabApply`, `PrefabRevert` and `ViewClick3D`** (`prefab_open_in_context`,
  `prefab_context`, `prefab_apply`, `prefab_revert`, `view_click_3d` on
  the wire); `status` answers `prefab_context` and `side_worlds`. The
  MCP's `prefab_variant` takes a glTF model.
- **`fanalor-core`: `UiFrame::side_worlds_open`**, how many side worlds
  are open.

### Changed
- **Breaking, `fanalor-bridge`: `Command` has five more variants** (stage
  182). Code matching every `Command` adds their arms or a `_` arm.
