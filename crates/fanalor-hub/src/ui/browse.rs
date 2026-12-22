//! The forms' Browse… buttons: one folder dialog at a time
//! ([`crate::picker`]), its folder written into the field it was opened
//! for on the frame its answer comes, while the form it was opened from is
//! still open: one closed or opened anew meanwhile
//! ([`HubWindow::open_form`]) is not filled by it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fanalor_core::egui::{self, Ui};

use super::forms::Dialog;
use super::{HubWindow, WARNING};
use crate::picker::{FolderPicker, Picked, Picking};

/// How often the window looks for the dialog's answer while it is open,
/// with no input to wake it.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// A folder field a Browse… button fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderField {
    /// New project's "In folder".
    NewParent,
    /// New project's engine checkout.
    NewEngine,
    /// Add existing's project folder.
    AddFolder,
}

impl FolderField {
    /// The dialog's title.
    fn title(self) -> &'static str {
        match self {
            Self::NewParent => "The folder to make the project in",
            Self::NewEngine => "The engine repository's folder",
            Self::AddFolder => "The project's folder",
        }
    }

    /// Its text in `dialog`, when its form is the one open.
    fn text(self, dialog: &mut Dialog) -> Option<&mut String> {
        match (self, dialog) {
            (Self::NewParent, Dialog::New(form)) => Some(&mut form.parent),
            (Self::NewEngine, Dialog::New(form)) => Some(&mut form.engine_path),
            (Self::AddFolder, Dialog::Add(form)) => Some(&mut form.folder),
            _ => None,
        }
    }
}

/// The window's folder dialog: what opens it, the one open, and what the
/// last one could not do.
pub(super) struct Browsing {
    picker: Arc<dyn FolderPicker>,
    open: Option<OpenPick>,
    note: Option<(FolderField, String)>,
}

/// The dialog open.
struct OpenPick {
    field: FolderField,
    picking: Picking,
    /// Whether its form was closed or another opened since: its answer
    /// goes nowhere.
    orphaned: bool,
}

impl Browsing {
    pub(super) fn new(picker: Arc<dyn FolderPicker>) -> Self {
        Self {
            picker,
            open: None,
            note: None,
        }
    }
}

impl HubWindow {
    /// Opens `form` over the list (or closes the one open, with
    /// [`Dialog::None`]): what a folder dialog said of the last one is
    /// forgotten, and a dialog still open fills nothing when it answers.
    pub fn open_form(&mut self, form: Dialog) {
        self.dialog = form;
        self.browsing.note = None;
        if let Some(open) = &mut self.browsing.open {
            open.orphaned = true;
        }
    }

    /// Opens the folder dialog for `field`, starting in the folder it
    /// holds when that is one; nothing while a dialog is open already.
    /// Its answer is taken on a later frame ([`HubWindow::show`]).
    pub fn browse(&mut self, field: FolderField) {
        if self.browsing.open.is_some() {
            return;
        }
        let start = field
            .text(&mut self.dialog)
            .map(|text| PathBuf::from(text.trim()))
            .filter(|folder| folder.is_dir());
        self.browsing.note = None;
        match Picking::start(&self.browsing.picker, field.title(), start) {
            Ok(picking) => {
                self.browsing.open = Some(OpenPick {
                    field,
                    picking,
                    orphaned: false,
                });
            }
            Err(picked) => self.picked(field, picked),
        }
    }

    /// The field whose folder dialog is open.
    pub fn browsing(&self) -> Option<FolderField> {
        self.browsing.open.as_ref().map(|open| open.field)
    }

    /// Why `field`'s last dialog gave no folder, when it could not open.
    pub fn browse_note(&self, field: FolderField) -> Option<&str> {
        match &self.browsing.note {
            Some((noted, note)) if *noted == field => Some(note),
            _ => None,
        }
    }

    /// Takes the open dialog's answer when there is one; while there is
    /// none, has `ctx` draw again soon to look.
    pub(super) fn take_picked(&mut self, ctx: &egui::Context) {
        let Some(open) = &self.browsing.open else {
            return;
        };
        let (field, orphaned) = (open.field, open.orphaned);
        match open.picking.poll() {
            Some(picked) => {
                self.browsing.open = None;
                if orphaned {
                    log::info!("a folder dialog answered for a form closed meanwhile: {picked:?}");
                } else {
                    self.picked(field, picked);
                }
            }
            None => ctx.request_repaint_after(LOOK_AGAIN),
        }
    }

    fn picked(&mut self, field: FolderField, picked: Picked) {
        match picked {
            Picked::Chosen(folder) => match field.text(&mut self.dialog) {
                Some(text) => *text = shown(&folder),
                None => log::info!(
                    "{} was chosen for a field its form does not have",
                    folder.display()
                ),
            },
            Picked::Cancelled => {}
            Picked::Unavailable(why) => {
                log::warn!("{why}");
                self.browsing.note = Some((field, why));
            }
        }
    }
}

/// A folder as a field holds it.
fn shown(folder: &Path) -> String {
    folder.display().to_string()
}

/// A folder field: `text`, a Browse… button beside it, and why the last
/// dialog could not open under it. Whether Browse… was pressed.
pub(super) fn folder_field(
    browsing: &Browsing,
    field: FolderField,
    text: &mut String,
    hint: &str,
    ui: &mut Ui,
) -> bool {
    let mut pressed = false;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .hint_text(hint)
                    .desired_width(320.0),
            );
            let open = browsing.open.as_ref().map(|open| open.field);
            let button = ui.add_enabled(open.is_none(), egui::Button::new("Browse…"));
            pressed = button
                .on_disabled_hover_text("a folder dialog is open")
                .clicked();
            if open == Some(field) {
                ui.spinner();
            }
        });
        if let Some((noted, note)) = &browsing.note {
            if *noted == field {
                ui.colored_label(WARNING, note);
            }
        }
    });
    pressed
}
