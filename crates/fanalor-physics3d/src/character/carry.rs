//! Moving floors: a character carried by the floor it stood on, and
//! turned with it when it asks to be (`carry_rotation`).
//!
//! By the floor's own pose, not its velocity (docs/decisions/
//! d092-one-way-colliders-remember-what-they-let-through.md): a platform
//! moved by a kinematic body, by an animation clip or by the game's code
//! moves its riders the same way, and one that turns carries them round
//! its centre. Godot carries by the platform's velocity, which a clip or a
//! script setting the position does not have.

use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::CharacterContact3D;

use crate::usable;

/// How far the floor `contact` names has carried a character at `at` since
/// it was stood on — moved, and turned about its own centre — and how it
/// has turned. Nothing for a floor that is gone, or none.
pub(super) fn carry(world: &World, contact: &CharacterContact3D, at: Vec3) -> (Vec3, Quat) {
    let (Some(floor), Some((was, was_turned))) = (contact.floor, contact.floor_pose) else {
        return (Vec3::ZERO, Quat::IDENTITY);
    };
    let Ok(now) = usable::composed_pose(world, floor) else {
        return (Vec3::ZERO, Quat::IDENTITY);
    };
    let turn = (now.rotation * was_turned.inverse()).normalize();
    let carried = now.translation + turn * (at - was) - at;
    if carried.is_finite() && turn.is_finite() {
        (carried, turn)
    } else {
        (Vec3::ZERO, Quat::IDENTITY)
    }
}

/// The part of `turn` about `up` (the swing–twist split's twist): what
/// turns a character that stays upright while its floor tilts.
pub(super) fn about(turn: Quat, up: Vec3) -> Quat {
    let along = up * Vec3::new(turn.x, turn.y, turn.z).dot(up);
    let twist = Quat::from_xyzw(along.x, along.y, along.z, turn.w);
    let length = twist.length();
    if length > 1e-6 && length.is_finite() {
        twist / length
    } else {
        // A half turn about an axis across `up`: no twist to keep.
        Quat::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_turn_about_up_is_kept() {
        let yaw = Quat::from_rotation_y(0.7);
        let tilt = Quat::from_rotation_x(0.3);
        let kept = about(yaw * tilt, Vec3::Y);
        let (axis, angle) = kept.to_axis_angle();
        assert!(axis.distance(Vec3::Y) < 1e-5, "{axis}");
        assert!((angle - 0.7).abs() < 0.05, "{angle}");
        assert!(about(tilt, Vec3::Y).angle_between(Quat::IDENTITY) < 1e-5);
    }
}
