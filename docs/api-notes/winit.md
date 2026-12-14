# winit 0.30 on the web

| Thing | winit 0.30.13 (`src/platform/web.rs`, `platform_impl/web/`) |
| --- | --- |
| Run | `EventLoopExtWebSys::spawn_app(app)` returns at once; `run_app` throws to unwind |
| Canvas | `WindowAttributesExtWebSys::with_append(true)` appends it to `<body>`; focusable (tabindex) by default |
| Size | A requested inner size is written into the canvas's **style** and pins it; leave it out and size the canvas in CSS — a `ResizeObserver` sends `Resized` |
| Fullscreen | `Window::set_fullscreen(Some(Borderless(_) or Exclusive(_)))` both call the canvas's `requestFullscreen()` at once (`web_sys/fullscreen.rs`), its rejection swallowed: it works only with transient activation, a few seconds after a trusted key, click or touch — a request made at the end of the frame that saw one is in time. `fullscreen()` answers `Borderless(None)` or `None` from `document.fullscreenElement`; a canvas already the page's size sends no `Resized` on entering, so poll it. `MonitorHandle::video_modes` is always empty. `set_fullscreen(None)` calls `document.exitFullscreen()` unconditionally and does not catch its promise: with nothing fullscreen Chromium rejects it ("Document not active"), an uncaught page error — `app/window_seam.rs` skips it while `fullscreen()` is `None` (stage 173a) |
| Proxy | `EventLoop::create_proxy` only (not on `ActiveEventLoop`); the web proxy is an `mpsc::Sender<T>` plus a wake, so `T` need not be `Send` |
| Pointer lock | `Window::set_cursor_grab(Locked)` calls the canvas's `requestPointerLock()` at once and returns `Ok` (`web_sys/canvas.rs` `set_cursor_lock`), the grant asynchronous and its answer dropped; `Confined` is always `NotSupported`; `None` calls `document.exitPointerLock()`. winit sends no event when the lock arrives or the browser lets go (Escape, blur): read `document.pointerLockElement` (web-sys `Document` + `Element`) and compare it with `WindowExtWebSys::canvas()`. Headless Chromium grants a lock without a gesture, and a CDP Escape does not exit it — `document.exitPointerLock()` does |
| Raw motion | `DeviceEvent::MouseMotion` comes from the *window's* `pointermove` (`movementX/Y`, scaled to physical pixels; Firefox's coalesced events corrected), with `Motion { axis: 0/1 }` beside it — only while a canvas has the focus under the default `DeviceEvents::WhenFocused` |

# winit 0.30 on the desktop: raw motion and the cursor

| Thing | winit 0.30.13 (`src/event.rs`, `src/window.rs`, `platform_impl/*`) |
| --- | --- |
| Raw motion | `DeviceEvent::MouseMotion { delta: (f64, f64) }` through `ApplicationHandler::device_event`: "unfiltered physical motion", units unspecified (a mouse's counts); y runs down. The default `DeviceEvents::WhenFocused` is honoured on Linux/BSD (X11) and on Windows (raw input registered without `RIDEV_INPUTSINK`, so only in the foreground; `Always` adds it); `listen_device_events` is unsupported on Wayland, macOS, iOS, Android and Orbital, where nothing promises the filter, so ignore motion while unfocused yourself. The web runner sends it for every pointer type, touch and pen drags included |
| `set_cursor_grab` | Returns `Result<(), ExternalError>`. `Locked`: Windows (a 1 × 1 `ClipCursor` at the cursor, re-applied on focus), macOS (`CGAssociateMouseAndMouseCursorPosition(false)`), Wayland (pointer-constraints `lock_pointer`; `NotSupported` without the protocol), **X11 `NotSupported`**. `Confined`: Windows, X11 (`grab_pointer`), Wayland; **macOS `NotSupported`**. iOS/Android support neither. Try `Locked`, then `Confined` on `NotSupported` |
| `set_cursor_visible` | Hidden within the window on Windows, X11 and Wayland; on macOS while the window has the focus, even outside it |
| egui-winit | `handle_platform_output` sets the window's cursor visibility from egui's cursor icon (`CursorIcon::None` hides), only when the icon changes — under egui hide through the icon, not `set_cursor_visible` |
