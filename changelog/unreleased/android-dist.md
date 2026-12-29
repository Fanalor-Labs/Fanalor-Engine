### Added
- **`cargo xtask dist --android` packages a game as an APK**, for 64-bit
  phones with Android 9 or newer, ready for `adb install`: the game's
  library, its pack and a manifest, with no Java or Gradle. It uses the
  Android SDK and NDK `ANDROID_HOME` names, and says how to install what is
  missing. An optional `android.ron` beside `build.ron` sets the
  application id, label, orientation, version and icon; it is signed with
  the usual Android debug key, or with your own from the environment
  (docs/ANDROID.md, #286).
