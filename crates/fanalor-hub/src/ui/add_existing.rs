//! The Add existing form: a folder with a standalone project in it.

use std::path::PathBuf;

use fanalor_core::egui::{self, Ui};

use super::forms::Dialog;
use super::{HubWindow, PROBLEM};

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let Dialog::Add(form) = &mut window.dialog else {
        return;
    };
    let mut open = true;
    let mut add = false;
    egui::Window::new("Add existing project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            ui.label(
                "The project's folder: the one with its workspace Cargo.toml, game/ and editor/.",
            );
            ui.add(egui::TextEdit::singleline(&mut form.folder).desired_width(420.0));
            if let Some(error) = &form.error {
                ui.colored_label(PROBLEM, error);
            }
            add = ui
                .add_enabled(!form.folder.trim().is_empty(), egui::Button::new("Add"))
                .clicked();
        });
    if add {
        let folder = PathBuf::from(form.folder.trim());
        match window.hub.add_existing(&folder) {
            Ok(()) => window.dialog = Dialog::None,
            Err(e) => form.error = Some(e),
        }
    } else if !open {
        window.dialog = Dialog::None;
    }
}
