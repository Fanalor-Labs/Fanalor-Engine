//! Joints, solved beside the contacts: Box2D v3's joint solver.
//!
//! Each [`Joint2D`] in the world becomes a [`JointConstraint`] at the start of
//! the step — its two bodies found, its anchors turned into the world, its
//! impulses from last step loaded, those of parts it no longer has reset
//! (`active.rs`) — and then goes through the same passes a
//! contact does: warm started, solved in every sub-step with the soft bias
//! (`SolverParams::joint_softness`), solved once more without it, and its
//! impulses stored back on the component for the next step. Joints are
//! solved before the contacts in each pass, as Box2D does: a contact against
//! a jointed body then sees the joint's correction.
//!
//! A joint's body is anything the solver gathers — a rigid body, or a
//! collider with none, which is immovable. The world, as `b`, is a body that
//! does not move, at the anchor's world point.
//!
//! After the step, each joint's load — its impulses over the sub-step — is
//! measured against its `break_force` and `break_torque` ([`breaking`]).

mod active;
mod block;
pub mod breaking;
mod distance;
mod ends;
mod line;
mod mouse;
mod numbers;
mod point;
mod prepare;
mod prismatic;
mod refused;
mod revolute;
mod side;
mod slide;
mod weld;
mod wheel;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Joint2D, JointImpulses2D, JointKind2D};

use super::{Softness, SolverBodies};
pub use ends::{joint_ends, JointEnds};
pub use prepare::prepare_joints;
pub use refused::{JointWarnings, Refused};
use side::{spin, turn, Side};

/// One joint, ready for the passes.
#[derive(Debug, Clone)]
pub struct JointConstraint {
    /// The entity carrying the [`Joint2D`], which the impulses go back to.
    pub owner: Entity,
    /// The bodies it joins, as the world names them: what a break reports.
    ends: (Entity, Option<Entity>),
    kind: JointKind2D,
    a: usize,
    /// `None` for the world.
    b: Option<usize>,
    /// The anchors relative to each body's centre, turned into the world as
    /// the step began.
    frame_a: Vec2,
    frame_b: Vec2,
    /// Where `b`'s centre was relative to `a`'s as the step began.
    delta_center: Vec2,
    /// `a`'s rotation less `b`'s as the step began.
    angle: f32,
    /// A wheel's or a prismatic's axis, unit length, turned into the world
    /// with `b` as the step began; zero for the other kinds.
    axis: Vec2,
    /// The kind's own spring — a distance's, a revolute's, a wheel's
    /// suspension, a prismatic's, a mouse's pull — solved at, this step.
    spring: Softness,
    impulses: JointImpulses2D,
}

/// Applies every joint's impulses from last step, before the sub-steps.
pub fn warm_start_joints(joints: &[JointConstraint], bodies: &mut SolverBodies) {
    for joint in joints {
        let (mut a, mut b) = (
            Side::load(bodies, Some(joint.a)),
            Side::load(bodies, joint.b),
        );
        let (ra, rb) = (turn(a.dq, joint.frame_a), turn(b.dq, joint.frame_b));
        let i = &joint.impulses;
        // The angular part turns `a` and `b` the other way: the joint's angle
        // is `a`'s against `b`'s.
        let (linear, angular) = match joint.kind {
            JointKind2D::Revolute { .. } => (i.linear, -(i.spring + i.motor + i.lower - i.upper)),
            JointKind2D::Weld { .. } => (i.linear, -i.angular),
            JointKind2D::Mouse { .. } => (i.linear, 0.0),
            JointKind2D::Wheel { .. } | JointKind2D::Prismatic { .. } => {
                // A line's arm on `b` reaches to `a`'s anchor, not `b`'s.
                line::warm_start(joint, &mut a, &mut b);
                a.store(bodies, Some(joint.a));
                b.store(bodies, joint.b);
                continue;
            }
            JointKind2D::Distance { .. } => {
                let d = (b.dp - a.dp) + joint.delta_center + rb - ra;
                let axis = d.normalize_or_zero();
                (axis * (i.axial + i.lower - i.upper), 0.0)
            }
        };
        a.v -= a.m * linear;
        a.w -= a.i * (ra.perp_dot(linear) + angular);
        b.v += b.m * linear;
        b.w += b.i * (rb.perp_dot(linear) + angular);
        a.store(bodies, Some(joint.a));
        b.store(bodies, joint.b);
    }
}

/// Solves every joint once: in a sub-step with `use_bias`, in the relax pass
/// without. `softness` is the joints' own spring; `h` the sub-step.
pub fn solve_joints(
    joints: &mut [JointConstraint],
    bodies: &mut SolverBodies,
    softness: Softness,
    h: f32,
    use_bias: bool,
) {
    for joint in joints {
        let (mut a, mut b) = (
            Side::load(bodies, Some(joint.a)),
            Side::load(bodies, joint.b),
        );
        match joint.kind {
            JointKind2D::Revolute {
                limit,
                motor,
                spring,
                ..
            } => revolute::solve(
                joint,
                &mut a,
                &mut b,
                revolute::Parts {
                    limit,
                    motor,
                    spring,
                },
                softness,
                h,
                use_bias,
            ),
            JointKind2D::Wheel { .. } => wheel::solve(joint, &mut a, &mut b, softness, h, use_bias),
            JointKind2D::Prismatic { .. } => {
                prismatic::solve(joint, &mut a, &mut b, softness, h, use_bias)
            }
            JointKind2D::Mouse { .. } => mouse::solve(joint, &mut a, &mut b, softness, h, use_bias),
            JointKind2D::Weld { .. } => weld::solve(joint, &mut a, &mut b, softness, use_bias),
            JointKind2D::Distance { .. } => {
                distance::solve(joint, &mut a, &mut b, softness, h, use_bias)
            }
        }
        a.store(bodies, Some(joint.a));
        b.store(bodies, joint.b);
    }
}

/// Puts every joint's impulses back on its component, for the next step.
pub fn store_joints(joints: &[JointConstraint], world: &mut World) {
    for joint in joints {
        if let Some(component) = world.get_mut::<Joint2D>(joint.owner) {
            component.impulses = joint.impulses;
        }
    }
}

impl JointConstraint {
    /// The anchors relative to the centres, turned with the bodies so far.
    fn arms(&self, a: &Side, b: &Side) -> (Vec2, Vec2) {
        (turn(a.dq, self.frame_a), turn(b.dq, self.frame_b))
    }

    /// The joint's angle now — `a`'s rotation against `b`'s — less
    /// `reference`.
    fn angle_now(&self, a: &Side, b: &Side, reference: f32) -> f32 {
        self.angle + (a.dq - b.dq) - reference
    }
}

#[cfg(test)]
mod tests;
