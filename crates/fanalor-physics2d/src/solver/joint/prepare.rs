//! Each joint made ready for the passes: its bodies found, its anchors
//! turned into the world, its impulses loaded — or refused, and said why.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Joint2D, JointImpulses2D, JointKind2D, Transform2D};

use super::side::turn;
use super::{active, numbers, JointConstraint, JointEnds, JointWarnings, Refused};
use crate::solver::{Softness, SolverBodies};

/// The joints of `ends` whose bodies the solver has, prepared for sub-steps
/// `h` long.
///
/// Each starts from last step's impulses when `warm_starting`, and from
/// none when not, as a contact does; either way its sub-steps warm start
/// it with what it has gathered so far in the step.
///
/// A joint that cannot be solved as it is — an end that is no body, a
/// number that is not one, a zero axis — joins nothing and is said once
/// through `warnings`.
pub fn prepare_joints(
    world: &World,
    bodies: &SolverBodies,
    ends: &[JointEnds],
    h: f32,
    warm_starting: bool,
    warnings: &mut JointWarnings,
) -> Vec<JointConstraint> {
    warnings.retain(|owner| world.get::<Joint2D>(owner).is_some());
    let mut out = Vec::with_capacity(ends.len());
    for end in ends {
        let Some(joint) = world.get::<Joint2D>(end.owner) else {
            continue;
        };
        let found = (
            bodies.index_of(end.a),
            end.b.map(|entity| bodies.index_of(entity)),
        );
        let (a, b) = match found {
            (Some(a), None) => (a, None),
            (Some(a), Some(Some(b))) => (a, Some(b)),
            _ => {
                warnings.say(end.owner, Refused::NotABody);
                continue;
            }
        };
        let place = |entity: Entity| {
            world
                .get::<Transform2D>(entity)
                .map_or((Vec2::ZERO, 0.0), |t| (t.translation, t.rotation))
        };
        let (center_a, angle_a) = place(end.a);
        let (center_b, angle_b) = match end.b {
            Some(entity) => place(entity),
            // The world: its "centre" is the anchor itself.
            None => (joint.anchor_b, 0.0),
        };
        let frame_b = if b.is_some() {
            turn(angle_b, joint.anchor_b)
        } else {
            Vec2::ZERO
        };
        let values = [
            center_a.x,
            center_a.y,
            center_b.x,
            center_b.y,
            angle_a,
            angle_b,
            joint.anchor_a.x,
            joint.anchor_a.y,
            joint.anchor_b.x,
            joint.anchor_b.y,
        ];
        if !values.iter().all(|v| v.is_finite()) {
            warnings.say(end.owner, Refused::Anchors);
            continue;
        }
        if !numbers::finite(&joint.kind) {
            warnings.say(end.owner, Refused::KindNotFinite);
            continue;
        }
        let spring = match joint.kind {
            JointKind2D::Distance {
                spring: Some(spring),
                ..
            } => Softness::new(spring.hertz, spring.damping_ratio, h),
            JointKind2D::Revolute {
                spring: Some(spring),
                ..
            }
            | JointKind2D::Wheel {
                spring: Some(spring),
                ..
            }
            | JointKind2D::Prismatic {
                spring: Some(spring),
                ..
            } => Softness::new(spring.hertz, spring.damping_ratio, h),
            JointKind2D::Mouse {
                hertz,
                damping_ratio,
                ..
            } => Softness::new(hertz, damping_ratio, h),
            _ => Softness::RIGID,
        };
        // A line's axis, in `b`'s space: a zero or broken one is no line,
        // and the joint joins nothing, as one naming a missing body does.
        let axis = match joint.kind {
            JointKind2D::Wheel { axis, .. } | JointKind2D::Prismatic { axis, .. } => {
                match axis.try_normalize() {
                    Some(axis) => turn(angle_b, axis),
                    None => {
                        warnings.say(end.owner, Refused::NoAxis);
                        continue;
                    }
                }
            }
            _ => Vec2::ZERO,
        };
        warnings.clear(end.owner);
        out.push(JointConstraint {
            owner: end.owner,
            ends: (end.a, end.b),
            kind: joint.kind,
            a,
            b,
            frame_a: turn(angle_a, joint.anchor_a),
            frame_b,
            delta_center: center_b - center_a,
            angle: angle_a - angle_b,
            axis,
            spring,
            impulses: if warm_starting {
                active::active(&joint.kind, &joint.impulses, h)
            } else {
                JointImpulses2D::default()
            },
        });
    }
    out
}
