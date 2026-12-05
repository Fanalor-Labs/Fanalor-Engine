//! Cameras that move themselves: following a target, and shaking.
//!
//! Godot's `Camera2D` does both itself — position smoothing, drag margins,
//! limits — and Unity hands them to Cinemachine; here they are two
//! components, [`CameraFollow2D`] on any entity, so a light can follow the
//! player the way a camera does, and [`CameraShake`] on a camera, whose
//! view it shakes. Neither is a field of
//! [`Camera2D`](crate::Camera2D): a camera that does not move is the common
//! authored case, and its file should not carry a rig.
//!
//! In 3D, [`CameraFollow3D`] orbits its target on a spring arm, or sits at
//! its eyes, turned by look actions ([`follow3d`]).
//!
//! [`update`] and [`update_3d`] run once per frame, while the game runs,
//! after the frame's poses are blended
//! (docs/decisions/152-characters-and-rigs-in-3d.md): what is
//! followed is what is drawn this frame — a target between its ticks too.

pub mod follow;
pub mod follow3d;
pub mod shake;

pub use follow::{CameraFollow2D, FollowBounds, FollowState, FollowZoom};
pub use follow3d::{ArmCast, CameraFollow3D, Follow3DState, FollowMode3D, LookActions, NoArmCast};
pub use shake::{CameraShake, ShakeState};

use fanalor_ecs::World;
use fanalor_render::glam::Vec2;

use crate::hierarchy::{drawn_matrix_2d, parent_matrix_2d, world_matrix_2d};
use crate::Transform2D;

/// Moves every following entity towards its target, then runs every
/// shake, by `delta` seconds. A camera's view is as wide as what it draws
/// into ([`camera::aspect`](crate::camera::aspect)): its viewport's share
/// of a screen of `screen_aspect` (width over height), or its render
/// texture's, found in `textures`.
///
/// A shake moves the view, not the transform, so following works from
/// where the camera rests and a shake never drifts it.
pub fn update(
    world: &mut World,
    delta: f32,
    screen_aspect: f32,
    textures: Option<&fanalor_assets::Textures>,
) {
    let delta = if delta.is_finite() {
        delta.max(0.0)
    } else {
        0.0
    };
    follow::update(world, delta, screen_aspect, textures);
    shake::update(world, delta);
}

/// Moves every [`CameraFollow3D`] by `delta` seconds: turned by `look`
/// (`look(negative, positive)`, the input's `action_axis`) and kept out of
/// walls by `arm`, the 3D world's cast.
pub fn update_3d(
    world: &mut World,
    delta: f32,
    look: &dyn Fn(&str, &str) -> f32,
    arm: &dyn ArmCast,
) {
    let delta = if delta.is_finite() {
        delta.max(0.0)
    } else {
        0.0
    };
    follow3d::update(world, delta, look, arm);
}

/// Where `entity` is drawn in the world: between ticks, when it is
/// interpolated ([`crate::physics_interpolation`]). What a follower aims
/// at, so the camera moves as smoothly as its target is drawn — the tick's
/// own pose would hand it the judder interpolation takes away.
fn drawn_position(world: &World, entity: fanalor_ecs::Entity) -> Vec2 {
    drawn_matrix_2d(world, entity).transform_point2(Vec2::ZERO)
}

/// Where `entity` is in the world: the follower's own place, which it
/// moves by writing its transform.
fn world_position(world: &World, entity: fanalor_ecs::Entity) -> Vec2 {
    world_matrix_2d(world, entity).transform_point2(Vec2::ZERO)
}

/// Puts `entity` at `position` in the world, through its parent if it has
/// one.
fn set_world_position(world: &mut World, entity: fanalor_ecs::Entity, position: Vec2) {
    let parent = parent_matrix_2d(world, entity);
    let local = if parent.determinant().abs() > f32::EPSILON {
        parent.inverse().transform_point2(position)
    } else {
        position
    };
    if let Some(transform) = world.get_mut::<Transform2D>(entity) {
        transform.translation = local;
    }
}

#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod shake_tests;
#[cfg(test)]
mod tests;
