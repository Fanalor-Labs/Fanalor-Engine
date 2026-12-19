//! The Upgrade engine form: the versions the engine's repository has, or
//! one typed.

use fanalor_core::egui::{self, Ui};

use super::forms::Dialog;
use super::new_project::version;
use super::{HubWindow, PROBLEM};
use crate::hub::{own_tag, Versions};

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let offered = window.hub.versions().offered(&own_tag());
    let failed = match window.hub.versions() {
        Versions::Failed { error, .. } => Some(error.clone()),
        _ => None,
    };
    let Dialog::Upgrade(form) = &mut window.dialog else {
        return;
    };
    let mut open = true;
    let mut upgrade = false;
    egui::Window::new(format!("Upgrade {}", form.name))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            ui.label(format!("At {}. Move it to:", form.from));
            version(&mut form.tag, &offered, ui);
            if let Some(error) = &failed {
                ui.weak(format!("The engine's versions could not be read ({error}); type one."));
            }
            ui.label("Its Cargo.toml's fanalor-* tags are rewritten, then cargo update, cargo xtask migrate and a build run. A project with uncommitted changes is refused, so git can undo it.");
            if let Some(error) = &form.error {
                ui.colored_label(PROBLEM, error);
            }
            let changed = !form.tag.trim().is_empty() && form.tag.trim() != form.from;
            upgrade = ui
                .add_enabled(changed, egui::Button::new("Upgrade"))
                .clicked();
        });
    if upgrade {
        let (project, tag) = (form.project.clone(), form.tag.trim().to_owned());
        match window.hub.upgrade(&project, &tag) {
            Ok(()) => window.dialog = Dialog::None,
            Err(e) => {
                if let Dialog::Upgrade(form) = &mut window.dialog {
                    form.error = Some(e);
                }
            }
        }
    } else if !open {
        window.dialog = Dialog::None;
    }
}
