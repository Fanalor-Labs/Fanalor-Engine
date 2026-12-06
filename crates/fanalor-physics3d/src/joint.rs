//! Joints, solved beside the contacts: Box2D v3's joint solver, in 3D.
//!
//! Each [`Joint3D`] in the world becomes a [`JointConstraint`] at the start
//! of the step — its two bodies found ([`ends`]), its anchors turned into
//! the world, its impulses from last step loaded and those of parts it no
//! longer has reset (`active.rs`) — and then goes through every sub-step as
//! a contact does: warm started, solved with the soft bias
//! ([`SolverParams::joint_softness`](crate::SolverParams::joint_softness)),
//! relaxed after the positions move, its impulses stored back on the
//! component. Joints go before the contacts in each pass, as Box2D does: a
//! contact against a jointed body then sees the joint's correction.
//!
//! The 3D parts are a [`Row`](row) — one direction held, pushed or limited
//! along, with the turn it gives each body — and two blocks solved at
//! once: the anchors' three rows and a held turn's three (`block.rs`).
//! Angles are read from the bodies' rotations against the joint's
//! reference (`angles.rs`): a hinge's angle and a ball's twist are a
//! swing–twist split, as Jolt's are.
//!
//! A joint's body is anything the solver gathers — a rigid body, or a
//! collider with none, which is immovable. The world, as `b`, does not
//! move, its anchor a world point. After the step each joint's load is
//! measured against its thresholds ([`breaking`]).

mod active;
mod angles;
mod ball;
mod block;
pub mod breaking;
mod distance;
pub mod ends;
mod fixed;
mod hinge;
mod limit;
mod mouse;
mod numbers;
mod point;
mod prismatic;
mod row;
mod side;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{BodyType, Joint3D, JointImpulses3D, JointKind3D};

use crate::body::SolverBodies;
use crate::softness::Softness;
use crate::usable::{Unusable, Warnings};
pub use breaking::break_joints;
pub use ends::{joint_ends, JointEnds};
use row::Row;
use side::Side;

/// One joint, ready for the sub-steps.
#[derive(Debug, Clone)]
pub struct JointConstraint {
    /// The entity carrying the [`Joint3D`], which the impulses go back to.
    pub owner: Entity,
    /// The bodies it joins, as the world names them: what a break reports.
    ends: (Entity, Option<Entity>),
    kind: JointKind3D,
    a: usize,
    /// `None` for the world.
    b: Option<usize>,
    /// The anchors relative to each body's centre of mass, in the world as
    /// the step began; zero for the world's.
    frame_a: Vec3,
    frame_b: Vec3,
    /// Where `b`'s centre was relative to `a`'s as the step began — `b`'s
    /// anchor itself, for the world.
    delta_center: Vec3,
    /// Each body's rotation as the step began; the world's is none.
    rotation_a: Quat,
    rotation_b: Quat,
    /// `a`'s rotation in `b`'s frame at which the joint stands at zero.
    reference: Quat,
    /// The kind's axis, unit length, in `b`'s space; zero for the kinds
    /// with none.
    axis: Vec3,
    /// The kind's own spring — a hinge's or a slider's, a bungee's, a
    /// mouse's pull — solved at, this step.
    spring: Softness,
    impulses: JointImpulses3D,
}

impl JointConstraint {
    /// The anchors relative to the centres, turned with the bodies so far.
    fn arms(&self, a: &Side, b: &Side) -> (Vec3, Vec3) {
        (a.dq * self.frame_a, b.dq * self.frame_b)
    }

    /// `b`'s anchor less `a`'s, now: what the anchors' constraint closes.
    fn separation(&self, a: &Side, b: &Side, ra: Vec3, rb: Vec3) -> Vec3 {
        (b.dp - a.dp) + (rb - ra) + self.delta_center
    }

    /// Each body's rotation now.
    fn rotations(&self, a: &Side, b: &Side) -> (Quat, Quat) {
        (
            (a.dq * self.rotation_a).normalize(),
            (b.dq * self.rotation_b).normalize(),
        )
    }

    /// The axis as `a` carries it, in the world, at `a`'s rotation `q_a`:
    /// on `b`'s when the joint stands at its reference.
    fn axis_of_a(&self, q_a: Quat) -> Vec3 {
        q_a * (self.reference.inverse() * self.axis)
    }
}

/// The joints of `ends` whose bodies the solver has and one of which is
/// awake and dynamic, prepared for sub-steps `h` long. A joint whose bodies
/// are all asleep or immovable is left out: nothing in it moves, and its
/// impulses stay on the component for when it wakes.
///
/// Each starts from last step's impulses when `warm_starting`, and from
/// none when not, as a contact does; either way its sub-steps warm start
/// it with what it has gathered so far in the step.
///
/// A joint that cannot be solved as it is — an end that is no body, a
/// number that is not one, a zero axis — joins nothing and is said once
/// through `warnings`, as a refused body is.
pub fn prepare_joints(
    world: &World,
    bodies: &SolverBodies,
    ends: &[JointEnds],
    h: f32,
    warm_starting: bool,
    warnings: &mut Warnings,
) -> Vec<JointConstraint> {
    warnings.retain(Joint3D::NAME, |owner| world.get::<Joint3D>(owner).is_some());
    let mut out = Vec::with_capacity(ends.len());
    for end in ends {
        let Some(joint) = world.get::<Joint3D>(end.owner) else {
            continue;
        };
        let mut refuse = |why| warnings.say(end.owner, Joint3D::NAME, why);
        let found = (
            bodies.index_of(end.a),
            end.b.map(|entity| bodies.index_of(entity)),
        );
        let (a, b) = match found {
            (Some(a), None) => (a, None),
            (Some(a), Some(Some(b))) => (a, Some(b)),
            _ => {
                refuse(Unusable::NotABody);
                continue;
            }
        };
        let moves = |index: usize| {
            let body = bodies.get(index);
            body.body_type == BodyType::Dynamic && !body.asleep && !body.is_immovable()
        };
        if !moves(a) && !b.is_some_and(moves) {
            continue;
        }
        let body_a = bodies.get(a);
        let (frame_b, centre_b, rotation_b) = match b {
            Some(index) => {
                let body = bodies.get(index);
                (
                    body.rotation * (joint.anchor_b - body.local_centre),
                    body.centre,
                    body.rotation,
                )
            }
            // The world: its "centre" is the anchor itself.
            None => (Vec3::ZERO, joint.anchor_b, Quat::IDENTITY),
        };
        let frame_a = body_a.rotation * (joint.anchor_a - body_a.local_centre);
        let reference = joint.reference.normalize();
        let finite = frame_a.is_finite()
            && frame_b.is_finite()
            && centre_b.is_finite()
            && body_a.centre.is_finite()
            && reference.is_finite();
        if !finite {
            refuse(Unusable::Anchors);
            continue;
        }
        // A kind's axis: a zero or broken one is no axis, and the joint
        // joins nothing, as one naming a missing body does.
        let axis = match joint.kind.axis() {
            Some(axis) => match axis.try_normalize() {
                Some(axis) => axis,
                None => {
                    refuse(Unusable::NoAxis);
                    continue;
                }
            },
            None => Vec3::ZERO,
        };
        if !numbers::finite(&joint.kind) {
            refuse(Unusable::KindNotFinite);
            continue;
        }
        warnings.clear(end.owner, Joint3D::NAME);
        let spring = match joint.kind {
            JointKind3D::Hinge {
                spring: Some(s), ..
            }
            | JointKind3D::Prismatic {
                spring: Some(s), ..
            } => Softness::new(s.hertz, s.damping_ratio, h),
            JointKind3D::Distance {
                spring: Some(s), ..
            } => Softness::new(s.hertz, s.damping_ratio, h),
            JointKind3D::Mouse {
                hertz,
                damping_ratio,
                ..
            } => Softness::new(hertz, damping_ratio, h),
            _ => Softness::RIGID,
        };
        out.push(JointConstraint {
            owner: end.owner,
            ends: (end.a, end.b),
            kind: joint.kind,
            a,
            b,
            frame_a,
            frame_b,
            delta_center: centre_b - body_a.centre,
            rotation_a: body_a.rotation,
            rotation_b,
            reference,
            axis,
            spring,
            impulses: if warm_starting {
                active::active(&joint.kind, &joint.impulses, h)
            } else {
                JointImpulses3D::default()
            },
        });
    }
    out
}

/// Applies every joint's impulses from before, at the start of a sub-step.
#[inline(never)]
pub fn warm_start_joints(joints: &[JointConstraint], bodies: &mut SolverBodies) {
    for joint in joints {
        let (mut a, mut b) = (
            Side::load(bodies, Some(joint.a)),
            Side::load(bodies, joint.b),
        );
        let (ra, rb) = joint.arms(&a, &b);
        let i = joint.impulses;
        match joint.kind {
            JointKind3D::Fixed => {
                point::push(&mut a, &mut b, ra, rb, i.linear);
                a.turn(i.angular);
                b.turn(-i.angular);
            }
            JointKind3D::Hinge { .. } => {
                point::push(&mut a, &mut b, ra, rb, i.linear);
                hinge::warm_start(joint, &mut a, &mut b);
            }
            JointKind3D::Ball { .. } => {
                point::push(&mut a, &mut b, ra, rb, i.linear);
                ball::warm_start(joint, &mut a, &mut b);
            }
            JointKind3D::Prismatic { .. } => prismatic::warm_start(joint, &mut a, &mut b),
            JointKind3D::Distance { .. } => distance::warm_start(joint, &mut a, &mut b),
            JointKind3D::Mouse { .. } => point::push(&mut a, &mut b, ra, rb, i.linear),
        }
        a.store(bodies, Some(joint.a));
        b.store(bodies, joint.b);
    }
}

/// Solves every joint once: in a sub-step with `use_bias`, in the relax
/// pass without. `softness` is the joints' own spring; `h` the sub-step.
#[inline(never)]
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
        let (sa, sb) = (&mut a, &mut b);
        match joint.kind {
            JointKind3D::Fixed => fixed::solve(joint, sa, sb, softness, use_bias),
            JointKind3D::Hinge { .. } => hinge::solve(joint, sa, sb, softness, h, use_bias),
            JointKind3D::Ball { .. } => ball::solve(joint, sa, sb, softness, h, use_bias),
            JointKind3D::Prismatic { .. } => prismatic::solve(joint, sa, sb, softness, h, use_bias),
            JointKind3D::Distance { .. } => distance::solve(joint, sa, sb, softness, h, use_bias),
            JointKind3D::Mouse { .. } => mouse::solve(joint, sa, sb, softness, h, use_bias),
        }
        a.store(bodies, Some(joint.a));
        b.store(bodies, joint.b);
    }
}

/// Puts every joint's impulses back on its component, for the next step.
pub fn store_joints(joints: &[JointConstraint], world: &mut World) {
    for joint in joints {
        if let Some(component) = world.get_mut::<Joint3D>(joint.owner) {
            component.impulses = joint.impulses;
        }
    }
}
