//! A joint turned to look at a target: a head at whoever is near, an eye,
//! a turret's barrel — within a cone round where the clip points it.
//!
//! Godot's `LookAtModifier3D` (4.4), Unity's `MultiAimConstraint`,
//! Unreal's Look At: an axis of the joint — its forward, in its own space —
//! turned by the shortest arc towards the target, so it keeps its roll
//! about that axis, and by no more than the limit away from the clip's.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use super::turn::{drawn_position, path_root, share, turn_towards};
use super::IkProblem3D;
use crate::hierarchy::{drawn_matrix_3d, is_ancestor};
use crate::keyframes::target::resolve;
use crate::transform3d::Transform3D;

/// Turns this joint so its forward points at a target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookAt3D {
    /// The entity it looks at, by path of names from the entity
    /// [`root`](Self::root) parents up.
    pub target: String,
    /// How many parents up from this joint the path starts: 0 is the joint
    /// itself, 1 its parent.
    pub root: u32,
    /// Which way the joint looks, in its own space: −Z, as a camera and a
    /// light look, unless the model was made facing another way (a glTF
    /// character faces +Z).
    pub forward: Vec3,
    /// The most it turns away from where the clip points it, in degrees:
    /// a target further round is looked towards as far as this. 180 has no
    /// limit.
    pub limit_degrees: f32,
    /// How much of the turn is used, 0 to 1. Zero leaves the clip's pose
    /// exactly.
    pub weight: f32,
    /// Whether it turns anything; off, the clip's pose stands.
    pub enabled: bool,
}

impl LookAt3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "LookAt3D";
}

impl Default for LookAt3D {
    fn default() -> Self {
        Self {
            target: "target".to_owned(),
            root: 1,
            forward: Vec3::NEG_Z,
            limit_degrees: 180.0,
            weight: 1.0,
            enabled: true,
        }
    }
}

/// What `joint`'s look-at looks at, or why it cannot. `None` when `joint`
/// has no [`LookAt3D`].
pub fn aim(world: &World, joint: Entity) -> Option<Result<Entity, IkProblem3D>> {
    let look = world.get::<LookAt3D>(joint)?;
    Some(aim_of(world, joint, look))
}

fn aim_of(world: &World, joint: Entity, look: &LookAt3D) -> Result<Entity, IkProblem3D> {
    world
        .get::<Transform3D>(joint)
        .ok_or(IkProblem3D::NotAJoint)?;
    let root = path_root(world, joint, look.root).ok_or(IkProblem3D::NoRoot)?;
    let target = resolve(world, root, &look.target).ok_or(IkProblem3D::NoTarget)?;
    if target == joint || is_ancestor(world, joint, target) {
        return Err(IkProblem3D::MovesWithJoints);
    }
    Ok(target)
}

/// What stops `joint`'s [`LookAt3D`] from solving, if anything.
pub fn problem(world: &World, joint: Entity) -> Option<IkProblem3D> {
    aim(world, joint)?.err()
}

/// Turns `joint` towards `target` by `look`, its rotation handed to
/// `turned` first. A weight of zero or less turns nothing; a forward of no
/// length, or a target on the joint, neither.
pub(super) fn solve(
    world: &mut World,
    joint: Entity,
    target: Entity,
    look: &LookAt3D,
    turned: &mut Vec<(Entity, Quat)>,
) {
    let Some(weight) = share(look.weight) else {
        return;
    };
    let Some(rotation) = world.get::<Transform3D>(joint).map(|t| t.rotation) else {
        return;
    };
    let matrix = drawn_matrix_3d(world, joint);
    let origin = drawn_position(world, joint);
    let (Some(forward), Some(to)) = (
        matrix.matrix3.mul_vec3(look.forward).try_normalize(),
        (drawn_position(world, target) - origin).try_normalize(),
    ) else {
        return;
    };
    let limit = if look.limit_degrees.is_nan() {
        0.0
    } else {
        look.limit_degrees.clamp(0.0, 180.0).to_radians()
    };
    let angle = forward.angle_between(to).min(limit) * weight;
    if angle.is_nan() || angle <= 0.0 {
        return;
    }
    turned.push((joint, rotation));
    turn_towards(world, joint, forward, forward.rotate_towards(to, angle));
}
