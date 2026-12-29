### Added

- **A game runs on Android**: `fanalor_core::android_main!(start)` in a
  game's library makes it an app the system opens. It draws on Vulkan (on
  OpenGL ES where there is none), has the whole screen, plays by touch,
  reads its assets from the APK without copying them, saves in the app's
  own folder, and goes on from where it was when its player comes back
  from another app, with nothing loaded again.
- **`cargo xtask dist --android` packages a game as an APK**, for 64-bit
  phones with Android 9 or newer, ready for `adb install`: the game's
  library, its pack and a manifest, with no Java or Gradle. It uses the
  Android SDK and NDK `ANDROID_HOME` names, and says how to install what is
  missing. An optional `android.ron` beside `build.ron` sets the
  application id, label, orientation, version and icon; it is signed with
  the usual Android debug key, or with your own from the environment
  (docs/ANDROID.md, #286).
- `Renderer::release_surface` has its other half, `restore_surface`: the
  window's surface made again on the same device.
- `Audio::pause`, which `resume` ends, and `Audio::follow_device`, which
  goes on playing on the new device when headphones are put on a phone.
- `fanalor_assets::pack::entries` and `fs::mount_static`: a pack served
  from where it is mapped, nothing copied until a file is read.
