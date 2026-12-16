//! A ragdoll's switch, root, start-speed cap and how many bones it has,
//! and the line saying why it would not fall (stage 177a). Its bones' rows
//! and the Create ragdoll button are 177b's.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::MAX_DEPTH;
use fanalor_scene::ragdoll3d::problem;
use fanalor_scene::Ragdoll3D;

use super::active;

const EDIT: &str = "Edit ragdoll";

/// The ragdoll's section, if `entity` has one; what to call the edit it is
/// in the middle of, if any.
pub(super) fn show(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    let said = problem(world, entity);
    let ragdoll = world.get_mut::<Ragdoll3D>(entity)?;
    let mut claim = None;
    ui.separator();
    ui.label(RichText::new("Ragdoll 3D").strong())
        .on_hover_text(
            "bodies the physics drops this model's joints with, while on and the game runs",
        );
    egui::Grid::new("ragdoll_3d").num_columns(2).show(ui, |ui| {
        ui.label("");
        if ui
            .checkbox(&mut ragdoll.active, "on")
            .on_hover_text("falls the frame it turns on; the clips pose it again when off")
            .changed()
        {
            claim = Some(EDIT);
        }
        ui.end_row();
        ui.label("root")
            .on_hover_text("how many parents up from this entity the bones' paths start");
        let response = ui.add(DragValue::new(&mut ragdoll.root).range(0..=MAX_DEPTH));
        claim = claim.or(active(&response, EDIT));
        ui.end_row();
        ui.label("max start speed").on_hover_text(
            "m/s: a joint moving faster than this at the switch was teleported, \
             and the ragdoll starts at rest",
        );
        let response = ui.add(
            DragValue::new(&mut ragdoll.max_start_speed)
                .range(0.0..=f32::MAX)
                .speed(0.5)
                .suffix(" m/s"),
        );
        claim = claim.or(active(&response, EDIT));
        ui.end_row();
        ui.label("bones");
        ui.label(ragdoll.bones.len().to_string());
        ui.end_row();
    });
    if let Some(problem) = said {
        ui.label(RichText::new(format!("would not fall: {}", problem.describe())).weak());
    }
    claim
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_scene::ragdoll3d::RagdollProblem3D;

    fn draw(world: &mut World, entity: Entity) -> Option<&'static str> {
        let ctx = egui::Context::default();
        let mut claim = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            claim = show(ui, world, entity);
        });
        claim
    }

    #[test]
    fn a_ragdoll_with_no_bones_is_shown_with_its_problem_and_left_as_it_was() {
        let mut world = World::new();
        let model = world.spawn();
        world.insert(model, Ragdoll3D::default());
        assert_eq!(problem(&world, model), Some(RagdollProblem3D::NoBones));
        assert_eq!(draw(&mut world, model), None);
        assert_eq!(world.get::<Ragdoll3D>(model), Some(&Ragdoll3D::default()));
        // Nothing to show on an entity without one.
        let bare = world.spawn();
        assert_eq!(draw(&mut world, bare), None);
    }
}
