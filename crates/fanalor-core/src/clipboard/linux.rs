//! Linux's clipboard: Wayland's own while the window is a Wayland one, X11's
//! otherwise.
//!
//! `arboard` reaches only X11's, which a Wayland compositor may not share
//! with a window that is not an X11 one; `smithay-clipboard` speaks Wayland
//! over the window's own connection, as `egui-winit` has the editor do.

use std::io::ErrorKind;
use std::sync::Arc;

use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use winit::window::Window;

use super::desktop;
use super::system::Connection;

pub(super) use super::system::Store;

/// The clipboard of the display `window` is on.
///
/// X11's waits until it is used. Wayland's cannot: a client is told what is
/// copied, and may copy, only through a seat it has seen get the keyboard,
/// so one connected at the paste itself would find nothing.
pub(super) fn open(window: &Arc<Window>) -> Store {
    match window.display_handle().map(|handle| handle.as_raw()) {
        Ok(RawDisplayHandle::Wayland(handle)) => {
            // SAFETY: the pointer is the live `wl_display` of the event
            // loop's connection. It must outlive the clipboard: the loop
            // drops this one in `App::exiting`, before the connection
            // closes, and nothing hands it out of `App`.
            let clipboard = unsafe { smithay_clipboard::Clipboard::new(handle.display.as_ptr()) };
            let wayland = Wayland {
                clipboard,
                said_secret: false,
            };
            Store::connected(Box::new(wayland), desktop::connect)
        }
        _ => Store::lazy(desktop::connect),
    }
}

struct Wayland {
    clipboard: smithay_clipboard::Clipboard,
    /// Whether it was said that a secret is copied as any text is.
    said_secret: bool,
}

impl Connection for Wayland {
    fn read(&mut self) -> Result<Option<String>, String> {
        match self.clipboard.load() {
            Ok(text) => Ok(Some(text)),
            // Something is copied, and none of it is text.
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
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
        self.clipboard.store(text);
        Ok(())
    }
}
