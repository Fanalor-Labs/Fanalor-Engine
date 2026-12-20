//! The Hub's window: the list of projects, the job panel under it, and
//! the forms for a new project, an existing one and an upgrade.
//!
//! egui, drawn through `fanalor-core`'s window as the editor is; the
//! window holds the [`Hub`] and the forms' text, and nothing it draws
//! holds anything else.

mod add_existing;
mod forms;
mod job;
mod list;
mod new_project;
mod top;
mod upgrade;

use fanalor_core::egui::{self, Color32, Ui};

pub use forms::{AddForm, Dialog, NewForm, UpgradeForm};

use crate::hub::Hub;

/// A problem's colour: a missing project, a failed build, a notice.
pub const PROBLEM: Color32 = Color32::from_rgb(235, 100, 90);

/// A warning's colour: a folder that is no project any more.
pub const WARNING: Color32 = Color32::from_rgb(230, 170, 60);

/// The window: the Hub and the form open over it.
pub struct HubWindow {
    /// The Hub it shows.
    pub hub: Hub,
    /// The form open, if any.
    pub dialog: Dialog,
}

impl HubWindow {
    /// The window over `hub`, no form open.
    pub fn new(hub: Hub) -> Self {
        Self {
            hub,
            dialog: Dialog::None,
        }
    }

    /// One frame: takes in what the jobs did, then lays the window out in
    /// `ui`, the root.
    pub fn frame(&mut self, ui: &mut Ui) {
        self.hub.poll();
        self.show(ui);
    }

    /// Lays the window out, without polling: a screenshot's frame.
    pub fn show(&mut self, ui: &mut Ui) {
        egui::Panel::top("hub-top").show(ui, |ui| top::show(self, ui));
        egui::Panel::bottom("hub-job")
            .resizable(true)
            .default_size(220.0)
            .show(ui, |ui| job::show(&mut self.hub, ui));
        egui::CentralPanel::default().show(ui, |ui| list::show(self, ui));
        match &mut self.dialog {
            Dialog::None => {}
            Dialog::New(_) => new_project::show(self, ui),
            Dialog::Add(_) => add_existing::show(self, ui),
            Dialog::Upgrade(_) => upgrade::show(self, ui),
        }
    }
}
