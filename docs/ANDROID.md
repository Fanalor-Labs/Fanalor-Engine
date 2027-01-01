# A game on an Android phone

`cargo xtask dist --android` packages a game as an APK for 64-bit phones
(`arm64-v8a`), Android 9 or newer. No Android Studio, Java code or Gradle:
the game is its Rust library, which Android's own `NativeActivity` loads.

## Install

Once per machine:

1. A JDK, 17 or newer: `sudo dnf install java-latest-openjdk-devel` on
   Fedora, `winget install EclipseAdoptium.Temurin.21.JDK` on Windows.
2. Android's [command-line tools](https://developer.android.com/studio#command-line-tools-only),
   unpacked as `<sdk>/cmdline-tools/latest` in a folder of your choice, and
   `ANDROID_HOME` set to `<sdk>`. With Android Studio installed, that is its
   SDK's folder.
3. The parts a build uses, and Rust's target:

   ```sh
   sdkmanager "platforms;android-35" "build-tools;35.0.0" "ndk;27.2.12479018" "platform-tools"
   rustup target add aarch64-linux-android
   ```

The newest installed version of each part is used (build-tools 35 or newer).
`ANDROID_SDK_ROOT` is read where `ANDROID_HOME` is not set, and
`ANDROID_NDK_HOME` names an NDK outside the SDK. What is missing is named,
with the command that installs it, before anything is built.

## Build and install

The game's `lib.rs` names its start, a `fn() -> Result<(), String>`:

```rust
fanalor_core::android_main!(start);
```

Then:

```sh
cargo xtask dist --android --manifest games/my-game/build.ron
adb install -r "dist/My Game-android/My Game.apk"
```

`adb` comes with `platform-tools`, and the phone needs *USB debugging* on in
its developer options. The APK can also be copied to the phone and opened
there.

It builds a game with code (`game: (package: …)` in its `build.ron`), not a
scene alone. A dedicated server the manifest names is built beside it, as
with `--web`.

## On the emulator

The emulator on a PC is an x86-64 Android, so it has an APK of its own:

```sh
rustup target add x86_64-linux-android
cargo xtask dist --android-emulator --manifest games/my-game/build.ron
adb install -r "dist/My Game-android/My Game-emulator.apk"
```

It is the same game, built with the same profile and signed with the same
key. Hand over the other one: a phone refuses this.

Android's images with Google's services also open a phone's APK, by
translating its ARM code. Do not try a game that way: an optimised one was
seen to die there as it opens, with `Expected an exception after
ExceptionCheck`, which says nothing of a phone.

On a Mac with Apple silicon the emulator is a 64-bit ARM Android, and the
phone's APK is the one to install.

## Settings

An optional `android.ron` beside `build.ron` (`x.android.ron` beside
`x.build.ron`); everything in it but `version` may be left out:

```ron
(
    version: 1,
    id: "com.studio.mygame",    // dev.fanalor.<package>
    label: "My Game",           // build.ron's name
    orientation: Landscape,     // or Portrait, or Any
    version_name: "1.2.0",      // the package's version
    version_code: 1002000,      // made from version_name: 1.2.0 is 1002000
    icon: "icon.png",           // Android's own; a square PNG, 192×192 or larger
)
```

Choose the `id` before anyone installs the game: to Android another id is
another game, with saves of its own. A `version_code` may never go down: a
phone refuses the update.

## Signing

Android installs an update only if the same key signed it. With nothing set,
the APK is signed with the debug key every Android tool shares,
`~/.android/debug.keystore`, made on first use: good for your own phones, not
for a store. Another machine has another debug key, so to update a game
installed from this one, copy the file there.

To sign with a key of your own, make it once and keep it safe:

```sh
keytool -genkeypair -keystore my-game.jks -alias my-game -keyalg RSA -keysize 4096 -validity 10000
```

and set, where `dist` runs:

| Variable | What it is |
| --- | --- |
| `FANALOR_ANDROID_KEYSTORE` | The keystore's path |
| `FANALOR_ANDROID_KEY_ALIAS` | The key's name in it (`my-game`) |
| `FANALOR_ANDROID_KEYSTORE_PASSWORD` | The keystore's password |
| `FANALOR_ANDROID_KEY_PASSWORD` | The key's, only if it has another |

The passwords are never printed or put on a command line.

Google Play takes new games as an app bundle (`.aab`), which this does not
make.
