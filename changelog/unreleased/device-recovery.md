### Added
- **`GpuContext::try_new`/`try_new_async` and `Renderer::try_new`/
  `try_new_async`** answer a `GpuInitError` (surface, adapter, device,
  unsupported) where `new` panics; **`release_surface`** on both lets a
  lost renderer give the window's surface up. **`EguiBackend::recreate`**
  and **`EguiLayer::recreate`** make the UI backend again on a new
  device, egui's own textures re-sent from a CPU copy;
  **`Textures::recreate`** makes every texture again under its handle;
  **`Meshes::forget_gpu`** drops the meshes' GPU buffers, keeping their
  triangles and revisions; **`Models::images_lost`** has every loaded
  model's images uploaded again by `install_images`, its meshes left as
  they are. **`App::with_every_device_loss(hook)`** runs a hook on every
  loss of the device, not only the first as `with_device_lost` does;
  **`Clock::skip_stall`** leaves a stall out of the next frame's delta.
  `GpuInitError` is `#[non_exhaustive]` (decision d158).

### Fixed
- **A lost GPU device is made again, and the game draws on.** Until now
  a lost device (a driver reset, a browser taking it back) stopped the
  drawing for good (stage 165). The player, the web player on WebGPU,
  the editor and a headless run now make a new device and surface the
  way startup does and rebuild every GPU store from what they kept on the
  CPU — textures and models' images read again, meshes, pipelines,
  targets and the UI made again — under the handles the world holds: a
  frame or a few of nothing, then the same picture. The editor's UI, its
  Console and its MCP bridge come back with it, and its recovery file
  is written on every loss. A failed try is tried again after 1, 2, 4
  and 8 s, a driver reset's few seconds; a device lost again soon after
  each of 3 recoveries is left lost as before ("gave up making the GPU
  device again"), which stops Chromium's ANGLE GL path from looping. GPU particles, an automatic
  exposure and a pick in flight start over. On the web the status line
  says "the GPU stopped; restarting it" meanwhile (decision d158,
  docs/WEB.md).
