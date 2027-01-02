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

/// How tall the list of what is left by hand grows before it scrolls: the
/// errors and the output stay in sight under any number of lines.
const BY_HAND_HEIGHT: f32 = 90.0;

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
        Some(state) => running(task, state, hub.by_hand(&project), ui),
    }
    if cancel {
        hub.cancel(&project);
    }
}

fn running(task: &Task, state: &JobState, left: &[String], ui: &mut Ui) {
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
    by_hand(left, ui);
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

/// What the upgrade left to change by hand, in a list of its own that scrolls.
fn by_hand(left: &[String], ui: &mut Ui) {
    if left.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(format!(
            "{} to change by hand; `cargo xtask migrate --check` in the project lists them too",
            left.len()
        ));
        if ui.button("Copy list").clicked() {
            ui.ctx().copy_text(left.join("\n"));
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("by-hand")
        .auto_shrink([false, true])
        .max_height(BY_HAND_HEIGHT)
        .show(ui, |ui| {
            for line in left {
                ui.add(
                    egui::Label::new(RichText::new(line).color(PROBLEM))
                        .selectable(true)
                        .wrap(),
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How tall `count` lines left by hand are in a window 600 points wide.
    fn height(count: usize) -> f32 {
        let left = vec!["a.material.ron: 6 textures, and how to write them ".repeat(6); count];
        let mut height = 0.0;
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 800.0));
        // A scroll area knows its content's height from the frame before.
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| {
                let top = ui.cursor().top();
                by_hand(&left, ui);
                height = ui.cursor().top() - top;
            });
        }
        height
    }

    #[test]
    fn sixty_lines_left_by_hand_are_as_tall_as_their_list_may_be_and_none_take_no_room() {
        assert_eq!(height(0), 0.0);
        let (one, sixty) = (height(1), height(60));
        assert!(one > 30.0 && one <= sixty, "{one} {sixty}");
        assert!(sixty < BY_HAND_HEIGHT + 50.0, "{sixty}");
    }
}
