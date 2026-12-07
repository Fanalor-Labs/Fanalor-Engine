//! What the keys ask the player to do this tick, in the world's own terms.

use fanalor_core::Input;
use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{Camera3D, CameraFollow3D, Transform3D};

/// One tick's wish: which way over the ground and whether to run.
///
/// Already turned into the world's axes — the camera's yaw applied — so the
/// tick that moves the player, wherever it runs, needs nothing but this.
/// That is what lets stage 161's server step a client's player from what
/// the client sent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Steer {
    /// Over the ground, world `x` and `z`; no longer than one.
    pub direction: Vec2,
    /// Whether to run rather than walk.
    pub run: bool,
}

impl Steer {
    /// The keys (or the stick) read against the camera following the
    /// player: forward is away from the camera, over the ground.
    pub fn read(input: &Input, world: &World) -> Self {
        let forward = input.action_axis("move_back", "move_forward");
        let right = input.action_axis("move_left", "move_right");
        Self::towards(
            Vec2::new(right, forward),
            camera_yaw(world),
            input.action("run").is_held(),
        )
    }

    /// `stick` (right, forward) turned by `yaw` about the world's up — the
    /// camera's turn — and kept no longer than one.
    pub fn towards(stick: Vec2, yaw: Quat, run: bool) -> Self {
        let forward = flat(yaw * Vec3::NEG_Z).unwrap_or(Vec2::new(0.0, -1.0));
        // Right of forward over the ground: forward × up.
        let right = Vec2::new(-forward.y, forward.x);
        let direction = (right * stick.x + forward * stick.y).clamp_length_max(1.0);
        let direction = if direction.is_finite() {
            direction
        } else {
            Vec2::ZERO
        };
        Self { direction, run }
    }
}

/// The turn of the camera that follows something, or else of the first
/// active `Camera3D`; unturned with none.
fn camera_yaw(world: &World) -> Quat {
    let follower = world
        .query::<CameraFollow3D>()
        .map(|(entity, _)| entity)
        .find(|&entity| world.get::<Camera3D>(entity).is_some_and(|c| c.active));
    let camera = follower.or_else(|| {
        world
            .query::<Camera3D>()
            .find(|(_, camera)| camera.active)
            .map(|(entity, _)| entity)
    });
    camera
        .and_then(|entity| world.get::<Transform3D>(entity))
        .map_or(Quat::IDENTITY, |transform| transform.rotation)
}

/// `v` over the ground (`x`, `z`), unit length; `None` when it points
/// straight up or down.
fn flat(v: Vec3) -> Option<Vec2> {
    Vec2::new(v.x, v.z).try_normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_is_away_from_the_camera_over_the_ground() {
        // Unturned, the camera looks down −Z.
        let ahead = Steer::towards(Vec2::new(0.0, 1.0), Quat::IDENTITY, false);
        assert!(ahead.direction.distance(Vec2::new(0.0, -1.0)) < 1e-6);
        // Turned a quarter left, forward is −X; and looking down at the
        // player does not shorten the step.
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.6);
        let left = Steer::towards(Vec2::new(0.0, 1.0), turn, true);
        assert!(
            left.direction.distance(Vec2::new(-1.0, 0.0)) < 1e-5,
            "{left:?}"
        );
        assert!(left.run);
    }

    #[test]
    fn right_is_right_of_forward_and_a_diagonal_is_no_faster() {
        let right = Steer::towards(Vec2::new(1.0, 0.0), Quat::IDENTITY, false);
        assert!(right.direction.distance(Vec2::new(1.0, 0.0)) < 1e-6);
        let diagonal = Steer::towards(Vec2::new(1.0, 1.0), Quat::IDENTITY, false);
        assert!((diagonal.direction.length() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_camera_looking_straight_down_still_steers() {
        let down = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let steer = Steer::towards(Vec2::new(0.0, 1.0), down, false);
        assert!(steer.direction.is_finite());
        assert!((steer.direction.length() - 1.0).abs() < 1e-5);
    }
}
