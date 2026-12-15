//! Why a 3D IK is not being solved: said by the inspector, and logged once
//! while it lasts rather than every frame.

use fanalor_ecs::{Entity, World};

use super::{look_at, two_bone};

/// What stops a [`TwoBoneIk3D`](super::TwoBoneIk3D) or a
/// [`LookAt3D`](super::LookAt3D) from solving. One that has a problem is
/// left exactly as the clips put it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IkProblem3D {
    /// The entity with the IK has no `Transform3D`: it is not a 3D joint.
    NotAJoint,
    /// The tip has no parent with a `Transform3D`: no middle joint to bend.
    NoParent,
    /// The middle joint has no parent with a `Transform3D`: no root joint
    /// to turn.
    NoGrandparent,
    /// The hierarchy is not `root` parents deep above the joint: nothing
    /// to name the target from.
    NoRoot,
    /// No entity has the target's path under the root.
    NoTarget,
    /// A pole is named, and no entity has its path under the root.
    NoPole,
    /// The target or the pole is one of the joints turned, or under one,
    /// so turning them would move what they reach for.
    MovesWithJoints,
}

impl IkProblem3D {
    /// The reason in a few words, for an inspector line and a log.
    pub fn describe(self) -> &'static str {
        match self {
            Self::NotAJoint => "this entity has no Transform3D",
            Self::NoParent => "its parent is not a 3D joint: no middle joint to bend",
            Self::NoGrandparent => "its grandparent is not a 3D joint: no root joint to turn",
            Self::NoRoot => "the hierarchy is not `root` parents deep",
            Self::NoTarget => "no entity has the target's path under the root",
            Self::NoPole => "no entity has the pole's path under the root",
            Self::MovesWithJoints => "the target or the pole moves with the joints it turns",
        }
    }
}

/// What stops the IK on `entity` from solving, if anything: its
/// [`TwoBoneIk3D`](super::TwoBoneIk3D)'s, else its
/// [`LookAt3D`](super::LookAt3D)'s. `None` when it has neither, or what it
/// has can solve.
pub fn problem(world: &World, entity: Entity) -> Option<IkProblem3D> {
    two_bone::problem(world, entity).or_else(|| look_at::problem(world, entity))
}
