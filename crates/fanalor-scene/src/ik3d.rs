//! 3D inverse kinematics: a limb of two joints bent so its tip reaches a
//! target, with a pole saying which way the middle joint points, and a
//! joint turned to look at a target within a cone (stage 176).
//!
//! The four engines that have IK agree on these two: Godot 4.6's
//! `TwoBoneIK3D` and `LookAtModifier3D`, Unity Animation Rigging's
//! `TwoBoneIKConstraint` and `MultiAimConstraint`, Unreal's Two Bone IK
//! and Look At. Both are analytic — the same pose for the same input, on a
//! server and on a predicting client. Chains (FABRIK, CCD) are not here.
//!
//! **2D's shape** (`skeleton::ik`, d148): a joint is an entity whose pose
//! is its [`Transform3D`](crate::Transform3D), and the component sits on
//! the joint the solve ends at — [`TwoBoneIk3D`] on the tip, its parent
//! the middle joint, its grandparent the root joint; [`LookAt3D`] on the
//! joint that turns. Targets and poles are named by path from an ancestor
//! `root` parents up, as [`Skin3D`](crate::Skin3D)'s joints are, so each
//! copy of a prefab reaches for its own. Unity's weight fades either in
//! and out.
//!
//! **When**: after the clips, the physics steps and the pose blend, before
//! the camera rigs — a target a body carries is reached in the frame the
//! body is drawn there, read through the drawn poses
//! ([`drawn_matrix_3d`](crate::hierarchy::drawn_matrix_3d)). Only
//! while the world simulates. [`Ik3D`] solves a frame and puts the poses
//! it wrote back before the next, as Godot's modifiers do: a joint no clip
//! keys starts each frame from its own pose, not from last frame's
//! solve, so a weight below one does not creep up to one.

pub mod look_at;
pub mod pass;
pub mod problem;
pub(crate) mod turn;
pub mod two_bone;

#[cfg(test)]
mod tests;

pub use look_at::LookAt3D;
pub use pass::Ik3D;
pub use problem::{problem, IkProblem3D};
pub use two_bone::{bend_two_bone, TwoBoneIk3D};
