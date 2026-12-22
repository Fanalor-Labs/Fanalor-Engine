//! Browse…: the platform's folder dialog, opened on a thread of its own so
//! the window keeps drawing, its answer taken on a later frame.
//!
//! `rfd`'s dialog: Windows' common item dialog, macOS's open panel, and on
//! Linux the xdg-desktop-portal's file chooser (`libdbus` opened at run
//! time), or `zenity` when there is no portal. Unparented: a parent needs
//! the window's raw handle, which only `fanalor-core` holds (it alone
//! names `winit`) and its `UiFrame` does not hand out — a field there
//! would change a published API in a patch. While it is open the window
//! draws on, and its Browse… buttons wait for the answer.
//!
//! `rfd` answers a cancel and a dialog that could not be shown alike, with
//! no folder. Where it certainly cannot show one — Linux with no session
//! bus to reach a portal over and no `zenity` ([`no_dialog`]) — the Hub
//! says so without trying. Otherwise [`classify`] goes by time: no person
//! closes a dialog within [`AT_ONCE`], so an answer that fast is said to
//! be a dialog that may never have opened. A portal that takes longer to
//! fail is taken for a cancel (docs/api-notes/rfd.md).

pub mod no_dialog;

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
    /// No dialog could be shown, or one closed at once: what to tell the
    /// user, who is to type the folder.
    Unavailable(String),
}

/// What asks the user for a folder: the platform's dialog
/// ([`NativePicker`]), or a test's stand-in.
pub trait FolderPicker: Send + Sync {
    /// Asks for a folder, its dialog titled `title`, starting in `start`;
    /// blocks until answered (it runs on a thread of its own).
    fn pick(&self, title: &str, start: Option<&Path>) -> Picked;
}

/// A dialog answered with no folder sooner than this most likely was
/// never shown.
pub const AT_ONCE: Duration = Duration::from_millis(300);

/// The platform's folder dialog, through `rfd`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativePicker;

impl FolderPicker for NativePicker {
    fn pick(&self, title: &str, start: Option<&Path>) -> Picked {
        if no_dialog::here() {
            return Picked::Unavailable(no_dialog::REASON.to_owned());
        }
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
/// [`AT_ONCE`] is said to be a dialog that may never have opened.
pub fn classify(chosen: Option<PathBuf>, took: Duration) -> Picked {
    match chosen {
        Some(folder) => Picked::Chosen(folder),
        None if took < AT_ONCE => Picked::Unavailable(unavailable()),
        None => Picked::Cancelled,
    }
}

/// A dialog that closed at once, with what this platform needs for one.
fn unavailable() -> String {
    let needs = if cfg!(target_os = "linux") {
        " A dialog needs the desktop's file chooser portal (GNOME, KDE or GTK) or zenity."
    } else {
        ""
    };
    format!(
        "The folder dialog closed at once; if none appeared, this system has none the Hub can open: type the folder instead.{needs}"
    )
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
    use std::sync::Mutex;

    use super::*;

    /// Answers what the test sends it, when it sends it.
    struct Gated(Mutex<Receiver<Picked>>);

    impl FolderPicker for Gated {
        fn pick(&self, _: &str, _: Option<&Path>) -> Picked {
            let gate = self.0.lock().expect("one pick at a time");
            gate.recv().unwrap_or(Picked::Cancelled)
        }
    }

    #[test]
    fn no_folder_within_300_ms_may_be_no_dialog_and_after_it_a_cancel() {
        let folder = PathBuf::from("/games");
        assert_eq!(
            classify(Some(folder.clone()), Duration::ZERO),
            Picked::Chosen(folder)
        );
        assert!(matches!(
            classify(None, AT_ONCE - Duration::from_millis(1)),
            Picked::Unavailable(why) if why.starts_with("The folder dialog closed at once; if none appeared")
        ));
        assert_eq!(classify(None, AT_ONCE), Picked::Cancelled);
    }

    #[test]
    fn a_pick_is_answered_on_the_poll_after_its_dialog_answers() {
        let folder = PathBuf::from("/games");
        let (release, gate) = mpsc::channel();
        let picker: Arc<dyn FolderPicker> = Arc::new(Gated(Mutex::new(gate)));
        let picking = Picking::start(&picker, "Folder", None).expect("a thread");
        assert_eq!(picking.poll(), None, "the dialog has not answered");
        assert_eq!(picking.poll(), None, "nor now");
        release.send(Picked::Chosen(folder.clone())).expect("sent");
        let answer = loop {
            if let Some(answer) = picking.poll() {
                break answer;
            }
            std::thread::yield_now();
        };
        assert_eq!(answer, Picked::Chosen(folder));
    }
}
