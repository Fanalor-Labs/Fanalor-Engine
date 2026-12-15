//! The selected event's popup: its name, its argument, its time and the
//! weight it needs to fire, and its removal.

use fanalor_core::egui::{self, DragValue, PopupCloseBehavior, Rect, RichText, Ui};
use fanalor_scene::AnimationClip;

use super::events::resort;
use crate::timeline::Timeline;

/// The popup beside the selected event's flag at `anchor`, opened this
/// frame when `opened`. Answers whether the clip changed.
pub(super) fn show(
    ui: &Ui,
    timeline: &mut Timeline,
    clip: &mut AnimationClip,
    anchor: Rect,
    opened: bool,
) -> bool {
    let Some(index) = timeline.event.filter(|&e| e < clip.events.len()) else {
        timeline.event = None;
        timeline.event_popup = false;
        return false;
    };
    let mut open = timeline.event_popup || opened;
    let mut changed = false;
    let mut retimed = false;
    let mut delete = false;
    let event = &mut clip.events[index];
    egui::Popup::new(
        ui.id().with("timeline_event_popup"),
        ui.ctx().clone(),
        anchor,
        ui.layer_id(),
    )
    .open_bool(&mut open)
    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
    .show(|ui| {
        egui::Grid::new("timeline_event_fields")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("name");
                changed |= ui.text_edit_singleline(&mut event.name).changed();
                ui.end_row();
                ui.label("argument")
                    .on_hover_text("handed to the game with the name: which foot, say");
                changed |= ui.text_edit_singleline(&mut event.arg).changed();
                ui.end_row();
                ui.label("at");
                if ui
                    .add(
                        DragValue::new(&mut event.time)
                            .speed(0.01)
                            .range(0.0..=3600.0)
                            .suffix("s"),
                    )
                    .changed()
                {
                    changed = true;
                    retimed = true;
                }
                ui.end_row();
                ui.label("min weight").on_hover_text(
                    "fires only while its clip weighs more than this in a blend: 0 fires \
                     whenever it plays at all",
                );
                changed |= ui
                    .add(
                        DragValue::new(&mut event.min_weight)
                            .speed(0.01)
                            .range(0.0..=1.0),
                    )
                    .changed();
                ui.end_row();
            });
        if let Some(sound) = &event.sound {
            let clip = sound.clip.as_ref().map_or("nothing", |c| c.as_str());
            let at = if event.target.is_empty() {
                "the player"
            } else {
                &event.target
            };
            ui.label(
                RichText::new(format!("plays {clip} at {at}"))
                    .weak()
                    .small(),
            );
        }
        delete = ui.button("Delete event").clicked();
    });
    // A click on another flag closes the popup open for this one: it opens
    // again, on that one.
    timeline.event_popup = (open || opened) && !delete;
    if delete {
        clip.events.remove(index);
        timeline.event = None;
        return true;
    }
    if retimed {
        let time = clip.events[index].time;
        timeline.event = Some(resort(&mut clip.events, index, time));
    }
    changed
}
