//! The Add existing form: a folder with a standalone project in it.

use std::path::PathBuf;

use fanalor_core::egui::{self, Ui};

use super::browse::{folder_field, FolderField};
use super::forms::Dialog;
use super::{HubWindow, PROBLEM};

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let Dialog::Add(form) = &mut window.dialog else {
        return;
    };
    let mut open = true;
    let mut add = false;
    let mut browse = false;
    let browsing = &window.browsing;
    egui::Window::new("Add existing project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            ui.label(
                "The project's folder: the one with its workspace Cargo.toml, game/ and editor/.",
            );
            browse = folder_field(browsing, FolderField::AddFolder, &mut form.folder, "", ui);
            if let Some(error) = &form.error {
                ui.colored_label(PROBLEM, error);
            }
            add = ui
                .add_enabled(!form.folder.trim().is_empty(), egui::Button::new("Add"))
                .clicked();
        });
    let folder = add.then(|| PathBuf::from(form.folder.trim()));
    if browse {
        window.browse(FolderField::AddFolder);
    }
    if let Some(folder) = folder {
        match window.hub.add_existing(&folder) {
            Ok(()) => window.open_form(Dialog::None),
            Err(e) => {
                if let Dialog::Add(form) = &mut window.dialog {
                    form.error = Some(e);
                }
            }
        }
    } else if !open {
        window.open_form(Dialog::None);
    }
}
