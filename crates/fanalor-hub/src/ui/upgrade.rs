//! The Upgrade engine form: the versions the engine's repository has, or
//! one typed.

use fanalor_core::egui::{self, Ui};

use super::forms::Dialog;
use super::new_project::{version, versions_note};
use super::{HubWindow, PROBLEM};
use crate::hub::{released_tag, NOT_IN_GIT};
use crate::upgrade::relock;

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let offered = window.hub.versions().offered(&released_tag());
    let versions = window.hub.versions();
    let Dialog::Upgrade(form) = &mut window.dialog else {
        return;
    };
    let mut open = true;
    let mut upgrade = false;
    let mut again = false;
    egui::Window::new(format!("Upgrade {}", form.name))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            ui.label(format!("At {}. Move it to:", form.from));
            version(&mut form.tag, &offered, ui);
            again = versions_note(versions, &offered, ui);
            ui.label(lock_note(form.tag.trim()));
            if form.in_git {
                ui.label("A project with uncommitted changes is refused, so git can undo it.");
            } else {
                ui.colored_label(
                    super::WARNING,
                    format!("Not upgraded until you agree: {NOT_IN_GIT}."),
                );
                ui.checkbox(
                    &mut form.without_git,
                    "Upgrade it without git, with a backup",
                );
            }
            if let Some(error) = &form.error {
                ui.colored_label(PROBLEM, error);
            }
            let changed = !form.tag.trim().is_empty() && form.tag.trim() != form.from;
            let agreed = form.in_git || form.without_git;
            upgrade = ui
                .add_enabled(changed && agreed, egui::Button::new("Upgrade"))
                .clicked();
        });
    if again {
        let url = form.url.clone();
        window.hub.fetch_versions(url.as_deref());
        return;
    }
    if upgrade {
        let (project, tag) = (form.project.clone(), form.tag.trim().to_owned());
        match window.hub.upgrade(&project, &tag, form.without_git) {
            Ok(()) => window.open_form(Dialog::None),
            Err(e) => {
                if let Dialog::Upgrade(form) = &mut window.dialog {
                    form.error = Some(e);
                }
            }
        }
    } else if !open {
        window.open_form(Dialog::None);
    }
}

/// What the upgrade does to the project's `Cargo.lock` when it moves to
/// `tag`: this Hub carries its own release's lock; another tag's is read
/// from the engine's repository, and kept as it is when it cannot be.
fn lock_note(tag: &str) -> String {
    let steps = "then cargo xtask migrate and a build run.";
    if relock::own_tag().as_deref() == Some(tag) {
        format!("Its Cargo.toml's fanalor-* tags are rewritten and its Cargo.lock takes the engine's {tag} lock, which this Hub carries; {steps}")
    } else {
        format!(
            "Its Cargo.toml's fanalor-* tags are rewritten and its Cargo.lock takes the engine's at {tag}, read from the engine's repository — when it cannot be read, the project's lock is kept and the job says what that risks; {steps}"
        )
    }
}
