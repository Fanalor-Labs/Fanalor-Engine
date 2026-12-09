# A lost device stops the drawing and says so; nothing panics (stage 165)

The engine never destroys its GPU device, but something else can: a
driver reset, a GPU taken away, or a browser. Chromium's ANGLE GL path
cannot share a WebGPU canvas's image and destroys the device on its
first present (`docs/api-notes/wgpu.md`, "Headless Chromium"). Until this
stage the engine then panicked on the next frame: `wgpu::util::DeviceExt::
create_buffer_init` maps the buffer at creation and copies into the
mapped range, and on a lost device the browser's `createBuffer` throws
(wgpu's WebGPU backend unwraps it, `backend/webgpu.rs`) and natively the
mapped range is refused (wgpu `expect`s it, `util/device.rs`; checked on
lavapipe: "Failed to get mapped range for buffer created with
mapped_at_creation … Buffer with '' label is invalid"). The strict
headless device of decision 164 would panic too, on the first uncaptured
error the lost device's calls raise.

**What the others do.** None recreates the device by default:

- **Godot** stops and says so. Natively its Vulkan driver prints the
  device's fault info and breadcrumbs and ends with `CRASH_NOW_MSG("Vulkan
  device was lost. …")` (`drivers/vulkan/rendering_device_driver_vulkan.cpp`);
  on the web a lost WebGL context is an `alert('WebGL context lost, please
  reload the page')` (`platform/web/js/libs/library_godot_display.js`).
- **Unreal** stops and says so: its D3D12 RHI handles a removed device in
  `FD3D12DynamicRHI::TerminateOnGPUCrash`, logs what it can (breadcrumbs,
  DRED, Aftermath) and exits with the "GPU crashed or D3D device removed"
  message (Epic's "Dealing with a GPU crash" page; issue reports' call
  stacks).
- **Bevy** records the loss from wgpu's lost callback ("Caught DeviceLost
  error") and turns it into a `RenderError` its `RenderErrorHandler`
  decides on: the default quits the app; `StopRendering` keeps it alive
  and stops drawing; `Recover` rebuilds the renderer
  (`crates/bevy_render/src/error_handler.rs`).

Recreating the device (Bevy's `Recover`) would need every GPU-side store
— textures, meshes, materials, pipelines, targets, particles, the 3D
world's caches — to rebuild itself from its CPU source: several sessions,
and a non-goal of 0.5.1. Quitting (Godot, Unreal, Bevy's default) throws
away a game that could go on — a networked client still talking to its
server, a headless test still stepping. So the engine takes Bevy's
`StopRendering`, said the way Godot says it on the web.

## Decided

- **`GpuContext` records the loss.** Both constructors, the window's and
  the headless one, install the device's lost callback (`context/lost.rs`),
  which stores the reason and the message and sets a flag. `is_lost()`
  reads the flag, `loss()` the `DeviceLoss { reason, message }`, and
  `take_unsaid_loss()` hands the loss to its first caller only, so
  whoever says it says it once. The callback itself says nothing: what a
  player is told is the platform's decision, and `fanalor-render` knows no
  platform.
- **After a loss, uncaptured errors are counted, never said, never a
  panic** — on every device, the strict headless one included
  (`context/errors.rs`). Each call on a lost device can raise one (an
  invalid buffer, a pass over it): the loss is the one thing worth saying.
  wgpu-core already drops the errors it types `DeviceLost`
  (`backend/wgpu_core.rs`, `handle_error_inner`); the ones it types
  `Validation`, which follow from them, are what this silences.
- **One upload helper.** `fanalor_render::upload_buffer` makes the buffer
  unmapped and writes its contents with `Queue::write_buffer`, padded with
  zeros to `COPY_BUFFER_ALIGNMENT` (the buffer's size and the write must
  both be multiples of 4), `COPY_DST` added to its usage; empty contents
  make an empty buffer and write nothing, as before. On a lost device
  WebGPU makes `writeBuffer` a no-op and wgpu-core an error the handler
  counts: no panic on either. It replaces all 16 `create_buffer_init`
  calls; the constructors that made one (`Mesh2D`, `Mesh3D`,
  `SkinnedMesh`, `SurfaceMaterial3D`, `PostPass`, `BloomPass`,
  `AutoExposurePass`, `LineBatch::upload`, `SpriteBatch::upload`,
  `Meshes::upload`, `LayerPass::record`, `LightPass::add`,
  `FrameBuffers::create`) take the queue. The write lands before the next
  submission's commands — where each of those buffers is first read
  (`docs/api-notes/wgpu.md`, "`Queue::write_buffer` ordering"). A
  workspace `clippy.toml` disallows `create_buffer_init`, naming the
  helper, so `clippy -D warnings` refuses a new call.
- **The frame's caller decides** (`fanalor-core`, `app/device_lost.rs`).
  The window's redraw asks `gpu_usable()` before drawing: once the device
  is lost neither draw path runs — no buffers, no passes, no acquire — and
  `update()` still does, so the simulation, the network, the sound and
  the input go on. `Headless::screenshot` answers the new
  `ScreenshotError::DeviceLost` and draws nothing. The first frame or
  screenshot after the loss says it: `log::error!("the GPU device was lost
  (Destroyed): … — nothing more is drawn; the game goes on")`, and on the
  web also the page's `#fanalor-status` line, "the GPU stopped; reload
  the page" (`start::status`, the line a game that cannot start already
  uses). `winit` stays out of `fanalor-render` and `wgpu` out of
  `fanalor-core`: render exposes the state, core says it.
- **`Headless::gpu()`** answers the run's `GpuContext` once a screenshot
  has made it, for a test to reach the device (and its `is_lost`).

## Tests

- `context/lost.rs`: `device().destroy()` then one `poll(Poll)`:
  `is_lost()` true, the reason `Destroyed`, `take_unsaid_loss()` answered
  once and then `None` (lavapipe, Mesa 25.2.8: ran).
- `context/errors.rs`: on a strict tally after a loss, 100 errors: 0
  panics, 100 counted, 0 said.
- `upload.rs`: 5 bytes land as 8 (`[1, 2, 3, 4, 5, 0, 0, 0]`), the usage
  carries `COPY_DST`, empty contents make a 0-byte buffer, 0 errors.
- `fanalor-scene/tests/device_lost.rs`: a strict headless `Renderer`, its
  device destroyed and polled, then 100 frames of a `SpriteBatch` rebuilt
  and uploaded (fresh and into kept buffers), a cube `Mesh3D`, a
  `LineBatch` and a lit, shadowed `render_scene`: 0 panics (800 errors
  counted). With the error tally's loss check taken out it panics in all
  100.
- `fanalor-core/tests/device_lost.rs`: a `Headless` run of
  `scenes/mixed3d.ron` draws one frame, loses its device, then: the next
  screenshot is `Err(DeviceLost)`, `step(60)` runs 60 frames, the one
  after is `Err(DeviceLost)` again, and the captured log
  (`logging::init_captured`) has exactly 1 error line saying the loss,
  with `Destroyed` in it.
- `crates/fanalor-player/web/test/device-lost.mjs`: the platformer on
  WebGPU (SwiftShader through Vulkan) — its HUD is a sprite batch uploaded
  fresh each frame, the upload that panicked on the live page; an init
  script keeps every `GPUDevice` the page asks for, and after the first
  frame the test destroys them. 5 s later: 0 "panicked" console lines,
  the status line shown and saying "the GPU stopped; reload the page",
  the loss said exactly once. Ran in the container (Chromium 1243):
  passes; the same test on the tree before the stage fails on the status
  line, which said nothing, and logs no panic either — destroyed on
  Vulkan, Chromium still hands out a mapped buffer, so the panic itself
  is ANGLE GL's alone and the unit tests above are what pin it. WebGL2
  has no device to destroy and is not run. CI's web job runs it after
  `play.mjs`, on that test's build.
- `batch/upload/100k` compared with a baseline taken before the change
  (`cargo xtask bench --compare`, 20 % limit): 1.130 ms ± 10.6 % before,
  0.499 ms ± 0.8 % after, "no regressions". The suite writes kept buffers
  (`MeshBuffers`), which this stage does not touch: the difference is
  the container's load (the baseline ran beside a build), not the
  change.

**Not yet**:
- Recreating the device after a loss, Bevy's `Recover`: every GPU store
  would need a rebuild path (0.5.1's non-goal).
- A loss after `destroy` but before the next poll: wgpu-core calls the
  lost callback from the poll that finds the queue empty, so errors in
  between are not yet known to be the loss's and are said (and panic on
  the strict headless device). A driver's own loss calls the callback at
  once (`Device::lose`), so only an explicit `destroy` has the gap.
- A lost WebGL2 context (`webglcontextlost`): wgpu's GL backend has no
  lost callback for it; the stage covers WebGPU, where Chromium's loss
  happens.
- The editor says the loss in its log only; a banner in its UI would need
  the UI to draw, which a lost device cannot.
