//! The Browse… buttons, headless, their folder dialog a stand-in that
//! answers only when the test lets it: the answer fills the field on a
//! later frame, a cancel leaves it, no dialog is said under it, and a form
//! closed or opened anew meanwhile is not filled.

mod ui_frames;

use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use fanalor_core::egui;
use fanalor_hub::picker::{FolderPicker, Picked};
use fanalor_hub::ui::{AddForm, Dialog, FolderField, HubWindow, NewForm};
use fanalor_testkit::scratch_root;
use ui_frames::{click, frame, has, hub, new_form};

/// Answers each dialog with what the test sends, when it sends it.
struct Gated(Mutex<Receiver<Picked>>);

impl FolderPicker for Gated {
    fn pick(&self, _: &str, _: Option<&Path>) -> Picked {
        let gate = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        gate.recv().unwrap_or(Picked::Cancelled)
    }
}

/// A window whose dialogs answer what is sent down the returned sender.
fn gated(root: &Path) -> (HubWindow, Sender<Picked>) {
    let (send, gate) = mpsc::channel();
    let picker = Arc::new(Gated(Mutex::new(gate)));
    (
        HubWindow::with_picker(hub(root, Arc::default()), picker),
        send,
    )
}

/// Draws frames until the dialog's answer is taken; the limit only stops
/// a test that would hang.
fn until_answered(ctx: &egui::Context, window: &mut HubWindow) -> Vec<(String, egui::Rect)> {
    let limit = Instant::now() + Duration::from_secs(30);
    loop {
        frame(ctx, window, Vec::new());
        if window.browsing().is_none() {
            return frame(ctx, window, Vec::new());
        }
        assert!(Instant::now() < limit, "the answer was never taken");
        std::thread::yield_now();
    }
}

#[test]
fn browse_fills_the_folder_on_a_later_frame_and_a_cancel_leaves_it() {
    let root = scratch_root();
    let chosen = root.join("Proyectos");
    let (mut window, answer) = gated(&root);
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    let ctx = egui::Context::default();

    click(&ctx, &mut window, "Browse…");
    assert_eq!(window.browsing(), Some(FolderField::NewParent));
    let before = new_form(&window).parent.clone();
    for _ in 0..3 {
        frame(&ctx, &mut window, Vec::new());
    }
    assert_eq!(new_form(&window).parent, before, "not answered yet");
    window.browse(FolderField::NewEngine);
    assert_eq!(
        window.browsing(),
        Some(FolderField::NewParent),
        "one dialog at a time"
    );
    answer.send(Picked::Chosen(chosen.clone())).expect("sent");
    until_answered(&ctx, &mut window);
    assert_eq!(new_form(&window).parent, chosen.display().to_string());

    window.browse(FolderField::NewParent);
    answer.send(Picked::Cancelled).expect("sent");
    until_answered(&ctx, &mut window);
    assert_eq!(new_form(&window).parent, chosen.display().to_string());
    assert_eq!(window.browse_note(FolderField::NewParent), None);
}

#[test]
fn no_dialog_is_said_under_its_field_until_a_form_is_opened() {
    let root = scratch_root();
    let (mut window, answer) = gated(&root);
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    let ctx = egui::Context::default();

    window.browse(FolderField::NewParent);
    answer
        .send(Picked::Unavailable("no dialog here".to_owned()))
        .expect("sent");
    let texts = until_answered(&ctx, &mut window);
    assert_eq!(
        window.browse_note(FolderField::NewParent),
        Some("no dialog here")
    );
    assert!(has(&texts, "no dialog here"), "said: {texts:?}");

    window.open_form(Dialog::None);
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    let texts = frame(&ctx, &mut window, Vec::new());
    assert_eq!(window.browse_note(FolderField::NewParent), None);
    assert!(!has(&texts, "no dialog here"), "{texts:?}");
}

#[test]
fn a_form_closed_and_opened_anew_while_its_dialog_is_open_is_not_filled() {
    let root = scratch_root();
    let (mut window, answer) = gated(&root);
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    let ctx = egui::Context::default();

    window.browse(FolderField::NewParent);
    window.open_form(Dialog::None);
    window.open_form(Dialog::New(NewForm::new(&root, "v0.6.0")));
    frame(&ctx, &mut window, Vec::new());
    assert_eq!(
        window.browsing(),
        Some(FolderField::NewParent),
        "the dialog is still open: no second one"
    );
    answer
        .send(Picked::Chosen(root.join("elsewhere")))
        .expect("sent");
    until_answered(&ctx, &mut window);
    assert_eq!(new_form(&window).parent, root.display().to_string());
}

#[test]
fn browse_fills_add_existing_s_folder() {
    let root = scratch_root();
    let (mut window, answer) = gated(&root);
    window.open_form(Dialog::Add(AddForm::default()));
    let ctx = egui::Context::default();
    click(&ctx, &mut window, "Browse…");
    answer
        .send(Picked::Chosen(root.join("cloned")))
        .expect("sent");
    until_answered(&ctx, &mut window);
    let Dialog::Add(form) = &window.dialog else {
        panic!("the Add form stays open");
    };
    assert_eq!(form.folder, root.join("cloned").display().to_string());
}
