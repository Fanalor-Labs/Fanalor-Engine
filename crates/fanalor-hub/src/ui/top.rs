//! The top of the window: what this is, the three actions, whether Rust is
//! installed, and the notice.

use fanalor_core::egui::{self, RichText, Ui};

use super::forms::{default_parent, AddForm, Dialog, NewForm};
use super::{HubWindow, PROBLEM};
use crate::hub::own_tag;

pub(super) fn show(window: &mut HubWindow, ui: &mut Ui) {
    let rust = window.hub.toolchain().is_ok();
    ui.horizontal(|ui| {
        ui.heading("Fanalor Hub");
        ui.weak(format!("engine {}", own_tag()));
        ui.separator();
        let new = ui
            .add_enabled(rust, egui::Button::new("New project…"))
            .on_disabled_hover_text("install Rust first");
        if new.clicked() {
            let recent = window
                .hub
                .rows()
                .first()
                .map(|row| row.project.folder.as_path());
            window.open_form(Dialog::New(NewForm::new(
                &default_parent(recent),
                &own_tag(),
            )));
            window.hub.fetch_versions(None);
        }
        if ui.button("Add existing…").clicked() {
            window.open_form(Dialog::Add(AddForm::default()));
        }
        if ui.button("Refresh").clicked() {
            window.hub.refresh();
        }
    });
    if let Err(missing) = window.hub.toolchain() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.colored_label(PROBLEM, RichText::new("Rust is not installed").strong());
            ui.label(format!(
                "Fanalor Hub builds each project's editor with Rust's cargo. {} Nothing is built until it is installed.",
                missing.to_string().lines().next().unwrap_or_default()
            ));
            ui.add(egui::Label::new(missing.instructions).selectable(true));
        });
    }
    if let Some(reason) = window.hub.read_only() {
        ui.colored_label(
            super::WARNING,
            format!("The project list is read-only: nothing is saved to it. {reason}"),
        );
    }
    let mut dismissed = false;
    if let Some(notice) = window.hub.notice() {
        ui.horizontal(|ui| {
            let text = RichText::new(&notice.text);
            let text = if notice.problem {
                text.color(PROBLEM)
            } else {
                text
            };
            ui.add(egui::Label::new(text).selectable(true).wrap());
            dismissed = ui.small_button("✕").on_hover_text("dismiss").clicked();
        });
    }
    if dismissed {
        window.hub.dismiss_notice();
    }
    ui.add_space(2.0);
}
