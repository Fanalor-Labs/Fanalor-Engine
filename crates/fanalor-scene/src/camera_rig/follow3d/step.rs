//! One frame of every 3D follower: the look, the pivot, the arm.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::{ArmCast, CameraFollow3D, FollowMode3D, LookActions};
use crate::format::entity_with_id;
use crate::hierarchy::{drawn_matrix_3d, set_drawn_world_transform_3d};
use crate::Transform3D;

/// One frame of every 3D follower, `delta` seconds long. `look(negative,
/// positive)` is how strongly the input holds the second action over the
/// first this frame — `Input::action_axis` — and `arm` the 3D world's cast.
pub(in crate::camera_rig) fn update(
    world: &mut World,
    delta: f32,
    look: &dyn Fn(&str, &str) -> f32,
    arm: &dyn ArmCast,
) {
    let followers: Vec<Entity> = world
        .query::<CameraFollow3D>()
        .map(|(entity, _)| entity)
        .collect();
    for entity in followers {
        follow_one(world, entity, delta, look, arm);
    }
}

fn follow_one(
    world: &mut World,
    entity: Entity,
    delta: f32,
    look: &dyn Fn(&str, &str) -> f32,
    arm: &dyn ArmCast,
) {
    let Some(mut rig) = world.get::<CameraFollow3D>(entity).cloned() else {
        return;
    };
    let Some(id) = rig.target else {
        return;
    };
    let target = entity_with_id(world, id).filter(|target| *target != entity);
    let at = target.map(|target| Vec3::from(drawn_matrix_3d(world, target).translation));
    let (Some(target), Some(at)) = (target, at.filter(|at| at.is_finite())) else {
        // Gone, never there, itself, or nowhere: it holds still where it is
        // and says so once, until the target is back.
        if !rig.state.missing {
            log::warn!("{entity:?}'s CameraFollow3D target {id:?} is not in the scene");
            set_missing(world, entity, true);
        }
        return;
    };
    rig.state.missing = false;

    // The angles: where the camera was put, the first frame, then turned
    // by this frame's look.
    let (yaw, pitch) = rig
        .state
        .angles
        .unwrap_or_else(|| facing(drawn_pose(world, entity).rotation));
    let (turn_yaw, turn_pitch) = rig
        .look
        .as_ref()
        .map_or((0.0, 0.0), |actions| turned(actions, look));
    let speed = if rig.look_speed.is_finite() {
        rig.look_speed
    } else {
        0.0
    };
    let (yaw, pitch) = rig.limited(
        yaw + turn_yaw * speed * delta,
        pitch + turn_pitch * speed * delta,
    );
    rig.state.angles = Some((yaw, pitch));
    let rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);

    let first = rig.state.pivot.is_none();
    let rate = if first || rig.smoothing <= 0.0 || !rig.smoothing.is_finite() {
        1.0
    } else {
        1.0 - (-rig.smoothing * delta).exp()
    };
    let offset = if rig.offset.is_finite() {
        rig.offset
    } else {
        Vec3::ZERO
    };
    let wanted = at + offset;
    let pivot = match rig.state.pivot {
        Some(was) => was + (wanted - was) * rate,
        None => wanted,
    };
    rig.state.pivot = Some(pivot);

    let position = match rig.mode {
        FollowMode3D::FirstPerson => pivot,
        FollowMode3D::ThirdPerson {
            distance,
            arm_radius,
        } => {
            let distance = finite_length(distance);
            let back = rotation * Vec3::Z;
            let free = arm
                .cast(
                    world,
                    pivot,
                    pivot + back * distance,
                    finite_length(arm_radius),
                    &[target, entity],
                )
                .clamp(0.0, distance);
            // Shortened at once, so it is never inside the wall; let out at
            // the smoothing rate, so the view does not jump back.
            let length = if first || free <= rig.state.arm {
                free
            } else {
                rig.state.arm + (free - rig.state.arm) * rate
            };
            rig.state.arm = length;
            pivot + back * length
        }
    };

    // Against its parent as drawn, not as ticked: under an interpolated
    // body the camera is drawn where it was put, not a tick's blend away.
    let mut placed = drawn_pose(world, entity);
    placed.translation = position;
    placed.rotation = rotation;
    set_drawn_world_transform_3d(world, entity, &placed);
    if let Some(stored) = world.get_mut::<CameraFollow3D>(entity) {
        stored.state = rig.state;
    }
}

/// Where `entity` is drawn in world space, as a transform.
fn drawn_pose(world: &World, entity: Entity) -> Transform3D {
    Transform3D::from_matrix(drawn_matrix_3d(world, entity))
}

/// The yaw and pitch of a camera turned by `rotation`: where its −z looks.
fn facing(rotation: Quat) -> (f32, f32) {
    let forward = rotation * Vec3::NEG_Z;
    if !forward.is_finite() {
        return (0.0, 0.0);
    }
    let yaw = (-forward.x).atan2(-forward.z);
    let pitch = forward.y.clamp(-1.0, 1.0).asin();
    (yaw, pitch)
}

/// This frame's look, as action strengths: left over right turns left (a
/// growing yaw), up over down tilts up.
fn turned(actions: &LookActions, look: &dyn Fn(&str, &str) -> f32) -> (f32, f32) {
    let yaw = look(&actions.right, &actions.left);
    let pitch = look(&actions.down, &actions.up);
    (
        if yaw.is_finite() { yaw } else { 0.0 },
        if pitch.is_finite() { pitch } else { 0.0 },
    )
}

fn set_missing(world: &mut World, entity: Entity, missing: bool) {
    if let Some(rig) = world.get_mut::<CameraFollow3D>(entity) {
        rig.state.missing = missing;
    }
}

/// `value` if it is a finite length, else none.
fn finite_length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
