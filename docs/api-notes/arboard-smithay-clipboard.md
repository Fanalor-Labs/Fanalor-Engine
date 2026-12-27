# `arboard` 3.6 and `smithay-clipboard` 0.7 notes

The system's clipboard (`crates/fanalor-core/src/clipboard/`), read from
the sources of arboard 3.6.1 and smithay-clipboard 0.7.3. Both were in the
tree already, through `egui-winit`'s `clipboard` feature.

| Thing | What it does |
| --- | --- |
| Features | arboard's `image-data` is its default and brings `image`; text needs none. `egui-winit` turns it on for the whole build anyway |
| `Clipboard::new()` | X11: connects and starts one server thread per process, shared by every `Clipboard`. Windows: opens nothing, each call opens the clipboard and closes it, trying 5 times; past them, `Error::ClipboardOccupied`. It "may be retried" |
| Empty, or no text | `Error::ContentNotAvailable`, on every platform: an answer, not a failure |
| Who holds the text on X11 | the program that copied, while a `Clipboard` of its lives; dropping the last one hands the text to a clipboard manager, if one runs. So the connection is kept, and dropped on the way out rather than leaked |
| A slow owner on X11 | `get_text` asks for six formats in turn and waits up to 4 s for each: 24 s for a program that hangs, then `ContentNotAvailable`, as if there were no text. Each read makes a connection of its own; writes go through the one server connection, so they do not wait behind a read |
| A slow owner on Wayland | `load` waits with no limit. Its own thread does not block — it reads the pipe as it fills — so another `store` would go out, but `Clipboard` is not `Sync` and `load` keeps the caller |
| Out of histories | extension traits on `Set`, one per platform: `SetExtWindows::exclude_from_monitoring` (history and cloud in one; its doc advises against adding the other two), `SetExtApple::exclude_from_history` (nspasteboard.org's mark), `SetExtLinux::exclude_from_history` (`x-kde-passwordManagerHint`) |
| Wayland | arboard speaks X11 there (XWayland) unless `wayland-data-control` is on, which needs `wl-clipboard-rs` and a compositor with that protocol. smithay-clipboard uses the core protocol over the window's own `wl_display`, as `egui-winit` does |
| smithay's `Clipboard::new` | `unsafe`: the `wl_display` must outlive it. winit's `run_app` owns the loop's connection and drops it on returning or unwinding, before the app it borrowed. `ActiveEventLoop::owned_display_handle()` is a clone of that `wayland_client::Connection`, which closes the display when the last clone goes, and is `Send`: kept in a field after the clipboard, it settles it |
| Two of them | each has a data device, released when its seat's keyboard goes. An offer on its way to a released one leaves a gap in libwayland's server ids and the next is fatal: `not a valid new object id, message data_offer(n)`, and `run_app` returns `ExitFailure(1)`. One clipboard: 4 times in some 700 keyboards removed by a script (`wtype`); two: twice in 18 |
| When to make it | with the window, not at the first paste: it loads and stores only through a seat it has seen take the focus, and one made on the spot has seen nothing (`no events received on any seat`) |
| Its errors | `io::Error`; `ErrorKind::NotFound` is "copied, and none of it is text"; an empty clipboard is an `Other`, `selection is empty`, told by its message alone. `store` answers nothing, and does nothing without the focus |
| Secrets | smithay-clipboard has no mark for them |

The browser's half is winit's: see [winit's notes](winit.md).
