### Added

- `cargo xtask dist --android-emulator` packages a game for the Android
  emulator on a PC, as `<name>-emulator.apk` beside the phone's APK: the
  same game and profile, built for its x86-64 processor. An optimised
  phone APK was seen to die as it opens on the emulators that translate it
  (#291).
