//! An active ragdoll's joints written where their parts are drawn: after
//! the steps and the pose blend, before the game's late turn and IK.

use fanalor_ecs::{Entity, World};

use super::RagdollPart3D;
use crate::hierarchy::{depth, drawn_matrix_3d, set_drawn_world_transform_3d};
use crate::transform3d::Transform3D;

/// Sets each driven joint's local `Transform3D` so it is drawn where its
/// part is drawn, its bone's placement undone ([`RagdollPart3D::joint_pose`]):
/// parents before children, so a joint is placed under its parent as that
/// was just placed. A joint between two bones, with no part of its own,
/// keeps its local pose and follows its parent. A part whose owner or joint
/// is gone drives nothing; the next frame's turn releases it (and, for a
/// joint gone, the rest of its ragdoll: [`Ragdolls3D::update`]).
///
/// [`Ragdolls3D::update`]: super::Ragdolls3D::update
pub fn drive(world: &mut World) {
    if world.component_count::<RagdollPart3D>() == 0 {
        return;
    }
    let mut parts: Vec<((u32, usize), Entity, RagdollPart3D)> = world
        .query::<RagdollPart3D>()
        .filter(|(_, part)| world.is_alive(part.owner) && world.is_alive(part.joint))
        .map(|(entity, part)| {
            (
                (part.owner.index(), depth(world, part.joint)),
                entity,
                *part,
            )
        })
        .collect();
    parts.sort_by_key(|(order, entity, _)| (*order, entity.index()));
    for (_, entity, part) in parts {
        let drawn = Transform3D::from_matrix(drawn_matrix_3d(world, entity));
        let target = part.joint_pose(&drawn);
        set_drawn_world_transform_3d(world, part.joint, &target);
    }
}
