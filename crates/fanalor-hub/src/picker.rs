//! Browse…: the platform's folder dialog, opened on a thread of its own so
//! the window keeps drawing, its answer taken on a later frame.
//!
//! `rfd`'s dialog: Windows' common item dialog, macOS's open panel, and on
//! Linux the xdg-desktop-portal's file chooser (`libdbus` opened at run
//! time), or `zenity` when there is no portal. Unparented: a parent needs
//! the window's raw handle, which only `fanalor-core` holds (it alone
//! names `winit`) and its `UiFrame` does not hand out — a field there
//! would change a published API in a patch. The dialog opens in front of
//! the Hub all the same; while it is open the window draws on, and its
//! Browse… buttons wait for the answer.
//!
//! `rfd` answers a cancel and a dialog that could not be shown alike, with
//! no folder; [`classify`] tells them apart by time: no person closes a
//! dialog within [`AT_ONCE`], so a dialog answered that fast never opened.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What a folder dialog answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// This folder was chosen.
    Chosen(PathBuf),
    /// The dialog was closed without one.
    Cancelled,
    /// No dialog could be shown, and why: the folder is to be typed.
    Unavailable(String),
}

/// What asks the user for a folder: the platform's dialog
/// ([`NativePicker`]), or a test's stand-in.
pub trait FolderPicker: Send + Sync {
    /// Asks for a folder, its dialog titled `title`, starting in `start`;
    /// blocks until answered (it runs on a thread of its own).
    fn pick(&self, title: &str, start: Option<&Path>) -> Picked;
}

/// A dialog answered with no folder sooner than this was never shown.
pub const AT_ONCE: Duration = Duration::from_millis(300);

/// The platform's folder dialog, through `rfd`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativePicker;

impl FolderPicker for NativePicker {
    fn pick(&self, title: &str, start: Option<&Path>) -> Picked {
        let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
        if let Some(start) = start {
            dialog = dialog.set_directory(start);
        }
        let asked = Instant::now();
        let chosen = pollster::block_on(dialog.pick_folder());
        classify(
            chosen.map(|handle| handle.path().to_owned()),
            asked.elapsed(),
        )
    }
}

/// What a dialog's answer means: `chosen` after `took`. No folder within
/// [`AT_ONCE`] is a dialog that never opened.
pub fn classify(chosen: Option<PathBuf>, took: Duration) -> Picked {
    match chosen {
        Some(folder) => Picked::Chosen(folder),
        None if took < AT_ONCE => Picked::Unavailable(unavailable()),
        None => Picked::Cancelled,
    }
}

/// Why no dialog opened, with what this platform needs for one.
fn unavailable() -> String {
    let needs = if cfg!(target_os = "linux") {
        " It needs an xdg-desktop-portal with a GTK, GNOME or KDE backend, or zenity, installed."
    } else {
        ""
    };
    format!("No folder dialog could be opened on this system: type the folder instead.{needs}")
}

/// A dialog open on a thread of its own, its answer not taken yet.
pub struct Picking {
    answer: Receiver<Picked>,
}

impl Picking {
    /// Opens `picker`'s dialog on a thread of its own; `Unavailable` when
    /// no thread can be started.
    pub fn start(
        picker: &Arc<dyn FolderPicker>,
        title: &str,
        start: Option<PathBuf>,
    ) -> Result<Self, Picked> {
        let (send, answer) = mpsc::channel();
        let (picker, title) = (Arc::clone(picker), title.to_owned());
        std::thread::Builder::new()
            .name("hub-folder-dialog".to_owned())
            .spawn(move || {
                // The window may have closed meanwhile: nobody to tell.
                let _ = send.send(picker.pick(&title, start.as_deref()));
            })
            .map(|_| Self { answer })
            .map_err(|e| Picked::Unavailable(format!("no thread for the folder dialog: {e}")))
    }

    /// The answer, once there is one; asked once a frame.
    pub fn poll(&self) -> Option<Picked> {
        match self.answer.try_recv() {
            Ok(picked) => Some(picked),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Picked::Unavailable(
                "the folder dialog ended without an answer: type the folder instead.".to_owned(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers `answer` after `wait`.
    struct After(Picked, Duration);

    impl FolderPicker for After {
        fn pick(&self, _: &str, _: Option<&Path>) -> Picked {
            std::thread::sleep(self.1);
            self.0.clone()
        }
    }

    #[test]
    fn no_folder_within_300_ms_is_no_dialog_and_after_it_a_cancel() {
        let folder = PathBuf::from("/games");
        assert_eq!(
            classify(Some(folder.clone()), Duration::ZERO),
            Picked::Chosen(folder)
        );
        assert!(matches!(
            classify(None, Duration::from_millis(5)),
            Picked::Unavailable(why) if why.contains("type the folder")
        ));
        assert_eq!(classify(None, Duration::from_secs(2)), Picked::Cancelled);
    }

    #[test]
    fn a_pick_is_answered_on_a_later_poll_without_blocking_the_first() {
        let folder = PathBuf::from("/games");
        let picker: Arc<dyn FolderPicker> = Arc::new(After(
            Picked::Chosen(folder.clone()),
            Duration::from_millis(200),
        ));
        let started = Instant::now();
        let picking = Picking::start(&picker, "Folder", None).expect("a thread");
        assert_eq!(picking.poll(), None, "not answered yet");
        assert!(
            started.elapsed() < Duration::from_millis(100),
            "starting it does not wait for the dialog"
        );
        let limit = Instant::now() + Duration::from_secs(5);
        let answer = loop {
            if let Some(answer) = picking.poll() {
                break answer;
            }
            assert!(Instant::now() < limit, "answered within 5 s");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(answer, Picked::Chosen(folder));
    }
}
