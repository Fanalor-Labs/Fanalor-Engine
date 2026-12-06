//! Joints loaded past what they hold: removed, and reported.
//!
//! 2D's (`solver/joint/breaking.rs`), Box2D v3's measure: a joint's load is
//! its constraint force — the impulse it needed over the sub-step, since
//! the impulse is a sub-step's — taken once the step is solved, so it is
//! the step's settled load rather than a sub-step's spike.

use fanalor_ecs::World;
use fanalor_scene::{Joint3D, JointImpulses3D, JointKind3D};

use super::JointConstraint;
use crate::events::JointBroken3D;

/// The force and the torque the joint's impulses hold over a sub-step `h`
/// long: every linear part at once, and every angular part at once.
pub fn load(kind: &JointKind3D, impulses: &JointImpulses3D, h: f32) -> (f32, f32) {
    let i = impulses;
    let (force, torque) = match kind {
        JointKind3D::Fixed => (i.linear.length(), i.angular.length()),
        // The held axes' impulse is across the axis, the rest about it.
        JointKind3D::Hinge { .. } => (
            i.linear.length(),
            i.angular
                .length()
                .hypot(i.spring + i.motor + i.lower - i.upper),
        ),
        JointKind3D::Ball { .. } => (i.linear.length(), i.cone.hypot(i.lower - i.upper)),
        JointKind3D::Prismatic { .. } => (
            i.linear
                .length()
                .hypot(i.spring + i.motor + i.lower - i.upper),
            i.angular.length(),
        ),
        JointKind3D::Distance { .. } => ((i.axial + i.lower - i.upper).abs(), 0.0),
        JointKind3D::Mouse { .. } => (i.linear.length(), 0.0),
    };
    if h > 0.0 {
        (force / h, torque / h)
    } else {
        (0.0, 0.0)
    }
}

/// Removes every joint of `joints` its load broke this step, sub-steps `h`
/// long, and says which. A joint whose entity is gone has nothing left to
/// break.
pub fn break_joints(joints: &[JointConstraint], world: &mut World, h: f32) -> Vec<JointBroken3D> {
    let mut broken = Vec::new();
    for joint in joints {
        let Some(component) = world.get::<Joint3D>(joint.owner) else {
            continue;
        };
        if component.break_force.is_none() && component.break_torque.is_none() {
            continue;
        }
        let (force, torque) = load(&joint.kind, &joint.impulses, h);
        if !component.breaks_under(force, torque) {
            continue;
        }
        world.remove::<Joint3D>(joint.owner);
        let (a, b) = joint.ends;
        log::debug!(
            "a {} joint broke under {force:.1} N and {torque:.1} N·m",
            joint.kind.name()
        );
        broken.push(JointBroken3D {
            entity: joint.owner,
            a,
            b,
            force,
            torque,
        });
    }
    broken
}
