//! The clipboard a game reads and writes, and its text fields copy to and
//! paste from.
//!
//! One type in front of three stores: the desktop's clipboard once there is
//! a window, the page's in a browser, and a text in memory everywhere else —
//! a headless run, a test, a dedicated server — so nothing without a window
//! ever touches what the person at the machine has copied. See
//! docs/decisions/d166-a-field-copies-and-pastes-by-the-system-s-keys.md.

use std::sync::Arc;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

#[cfg(target_os = "android")]
use self::app as platform;
#[cfg(not(any(target_arch = "wasm32", target_os = "linux", target_os = "android")))]
use self::desktop as platform;
#[cfg(target_os = "linux")]
use self::linux as platform;
#[cfg(target_arch = "wasm32")]
use self::page as platform;

#[cfg(target_os = "android")]
mod app;
#[cfg(target_os = "linux")]
mod deadline;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
mod desktop;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_arch = "wasm32")]
mod page;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
mod system;

/// The clipboard: `tick.clipboard`.
///
/// ```
/// use fanalor_core::Tick;
///
/// fn copy_invitation(tick: &mut Tick<'_>, invitation: &str) {
///     tick.clipboard.set_text(invitation);
/// }
/// ```
///
/// - **A window** (the player, a game's own binary, the editor's Play): the
///   system's, shared with every other program.
/// - **A browser**: a page may put a text on it — over `https` or on
///   `localhost`, soon after a key or a click — but may not read it, so
///   [`text`](Self::text) is always `None`; a text field still takes
///   Ctrl+V, whose text the browser hands over.
/// - **An Android app**: one of its own, in memory; the system's is not
///   reached yet.
/// - **Without a window** ([`Headless`](crate::Headless), a test, a
///   dedicated server): one of its own, in memory, empty at first.
///
/// A [`UiTextField`](fanalor_scene::UiTextField) copies, cuts and pastes on
/// it by the system's keys with no code of the game's.
///
/// A clipboard that cannot be reached is said once in the log, reads as
/// `None` and refuses what is put on it; it is asked again each time.
#[derive(Debug, Default)]
pub struct Clipboard {
    store: Store,
}

enum Store {
    Memory(Option<String>),
    /// The platform's: the desktop's, or the page's.
    Platform(platform::Store),
}

/// Never the text, which may be a password: how long it is.
impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Memory(None) => f.write_str("Memory(empty)"),
            Self::Memory(Some(text)) => write!(f, "Memory({} bytes)", text.len()),
            Self::Platform(store) => f.debug_tuple("Platform").field(store).finish(),
        }
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::Memory(None)
    }
}

impl Clipboard {
    /// The clipboard of the platform `window` is on, `event_loop` its loop.
    pub(crate) fn of_window(window: &Arc<Window>, event_loop: &ActiveEventLoop) -> Self {
        Self {
            store: Store::Platform(platform::open(window, event_loop)),
        }
    }

    /// The text on the clipboard; `None` when it is empty, holds something
    /// that is no text (an image, files), or cannot be read — always in a
    /// browser.
    ///
    /// Read it when the player asks — a Paste button — rather than every
    /// frame: it asks the program that copied, and waits for it. On Linux
    /// one that hangs holds the frame for a second at most, and is not
    /// waited for again until it answers; meanwhile this is `None`.
    pub fn text(&mut self) -> Option<String> {
        let text = match &mut self.store {
            Store::Memory(text) => text.clone(),
            Store::Platform(store) => store.text(),
        };
        text.filter(|text| !text.is_empty())
    }

    /// Puts `text` on the clipboard, in place of what it holds. Whether it
    /// was put there, where the system says so. A browser answers later, so
    /// there it is whether the page could ask, and a refusal is in the log;
    /// Wayland never answers, and takes nothing while the window has no
    /// focus.
    pub fn set_text(&mut self, text: &str) -> bool {
        self.put(text, false)
    }

    /// [`set_text`](Self::set_text) for a password or a key: a text to
    /// paste once, which clipboard histories are asked not to keep.
    ///
    /// Any program can still read it until something else is copied. On
    /// Windows it stays out of the clipboard history (Win+V) and is not
    /// synced to other devices; on macOS and on Linux's X11 it carries the
    /// mark that history programs look for and honour if they choose. On
    /// Wayland and in a browser there is no such mark: it is copied as any
    /// text is, and the log says so once.
    pub fn set_secret_text(&mut self, text: &str) -> bool {
        self.put(text, true)
    }

    fn put(&mut self, text: &str, secret: bool) -> bool {
        match &mut self.store {
            Store::Memory(held) => {
                *held = Some(text.to_owned());
                true
            }
            Store::Platform(store) => store.set_text(text, secret),
        }
    }

    /// The texts the page's player pasted since this was last asked.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn take_pasted(&mut self) -> Vec<String> {
        match &mut self.store {
            Store::Memory(_) => Vec::new(),
            Store::Platform(store) => store.take_pasted(),
        }
    }
}

impl fanalor_scene::ui::UiClipboard for Clipboard {
    fn text(&mut self) -> Option<String> {
        Clipboard::text(self)
    }

    fn set_text(&mut self, text: &str) -> bool {
        Clipboard::set_text(self, text)
    }

    fn set_secret_text(&mut self, text: &str) -> bool {
        Clipboard::set_secret_text(self, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_window_it_is_a_text_in_memory() {
        let mut clipboard = Clipboard::default();
        assert_eq!(clipboard.text(), None);
        assert!(clipboard.set_text("invite"));
        assert_eq!(clipboard.text().as_deref(), Some("invite"));
        assert!(clipboard.set_secret_text("key"));
        assert_eq!(clipboard.text().as_deref(), Some("key"));
        assert_eq!(Clipboard::default().text(), None, "each has its own");
    }

    #[test]
    fn its_debug_never_shows_the_text() {
        let mut clipboard = Clipboard::default();
        clipboard.set_text("hunter2");
        let shown = format!("{clipboard:?}");
        assert!(shown.contains("7 bytes"), "{shown}");
        assert!(!shown.contains("hunter2"));
    }

    #[test]
    fn an_empty_text_reads_as_none() {
        let mut clipboard = Clipboard::default();
        clipboard.set_text("invite");
        clipboard.set_text("");
        assert_eq!(clipboard.text(), None);
    }
}
