//! The desktop's clipboard through `arboard`: Windows', macOS's and X11's —
//! the crate `egui-winit` already gives the editor.

use arboard::Error;

use super::system::Connection;

#[cfg(not(target_os = "linux"))]
pub(super) use super::system::Store;

/// The desktop's clipboard, connected to when it is first used.
#[cfg(not(target_os = "linux"))]
pub(super) fn open(
    _window: &std::sync::Arc<winit::window::Window>,
    _event_loop: &winit::event_loop::ActiveEventLoop,
) -> Store {
    Store::lazy(connect)
}

/// Connects to the desktop's clipboard.
pub(super) fn connect() -> Result<Box<dyn Connection>, String> {
    let clipboard = arboard::Clipboard::new().map_err(|error| error.to_string())?;
    Ok(Box::new(Desktop(clipboard)))
}

struct Desktop(arboard::Clipboard);

impl Connection for Desktop {
    fn read(&mut self) -> Result<Option<String>, String> {
        match self.0.get_text() {
            Ok(text) => Ok(Some(text)),
            // Empty, or an image or files: no failure to say.
            Err(Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn write(&mut self, text: &str, secret: bool) -> Result<(), String> {
        let set = self.0.set();
        let set = if secret { unrecorded(set) } else { set };
        set.text(text).map_err(|error| error.to_string())
    }
}

/// `set`, marked to stay out of clipboard histories.
#[cfg(windows)]
fn unrecorded(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtWindows;
    // The one format that keeps it out of both the history and the cloud.
    set.exclude_from_monitoring()
}

/// `set`, marked to stay out of clipboard histories.
#[cfg(target_os = "macos")]
fn unrecorded(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtApple;
    set.exclude_from_history()
}

/// `set`, marked to stay out of clipboard histories.
#[cfg(all(unix, not(target_os = "macos")))]
fn unrecorded(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtLinux;
    set.exclude_from_history()
}
