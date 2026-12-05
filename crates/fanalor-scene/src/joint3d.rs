//! 3D joints: two bodies held to each other, or one held to the world.
//!
//! The twin of [`Joint2D`](crate::Joint2D), solved by `fanalor-physics3d`
//! inside the same sub-steps as the contacts (Box2D v3's soft joints, with
//! Jolt's and Rapier's 3D angles). A [`Joint3D`] lives on any entity and
//! names the two bodies it joins — 2D's shape, and Godot's `Joint3D` node
//! with its `node_a`/`node_b`: one entity holds one component of a kind, and
//! a door on two hinges needs two joints. The common case — a joint on the
//! body itself, held to the world — names neither.

use fanalor_render::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::scene_id::SceneId;

mod anchor;
mod impulses;
mod kind;

pub use impulses::JointImpulses3D;
pub use kind::JointKind3D;

/// Holds two 3D bodies together by `kind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Joint3D {
    /// The first body, by identity; `None` — the default, and not written —
    /// is the entity carrying the joint. The joint lives on the body that
    /// moves: a hinge's angle, a slider's travel and a motor's speed are
    /// `a`'s against `b`'s.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub a: Option<SceneId>,
    /// The second body, by identity; `None` — the default, and not written —
    /// is the world, which does not move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub b: Option<SceneId>,
    /// Where on `a` the joint holds, in `a`'s own space: turned and moved
    /// with `a`, not scaled ([`Joint3D::anchor_in_world`]).
    pub anchor_a: Vec3,
    /// Where on `b` the joint holds, in `b`'s own space as `anchor_a` is in
    /// `a`'s — or the point in the world, when `b` is the world.
    pub anchor_b: Vec3,
    /// `a`'s rotation in `b`'s frame (the world's, when `b` is the world) at
    /// which the joint stands at zero: what a hinge's angle and limits, a
    /// ball's cone and twist, and the turn a fixed joint or a slider holds
    /// are measured from — 2D's `reference_angle`, one rotation for every
    /// kind that holds one. Identity — the default, and not written — is
    /// both bodies turned as they were authored.
    #[serde(skip_serializing_if = "is_identity")]
    pub reference: Quat,
    /// Whether the two bodies still collide with each other. Off — Box2D's,
    /// Jolt's and Godot's default — so a hinge's two halves can overlap
    /// where they meet.
    pub collide_connected: bool,
    /// Which constraint this is, and its own parameters.
    pub kind: JointKind3D,
    /// The force, in newtons, past which the joint breaks: the physics
    /// removes the component and reports a `JointBroken3D`. `None` — the
    /// default, and not written — never breaks. Measured, as Box2D does,
    /// from the impulse the solver needed over the sub-step it acted in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub break_force: Option<f32>,
    /// The torque, in newton-metres, past which the joint breaks, as
    /// `break_force`. Only the kinds that hold a turn feel one: a fixed
    /// joint, a hinge's held axis, limit, motor and spring, a ball's
    /// limits, a slider's held turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub break_torque: Option<f32>,
    /// The impulses the joint needed last step, which the next one starts
    /// from — warm starting, as the contacts do. Never saved: a loaded joint
    /// starts from rest.
    #[serde(skip)]
    pub impulses: JointImpulses3D,
}

fn is_identity(rotation: &Quat) -> bool {
    *rotation == Quat::IDENTITY
}

impl Default for Joint3D {
    /// A ball joint through the carrying entity's origin, held to the world
    /// at the world's origin.
    fn default() -> Self {
        Self {
            a: None,
            b: None,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            reference: Quat::IDENTITY,
            collide_connected: false,
            kind: JointKind3D::default(),
            break_force: None,
            break_torque: None,
            impulses: JointImpulses3D::default(),
        }
    }
}

impl Joint3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Joint3D";

    /// Whether a load of `force` newtons and `torque` newton-metres is past
    /// what the joint holds. A threshold that is not a number never breaks
    /// it.
    pub fn breaks_under(&self, force: f32, torque: f32) -> bool {
        let past = |limit: Option<f32>, load: f32| limit.is_some_and(|limit| load.abs() > limit);
        past(self.break_force, force) || past(self.break_torque, torque)
    }
}

impl crate::format::SceneRefs for Joint3D {
    /// The bodies it names: a copy's joint to a body inside the copy follows
    /// the copy, one to a body outside it keeps that body.
    fn remap(&mut self, map: &dyn Fn(SceneId) -> Option<SceneId>) {
        for end in [&mut self.a, &mut self.b] {
            if let Some(id) = *end {
                *end = Some(map(id).unwrap_or(id));
            }
        }
    }
}

#[cfg(test)]
mod tests;
