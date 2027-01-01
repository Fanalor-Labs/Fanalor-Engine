# An Android app is the game's library, and outlives its surface

A game's request: the game on a phone, installed from a link, against the
server the desktop plays on. The browser does not serve it (its transport,
the weight of its assets). What was missing was everything between "winit,
wgpu and cpal each run on Android" and a game that does.

**The library is the app.** Android opens an app by loading a `cdylib` and
calling into it, and a game already is one, for the editor to load. So a
game adds one line, `fanalor_core::android_main!(start)`, naming the
`start` its `main` hands to `when_assets_ready`. Bevy's `#[bevy_main]` is
the same idea as an attribute on `main`; here `main` belongs to the binary,
which an APK has no use for, so `start` moves to the library and both call
it. The macro is nothing on every other target.

**The system's own activity.** `android-activity` offers `NativeActivity`,
which is in every Android, and `GameActivity`, a Java class from Google's
repository. The first needs no Java, no Kotlin and no Gradle: an APK is a
manifest, a library and a pack. What `GameActivity` adds is mostly text
input, which is where this may be weighed again. What Android has in Java
alone is called through `jni`, already in the tree: the system's bars, hidden
while the game has the player's attention.

**The surface comes and goes; the device stays.** The system takes the
window's surface each time the app leaves the screen. `suspended` lets go of
it before returning, as it must, and `resumed` makes another from the same
instance and adapter, in the same format (`GpuContext::restore_surface`).
Bevy does the same with its `RawHandleWrapper`. The road already there, the
one a lost device takes (d158), makes the device and every store again: right
for a loss, a loading screen for a look at a message. It is still the way on
when the new surface will not do. In between nothing ticks and nothing is
heard, and the loop waits: between two frames a phone's always waits for the
redraw the frame asked for (`ControlFlow::Wait`), where a desktop's polls,
because a paused app that polls holds a core for nobody.

**The pack is mapped.** The files are one `game.pak` in the APK, the one a
web build fetches, stored and not compressed, so `AAsset_getBuffer` hands
back a mapping of the APK itself. `pack::entries` reads only its headers and
`fs::mount_static` keeps slices of it: a game of 270 MB starts without
copying one of them, and a file is copied when it is read. Copying it all
out to the app's folder at the first start, which many engines do, would
hold it twice on the phone.

**One graphics API, chosen first.** An Android window takes one producer at
a time, and `wgpu` makes a surface on every backend its instance has, so a
phone with a Vulkan loader and no Vulkan device could draw with neither
(`EGL_BAD_ALLOC`; an emulated phone is one). The instance is made with
Vulkan alone where it lists a device, else with OpenGL ES alone. OpenGL ES
without an sRGB window draws too dark and says so, rather than nothing.

**The APK.** `cargo xtask dist --android` puts the library, a generated
manifest and the pack together with the SDK's own tools. Library and pack
are stored, the library on 16 KB pages, because both are mapped from the
APK; `aapt` adds them, as `aapt2` adds no libraries. The library is built as
a `cdylib` alone, or the fat LTO of a shipped build is lost, and one with no
`android_main!` is refused before it is packaged. The toolchain is looked
for and named when missing, never installed, as `wasm-bindgen` is. The
settings a phone needs (id, version, icon, orientation) are in an
`android.ron` beside `build.ron`: a field more in the public `Manifest` would
break a game that builds one (173b). Without a key of the game's own it is
signed with Android's shared debug key, so an update installs over the last;
a key's passwords reach `apksigner` by the name of their variable.

**Sound follows the phone.** AAudio closes a stream when headphones are put
on or taken off, and `cpal` does not open another. The mixer outlives its
stream: the next is opened on the device that is the default by then, within
a second, and the music goes on from the same sample. Only on Android, where
the platform leaves it to the app.

**Folders.** Android sets no `HOME`. The app's own folder stands in for
`XDG_DATA_HOME`, and its cache for `XDG_CACHE_HOME`, in the one function that
reads the environment; `saves::dir::Platform` is a public enum a game may
match on, and a patch keeps it as it is (173b), so Android is its `Unix`.

**An app that ends takes its process with it.** Android keeps the process
and would call into the same library again, where winit makes one event loop
in a process's life. The activity is finished when the game returns, and the
process ends half a second later, after a panic too. Unity's `Application.Quit` ends its process
too.

**Tried by hand.** The courtyard's APK on one real phone, on 2026-12-30,
found nothing wrong: its colours, leaving and coming back, the sound as
headphones change, a change of the phone's language, both thumbs.

**The emulator has an APK of its own** (0.6.6, issue #291). A game's
optimised arm64 APK died as it opened on x86-64 emulators that translate
it, in `jni`'s first lookup of a class: `ExceptionCheck` said there was an
exception and `ExceptionOccurred` gave none. It ran there with `jni`,
`android-activity`, `winit` and `cpal` unoptimised. What is known of it:
the courtyard, optimised alike, runs on a real arm64 phone, and its
compiled code reads only the lowest bit of `ExceptionCheck`'s answer, as
it should, so the guess that it reads past the byte is wrong. The cause was
not found: no image that translates would stay up on the build machine,
which has no virtualisation. `dist --android-emulator` builds for
`x86_64-linux-android`, so nothing is translated and what is tried is the
same code and the same profile. A build of its own and not one APK with
both: it would take every phone twice the size and every build twice the
time. Turning the four crates' optimisation off for the phone's build was
not done: it would be for an emulator alone, and no phone asks for it.

**Not yet**

- The on-screen keyboard tried: the courtyard has no text field.
- An `.aab` for the Play shop, a phone that is not arm64, a build with scenes
  and no code.
- Sound held while a system window covers the game without taking the
  surface: winit does not hand `Pause` on.
- What a game would save as it is put away: no tick hears of it. An app off
  the screen may be ended with no further word, so save as it goes.
- The server counts a client away for long as gone, as it would one that
  hangs; coming back is a new join.
- A system that destroys the activity and keeps the process (memory, the
  developer option "Don't keep activities"): winit does not say so.
- The system's clipboard, the area beside the camera, the back button as a
  key a game can bind, gamepads (`gilrs` has no Android).
