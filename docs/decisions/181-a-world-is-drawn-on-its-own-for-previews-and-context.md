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
  `SideWorldSource` names what it is spawned from, the two the spec
  names: a `SceneFile` already read (`Loaded`, what prefab mode set
  aside, or a scene file the caller read) or a prefab or model
  (`Prefab`, through `prefab::spawn` as authored, its nested prefabs
  followed). `UiFrame::open_side_world` answers a `SideWorldId`, never
  handed out twice, or a `SideWorldError` (`Unreadable`, `Spawn`);
  `UiFrame::drop_side_world` drops it. It is a copy taken when it opens:
  a file changed after is not followed (its images and models are, being
  the app's). `SideWorldSource`, `SideWorldError`, `MergedWorld3D` and
  `Merged3D` are `#[non_exhaustive]` (0.6's API policy, stage 173b),
  each with a `compile_fail` doctest: made by their constructors and
  setters, matched with a `_` arm.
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
  the preview sun and sky where it has none, through the default look
  (`Look3D::default()`: AgX at the simple exposure, never adapting, so
  no camera's exposure is read or disturbed). Each side world keeps its
  own draw list and what was said about it (`Framed3D`, swapped into
  `World3D` for the draw): its entities share their indices with the
  app's, so one list would take a broken side entity for the app's —
  or the other way — and never say it, and the lights' warnings say "a
  world drawn alone", not "the editor's 3D view".
  Any other world is 2D (`side_world/flat.rs`): its sprite batch built
  uncut, the view fitted to the batch's bounds with a twentieth's margin
  (`View2D::framing`, new: a `View2D` of a half-height, not held to the
  zoom range a person may use, so a world a thousand units across or a
  hundredth of one fits; a `View2D`, not a `Camera2D` entity: nothing is
  put into the world it draws), its 2D lights and post-processing its
  own, graded as an overlay, so it clears transparent. Its batch and
  tile chunks are its own, as they are keyed by entity and a side
  world's entities collide with the app's; its material bank is its
  own too — the bank's pipelines are keyed by (revision, format) and
  could be shared, but its uniforms are written for the last batch it
  prepared, so sharing the app's would rewrite them mid-frame (Not
  yet). `Headless::side_world_screenshot` reads one back, with
  `Headless::open_side_world` and `drop_side_world`. Both pictures are
  **premultiplied alpha** — the 3D one premultiplied in linear light,
  before the sRGB encoding: a straight-alpha PNG (183's) divides the
  colour by the alpha first.
- **Merged into a 3D shot at a tint, out of the ID pass.**
  `EditorView3D::merged` lists `MergedWorld3D`s — a side world, a
  tint and a placement (`at_strength(id, 0.5)` is half,
  `with_placement` stands it elsewhere) — drawn among the 3D view's
  world. The tint is linear: half strength halves each channel in
  linear light, about 73 % of the brightness once encoded (182's "half
  its colour" is the linear half). The placement is where the whole
  world stands — 182's instance's world placement — applied to each of
  its candidates' model matrices and bounds as they are gathered
  (`WorldTransforms3D::placed`), an entity with no `Transform3D`
  included. In `fanalor-scene`, `DrawList3D::rebuild_merged` gathers
  the view's world and each `Merged3D` (`Merged3D::new(world, key)`,
  `with_tint`, `with_placement`) into one list: culled, sorted, batched
  and shadowed together, each merged candidate's tint multiplied by its
  world's, and `DrawList3D::merged` marking each instance that is not
  the view's own. The view's lights light them; a side world's own
  lights do not (the scene around a prefab is lit as the prefab is). The
  pick draws a merged instance as `PICK_NONE` — nothing, still hiding
  what is behind it — so a click on the scene around a prefab selects
  nothing, as on empty space, and never an entity of the wrong world
  (their indices collide: the test's mutation picked the app's camera).
  The outline skips them. What a broken entity is said to be is kept per
  world, as indices collide: the list's own world's, and each merged
  world's by its key (the `SideWorldId`). A rebuild that merges nothing
  — a render texture's shot or the camera inset, earlier in the same
  frame — keeps the merged worlds' as they were; one that merges some
  lets go of the worlds it no longer merges. So a broken side entity is
  said once, not once a frame.
- **Let go entity by entity when dropped, its models with it.**
  `SideWorlds::drop_world` despawns each entity, and the app then lets
  go of every model neither its world nor an open side world names
  (`World3D::forget_unused_models` now takes the worlds): the same
  sweep a scene change does, and a scene change now keeps a model an
  open side world still names. A drop — from a layout, a headless
  session or the app — is swept before the next draw, never at once:
  183's thumbnails open, draw and drop a prefab after another, and one
  that names the same glTF as the last finds it still loaded. A lost
  device drops each side world's 2D targets, made again on the next
  draw.

**Acceptance** (`crates/fanalor-core/src/app/side_world/tests/`, on
lavapipe; colours compared within 4/255 a channel). Each test was
checked by breaking what it guards — named after it — and seeing it
fail:

- Drawn alone (`alone.rs`): the courtyard's player prefab fills 18.1 %
  of a 128-pixel picture and its character model 17.9 %, each between
  10 % and 60 %, every pixel of the picture's edge transparent, the 8
  corners of its bounds inside the view it was drawn through (framed
  as nothing: the corners fall out; cleared opaque: 100 % drawn); the
  platformer's coin prefab `[255, 214, 66, 255]` at the middle, its
  sheet's frame-0 texel, the corner transparent; a 2D square 1000 units
  across and one 0.01 across each fill 90.8 % (1 / 1.05²), the edge
  transparent (held to the zoom range: neither fits).
- Merged (`merged.rs`), through an unlit material and no tonemap: the
  side cube `[231, 203, 169]` at full strength (`[231, 203, 170]` its
  colour) and `[169, 149, 124]` at half (`[170, 149, 124]` half its
  colour); a pick on it answers no entity, one on the app's cube that
  cube; placed a metre up and a quarter turn about Y, the cube is drawn
  where the placement stands it (`[231, 203, 169]`) and not where it
  stood (`[89, 89, 97]`, placement ignored: the reverse); with the
  app's camera selected — its index the side cube's — 0 outline pixels,
  264 with the app's cube selected (outline not skipping merged: 264
  for the camera too).
- Said once (`warnings.rs`): a side cube whose transform is not finite,
  merged, while a render-texture camera's shot rebuilds the list first
  each frame: said once over 60 frames (keyed by position and cleared
  by every rebuild: 60); the app's broken cube and a side world's at
  the same index, the app's drawn by the view and the side's alone for
  30 frames: said twice, once each (one list: once).
- Never run (`isolation.rs`): a side world holding an emitter, a button
  and a moving body, beside the same three in the app's world, 30
  frames: exactly 30 tick calls, none seeing a side entity; the app's
  emitter exactly 10 particles alive (20 a second for half a second),
  the side's 0; the app's button's face written, the side's untouched;
  the app's body moved, the side's at 0.
- Opened from each source (`sources.rs`): a scene read, the player
  prefab, the character model; a missing prefab answers `Unreadable`
  with its path.
- Let go (`sweep.rs`): 50 side worlds of the player prefab opened,
  drawn and dropped: each loaded `models/character.gltf` and stored
  its meshes, still loaded after the drop and let go by the next draw,
  the mesh store back to its built-in count each round; textures and
  materials no more after the first round; after, 0 side worlds, the
  app's 1 entity, 0 models. Dropped as a UI frame drops it, the model
  stays until the next frame (swept at once: gone) and stays through
  it when a side world opened meanwhile names it. A scene change
  requested by a tick keeps the model an open side world names (side
  worlds left out of the sweep: let go).

**Where the spec was off.**

- *A `Ragdoll3D`* is stage 177a's (round 3), not in the tree; its
  "0 parts spawned" is for 177a to add to the never-run test, which
  says so.
- *The app's stores back to where they were*: the mesh store is, each
  round; textures and a model's materials are never unloaded — a scene
  change keeps them too, keyed by path — so the test holds their counts
  from the first round to the fiftieth instead.
- *"A SceneFile or a prefab"*: kept as the spec names them; a scene file
  by path is read by the caller into `Loaded`.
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
- **One material bank for every 2D side world**: each compiles its own
  pipelines, once, the first time it is drawn alone. Sharing the app's
  needs the bank's uniforms written per prepared batch, not per bank.
- **A framed world seen from its front**: the thumbnail's view looks
  from +Z, as a model's does; a prefab authored facing −Z (the
  engine's forward) is seen from behind. Stage 183 kept +Z, glTF's
  front (*A thumbnail is drawn per kind and kept on disk*); a view per
  asset is its Not yet.
