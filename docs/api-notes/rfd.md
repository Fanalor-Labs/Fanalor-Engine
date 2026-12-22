# `rfd` 0.18 notes

Fanalor Hub's Browse… (`crates/fanalor-hub/src/picker.rs`), read from
rfd 0.18.0's source.

| Thing | 0.18 |
| --- | --- |
| Default features | `xdg-portal` and `wayland`. `wayland` turns on `wayland-backend`'s `client_system`, which links `libwayland-client` at build time; it is only for parenting a dialog to a Wayland window. The Hub takes `default-features = false, features = ["xdg-portal"]` |
| `xdg-portal` on Linux | talks D-Bus to the portal's `FileChooser` through `libdbus-1.so.3`, opened with `dlopen` at run time: no build-time system library (no pkg-config, no `-dev` package). No libdbus, no session bus or no portal answering: it falls back to running `zenity` |
| `gtk3` / `gtk4` | the other Linux backend, used only with `xdg-portal` off; needs GTK's development package to build |
| No dialog vs cancel | the same answer, `None`: the portal's and zenity's failures are only logged (`log::error!`). The Hub tells them apart by time: no folder within 300 ms is a dialog that never opened |
| Sync from a thread | Windows runs the common item dialog on the calling thread after its own `CoInitializeEx`; macOS's sync `pick_folder` dispatches to the main thread and runs the panel modally there, which stops the window's frames. `AsyncFileDialog` does not on macOS (a sheet over the app's main window, answered as a future) and is a thread of rfd's own on Windows and Linux, so the Hub awaits it with `pollster::block_on` on a thread of its own |
| Parenting | `set_parent(&impl HasWindowHandle + HasDisplayHandle)`; the window's raw handle lives in `fanalor-core` with winit, so the Hub opens it unparented. `FileDialog` is `Send + Sync` (an `unsafe impl` over its raw handles) |
| `FileHandle` | `AsyncFileDialog::pick_folder` answers `Option<FileHandle>`; `handle.path()` is the folder on native targets |
| MSRV | 1.92 |
