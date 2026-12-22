//! The list of projects: each with its engine, its folder, when it was
//! last opened and what can be done with it. A missing project says so
//! and offers only to leave the list.

use fanalor_core::egui::{self, RichText, Ui};

use super::forms::{Dialog, UpgradeForm};
use super::{HubWindow, PROBLEM, WARNING};
use crate::hub::{Hub, Purpose, Row};
use crate::projects::{ago, now};

/// What a row asked for this frame, applied after the list is drawn.
enum Asked {
    Open,
    Upgrade,
    Remove,
    Details,
}

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    if window.hub.rows().is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                "No projects yet: make one with New project, or add a folder with Add existing.",
            );
        });
        return;
    }
    let time = now();
    let mut asked = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("hub-projects")
            .num_columns(4)
            .striped(true)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                for header in ["Project", "Engine", "Last opened", ""] {
                    ui.strong(header);
                }
                ui.end_row();
                for row in window.hub.rows() {
                    if let Some(action) = draw_row(&window.hub, row, time, ui) {
                        asked = Some((row.clone(), action));
                    }
                    ui.end_row();
                }
            });
    });
    let Some((row, action)) = asked else {
        return;
    };
    let folder = row.project.folder.clone();
    match action {
        Asked::Open => window.hub.open(&folder),
        Asked::Remove => {
            if let Err(e) = window.hub.remove(&folder) {
                window.hub.tell(true, e);
            }
        }
        Asked::Details => window.hub.focus = Some(folder),
        Asked::Upgrade => {
            let (from, url) = match &row.layout {
                Ok(layout) => match &layout.engine {
                    crate::engine::EngineSource::Git { url, tag } => {
                        (tag.clone(), Some(url.clone()))
                    }
                    crate::engine::EngineSource::Path(_) => ("path".to_owned(), None),
                },
                Err(_) => (String::new(), None),
            };
            window.hub.fetch_versions(url.as_deref());
            window.open_form(Dialog::Upgrade(UpgradeForm {
                in_git: crate::git::repository_of(&folder).is_some(),
                project: folder,
                name: row.project.name.clone(),
                tag: from.clone(),
                from,
                url,
                without_git: false,
                error: None,
            }));
        }
    }
}

/// How wide a folder's path is drawn before it is cut short with `…`; the
/// whole path is its tooltip.
const FOLDER_WIDTH: f32 = 340.0;

fn draw_row(hub: &Hub, row: &Row, time: u64, ui: &mut Ui) -> Option<Asked> {
    ui.vertical(|ui| {
        ui.set_max_width(FOLDER_WIDTH);
        ui.strong(&row.project.name);
        let folder = row.project.folder.display().to_string();
        let path = RichText::new(&folder).monospace().small().weak();
        ui.add(egui::Label::new(path).truncate())
            .on_hover_text(folder);
    });
    match &row.layout {
        Ok(layout) => {
            ui.label(layout.engine.label());
        }
        Err(_) if row.is_missing() => {
            ui.colored_label(PROBLEM, "missing")
                .on_hover_text("its folder is gone: moved, renamed or deleted");
        }
        Err(problem) => {
            ui.colored_label(WARNING, "not a project")
                .on_hover_text(problem.to_string());
        }
    }
    ui.label(ago(row.project.last_opened, time));
    let mut asked = None;
    ui.horizontal(|ui| {
        if row.is_missing() {
            if ui
                .button("Remove from list")
                .on_hover_text("its folder is not touched")
                .clicked()
            {
                asked = Some(Asked::Remove);
            }
            return;
        }
        asked = actions(hub, row, ui);
    });
    asked
}

fn actions(hub: &Hub, row: &Row, ui: &mut Ui) -> Option<Asked> {
    let folder = &row.project.folder;
    let mut asked = None;
    let busy = hub.task(folder).filter(|task| !task.is_finished());
    let rust = hub.toolchain().is_ok();
    let usable = row.layout.is_ok();
    if let Some(editor) = hub.editor(folder) {
        ui.weak(format!("open (process {})", editor.id()));
    } else if ui
        .add_enabled(rust && usable, egui::Button::new("Open"))
        .on_disabled_hover_text(if rust {
            "not a standalone project"
        } else {
            "install Rust first"
        })
        .clicked()
    {
        asked = Some(Asked::Open);
    }
    let tagged = matches!(&row.layout, Ok(layout) if layout.engine.tag().is_some());
    let upgrade = ui
        .add_enabled(
            rust && tagged && busy.is_none(),
            egui::Button::new("Upgrade engine…"),
        )
        .on_disabled_hover_text("needs Rust, a project on a tagged engine, and no build running");
    if upgrade.clicked() {
        asked = Some(Asked::Upgrade);
    }
    if ui
        .button("Remove from list")
        .on_hover_text("its folder is not touched")
        .clicked()
    {
        asked = Some(Asked::Remove);
    }
    if let Some(task) = hub.task(folder) {
        let status = status(task);
        let label = match task.state().and_then(|s| s.outcome.as_ref()) {
            Some(Err(_)) => RichText::new(status).color(PROBLEM),
            _ => RichText::new(status),
        };
        if !task.is_finished() {
            ui.spinner();
        }
        if ui
            .link(label)
            .on_hover_text("show its output below")
            .clicked()
        {
            asked = Some(Asked::Details);
        }
    }
    asked
}

/// A task in a few words, for its row.
fn status(task: &crate::hub::Task) -> String {
    if task.is_waiting() {
        return "waiting for another build…".to_owned();
    }
    let Some(state) = task.state() else {
        return "cancelled".to_owned();
    };
    match &state.outcome {
        Some(Ok(_)) if task.purpose() == Purpose::Open => "opened".to_owned(),
        Some(Ok(_)) => "ready".to_owned(),
        Some(Err(_)) => "failed — see below".to_owned(),
        None if state.total > 0 => format!("{} {}/{}", task.title(), state.done, state.total),
        None => task.title().to_owned(),
    }
}
