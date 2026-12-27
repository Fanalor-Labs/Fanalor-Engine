//! Linux's clipboard: Wayland's own while the window is a Wayland one, X11's
//! otherwise, each read with a deadline (`deadline.rs`).
//!
//! `arboard` reaches only X11's, which a Wayland compositor may not share
//! with a window that is not an X11 one; `smithay-clipboard` speaks Wayland
//! over the window's own connection, as `egui-winit` has the editor do.

use std::io::{Error, ErrorKind};
use std::sync::Arc;

use winit::event_loop::{ActiveEventLoop, OwnedDisplayHandle};
use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use winit::window::Window;

use super::deadline::Patient;
use super::desktop;
use super::system::Connection;

pub(super) use super::system::Store;

/// The clipboard of the display the loop is on.
///
/// X11's waits until it is used. Wayland's cannot: a client is told what is
/// copied, and may copy, only through a seat it has seen get the keyboard,
/// so one connected at the paste itself would find nothing.
pub(super) fn open(_window: &Arc<Window>, event_loop: &ActiveEventLoop) -> Store {
    let display = event_loop.owned_display_handle();
    let raw = display.display_handle().map(|handle| handle.as_raw());
    if !matches!(raw, Ok(RawDisplayHandle::Wayland(_))) {
        return Store::lazy(x11);
    }
    // One connection for both ways: each has a data device of its own, and
    // libwayland may lose the display for good when one goes with an offer
    // on its way to it, as when the keyboard is unplugged.
    match Patient::new(None, move || Wayland::connect(&display)) {
        Ok(patient) => Store::connected(Box::new(patient), x11),
        Err(error) => {
            log::warn!("the system's clipboard cannot be used: {error}");
            Store::lazy(x11)
        }
    }
}

/// X11's clipboard. `arboard` has one connection a process to write with,
/// however many are asked for, and makes another for each read.
fn x11() -> Result<Box<dyn Connection>, String> {
    let patient = Patient::new(Some(desktop::connect()?), desktop::connect)?;
    Ok(Box::new(patient))
}

struct Wayland {
    /// Before `_display`, so dropped before it.
    clipboard: smithay_clipboard::Clipboard,
    /// Keeps the connection open: a thread that never comes back from a
    /// read may outlive the event loop.
    _display: OwnedDisplayHandle,
    /// Whether it was said that a secret is copied as any text is.
    said_secret: bool,
}

impl Wayland {
    /// Wayland's clipboard over `display`'s own connection.
    fn connect(display: &OwnedDisplayHandle) -> Result<Box<dyn Connection>, String> {
        let raw = display.display_handle().map_err(|e| e.to_string())?;
        let RawDisplayHandle::Wayland(handle) = raw.as_raw() else {
            return Err("not a Wayland display".to_owned());
        };
        // SAFETY: `handle` is the `wl_display` of the connection `display`
        // counts a reference to, closed when the last of them goes. The
        // clone kept beside the clipboard is one, and as its field comes
        // after, it goes once the clipboard's drop has joined the thread
        // that uses the display: whichever thread this is on, whether the
        // loop has ended or a panic unwound it.
        let clipboard = unsafe { smithay_clipboard::Clipboard::new(handle.display.as_ptr()) };
        Ok(Box::new(Self {
            clipboard,
            _display: display.clone(),
            said_secret: false,
        }))
    }
}

impl Connection for Wayland {
    fn read(&mut self) -> Result<Option<String>, String> {
        match self.clipboard.load() {
            Ok(text) => Ok(Some(text)),
            Err(error) if holds_no_text(&error) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn write(&mut self, text: &str, secret: bool) -> Result<(), String> {
        if secret && !std::mem::replace(&mut self.said_secret, true) {
            log::warn!(
                "a secret was copied as any text is: on Wayland nothing asks a \
                 clipboard history not to keep it"
            );
        }
        // Nothing says whether it was taken: without the focus it is not.
        self.clipboard.store(text);
        Ok(())
    }
}

/// Whether `error` is `smithay-clipboard`'s way of saying that there is
/// nothing to read: something is copied and none of it is text, or nothing
/// is copied, which has a message and no kind of its own.
fn holds_no_text(error: &Error) -> bool {
    error.kind() == ErrorKind::NotFound || error.to_string() == "selection is empty"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_clipboard_is_no_failure() {
        assert!(holds_no_text(&Error::other("selection is empty")));
        let image = Error::new(ErrorKind::NotFound, "supported mime-type is not found");
        assert!(holds_no_text(&image));
        for failure in ["client doesn't have focus", "clipboard is dead."] {
            assert!(!holds_no_text(&Error::other(failure)), "{failure}");
        }
    }

    /// What lets the display's handle go to the reading thread.
    #[test]
    fn the_display_s_handle_can_be_another_thread_s() {
        fn sent<T: Send>() {}
        sent::<OwnedDisplayHandle>();
    }
}
