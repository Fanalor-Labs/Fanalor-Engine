# A model gets a variant, and a prefab is edited in its scene (stage 182)

Prefab mode (d132) opened a prefab in isolation; `Placement` (133) made
spawn, sync, compare, apply and variants generic over both transforms;
variants (126) were prefabs whose root is an instance of another. Three
things were missing for 3D: a model was read-only and nothing could be
added to it (144's Not yet: "a variant of a model, or Apply into one");
d132's Not yet, Unity's "in context"; and every prefab-mode test was 2D.

**Prior art.** Unity: Prefab Mode in isolation or in context — the scene
greyed around the prefab, at its instance's place, never selectable; a
model prefab is read-only and a Prefab Variant of it is where components
are added. Godot: an imported scene opens as a New Inherited Scene (our
variant) or with editable children. Unreal: a Blueprint in its own
viewport; a Level Instance edited in place in its level. Ours is Unity's
model variant — Godot's inherited scene is the same idea — and Unity's
in-context mode, drawn through stage 181's side world.

- **A model's variant is a variant** (`prefab/variant.rs`,
  `write_variant`). `fanalor_scene::prefab::variant` already spawned
  its base as authored and wrote the instance out whole; a model's base
  is read by the store as a prefab (144), so the variant's root is the
  model's instance — its records under the model's derived ids, a
  `PrefabInstance` naming the `.glb`, a `PrefabPart` on each — and
  everything 64, 126 and 144 built runs on it unchanged: in prefab mode it
  takes components, children and overrides, recorded as the variant's
  overrides on the model; a re-export reads the model again and the
  store re-reads every prefab holding an instance of it (`reload`'s
  dependents), so the variant's instances follow, keeping what it added;
  Apply from one of its instances writes the variant (its root is not a
  model), and Apply on the model's own instance stays refused
  (`WriteError::Model`). The only change in `fanalor-scene` is the name:
  `variant_name` strips `.glb` and `.gltf` (`crate.glb` → `crate
  Variant.prefab.ron`, numbered when taken). Offered as **Create variant**
  on a model's tile and on a model instance's root in the inspector, and
  over the bridge (`prefab_variant` with a model's path, as before). The
  instance it was made from is not relinked to the variant: Unity's
  model-to-variant drag does, but here a click must not change the scene
  — place the variant instead.
- **In context** (`prefab_mode/context.rs`): **Open in context** on a 3D
  instance's inspector (and `prefab_open_in_context`) opens its prefab as
  prefab mode does, and the document it set aside — a `SceneFile` already,
  d132's snapshot — is spawned into a side world (181,
  `SideWorldSource::Loaded`) **without the instance's records**: the
  prefab is drawn in their place. The side world stands at
  **`M_p · W⁻¹`** (`Anchor::placement`): `W` the instance root's world
  matrix, `M_p` the root prefab mode spawned — the record the instance's
  root names (`PrefabPart::record`), which keeps the turn and scale the
  root was saved with, its move zeroed (`prefab::placement::at_origin`).
  So the instance's root lands exactly on the prefab's, and Save writes
  the prefab's root as authored — moving the prefab to the instance
  instead would have written the instance's placement into the file. The
  prefab is opened first and the side world after it, so `M_p` is the
  root as opened; one not found (a file changed since) is taken at the
  identity, and said. (181's decision called the merged placement "the
  instance's world placement"; it is that placement's inverse, times the
  root's own.) The 3D view merges it each frame at half strength
  (`STRENGTH`, the linear half 181 defines); its camera is the scene's
  carried by the same placement (`InContext::camera`: eye and target,
  through `look_at`), so the scene is seen as it was — a move and a turn
  about Y exactly; a roll, which the view's camera has none of, is
  dropped; a distance a scale carries past the view's range is clamped,
  and logged. The 3D view is shown for the level and not remembered as
  the prefab's view. **While playing**, Open in context stops play first,
  as Open does, and finds the instance again by its `SceneId` in the
  scene play restored, so it stands where it was edited, not where play
  moved it; a refusal (no instance, a model's, not 3D) is decided on the
  world as it is and stops nothing. A side world is
  never the app's: nothing of it is picked (181 draws it as `PICK_NONE`),
  outlined, boxed by the marquee, given a gizmo or an icon, ticked, saved
  into the prefab or touched by an undo — by construction, as each of
  those reads the app's world. The prefab bar's **In context** checkbox
  (`prefab_context`) stops merging it and merges it again; the side world
  stays open meanwhile. **Back** drops it and puts the scene back from its
  file, as in isolation; nested levels each keep their own (`Parked`
  holds the level's context, shown again when Back returns to it), and a
  scene replaced while prefab mode was open drops every one
  (`PrefabMode::abandon`). The bridge's `status` counts the open side
  worlds (`side_worlds`, `UiFrame::side_worlds_open`). Refused for an instance with no `Transform3D`
  (merging into a 2D view is 181's Not yet), one scaled flat (no
  inverse), and a model's own instance (a model is not opened; its
  variant is).
- **The look and the lights in context are the prefab's.** The view is
  drawn through the prefab world's active camera's curve and grade (or the
  default) and lit by its lights or the preview sun (181: a merged
  world's own lights do not light), so the scene around a prefab is seen
  as the prefab is — Unity uses the scene's environment. Not yet, below.
- **The bridge** gains what the stage's test drives and an agent needs:
  `prefab_open_in_context { entity }`, `prefab_context { shown }`,
  `prefab_apply { entity }` and `prefab_revert { entity, component? }`
  (the inspector's buttons, one undo entry each; `instance::apply` and
  `revert` now answer their error as well as logging it, a refusal before
  anything is touched too), and
  `view_click_3d { at }` — a click at a share of the 3D view, taken next
  frame as the mouse's. `status` gains `prefab_context` (`null` in
  isolation). A separate `prefab_open_in_context` rather than a flag on
  `prefab_open`: a field added to that variant would break every Rust
  client building one.

**Acceptance**, every number measured:

- `crates/fanalor-editor/src/prefab/variant/tests.rs`, on the courtyard's
  `crate.glb` copied into a scratch project: the variant written as
  `models/crate Variant.prefab.ron` with **0** overrides and one link,
  to the `.glb` (a second one `crate Variant 1.prefab.ron`); opened as
  prefab mode opens it, given a box `Collider3D` on its root and saved,
  an instance placed before has **0 → 1** `Collider3D` (the model's own
  instance 0), its placement (2, 0, −1) kept; the glTF byte for byte
  the same. The `.glb` rewritten with `Box` at (0, 1, 0): the variant is
  among `reload`'s answers, the instance's `Box` at (0, 1, 0) and its
  collider kept. Apply from an instance whose `Box` moved to
  (0, 0.25, 0): the variant's file changes, the other instance's `Box`
  is at (0, 0.25, 0), the instance overrides 0, the variant stores 1
  override (its `Box`'s `Transform3D`) and still names the `.glb`, the
  glTF unchanged.
- `crates/fanalor-editor/src/prefab_mode/context/tests.rs`: an instance
  turned a quarter about Y at (3, 0, −2), its lid a metre up — the root
  lands on the origin within 1e-5, the lid on (0, 1, 0), a metre along
  the instance's −Z on the prefab's −Z; the scene drawn around it holds
  the post alone (3 records, the instance's 2 left out); the carried
  camera's frame is the anchor times the parked one's within 1e-5, its
  distance kept; a non-instance, a flat one and a 2D one refused. A
  prefab saved turned a quarter about Y and scaled twice: its instance's
  root lands on that root, `placement · W = M_p` within 1e-5, the
  placement a move alone; so under a parent turned about X and Z and
  scaled (1.5, 0.5, 3), the lid too; a root the prefab does not hold
  taken at the identity. A context opened in a headless run drops its
  side world when closed; `abandon` over a stack holding one in context,
  and one in context on top, drops both (`drop_side_world` answers
  false for each after). Mutations: the placement not inverted fails
  the first; `W⁻¹` without `M_p` fails the turned and the tilted ones.
- `crates/fanalor-editor/tests/prefab_mode3d.rs` (Xvfb, lavapipe, in
  CI): a yard of an unlit wall `[0.8, 0.6, 0.4]` and an instance of an
  unlit pillar prefab at (1.5, 0.5, 0), seen through no tone curve. In
  the scene the wall is `[231, 203, 170]` (3680 pixels). In context
  the camera is carried to (−1.5, 2.5, 9) looking at (−1.5, 0, 0) within
  1e-4; the wall's middle pixel is **`[169, 149, 124]`**, half its
  colour `[170, 149, 124]` within 4/255 (mutation: merged at full
  strength, `[231, 203, 169]`, fails); the pillar drawn where its
  instance was (0.6228 of the view across against 0.6293: the prefab
  bar's row makes the view shorter). A click on the wall selects
  nothing (the pillar selected before: `[]` after), one on the pillar
  selects it; toggled off the wall's pixel is not half, on again it is.
  An edit saved writes **2** records, none of the yard's. Back: the
  yard's `unsaved_changes`, undo and redo labels, entity count and
  file as before, the wall's components unchanged, the camera at
  (0, 3, 9) looking at (0, 0.5, 0) within 1e-4. Then a variant of the
  crate made over the bridge, an instance of it placed, the variant
  opened in isolation, given a `Collider3D` and saved: the instance 0 →
  1 collider, the camera back within 1e-4, the `.glb`'s bytes the same;
  the `.glb` rewritten with its box a metre up: the instance's `Box` at
  (0, 1, 0) through the editor's watcher, the collider kept; Apply from
  it with its box at 0.25 writes the variant and a second instance's
  box is at (0, 0.25, 0), the `.glb` as exported; Apply on the model's
  own instance refused; a `Transform3D` override on the second instance's
  box reverted: 0 overrides, back at 0.25. `status`'s `side_worlds` is
  one more in context and as before after Back.
- `prefab_mode3d/turned.rs` (Xvfb, the same binary): a post saved turned
  a quarter about Y and scaled (2, 1, ½), with a dynamic body, placed at
  (2, 0.5, 1) — its root's turn and scale kept. Played until it falls,
  then opened in context: play is `Editing`, the camera carried to
  (−2, 2.5, 8) looking at (−2, 0, −1) within 1e-4 (a move alone), and
  the post seen as the scene saw it — its middle from the view's
  centre, its width and its height in view heights within 0.005
  (0.0015 measured; the prefab bar's row changes the view's pixels, not
  its field). The pillar opened over it in isolation: `prefab_context`
  null, `side_worlds` still one more; Back to the post: in context
  again, the carried camera back; Back to the yard: as many side worlds
  as before. Mutations: `W⁻¹` alone, the camera turned (−4, 2.5, −4);
  the instance taken from the playing world, the camera 0.14 m high.
- `fanalor-bridge` `protocol/tests.rs`: the five commands' names on the
  wire, read and written back.

**Where the spec was off.**

- *"Create variant … following re-imports (144)"* needed no new code
  beyond the name: 126's variant and 144's model-as-prefab already
  composed. The stage is UI, the bridge and in context.
- *"placed at the instance's world placement"*: the scene is placed at
  its inverse times the prefab root's own turn and scale, the prefab at
  the origin (above).
- *"a known scene entity's pixel is half its colour"* holds through no
  tone curve, and the view's curve is the prefab's, so the test's prefab
  carries a camera with `tonemap: None`, as 181's test set it on the
  app's camera.

## Not yet

- **In context in the 2D view**: a 2D instance opens in isolation; merging
  into a 2D shot is 181's Not yet.
- **The scene's look and lights in context**: its camera's curve, grade
  and exposure, its sun and sky; the prefab's (or the preview's) are used.
- **The scene following edits made below it**: the side world is a copy
  taken when the prefab opened; other instances of the prefab in it show
  the prefab as it was until Back.
- **Relinking the instance a variant was made from**, Unity's drag of a
  model into a variant: Create variant writes the file only.
- **A nested level in context shows only the document it was opened
  from**: a prefab opened in context from inside another prefab shows
  that prefab around it, not the scene under both.
