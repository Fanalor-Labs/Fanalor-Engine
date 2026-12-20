//! The New project form: name, 2D or 3D, parent folder, engine version.

use std::path::PathBuf;

use fanalor_core::egui::{self, Ui};

use super::forms::{Dialog, NewForm};
use super::{HubWindow, PROBLEM};
use crate::engine::EngineSource;
use crate::generator::{Dimension, NewProject};
use crate::hub::{own_tag, Versions, ENGINE_REPOSITORY};

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let Dialog::New(form) = &mut window.dialog else {
        return;
    };
    let offered = window.hub.versions().offered(&own_tag());
    let mut open = true;
    let mut create = false;
    let mut again = false;
    let versions = window.hub.versions();
    egui::Window::new("New project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            create = fields(form, &offered, ui);
            if !form.local_engine {
                again = versions_note(versions, ui);
            }
        });
    if again {
        window.hub.fetch_versions(None);
    }
    if create {
        let request = request(form);
        match window.hub.create(request) {
            Ok(()) => window.dialog = Dialog::None,
            Err(e) => form_error(&mut window.dialog, e),
        }
    } else if !open {
        window.dialog = Dialog::None;
    }
}

fn form_error(dialog: &mut Dialog, error: String) {
    if let Dialog::New(form) = dialog {
        form.error = Some(error);
    }
}

/// The form's fields; whether Create was pressed.
fn fields(form: &mut NewForm, offered: &[String], ui: &mut Ui) -> bool {
    egui::Grid::new("hub-new")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label("Project name");
            ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("my-game"));
            ui.end_row();
            ui.label("Kind");
            ui.horizontal(|ui| {
                ui.radio_value(&mut form.three_d, false, "2D");
                ui.radio_value(&mut form.three_d, true, "3D");
            });
            ui.end_row();
            ui.label("In folder");
            ui.text_edit_singleline(&mut form.parent);
            ui.end_row();
            ui.label("Engine");
            ui.vertical(|ui| {
                ui.add_enabled_ui(!form.local_engine, |ui| version(&mut form.tag, offered, ui));
                ui.checkbox(
                    &mut form.local_engine,
                    "A local engine checkout (engine work)",
                );
                if form.local_engine {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.engine_path)
                            .hint_text("the engine repository's folder"),
                    );
                }
            });
            ui.end_row();
        });
    if !form.name.is_empty() {
        let folder = PathBuf::from(&form.parent).join(&form.name);
        ui.weak(format!("Made in {}", folder.display()));
    }
    if let Some(error) = &form.error {
        ui.colored_label(PROBLEM, error);
    }
    ui.add_enabled(!form.name.trim().is_empty(), egui::Button::new("Create"))
        .clicked()
}

/// What is known of the engine's versions, under a version field: being
/// read, or why they could not be, with a button to ask again; whether it
/// was pressed.
pub(super) fn versions_note(versions: &Versions, ui: &mut Ui) -> bool {
    match versions {
        Versions::Loading { .. } => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("reading versions…");
            });
            false
        }
        Versions::Failed { error, .. } => {
            ui.colored_label(
                super::WARNING,
                format!("The engine's versions could not be read: {error}. This Hub's own is offered; another can be typed."),
            );
            ui.button("Ask again").clicked()
        }
        _ => false,
    }
}

/// A tag field with the versions on offer beside it.
pub(super) fn version(tag: &mut String, offered: &[String], ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(tag).desired_width(120.0));
        egui::ComboBox::from_id_salt("hub-versions")
            .selected_text("versions")
            .show_ui(ui, |ui| {
                for offer in offered {
                    ui.selectable_value(tag, offer.clone(), offer);
                }
            });
    });
}

fn request(form: &NewForm) -> NewProject {
    NewProject {
        name: form.name.trim().to_owned(),
        dimension: if form.three_d {
            Dimension::D3
        } else {
            Dimension::D2
        },
        parent: PathBuf::from(form.parent.trim()),
        engine: if form.local_engine {
            EngineSource::Path(PathBuf::from(form.engine_path.trim()))
        } else {
            EngineSource::Git {
                url: ENGINE_REPOSITORY.to_owned(),
                tag: form.tag.trim().to_owned(),
            }
        },
    }
}
