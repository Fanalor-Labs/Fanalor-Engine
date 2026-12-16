//! What both solvers share: the entity a path starts from, where a joint
//! is drawn, and a joint turned by the shortest arc in its parent's space.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use crate::hierarchy::parent_of;
use crate::hierarchy::{drawn_matrix_3d, drawn_parent_matrix_3d};
use crate::transform3d::Transform3D;

/// The entity `root` parents up from `entity`: what an IK's target and
/// pole paths start from, as [`skin_root`](crate::skin3d::skin_root) is a
/// skin's. `None` when the hierarchy is not that deep.
pub fn path_root(world: &World, entity: Entity, root: u32) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..root {
        at = parent_of(world, at)?;
    }
    Some(at)
}

/// How much of a solve a `weight` uses: `None` for none — zero, below, or
/// not a number — else the weight, at most one.
pub fn share(weight: f32) -> Option<f32> {
    (weight > 0.0).then(|| weight.min(1.0))
}

/// Where `entity`'s origin is drawn this frame, in the world.
pub fn drawn_position(world: &World, entity: Entity) -> Vec3 {
    drawn_matrix_3d(world, entity).transform_point3(Vec3::ZERO)
}

/// Turns `joint` so that what pointed along `from` from its origin, in the
/// world, points along `to`: the shortest arc, so its twist about the line
/// is kept. Whether it was turned.
///
/// Worked in the joint's parent's drawn frame: the arc between the two
/// directions taken into it is put before the joint's own rotation. Under a
/// parent scaled the same on every axis, or mirrored, the turned direction
/// lands exactly on `to`; under one scaled unevenly the direction still
/// does, though the length along it follows the scale. A parent collapsed
/// flat, or a direction of no length, turns nothing.
pub fn turn_towards(world: &mut World, joint: Entity, from: Vec3, to: Vec3) -> bool {
    let parent = drawn_parent_matrix_3d(world, joint).matrix3;
    let det = parent.determinant();
    if !(det.is_finite() && det.abs() > 1e-12) {
        return false;
    }
    let undo = parent.inverse();
    let (Some(from), Some(to)) = (
        undo.mul_vec3(from).try_normalize(),
        undo.mul_vec3(to).try_normalize(),
    ) else {
        return false;
    };
    let arc = Quat::from_rotation_arc(from, to);
    if !arc.is_finite() {
        return false;
    }
    let Some(transform) = world.get_mut::<Transform3D>(joint) else {
        return false;
    };
    transform.rotation = (arc * transform.rotation).normalize();
    true
}

/// Turns `joint` by `angle` radians about `axis`, a world direction, as
/// what pointed along `from` from its origin — square to `axis` — swings
/// round it. Whether it was turned.
///
/// [`turn_towards`] in steps of at most a right angle, so a half turn has
/// the axis it was asked for rather than whichever the shortest arc
/// between two opposite directions picks.
pub fn turn_about(world: &mut World, joint: Entity, from: Vec3, axis: Vec3, angle: f32) -> bool {
    let (Some(axis), true) = (axis.try_normalize(), angle.is_finite()) else {
        return false;
    };
    let Some(from) = square_to(from, axis) else {
        return false;
    };
    let steps = (angle.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0);
    let step = Quat::from_axis_angle(axis, angle / steps);
    let mut at = from;
    for _ in 0..steps as u32 {
        let next = step * at;
        if !turn_towards(world, joint, at, next) {
            return false;
        }
        at = next;
    }
    true
}

/// The angle, in radians, that turns `from` onto `to` about `axis`: both
/// taken square to it first, signed by the right hand round it. `None`
/// when either lies along the axis (within 1e-4 rad).
pub fn angle_about(from: Vec3, to: Vec3, axis: Vec3) -> Option<f32> {
    let axis = axis.try_normalize()?;
    let (from, to) = (square_to(from, axis)?, square_to(to, axis)?);
    Some(axis.dot(from.cross(to)).atan2(from.dot(to)))
}

/// `v`'s part square to the unit `axis`, unit length; `None` when `v` lies
/// so near the axis (within 1e-4 rad) that the part left is rounding.
fn square_to(v: Vec3, axis: Vec3) -> Option<Vec3> {
    let flat = v - axis * v.dot(axis);
    (flat.length() > 1e-4 * v.length()).then(|| flat.normalize())
}
