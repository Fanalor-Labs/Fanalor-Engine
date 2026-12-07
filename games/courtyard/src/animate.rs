//! The player as it is seen: its model turned to where it walks, and its
//! animator told how fast, so the blend tree mixes idle, walk and run.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2};
use fanalor_scene::hierarchy::{children_of, descendants};
use fanalor_scene::{Animator, Name, Transform3D};

/// The player's child drawing it: turned here, since a character's capsule
/// does not turn (`CharacterBody3D`).
pub const MODEL: &str = "Model";

/// The animator parameter the blend tree reads: metres a second over the
/// ground (`animations/character.animator.ron`).
pub const SPEED: &str = "speed";

/// Below this, in metres a second, the player stands still: its model
/// keeps the way it last faced.
const STILL: f32 = 0.05;

/// How fast the model turns to face where it walks: the share of the turn
/// left closed per second, as an exponential rate.
const TURN_RATE: f32 = 12.0;

/// Shows `player` moving at `velocity` (world `x`, `z`, metres a second)
/// for a frame of `delta` seconds: its [`MODEL`] child turns towards it,
/// and the first animator under the player is told its [`SPEED`].
pub fn show(world: &mut World, player: Entity, velocity: Vec2, delta: f32) {
    let speed = velocity.length();
    if let Some(model) = model_of(world, player) {
        if speed > STILL && velocity.is_finite() {
            let facing = Quat::from_rotation_y((-velocity.x).atan2(-velocity.y));
            if let Some(transform) = world.get_mut::<Transform3D>(model) {
                let share = 1.0 - (-TURN_RATE * delta.max(0.0)).exp();
                transform.rotation = transform.rotation.slerp(facing, share).normalize();
            }
        }
    }
    let animator = descendants(world, player)
        .into_iter()
        .find(|&entity| world.get::<Animator>(entity).is_some());
    if let Some(animator) = animator.and_then(|entity| world.get_mut::<Animator>(entity)) {
        animator.set_float(SPEED, speed);
    }
}

/// The child of `player` named [`MODEL`].
fn model_of(world: &World, player: Entity) -> Option<Entity> {
    children_of(world, player).into_iter().find(|&child| {
        world
            .get::<Name>(child)
            .is_some_and(|n| n.as_str() == MODEL)
    })
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;
    use fanalor_scene::animator::ParamValue;
    use fanalor_scene::hierarchy::{resolve_parents, set_parent};
    use fanalor_scene::SceneId;

    use super::*;

    fn player_with_model() -> (World, Entity, Entity, Entity) {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, SceneId::new());
        world.insert(player, Transform3D::default());
        let model = world.spawn();
        world.insert(model, SceneId::new());
        world.insert(model, Name::new(MODEL));
        world.insert(model, Transform3D::default());
        set_parent(&mut world, model, player).expect("a plain reparent");
        let rig = world.spawn();
        world.insert(rig, SceneId::new());
        world.insert(rig, Animator::default());
        set_parent(&mut world, rig, model).expect("a plain reparent");
        resolve_parents(&mut world);
        (world, player, model, rig)
    }

    fn facing(world: &World, model: Entity) -> Vec3 {
        world.get::<Transform3D>(model).expect("placed").rotation * Vec3::NEG_Z
    }

    #[test]
    fn the_model_turns_to_where_the_player_walks_and_the_animator_hears_the_speed() {
        let (mut world, player, model, rig) = player_with_model();
        // Walking along +X for a second of frames: the model faces +X.
        for _ in 0..60 {
            show(&mut world, player, Vec2::new(2.0, 0.0), 1.0 / 60.0);
        }
        assert!(
            facing(&world, model).distance(Vec3::X) < 1e-3,
            "{}",
            facing(&world, model)
        );
        let animator = world.get::<Animator>(rig).expect("an animator");
        assert_eq!(animator.parameter(SPEED), Some(ParamValue::Float(2.0)));

        // Stopping keeps the facing and tells the animator zero.
        show(&mut world, player, Vec2::ZERO, 1.0 / 60.0);
        assert!(facing(&world, model).distance(Vec3::X) < 1e-3);
        assert_eq!(
            world.get::<Animator>(rig).expect("kept").parameter(SPEED),
            Some(ParamValue::Float(0.0))
        );
    }

    #[test]
    fn a_player_with_no_model_or_animator_is_left_alone() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(player, Transform3D::default());
        show(&mut world, player, Vec2::new(f32::NAN, 1.0), 1.0 / 60.0);
        assert_eq!(
            world.get::<Transform3D>(player),
            Some(&Transform3D::default())
        );
    }
}
