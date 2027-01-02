//! The New project form: name, 2D or 3D, parent folder, engine version,
//! and under Advanced an engine checkout in its place.

use std::path::PathBuf;

use fanalor_core::egui::{self, Ui};

use super::browse::{folder_field, Browsing, FolderField};
use super::forms::{Dialog, NewForm};
use super::{HubWindow, PROBLEM};
use crate::engine::EngineSource;
use crate::generator::{engines, given_title, Generator, NewProject};
use crate::hub::{release, Hub, Versions};

/// What the Package field is for, under it.
const PACKAGE_HELP: &str = "The game's crate and folder name, made from the name above. Type one to choose it yourself — for a name with no Latin letters, say: lowercase a–z, digits and single dashes. Cleared, it follows the name again.";

/// What the engine checkout is for, under its box.
const LOCAL_ENGINE_HELP: &str = "For changing the engine itself: the project builds against the engine's source in a folder on this machine instead of a released version. Leave it off to make a game.";

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let Dialog::New(form) = &mut window.dialog else {
        return;
    };
    let hub = &window.hub;
    let engines = hub.new_engines();
    let mut open = true;
    let mut pressed = Pressed::default();
    let browsing = &window.browsing;
    egui::Window::new("New project")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            pressed = fields(form, hub, browsing, &engines.tags, ui);
            if !form.local_engine {
                pressed.again = versions_note(hub.versions(), &engines.tags, ui);
                if engines.others {
                    ui.weak(others_note());
                }
            }
        });
    let request = match pressed.create.then(|| request(form, hub.generator())) {
        Some(Ok(request)) => Some(request),
        Some(Err(why)) => {
            form.error = Some(why);
            None
        }
        None => None,
    };
    if pressed.again {
        window.hub.fetch_versions(None);
    }
    if let Some(field) = pressed.browse {
        window.browse(field);
    }
    if let Some(request) = request {
        match window.hub.create(request) {
            Ok(()) => window.open_form(Dialog::None),
            Err(e) => form_error(&mut window.dialog, e),
        }
    } else if !open {
        window.open_form(Dialog::None);
    }
}

/// The form's buttons pressed this frame.
#[derive(Default)]
struct Pressed {
    create: bool,
    again: bool,
    browse: Option<FolderField>,
}

fn form_error(dialog: &mut Dialog, error: String) {
    if let Dialog::New(form) = dialog {
        form.error = Some(error);
    }
}

/// The form's fields; the buttons pressed.
fn fields(
    form: &mut NewForm,
    hub: &Hub,
    browsing: &Browsing,
    offered: &[String],
    ui: &mut Ui,
) -> Pressed {
    let mut pressed = Pressed::default();
    let folder = form
        .package(hub.generator())
        .and_then(|package| free_folder(&form.parent, &package));
    egui::Grid::new("hub-new")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label("Name");
            ui.vertical(|ui| {
                ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("My Game"));
                name_note(form, &folder, ui);
            });
            ui.end_row();
            ui.label("Kind");
            ui.horizontal(|ui| {
                ui.radio_value(&mut form.three_d, false, "2D");
                ui.radio_value(&mut form.three_d, true, "3D");
            });
            ui.end_row();
            ui.label("In folder");
            if folder_field(browsing, FolderField::NewParent, &mut form.parent, "", ui) {
                pressed.browse = Some(FolderField::NewParent);
            }
            ui.end_row();
            ui.label("Engine");
            ui.add_enabled_ui(!form.local_engine, |ui| version(&mut form.tag, offered, ui));
            ui.end_row();
        });
    egui::CollapsingHeader::new(advanced_title(form))
        .id_salt("hub-new-advanced")
        .default_open(form.local_engine || form.package_typed)
        .show(ui, |ui| {
            if let Some(field) = advanced(form, browsing, ui) {
                pressed.browse = Some(field);
            }
        });
    // A checkout's files are read by Create, not every frame.
    let engine = if form.local_engine {
        Ok(())
    } else {
        hub.check_engine(&release(&form.tag))
    };
    if let Err(why) = &engine {
        ui.colored_label(PROBLEM, why);
    }
    if let Ok(folder) = &folder {
        ui.weak(format!("Made in {}", folder.display()));
    }
    if let Some(error) = &form.error {
        ui.colored_label(PROBLEM, error);
    }
    pressed.create = ui
        .add_enabled(
            folder.is_ok() && engine.is_ok(),
            egui::Button::new("Create"),
        )
        .clicked();
    pressed
}

/// The folder `package` would be made in under `parent`; refused when
/// something is there already, as Create would refuse it.
fn free_folder(parent: &str, package: &str) -> Result<PathBuf, String> {
    let folder = PathBuf::from(parent.trim()).join(package);
    if folder.exists() {
        return Err(format!("{} is there already", folder.display()));
    }
    Ok(folder)
}

/// Under the name: the package it makes, or why the project cannot be
/// made from it.
fn name_note(form: &NewForm, folder: &Result<PathBuf, String>, ui: &mut Ui) {
    match folder {
        Ok(_) if form.typed_package().is_some() => {
            ui.weak(format!("package: {} (typed)", form.package.trim()));
        }
        Ok(_) => {
            ui.weak(format!("package: {}", form.package));
        }
        Err(why) if !form.name.is_empty() => {
            ui.colored_label(PROBLEM, why);
        }
        Err(_) => {
            ui.weak("a title, in your own words");
        }
    }
}

/// The fold's title, naming what in it is not the default, so folding it
/// hides nothing that is on.
fn advanced_title(form: &NewForm) -> String {
    let mut on = Vec::new();
    if form.local_engine {
        on.push("local engine on");
    }
    if form.typed_package().is_some() {
        on.push("package typed");
    }
    if on.is_empty() {
        "Advanced".to_owned()
    } else {
        format!("Advanced ({})", on.join(", "))
    }
}

/// What is under Advanced: the package, typed in place of the one made
/// from the name, and the engine checkout. The Browse… pressed.
fn advanced(form: &mut NewForm, browsing: &Browsing, ui: &mut Ui) -> Option<FolderField> {
    ui.horizontal(|ui| {
        ui.label("Package");
        let typed = ui.add(egui::TextEdit::singleline(&mut form.package).desired_width(200.0));
        if typed.changed() {
            form.package_typed = true;
        }
    });
    ui.weak(PACKAGE_HELP);
    ui.checkbox(
        &mut form.local_engine,
        "Use a local engine checkout instead (engine work)",
    )
    .on_hover_text(LOCAL_ENGINE_HELP);
    ui.weak(LOCAL_ENGINE_HELP);
    if !form.local_engine {
        return None;
    }
    let field = FolderField::NewEngine;
    let hint = "the engine repository's folder";
    folder_field(browsing, field, &mut form.engine_path, hint, ui).then_some(field)
}

/// What is known of the engine's versions, under a version field: being
/// read, or why they could not be and what is `offered` all the same, with a
/// button to ask again; whether it was pressed.
pub(super) fn versions_note(versions: &Versions, offered: &[String], ui: &mut Ui) -> bool {
    match versions {
        Versions::Loading { .. } => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("reading versions…");
            });
            false
        }
        Versions::Failed { error, .. } => {
            let known = offered.first().map_or_else(
                || "None is offered; one can be typed".to_owned(),
                |tag| format!("{tag} is offered; another can be typed"),
            );
            ui.colored_label(
                super::WARNING,
                format!("The engine's versions could not be read: {error}. {known}."),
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

/// The project the form asks for; why not, when its name cannot be one.
pub(super) fn request(form: &mut NewForm, generator: &dyn Generator) -> Result<NewProject, String> {
    let name = form.package(generator)?;
    Ok(NewProject {
        title: given_title(&form.name, &name),
        name,
        dimension: form.dimension(),
        parent: PathBuf::from(form.parent.trim()),
        engine: if form.local_engine {
            EngineSource::Path(PathBuf::from(form.engine_path.trim()))
        } else {
            release(&form.tag)
        },
    })
}

/// Why some of the engine's versions are not on offer.
fn others_note() -> String {
    format!(
        "New projects here are for engine {}. For another version, make the project with that version's own Hub; this one opens and upgrades it all the same.",
        engines()
    )
}
