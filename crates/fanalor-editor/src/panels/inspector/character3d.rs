//! The 3D character body: the 2D one's rows on a `CharacterBody3D`.

use fanalor_core::egui::{RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{CharacterBody3D, Collider3D, Parent, RigidBody3D};

use super::character::{rows, Rows};

/// The 3D character's rows, or the button that makes a collider one.
///
/// Offered for a root's collider without a rigid body, as 2D's is: a
/// character is moved by the game's `move_and_slide`, and is a root.
pub(super) fn show(ui: &mut Ui, world: &mut World, entity: Entity) -> Option<&'static str> {
    if world.get::<CharacterBody3D>(entity).is_none() {
        let offered = world.get::<Collider3D>(entity).is_some()
            && world.get::<RigidBody3D>(entity).is_none()
            && world.get::<Parent>(entity).is_none();
        if !offered {
            return None;
        }
        ui.separator();
        return ui
            .button("Make character")
            .on_hover_text(
                "moved by the game's move_and_slide: stops at walls, walks slopes and steps",
            )
            .clicked()
            .then(|| {
                world.insert(entity, CharacterBody3D::default());
                "Make character"
            });
    }
    let doubled = world.get::<RigidBody3D>(entity).is_some();
    let body = world
        .get_mut::<CharacterBody3D>(entity)
        .expect("the component is there: it was just tested for");

    ui.separator();
    ui.label(RichText::new("Character 3D").strong())
        .on_hover_text("a velocity in from the game's tick, a move that stops and slides");
    if doubled {
        ui.label(
            RichText::new("has a rigid body too: the physics step will also move it")
                .color(ui.visuals().warn_fg_color),
        );
    }
    rows(
        ui,
        "character 3d",
        Rows {
            floor_max_angle: &mut body.floor_max_angle,
            step_height: &mut body.step_height,
            snap: &mut body.snap,
            skin: &mut body.skin,
            max_slides: &mut body.max_slides,
            push_force: &mut body.push_force,
            stop_on_slope: &mut body.stop_on_slope,
            constant_speed_on_slopes: &mut body.constant_speed_on_slopes,
            carry_rotation: &mut body.carry_rotation,
            touching: [
                body.contact.on_floor,
                body.contact.on_wall,
                body.contact.on_ceiling,
            ],
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_core::egui;

    fn click_make(world: &mut World, entity: Entity) -> Option<&'static str> {
        let ctx = egui::Context::default();
        let mut claim = None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            claim = show(ui, world, entity);
        });
        claim
    }

    #[test]
    fn only_a_roots_collider_without_a_body_is_offered_a_character() {
        let mut world = World::new();
        let plain = world.spawn();
        assert_eq!(click_make(&mut world, plain), None);
        let body = world.spawn();
        world.insert(body, Collider3D::sphere(0.5));
        world.insert(body, RigidBody3D::new_dynamic(1.0));
        assert_eq!(click_make(&mut world, body), None);
        assert!(world.get::<CharacterBody3D>(body).is_none());
        let runner = world.spawn();
        world.insert(runner, Collider3D::sphere(0.5));
        world.insert(runner, CharacterBody3D::default());
        // Shown, and nothing edited by drawing it.
        assert_eq!(click_make(&mut world, runner), None);
        assert_eq!(
            world.get::<CharacterBody3D>(runner),
            Some(&CharacterBody3D::default())
        );
    }
}
