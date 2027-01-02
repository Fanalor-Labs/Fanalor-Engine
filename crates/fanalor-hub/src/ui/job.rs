//! The job panel: the focused project's build — its step, its progress in
//! crates, its compiler errors as a terminal shows them, readable and
//! copyable — and how it ended.

use fanalor_core::egui::{self, RichText, Ui};

use super::PROBLEM;
use crate::hub::{Hub, Task};
use crate::jobs::JobState;

/// Lines of output the panel shows; the job keeps more, which Copy output
/// copies.
const SHOWN_LINES: usize = 400;

pub(super) fn show(hub: &mut Hub, ui: &mut Ui) {
    let Some(task) = hub.focused_task() else {
        ui.weak("Open, make or upgrade a project to see its build here.");
        return;
    };
    let project = task.project().to_owned();
    let mut cancel = false;
    ui.horizontal(|ui| {
        ui.strong(task.title());
        ui.weak(project.display().to_string());
        if !task.is_finished() && ui.button("Cancel").clicked() {
            cancel = true;
        }
    });
    match task.state() {
        None if task.is_waiting() => {
            ui.label("Waiting: another project is building in the same engine version's folder.");
        }
        None => {
            ui.label("Cancelled.");
        }
        Some(state) => running(task, state, ui),
    }
    if cancel {
        hub.cancel(&project);
    }
}

fn running(task: &Task, state: &JobState, ui: &mut Ui) {
    ui.label(&state.step);
    if state.total > 0 {
        let fraction = state.done as f32 / state.total as f32;
        let text = format!("{} of {} crates", state.done, state.total);
        ui.add(egui::ProgressBar::new(fraction).text(text));
    }
    match &state.outcome {
        Some(Err(error)) => {
            ui.colored_label(PROBLEM, RichText::new("Failed").strong());
            ui.add(egui::Label::new(error.as_str()).selectable(true).wrap());
        }
        Some(Ok(_)) if task.opens() => {
            ui.label("Built, and its editor launched.");
        }
        Some(Ok(_)) => {
            ui.label("Built: Open starts its editor at once.");
        }
        None => {}
    }
    if state.by_hand().next().is_some() {
        ui.label("To change by hand, in the project (guide, chapter 3, Coming from…):");
        for line in state.by_hand() {
            ui.add(
                egui::Label::new(RichText::new(line).color(PROBLEM))
                    .selectable(true)
                    .wrap(),
            );
        }
    }
    ui.horizontal(|ui| {
        if !state.errors.is_empty() && ui.button("Copy errors").clicked() {
            ui.ctx().copy_text(state.errors.join("\n"));
        }
        if !state.output.is_empty() && ui.button("Copy output").clicked() {
            ui.ctx().copy_text(state.output.join("\n"));
        }
    });
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for error in &state.errors {
                let mut text = error.as_str();
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .code_editor()
                        .desired_width(f32::INFINITY),
                );
            }
            egui::CollapsingHeader::new(format!("Output ({} lines)", state.output.len()))
                .default_open(state.errors.is_empty() && state.outcome.is_some())
                .show(ui, |ui| {
                    let from = state.output.len().saturating_sub(SHOWN_LINES);
                    let joined = state.output[from..].join("\n");
                    let mut text = joined.as_str();
                    ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
        });
}
