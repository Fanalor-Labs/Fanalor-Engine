//! A followed element: what it stands over, how far off, and whether it
//! hides off the screen.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::UiFollow;

use super::camera_rig::pick_target;

/// `entity`'s [`UiFollow`]; what to call the edit in progress, if any.
pub(super) fn show(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    ui.separator();
    ui.label(RichText::new("Follow").strong()).on_hover_text(
        "keeps the rect over the target's place on the screen, through the camera of its \
         dimension; hidden behind the camera",
    );
    let current = world.get::<UiFollow>(entity).and_then(|f| f.target);
    let mut claim = None;
    if let Some(picked) = pick_target(ui, world, entity, current, UiFollow::NAME) {
        if let Some(follow) = world.get_mut::<UiFollow>(entity) {
            follow.target = picked;
            claim = Some("Set follow target");
        }
    }
    let follow = world.get_mut::<UiFollow>(entity)?;
    egui::Grid::new("ui_follow").num_columns(2).show(ui, |ui| {
        ui.label("offset")
            .on_hover_text("points from the target's projected place, y down");
        ui.horizontal(|ui| {
            for value in [&mut follow.offset.x, &mut follow.offset.y] {
                if ui.add(DragValue::new(value).speed(0.5)).changed() {
                    claim = claim.or(Some("Edit follow offset"));
                }
            }
        });
        ui.end_row();
        ui.label("off screen");
        if ui
            .checkbox(&mut follow.hide_offscreen, "hide")
            .on_hover_text("hidden while the target is outside the camera's view")
            .changed()
        {
            claim = claim.or(Some("Set follow hiding"));
        }
        ui.end_row();
    });
    claim
}
