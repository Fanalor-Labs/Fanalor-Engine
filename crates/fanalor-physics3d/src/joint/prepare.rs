//! Each joint made ready for the sub-steps: its bodies found, its anchors
//! turned into the world, its impulses loaded — or refused, and said why.

use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{BodyType, Joint3D, JointImpulses3D, JointKind3D};

use super::{active, numbers, JointConstraint, JointEnds};
use crate::body::SolverBodies;
use crate::softness::Softness;
use crate::usable::{Unusable, Warnings};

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
