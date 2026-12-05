//! Whether an entity the fixed tick moves is drawn between its ticks.

use fanalor_core::egui::Ui;
use fanalor_ecs::{Entity, World};
use fanalor_scene::{
    CharacterBody2D, CharacterBody3D, InterpolatedPose, RigidBody2D, RigidBody3D, Transform2D,
    Transform3D,
};

/// The interpolated-pose mark, under an entity's transform: a checkbox that
/// inserts or removes it, as the sensor's does. Not shown for an entity
/// with no transform, nor for a body or a character, which are drawn
/// between ticks whenever the project interpolates — unless one carries
/// the mark anyway, so it is never hidden.
pub(super) fn show(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    let mut marked = world.get::<InterpolatedPose>(entity).is_some();
    let placed =
        world.get::<Transform2D>(entity).is_some() || world.get::<Transform3D>(entity).is_some();
    let body = world.get::<RigidBody2D>(entity).is_some()
        || world.get::<CharacterBody2D>(entity).is_some()
        || world.get::<RigidBody3D>(entity).is_some()
        || world.get::<CharacterBody3D>(entity).is_some();
    if !marked && (!placed || body) {
        return None;
    }
    if ui
        .checkbox(&mut marked, "interpolated pose")
        .on_hover_text(
            "drawn between its last two fixed ticks when the project's physics \
             interpolation is on (default.render.ron): for what the fixed tick \
             moves by hand. Bodies and characters are already",
        )
        .changed()
    {
        if marked {
            world.insert(entity, InterpolatedPose);
        } else {
            world.remove::<InterpolatedPose>(entity);
        }
        return Some("Toggle interpolated pose");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_core::egui;

    fn shown(world: &mut World, entity: Entity) -> (bool, Option<&'static str>) {
        let ctx = egui::Context::default();
        let mut claim = Some("untouched");
        let mut drew = false;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let before = ui.min_rect().height();
            claim = show(ui, world, entity);
            drew = ui.min_rect().height() > before;
        });
        (drew, claim)
    }

    #[test]
    fn nothing_is_written_until_it_is_ticked_and_bodies_are_not_offered_it() {
        let mut world = World::new();
        let platform = world.spawn();
        world.insert(platform, Transform3D::default());
        let (drew, claim) = shown(&mut world, platform);
        assert!(drew, "offered under a transform");
        assert_eq!(claim, None);
        assert_eq!(world.get::<InterpolatedPose>(platform), None);

        let ball = world.spawn();
        world.insert(ball, Transform2D::default());
        world.insert(ball, RigidBody2D::new_dynamic(1.0));
        assert!(!shown(&mut world, ball).0, "a body is interpolated already");
        let runner = world.spawn();
        world.insert(runner, Transform3D::default());
        world.insert(runner, CharacterBody3D::default());
        assert!(!shown(&mut world, runner).0, "so is a 3D character");
        let bare = world.spawn();
        assert!(!shown(&mut world, bare).0, "nothing to draw between ticks");
        world.insert(ball, InterpolatedPose);
        assert!(shown(&mut world, ball).0, "a mark is never hidden");
    }
}
