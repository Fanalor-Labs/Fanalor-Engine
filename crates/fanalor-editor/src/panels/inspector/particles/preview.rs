//! The preview's controls — restart, a burst — and the presets an emitter
//! of either dimension starts from.
//!
//! Restart and burst touch only the live particles, which a scene never
//! saves, so neither is an edit; a preset rewrites the emitter and is one
//! undo entry.

use fanalor_core::egui::{self, DragValue, RichText, Ui};

/// What a control asks of the emitter shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Control<P> {
    /// Its particles cleared, and it started again.
    Restart,
    /// This many at once.
    Burst(u32),
    /// Started from a preset — for the caller to apply to every selected
    /// emitter from its own, which keeps each one's texture and flipbook.
    Preset(P),
}

/// The controls, offering `presets` with their labels and what each
/// makes; the one used this frame.
pub(in super::super) fn show<P>(
    ui: &mut Ui,
    presets: impl IntoIterator<Item = (P, &'static str, &'static str)>,
    about: &str,
) -> Option<Control<P>> {
    let mut used = None;
    let count_id = ui.id().with("burst_count");
    let mut count: u32 = ui.ctx().data(|d| d.get_temp(count_id)).unwrap_or(20);
    ui.horizontal(|ui| {
        if ui
            .button("Restart")
            .on_hover_text("clear the particles and start again")
            .clicked()
        {
            used = Some(Control::Restart);
        }
        if ui
            .button("Burst")
            .on_hover_text("emit this many at once")
            .clicked()
        {
            used = Some(Control::Burst(count));
        }
        ui.add(DragValue::new(&mut count).range(1..=10_000));
        egui::ComboBox::from_id_salt("particle_preset")
            .selected_text("preset…")
            .show_ui(ui, |ui| {
                for (preset, label, makes) in presets {
                    let response = ui.selectable_label(false, label);
                    let response = if makes.is_empty() {
                        response
                    } else {
                        response.on_hover_text(makes)
                    };
                    if response.clicked() {
                        used = Some(Control::Preset(preset));
                    }
                }
            })
            .response
            .on_hover_text(about);
    });
    ui.ctx().data_mut(|d| {
        d.insert_temp(count_id, count);
    });
    ui.label(RichText::new("previews while selected, without playing").weak());
    used
}
