### Added

- **A game runs on Android**: `fanalor_core::android_main!(start)` in a
  game's library makes it an app the system opens. It draws on Vulkan (on
  OpenGL ES where there is none), has the whole screen, plays by touch,
  reads its assets from the APK without copying them, saves in the app's
  own folder, and goes on from where it was when its player comes back
  from another app, with nothing loaded again.
- `Renderer::release_surface` has its other half, `restore_surface`: the
  window's surface made again on the same device.
- `Audio::pause`, which `resume` ends, and `Audio::follow_device`, which
  goes on playing on the new device when headphones are put on a phone.
- `fanalor_assets::pack::entries` and `fs::mount_static`: a pack served
  from where it is mapped, nothing copied until a file is read.
