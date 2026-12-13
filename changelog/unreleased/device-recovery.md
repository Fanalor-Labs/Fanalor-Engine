### Added
- **`GpuContext::try_new`/`try_new_async` and `Renderer::try_new`/
  `try_new_async`** answer a `GpuInitError` (surface, adapter, device,
  unsupported) where `new` panics; **`release_surface`** on both lets a
  lost renderer give the window's surface up. **`EguiBackend::recreate`**
  and **`EguiLayer::recreate`** make the UI backend again on a new
  device, egui's own textures re-sent from a CPU copy;
  **`Textures::recreate`** makes every texture again under its handle;
  **`Meshes::forget_gpu`** drops the meshes' GPU buffers, keeping their
  triangles (decision d158).

### Fixed
- **A lost GPU device is made again, and the game draws on.** Until now
  a lost device (a driver reset, a browser taking it back) stopped the
  drawing for good (stage 165). The player, the web player on WebGPU,
  the editor and a headless run now make a new device and surface the
  way startup does and rebuild every GPU store from what they kept on the
  CPU — textures read again, models imported again, meshes, pipelines,
  targets and the UI made again — under the handles the world holds: a
  frame or a few of nothing, then the same picture. The editor's UI, its
  Console and its MCP bridge come back with it. A failed try is tried
  again after 1 s, then 2 s; a device lost 3 times in a row is left
  lost as before ("gave up making the GPU device again"), which stops
  Chromium's ANGLE GL path from looping. GPU particles, an automatic
  exposure and a pick in flight start over. On the web the status line
  says "the GPU stopped; restarting it" meanwhile (decision d158,
  docs/WEB.md).
