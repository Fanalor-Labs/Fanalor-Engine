//! A 3D limb's two-bone IK and a joint's look-at: their paths, weight and
//! switches, and the line saying why one is not solving (stage 176).

use fanalor_core::egui::{self, DragValue, RichText, TextEdit, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::MAX_DEPTH;
use fanalor_scene::ik3d::{look_at, two_bone, IkProblem3D};
use fanalor_scene::{LookAt3D, TwoBoneIk3D};

use super::active;

const EDIT: &str = "Edit IK";

/// The sections of the IK `entity` has; what to call the edit one of them
/// is in the middle of, if any.
pub(super) fn show(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    let mut claim = None;
    let limb_problem = two_bone::problem(world, entity);
    if let Some(ik) = world.get_mut::<TwoBoneIk3D>(entity) {
        ui.separator();
        ui.label(RichText::new("Two-bone IK 3D").strong())
            .on_hover_text(
                "bends this joint's parent and grandparent so this joint reaches the target, \
             the middle one pointing at the pole; while the game runs",
            );
        egui::Grid::new("two_bone_ik_3d")
            .num_columns(2)
            .show(ui, |ui| {
                claim = claim.or(path(ui, "target", &mut ik.target, "what the tip reaches"));
                let mut poled = ik.pole.is_some();
                ui.label("pole").on_hover_text(
                    "what the middle joint points at: a knee's front, an elbow's back",
                );
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut poled, "").changed() {
                        ik.pole = poled.then(|| "pole".to_owned());
                        claim = claim.or(Some(EDIT));
                    }
                    if let Some(pole) = ik.pole.as_mut() {
                        let response = ui.add(TextEdit::singleline(pole).hint_text("name/path"));
                        claim = claim.or(active(&response, EDIT));
                    }
                });
                ui.end_row();
                claim = claim.or(root(ui, &mut ik.root));
                claim = claim.or(weight(ui, &mut ik.weight));
                ui.label("");
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut ik.enabled, "on").changed() {
                        claim = claim.or(Some(EDIT));
                    }
                    if ui
                        .checkbox(&mut ik.align_tip, "align tip")
                        .on_hover_text("the tip takes the target's rotation too")
                        .changed()
                    {
                        claim = claim.or(Some(EDIT));
                    }
                });
                ui.end_row();
            });
        said(ui, limb_problem);
    }
    let look_problem = look_at::problem(world, entity);
    if let Some(look) = world.get_mut::<LookAt3D>(entity) {
        ui.separator();
        ui.label(RichText::new("Look at 3D").strong())
            .on_hover_text(
            "turns this joint's forward towards the target, within the limit; while the game runs",
        );
        egui::Grid::new("look_at_3d").num_columns(2).show(ui, |ui| {
            claim = claim.or(path(ui, "target", &mut look.target, "what it looks at"));
            claim = claim.or(root(ui, &mut look.root));
            ui.label("forward").on_hover_text(
                "which way the joint looks, in its own space: −Z, or +Z for a glTF character",
            );
            ui.horizontal(|ui| {
                for axis in [
                    &mut look.forward.x,
                    &mut look.forward.y,
                    &mut look.forward.z,
                ] {
                    let response = ui.add(DragValue::new(axis).speed(0.01).range(-1.0..=1.0));
                    claim = claim.or(active(&response, EDIT));
                }
            });
            ui.end_row();
            ui.label("limit")
                .on_hover_text("the most it turns from where the clip points it");
            let response = ui.add(
                DragValue::new(&mut look.limit_degrees)
                    .speed(0.5)
                    .range(0.0..=180.0)
                    .suffix("°"),
            );
            claim = claim.or(active(&response, EDIT));
            ui.end_row();
            claim = claim.or(weight(ui, &mut look.weight));
            ui.label("");
            if ui.checkbox(&mut look.enabled, "on").changed() {
                claim = claim.or(Some(EDIT));
            }
            ui.end_row();
        });
        said(ui, look_problem);
    }
    claim
}

/// A path row: the entity it names, from the root.
fn path(ui: &mut Ui, label: &str, path: &mut String, hover: &str) -> Option<&'static str> {
    ui.label(label).on_hover_text(hover);
    let response = ui.add(TextEdit::singleline(path).hint_text("name/path"));
    ui.end_row();
    active(&response, EDIT)
}

/// How many parents up the paths start.
fn root(ui: &mut Ui, root: &mut u32) -> Option<&'static str> {
    ui.label("root")
        .on_hover_text("how many parents up from this joint the paths start");
    let response = ui.add(DragValue::new(root).range(0..=MAX_DEPTH));
    ui.end_row();
    active(&response, EDIT)
}

/// How much of the solve is used.
fn weight(ui: &mut Ui, weight: &mut f32) -> Option<&'static str> {
    ui.label("weight")
        .on_hover_text("0 leaves the clip's pose, 1 the solved one");
    let response = ui.add(DragValue::new(weight).speed(0.01).range(0.0..=1.0));
    ui.end_row();
    active(&response, EDIT)
}

/// The reason it is not solving, if it is not.
fn said(ui: &mut Ui, problem: Option<IkProblem3D>) {
    if let Some(problem) = problem {
        ui.label(RichText::new(format!("not solving: {}", problem.describe())).weak());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(world: &mut World, entity: Entity) -> Option<&'static str> {
        let ctx = egui::Context::default();
        let mut claim = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            claim = show(ui, world, entity);
        });
        claim
    }

    #[test]
    fn a_lone_joint_s_ik_is_shown_with_its_problem_and_left_as_it_was() {
        let mut world = World::new();
        let joint = world.spawn();
        world.insert(joint, TwoBoneIk3D::default());
        world.insert(joint, LookAt3D::default());
        // Neither can solve: the two-bone has no 3D parent, the look no root.
        assert_eq!(
            two_bone::problem(&world, joint),
            Some(IkProblem3D::NotAJoint)
        );
        assert!(look_at::problem(&world, joint).is_some());
        assert_eq!(draw(&mut world, joint), None);
        assert_eq!(
            world.get::<TwoBoneIk3D>(joint),
            Some(&TwoBoneIk3D::default())
        );
        assert_eq!(world.get::<LookAt3D>(joint), Some(&LookAt3D::default()));
    }
}
