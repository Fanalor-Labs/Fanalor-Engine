# Android: `winit` 0.30.13 over `android-activity` 0.6.1, `ndk` 0.9

Read in the vendored sources, for d173.

| Thing | What it does |
| --- | --- |
| Entry | `android-activity` exports `ANativeActivity_onCreate`, makes a thread and calls `android_main(app: AndroidApp)`, a plain `#[no_mangle]` Rust function of the game's library. A library without one links and fails to load |
| Activity | features `android-native-activity` (the system's `android.app.NativeActivity`, no Java) or `android-game-activity` (a Java class to compile in); exactly one, else `android-activity` does not compile |
| Loop | `EventLoop::builder().with_android_app(app)`; without it `build` panics. Once in a process: a second is `RecreationAttempt` |
| Surface | `InitWindow` is `resumed`, `TerminateWindow` is `suspended`: the surface must be gone when `suspended` returns. The same `Window` gives the new one's handle afterwards |
| Pace | `RedrawRequested` and `Resized` are only sent between the activity's `Resume` and `Pause`; a request made meanwhile is kept. `ControlFlow::Poll` does not stop at `Pause` and spins a core; `Wait` does not |
| `Destroy` | ignored by winit, and `onDestroy` waits for `android_main` to return |
| End | when `android_main` returns the glue calls `ANativeActivity_finish`; the process stays, and the next launch may call `android_main` in it again |
| Log | the glue sends stdout and stderr to logcat, tag `RustStdoutStderr`: `env_logger` to the terminal is enough, a panic's message too |
| Touch | `WindowEvent::Touch`, one event for each pointer that moved |
| Keys | `KeyboardInput` with `text` from the device's key map, the on-screen keyboard's too when it sends keys. Volume keys are left to the system; every other, Back among them, is taken |
| Keyboard | `set_ime_allowed` does nothing; `AndroidApp::show_soft_input(false)` / `hide_soft_input(false)` go through `InputMethodManager` |
| Assets | `AssetManager::open` then `Asset::buffer`: for a file **stored** in the APK, a mapping of it; for a compressed one, all of it unpacked in memory. The bytes live as long as the `Asset` |
| Folders | `internal_data_path()` is `/data/user/0/<package>/files`; no `HOME`, no `XDG_*`; `current_exe` is the system's `app_process` |
| `wgpu` surfaces | `Instance::create_surface` makes one on each backend; Vulkan's (`vkCreateAndroidSurfaceKHR`) connects the window, after which `eglCreateWindowSurface` fails with `BadAlloc`: one backend for an instance |
| `wgpu` frames | `VK_SUBOPTIMAL_KHR` is taken as success, since a landscape app on a portrait panel gets it every frame |
| `gilrs`, `arboard` | neither has an Android backend: `gilrs` answers "not implemented", `arboard` does not compile |
