//! A 3D joint that broke under its load.

use fanalor_ecs::Entity;

/// A `Joint3D` loaded past its `break_force` or `break_torque` during a
/// step: the twin of `JointBroken2D`, with the same fields.
///
/// By the time a game reads it the joint is gone from `entity` — Unity's
/// breakable joints' shape (the component destroyed, then `OnJointBreak`),
/// where Box2D v3 and Jolt only report: a joint left in place would hold
/// again on the next step, and report again. Raised once, in the step that
/// broke it. The load is measured as Box2D measures it: the impulse the
/// solver needed over the sub-step it acted in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointBroken3D {
    /// The entity that carried the joint.
    pub entity: Entity,
    /// The first body it joined.
    pub a: Entity,
    /// The second, or `None` for the world.
    pub b: Option<Entity>,
    /// The force it held when it broke, in newtons.
    pub force: f32,
    /// The torque it held, in newton-metres.
    pub torque: f32,
}

impl JointBroken3D {
    /// Whether `body` is one the joint held: what a game asks when it cares
    /// about its own door, not every joint in the level.
    pub fn joined(&self, body: Entity) -> bool {
        self.a == body || self.b == Some(body)
    }
}
