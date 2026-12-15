# A world is drawn on its own, for previews and context (stage 181)

The editor and the player drew one `World`, the app's. Two 0.6 stages
need a second: 182's in-context prefab mode draws the scene, set aside
by prefab mode (`prefab_mode/swap.rs`), around the prefab being edited;
183's asset thumbnails draw a prefab or a scene whole — its sprites,
texts, skins and lights gathered as a scene's are, which a model's
thumbnail (`model_previews.rs`) never needed. This stage builds the one
capability both use, and nothing of either.

Godot draws an editor preview from a scene instanced into a world of its
own (`EditorResourcePreview`, a `SubViewport` with its own `World3D`);
Unity's in-context prefab mode draws the stage behind the prefab through
the scene's own renderers, greyed, and never lets a click land on them.
Both fit our layering: a `World` is a value (`fanalor-ecs`), every draw
path already takes the world it draws as an argument, and the stores —
textures, atlases, fonts, materials, meshes, models — are keyed by
asset path, not by world, so a second world resolved through them
shares every image and mesh with the first.

- **A side world is a `World` beside the app's** (`app/side_world.rs`).
  `SideWorldSource` names what it is spawned from: a `SceneFile` already
  read (`Loaded`, what prefab mode set aside), a prefab or model
  (`Prefab`, through `prefab::spawn` as authored, its nested prefabs
  followed) or a scene file (`Scene`, read as a level is, its instances
  brought in step). `UiFrame::open_side_world` answers a `SideWorldId`,
  never handed out twice, or a `SideWorldError` (`Unreadable`, `Spawn`);
  `UiFrame::drop_side_world` drops it. It is a copy taken when it opens:
  a file changed after is not followed (its images and models are, being
  the app's).
- **Resolved through the app's stores, never run.** Before a frame
  draws (`resolve_side_worlds`, once a device exists) each new entity's
  handles are resolved as a scene's are — textures, slicings and faces
  (never its sounds: a side world is never heard), sprite and surface
  materials, models, 3D sprites, text icons. Nothing else
  reads it: the tick, the fixed steps, both physics, particles, the
  animator, the UI controls, audio, replication and prefab sync each
  take the app's world, so a side world is never ticked, stepped, heard
  or replicated by construction, not by a flag each system checks.
- **Drawn alone, framed by its bounds, by its dimension.**
  `App::draw_side_world` (`side_world/alone.rs`) draws one into a
  target, transparent around it, its HUD over it at one pixel a point.
  A world with any `MeshInstance3D` or `Sprite3D` is a 3D shot
  (`World3D::draw_framed`, `world3d/framed.rs`): its draw list is
  gathered once for the bounds of everything it draws, seen or not
  (`DrawList3D::gathered_bounds`), then drawn through the model
  thumbnail's view (`framing`), which now holds the bounds' sphere at
  any aspect — the narrower of the two angles — lit by its own lights,
  the preview sun and sky where it has none, through AgX, adapting as an
  eye of its own (`FRAMED_EYE`) so no camera's exposure is disturbed.
  Any other world is 2D (`side_world/flat.rs`): its sprite batch built
  uncut, the view fitted to the batch's bounds with a twentieth's margin
  (a `View2D`, not a `Camera2D` entity: nothing is put into the world it
  draws), its 2D lights and post-processing its own, graded as an
  overlay, so it clears transparent. Its batch, tile chunks and
  material bank are its own — they are keyed by entity, and a side
  world's entities collide with the app's. `Headless::side_world_screenshot`
  reads one back, with `Headless::open_side_world` and
  `drop_side_world`.
- **Merged into a 3D shot at a tint, out of the ID pass.**
  `EditorView3D::merged` lists `MergedWorld3D`s — a side world and a
  linear tint (`at_strength(id, 0.5)` is half) — drawn among the 3D
  view's world. In `fanalor-scene`, `DrawList3D::rebuild_merged` gathers
  the view's world and each `Merged3D` into one list: culled, sorted,
  batched and shadowed together, each merged candidate's tint multiplied
  by its world's, and `DrawList3D::merged` marking each instance that is
  not the view's own. The view's lights light them; a side world's own
  lights do not (the scene around a prefab is lit as the prefab is). The
  pick draws a merged instance as `PICK_NONE` — nothing, still hiding
  what is behind it — so a click on the scene around a prefab selects
  nothing, as on empty space, and never an entity of the wrong world
  (their indices collide: the test's mutation picked the app's camera).
  The outline skips them. What a broken entity is said to be is kept per
  world, as indices collide.
- **Let go entity by entity when dropped, its models with it.**
  `SideWorlds::drop_world` despawns each entity, and the app then lets
  go of every model neither its world nor an open side world names
  (`World3D::forget_unused_models` now takes the worlds): the same
  sweep a scene change does, and a scene change now keeps a model an
  open side world still names. A drop from a layout is swept at the
  top of the next draw. A lost device drops each side world's 2D
  targets, made again on the next draw.

**Acceptance** (`crates/fanalor-core/src/app/side_world/tests.rs`, on
lavapipe):

- The courtyard's player prefab drawn alone: 18.1 % of a 128-pixel
  picture drawn, its bounds' 8 corners inside the framed view; the
  platformer's coin prefab: `[255, 214, 66, 255]` at the middle, its
  sheet's frame-0 texel exactly, the corner transparent.
- Merged into a shot of the app's world through an unlit material and
  no tonemap: the side cube `[231, 203, 169]` at full strength
  (`[231, 203, 170]` its colour) and `[169, 149, 124]` at half
  (`[170, 149, 124]` half its colour); a pick on it answers no entity,
  one on the app's cube answers that cube.
- A side world holding a game tick's subject, an emitter, a button and
  a moving body, beside the same three in the app's world, 30 frames:
  30 tick calls, none seeing a side entity; the app's emitter 10
  particles alive, the side's 0; the app's button's face written, the
  side's untouched; the app's body moved, the side's at 0.
- 50 side worlds of the player prefab opened, drawn and dropped: each
  loaded `models/character.gltf`; after, 0 side worlds, the app's 1
  entity, 0 models loaded, and no texture more than after the first.

**Where the spec was off.**

- *A `Ragdoll3D`* is stage 177a's (round 3), not in the tree; its
  "0 parts spawned" is for 177a to add to the never-run test, which
  says so.
- *The app's stores back to where they were*: textures are never
  unloaded — a scene change keeps them too — so the test holds the
  texture count from the first round to the fiftieth instead.
- *"The ID pass reads 0 side entities"* is kept by drawing them as
  nothing rather than leaving them out: left out, a click on the scene
  around a prefab would select whatever is behind it.

## Not yet

- **2D in a 3D side world, drawn alone**: its HUD is, but its 2D
  sprites and a `Camera2D` of its own are not; a world is drawn alone by
  one dimension.
- **A side world's skinned 2D sprites and GPU emitters** are not drawn
  alone (neither is ever stepped); CPU emitters draw what they hold —
  nothing, as they are never stepped.
- **A side world following its file**: a prefab edited after its side
  world opened is not re-spawned; 182 and 183 reopen it.
- **A merged world's own lights**, and merging into a 2D shot or a
  camera's shot: only the editor's 3D view merges.
- **Textures only a side world named** stay loaded after it is
  dropped, as a scene change keeps them.
- **A framed world seen from its front**: the thumbnail's view looks
  from +Z, as a model's does; a prefab authored facing −Z (the
  engine's forward) is seen from behind — 183 decides.
