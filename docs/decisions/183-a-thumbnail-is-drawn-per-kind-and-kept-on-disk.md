# A thumbnail is drawn per kind and kept on disk (stage 183)

The asset browser showed textures and atlases by their own GPU texture
(d040), models drawn offscreen two a frame (`model_previews.rs`) and
surface materials on a sphere; scenes, prefabs, skies, sounds, fonts and
sprite materials were badges. Nothing was kept: every launch drew every
model and material on screen again, and a thumbnail had no way to know a
file it was drawn from had changed but by the model's own list.

**What the others do.** Godot's `EditorResourcePreview` runs a
generator per kind — scenes through a preview world, meshes, materials,
textures, audio waveforms, fonts — on a thread, and keeps each preview
in its editor cache folder under a hash of the path, checked against the
file's modification time. Unity's `AssetPreview` renders prefabs and
keeps previews in its `Library` folder. Unreal draws a thumbnail and
stores it inside the asset's own package, writing into the user's file.
Bevy has no editor.

**Chosen: Godot's shape.** A generator per kind, a cache in
`.fanalor/thumbnails/` — git-ignored with `editor-state.ron` (stage 145),
never in the user's files — and a key that names everything a picture
was drawn from, not a modification time: a file copied in from
elsewhere, a branch checked out, an image a nested prefab's model names
all change what is drawn without touching the asset's own file.

- **A generator per kind** (`app/draw/thumbnails.rs`, `Kind::of`), 128
  pixels a side, sRGB, straight alpha:
  - a **scene, prefab or model** through stage 181's side world
    (`SideWorldSource::Prefab`), drawn alone, framed whole, read back
    and its alpha divided out (`world.rs`);
  - a **material**: a surface material on the built-in sphere, a sprite
    material on a sprite, each a world of one entity drawn the same way
    — the material inspector's live preview (stage 137) stays live;
  - a **sky** (`sky.rs`): its panorama averaged down to 128 × 64, exposed
    so its log-average luminance is middle grey (0.18) — a sky a
    thousand times brighter reads the same — tone-mapped by AgX and
    letterboxed, transparent above and below;
  - a **sound** (`waveform.rs`): the file (or the one a `*.clip.ron`
    names) decoded whole on the CPU, each of the 128 columns a bar from
    the middle to its span's loudest sample, a full-scale peak 60 rows
    each way, its ends covered by the fraction they reach;
  - a **font** (`face.rs`): "Aa" rasterised in the face by `fontdue`,
    fitted to 112 pixels, light on the browser's card colour.
  - Textures and atlases keep d040's thumbnail (their loaded texture);
    animations, animators and settings files keep their badge.
- **One drawn a frame**, of every kind (the models' two a frame is
  gone): the first on-screen tile whose picture is neither shown nor on
  disk. A tile asks (`UiFrame::asset_thumbnail`) only while it is on
  screen (`ui.is_rect_visible`), so a long folder scrolled past draws
  nothing; a picture unasked for 120 frames lets its texture go, its file
  stays. Until its picture arrives a tile shows its badge.
- **The key** (`key.rs`) is FNV-1a 64 — stable across runs and builds,
  which std's hasher is not — over a format version, the size, the
  path, and each file the walk lists: its path, whether it is there, and
  its bytes. At most 32 MiB of files are hashed a frame past the first
  thumbnail keyed, so opening a folder of large models spreads its
  hashing.
- **The walk** (`walk.rs`) lists the asset and every file it reads, to
  the end: every string in a RON asset — a scene, prefab, material,
  atlas or clip's settings — that is an asset path with an extension
  and either there or of a kind the engine loads (`EntryKind::of_file`),
  a model's part (`crate.glb#Mesh0/Primitive0`) cut to its file; a glTF
  model's buffers and images by URI (`fanalor_gltf::files`, through
  `fanalor_assets::read_model_files`, relative to the model). A string,
  not a field list, because the registry knows a component's fields only
  as serde data: a new component with an asset field is followed without
  joining a list. A file the walk lists that is missing is hashed as
  missing, so its arrival changes the key. A hot-reloaded file
  (`file_changed`) sends every thumbnail whose walk holds it back to be
  keyed: a changed key is a picture not on disk, drawn again.
- **The cache** (`cache.rs`): one `<key as 16 hex digits>.png` a
  picture. Every thumbnail asked for is keyed and its file read in the
  update before the first draw, so a folder seen before is shown whole
  the first frame it is asked for. A file that does not decode as a
  128-pixel PNG is said once, by path, removed and drawn again. Written
  to a `.png.tmp` and renamed, so a crash leaves no half picture under a
  key. Past 64 MiB the least recently shown go — a read or a write sets
  the file's modification time, so the order survives a restart with no
  index file to fall out of step — until it is under. A folder that will
  not write is said once a session; the thumbnails still show.
- **Recovery.** A lost device (d158) lets every picture's texture go and
  frees its UI id; each is read back from disk the next frame asked. The
  texture thumbnails' ids are pointed again **after** the models'
  images are provided again — before, a model image's id showed the
  checker it was mid-rebuild — the order d158's Not yet asked a test
  for.
- **Seen from +Z.** Stage 181 left the framed view's side to 183: a
  side world is seen from +Z, glTF's front (*the front of an asset faces
  +Z*), so a model and every prefab made of one is seen from the face
  it was modelled with. A prefab authored facing the engine's −Z
  forward is seen from behind (Not yet: a view per asset).
- **The API.** `UiFrame::asset_thumbnail(path) -> Option<TextureId>`
  and `UiFrame::thumbnail_stats() -> ThumbnailStats` (`#[non_exhaustive]`,
  its fields read only, a `compile_fail` doctest: 0.6's API policy, stage
  173b). `UiFrame::model_preview` is gone with `ModelPreviews` (breaking).
  `Headless::thumbnails(paths)` asks and updates as a frame does, with no
  UI, answering the counts — the benchmark's way in, and a tool's.
  `THUMBNAIL_CACHE_DIR` names the folder. The editor bridge's
  `thumbnails` answers the counts (docs/MCP.md).

**Acceptance** (`crates/fanalor-core/src/app/draw/thumbnails/tests/`
and `cache/tests.rs`, on lavapipe; `crates/fanalor-editor/tests/thumbnails.rs`
under Xvfb, a line in `ci.yml`). Each was checked by breaking what it
guards and seeing it fail:

- A folder of 20 prefabs (`folder.rs`): 20 drawn, at most 1 a frame,
  all shown in frames 0–19 (20 frames, under 25); a new session on the
  same project: 0 drawn, 20 read, all 20 in its first frame (frame 0); a
  third with one kept file corrupted: 19 read and 1 drawn, in its first
  frame too, the corrupt file said once. Two draws a frame: most drawn
  in a frame 2, the test fails.
- The walk (`walked.rs`): a prefab nesting a prefab that instances a
  glTF model naming `../textures/brick.png` lists exactly those four
  files; the inner prefab three, the model two. The image changed and
  hot-reloaded redraws exactly 3 (outer, inner, model) and not a sprite
  prefab beside them; 0 read (a new key is on no file). The model's
  files left out of the walk: 0 redrawn.
- A 1 s, 440 Hz sine at amplitude 0.5, 48 kHz (`pictures.rs`): every
  one of the 128 columns' peak, read from the decoded sound and from
  the drawn picture's coverage, is 0.5 ± 0.02.
- A sky: a uniform panorama at 0.05 and at 500 draw the same picture
  within 2/255, the middle mid-grey, the rows above and below clear. A
  font: between 2 % and 50 % of the picture inked, the corner the card;
  a file that is not a font is said, not drawn.
- The cache (`cache/tests.rs`): a picture reads back as written; a
  garbage file and a 2 × 2 PNG each said once (2 warnings, each naming
  the file), removed, missing after; ten 8 MiB files a minute apart and
  a new one written: the two oldest go, 64 MiB or less kept.
- A rebuild (`recovered.rs`): every picture's UI id freed, then read
  back from disk — 1 drawn, 1 read in all.
- d158's order (`headless/recovery_tests.rs`,
  `a_rebuild_points_the_ui_at_a_models_image_not_its_checker`): after a
  rebuild of the GPU stores with a UI, `models/pair.gltf#Image0`'s id
  shows the image provided again, and every id its texture as it now
  is. Repointed before the models' images: it shows the checker, the
  test fails.
- The editor (`thumbnails.rs`): 8 prefabs searched for (`t:prefab`), 8
  drawn, 1 a frame at most, 8 PNGs in the project's
  `.fanalor/thumbnails/`; the editor started again: 0 drawn, 8 read,
  all in the first frame they were asked for.
- Benchmark `thumbnails/1000-shown`: a frame of 1000 tiles on screen,
  every picture made — the asks and the update's pass over them.

**Where the spec was off.**

- *"Through the registry's asset fields and `format/refs.rs`"*: the
  registry has no asset fields — a component's data is serde's — and
  `format/refs.rs` is about references between entities. Every string
  naming a file is followed instead (above).
- *"As `model_previews` already lists them"*: it listed a model's files
  from the parse; the list is now `fanalor_gltf::files`, read from the
  JSON alone, as the outline is.
- *The editor test's 20 prefabs*: the browser's panel at the editor's
  first size shows 11 tiles, and a tile off screen is never asked for,
  so the editor test holds 8; the 20 are the core test's.
- *A surface material's tile* was the live preview at the tile's size;
  it is now its thumbnail, kept on disk with the rest. The inspector's
  preview stays live.

## Not yet

- **The readback waits**: a drawn thumbnail is read back from the GPU
  in the frame it is drawn (`read_rgba8`), one 128² stall a frame while a
  folder fills. A readback a frame later is the picking pass's shape.
- **A sound decoded whole** for its waveform, on the frame its tile is
  drawn: a long piece of music is a hitch once, then kept.
- **A scene drawn whole**: a large level spawned into a side world is a
  hitch the frame its thumbnail is drawn.
- **Stale pictures** — of keys no thumbnail has any more — stay on disk
  until the 64 MiB limit takes them, oldest first.
- **The walk's false friends**: a string that happens to name a file
  there (a line of dialogue saying `door.png`) joins the key — a
  needless redraw, never a missed one. A shader's own includes are not
  followed.
- **Keys hashed again each session**: every file a thumbnail reads is
  read once a session to key it (32 MiB a frame).
- **A view per asset**, and 2D parts of a 3D prefab, which a side world
  drawn alone leaves out (181's Not yet).
- **A sky's exposure** is its own average, not the environment's
  intensity a scene gives it.
