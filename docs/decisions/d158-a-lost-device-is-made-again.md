# A lost device is made again, and every store with it

Stage 165 made a lost GPU device stop the drawing and say so, the game
going on undrawn; its first **Not yet** was making the device again,
Bevy's `Recover`, because "every GPU store would need a rebuild path".
This decision (0.5.3, no stage) is that path: after a loss the player,
the web player where WebGPU reports one, the editor and a headless run
make the adapter, device and surface again, rebuild every GPU store from
what they kept on the CPU, and draw again — a frame, or a few, of
nothing, not a dead window.

**What the others do.**

- **Bevy**'s `RenderErrorHandler::Recover(RenderCreation)` runs renderer
  creation again (`insert_future_resources`), sets
  `RenderState::Reinitializing`, and on a later frame unpacks the new
  device into both worlds and runs `RenderStartup` again
  (`crates/bevy_render/src/error_handler.rs`). Its default handler still
  quits; `Recover` is opt-in. Recovery there *is* startup again.
- **Godot** and **Unreal** do not recover (stage 165: `CRASH_NOW_MSG`,
  `TerminateOnGPUCrash`; on the web Godot asks for a reload).
- **Unity** on the APIs that lose devices (D3D9, GL ES) resets its
  graphics device and recreates its objects itself; a render texture's
  contents are lost (`RenderTexture.IsCreated()` turns false) and the
  game draws it again — what it kept on the CPU comes back, what lived
  only on the GPU does not.
- **three.js** on `webglcontextrestored` initialises its state again and
  uploads every texture again from the image it kept.

The common shape: the GPU side is a cache of the CPU side, made again
from it. Here every store already keeps its CPU source or can read it
again — textures from their files, meshes their triangles, models their
files, fonts their atlas image — so Bevy's shape fits, and the rebuild
is startup's.

**wgpu 30** (vendored source): a device lost stays lost; `destroy()`
and a driver's loss reach `set_device_lost_callback` (stage 165); a new
`Adapter::request_device` is the only way back. `wgpu::Device` is
`Eq`/`Hash` (`impl_eq_ord_hash_proxy!(Device => .inner)`), which a store
could compare against; nothing here needs to, since one owner rebuilds
everything.

## Decided

- **Recovery is startup again, keeping the CPU side, in one place**
  (`fanalor-core`, `app/recovery.rs`): the `App` owns every GPU store,
  so it rebuilds them all — no per-store generation counter to forget.
  The frame that notices the loss (`App::gpu_usable`) says it, runs the
  app's hook (`with_every_device_loss` on every loss; the older
  `with_device_lost` on the first only), and starts a try: the lost renderer lets go
  of the window's surface (`Renderer::release_surface`: one surface per
  window at a time), then a new renderer is built exactly as at startup
  — a new instance, adapter, device and surface — natively at once
  (`Renderer::try_new`, blocking), on the web in a future handed back
  through `user_event` (`try_new_async`, the startup's path), headless at
  once (`Renderer::headless`). That frame draws nothing; the next draws.
  The 2D camera, clear colour and vsync carry over — not the 2D
  lighting, which the frame gathers from the world again and whose
  cookies are bind groups of the lost device. Natively the frame waited
  for the device and the stores, as startup's did, so the clock skips
  that wait (`Clock::skip_stall`): the next step is not a 0.25 s jump.
- **The new device is polled before anything is built on it**, so a
  device lost already (destroyed mid-recovery) is recorded by the loss
  callback rather than met by the builds: such a replacement is a
  failed try, and the lost renderer stays in place.
- **Every store, rebuilt from its CPU side under its handles**
  (`app/recovery/stores.rs`). Handles stay because the world, the scene
  files and a game's own fields hold them:
  - `Renderer`: everything it owns (pipelines, camera and viewport
    bindings, post, bloom, 2D lights, normals, layers, graph pool, GPU
    timer, particle and skin pipelines, the 3D pass, HDR and shadow
    targets, sky light, exposure, picks, composite) is made by its
    constructor.
  - `Textures::recreate(device, queue, layout, jobs)`: files decoded
    again across the jobs, render textures from their file, generated
    textures (the glyph atlas) from the copy of their pixels kept since
    `insert_generated`/`replace` (a few megabytes for an atlas), the
    placeholder as itself; bind groups against the new texture layout.
    A file gone, and a model's image (it has no file of its own), hold
    the checker, marked broken, until they are back.
  - The models: only their images (`Models::images_lost`, then
    `install_images`, the path a model loaded without a device takes):
    each file is read again and its images provided under their handles.
    Its meshes and materials are not touched, so no mesh revision moves,
    no mesh collider is rebuilt and nothing is logged as reloaded; a file
    whose image count changed on disk meanwhile is read whole, and says
    so. Keeping every decoded model image on the CPU instead would
    double their memory for an event that may never come.
  - `Meshes::forget_gpu`: triangles and revisions kept, uploaded again
    next frame.
  - Made again on first use, as at startup: material pipelines
    (`MaterialBank`), the cameras' targets, GPU particle rings, skinned
    meshes, the batch's kept buffers, the 3D surfaces, skies' maps,
    material and model previews, picks and the camera inset.
  - The UI: `EguiBackend::recreate` makes the pipeline again and uploads
    egui's own textures (the font atlas) from a CPU copy the backend
    now keeps, patches applied — egui sends a texture whole once and
    then only changes. egui's memory (panels, scroll, focus) is not
    touched. The ids `register_view` gave stay reserved; core points
    each again (the viewport, every thumbnail — after the models'
    images, so a model image's thumbnail is its picture, not the
    checker), so panels holding one need not ask again.
  - The editor holds no GPU object of its own (its egui ids come from
    core), so it needs nothing: its UI, its Console — which shows the
    loss and the recovery lines — and its MCP bridge, polled from the UI
    frame, come back with the device. Its recovery file
    (`<scene>.recovered.ron`) is written on **every** loss
    (`App::with_every_device_loss`), the safety net for a device left
    lost: the loss that leaves it lost may follow recoveries and edits,
    and the close then goes ahead without "save changes?". Once, on the
    first loss, it would hold a stale scene.
- **When to try, and when to stop** (`app/recovery/attempts.rs`, pure):
  each loss gets 5 tries — at once, then after 1, 2, 4 and 8 s, 15 s in
  all. A Windows driver reset (TDR) takes the 2 s timeout and then the
  driver's own restart, which can be seconds more; 3 tries within 3 s
  would give up on a GPU about to come back, and Unity and Bevy both
  wait for the driver rather than count it out. Every loss gets its
  tries afresh — a recovery that took its last try does not leave the
  next loss with none. The guard against a device lost every time it is
  used is separate: a loss within 10 s of a recovery is a *quick* one,
  starts further along the waits (1 s after the first, 2 s after the
  second), and the third in a row leaves the device lost. Either way the
  device is then left lost — stage 165's behaviour, said once ("gave up
  making the GPU device again after 5 tries", or "after 4 losses in a
  row, each within 10 s of the device being made again", "— nothing
  more is drawn; the game goes on"; on the web the status line's "the
  GPU stopped; reload the page"). Chromium's ANGLE GL path destroys
  every WebGPU device on its first present (`docs/api-notes/wgpu.md`):
  without the guard the page would rebuild every store every few
  seconds for ever.
- **Said once each, in the log**: the loss as an error ("the GPU device
  was lost (Destroyed): … — making it again; the game goes on"), the
  recovery as info ("the GPU device was made again on <adapter>;
  drawing again"), a failed try as a warning with its wait. On the web
  the status line says "the GPU stopped; restarting it" during a try
  and is cleared once the new device is in place.
- **All additive** (0.5.3 is a patch): `GpuInitError`,
  `GpuContext::try_new`/`try_new_async`/`release_surface`,
  `Renderer::try_new`/`try_new_async`/`release_surface`,
  `EguiBackend::recreate`, `EguiLayer::recreate`, `Textures::recreate`,
  `Meshes::forget_gpu`, `Models::images_lost`,
  `App::with_every_device_loss`, `Clock::skip_stall`. `GpuInitError` is
  `#[non_exhaustive]` from its first release, so a new way to fail is not
  a break later. `with_device_lost` keeps its `FnOnce` and its first-loss
  meaning. The panicking constructors keep their words.
  `ScreenshotError::DeviceLost` keeps its meaning — nothing was drawn —
  and is now followed by drawn screenshots.

## What is lost on the way

What lived only on the lost device: a GPU emitter's particles start
over, an auto exposure adapts again from its start, a pick in flight
from the editor's 3D view is not answered (the next click is), and a
render texture is blank until its camera draws it again (the next
frame).

## Tests

Each skips without a GPU adapter unless `FANALOR_REQUIRE_GPU=1`, under
which none is a failure (CI's lavapipe step).

- `fanalor-core/tests/device_lost.rs` (stage 165's, extended): on the
  strict headless device, `platformer.ron`, `lights.ron` (normal maps,
  cookies), `models3d.ron` (a glTF's images) and `sky3d.ron` each draw a
  64×64 frame, lose the device (`destroy` + poll); the next screenshot
  is `Err(DeviceLost)`, the one after it the same frame, **0 pixels
  differing**, on a live device; the loss logged once as an error with
  `Destroyed`, the recovery once as info. `mixed3d.ron` then loses its
  device four times: drawn again at once (60 frames stepped meanwhile),
  after ≥ 1 s (the first quick loss), after 2 s (the second), each frame
  identical; the fourth loss, the third quick one, leaves it lost (3 screenshots `Err(DeviceLost)`, 10 more
  frames stepped), 4 losses, 3 recoveries and 1 "gave up" in the log.
  Taking out `Textures::recreate`, or `World3D::recreate`, panics the
  test inside wgpu-core (a resource of another device).
- `fanalor-core/tests/device_lost_stores.rs`, the stores no sample scene
  reaches: `materials.ron` (a hit flash and an outline: the material
  pipelines), a GPU particle emitter (its rings) and a skinned sprite
  (its buffers) each lose the device and draw the healthy frame again,
  0 pixels differing — the emitter's after ten frames of emitting again,
  as before the loss. Taking out the `MaterialBank`, GPU ring or skinned
  mesh reset panics exactly its test inside wgpu-core.
- `fanalor-core/src/app/headless/recovery_tests.rs`: a replacement
  device destroyed before it is installed is refused without a panic,
  the lost renderer stays, the failed try is said once, and the next
  try draws the healthy frame again (0 pixels differing). A hook
  installed with `with_every_device_loss` runs on both of two losses,
  each with the world as it stood (an entity spawned between them is
  seen by the second). Across a recovery of `models3d.ron` every mesh
  revision is unchanged and the frame is the same; with the models
  imported whole again, as at first, the revisions move (1, 2 → 3, 4).
- `fanalor-editor/src/recovery.rs`: the editor's every-loss hook writes
  the scene after each loss — one sprite after the first, two after an
  edit and a second loss — and says, without a panic, that it could not
  while the UI holds the editor.
- `app/recovery/attempts.rs`: on a set clock, tries at 0, 1, 2, 4 and
  8 s, then none; a recovery on the fifth try, then a loss 9 s later,
  gets all 5 tries again (waits 1, 2, 4, 8, 16 s); a loss 1 s after
  each of 3 recoveries gives up, its tries waiting 0, 1, 2 s; a loss
  11 s after each recovery recovers every time (10 runs).
  `time.rs`: a skipped stall is left out of the next delta, not out of
  the elapsed time.
- `fanalor-render/tests/egui_recreate.rs`: a texture patched after its
  whole upload draws the same 1024 pixels after `recreate` on a second
  device (the first destroyed); a registered id draws nothing until
  pointed again, then 1024 blue pixels, and a new id never reuses it.
  `egui_backend/mirror.rs`: a patch lands at row 2, columns 1–2 of a
  4×4 copy; a freed texture is forgotten.
- `fanalor-assets/tests/recreate.rs`: a file, a missing file, a file
  deleted after loading, a replaced generated texture, a model's image
  and a render texture come back under the same handles, sizes (4×4,
  2×3, 16×8) and broken flags, 3 of them the checker; providing the
  model's image again swaps it in. Each is then drawn on the second
  device through the bind group the store holds: hero.png red, the
  glyphs green, the three checkers neither red nor blue, the model's
  image blue once provided. A recreate that skips a file's swap fails
  it. `meshes/tests.rs`: built-in meshes
  forgotten (every one was on the GPU) and uploaded on a second device.
- `crates/fanalor-player/web/test/device-lost.mjs`: updated to expect
  the recovery (the loss said once, the recovery once, the status line
  hidden again, the level's crates on screen again). **Not run here**:
  the container had no Chromium.

The thumbnails pointed again after the models' images (not before,
which left a model image's thumbnail the checker) were pinned by no test
until stage 183: `a_rebuild_points_the_ui_at_a_models_image_not_its_checker`
(`app/headless/recovery_tests.rs`) rebuilds the stores with a UI that
records what it is handed, and fails with the order reversed.

**Not yet**:
- A loss *during* the store rebuild, after the replacement's first
  poll: a destroyed device's errors before the next poll are not yet
  known to be the loss's (stage 165's gap) and panic on the strict
  headless device; the window's device says them and the next frame's
  poll notices the loss. Only a loss before the install is pinned.
- A lost WebGL2 context (`webglcontextlost`): still no callback in
  wgpu's GL backend (stage 165).
- The windowed paths (a new instance and surface on the same window,
  the egui layer made again) are checked by hand only, not by a test:
  no test drives the winit loop. By hand, under Xvfb on llvmpipe, with
  a throwaway patch destroying the device at set frames: the player on
  `mixed3d.ron` and the editor each made the device again twice and
  drew on; the editor's 1280×800 screen after each recovery matched
  its screen before the first loss with 0 pixels differing, and its
  Console, opened afterwards, held the loss. That check found the
  editor's scene view squashed to the window's shape after a recovery,
  fixed in `recovery/stores.rs`. A test would have caught it.
- Keeping a pick in flight, a GPU emitter's particles or a render
  texture's last picture across a loss.
