//! A camera's spring arm: how far a ball moves from the pivot towards
//! where the camera wants to be.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::camera_rig::ArmCast;
use parry3d::math::Pose;
use parry3d::shape::Ball;

use super::cast::{cast_among, swept, TOUCH};
use super::{gather, QueryFilter};
use crate::PhysicsWorld3D;

/// The smallest ball an arm casts, in metres: one of no radius would slip
/// between two boxes that meet.
const THINNEST: f32 = 1e-3;

/// The 3D world's cast for [`CameraFollow3D`](fanalor_scene::CameraFollow3D)'s
/// arm — Godot's `SpringArm3D`: a ball swept from the pivot, stopped at
/// the first solid collider that is not the target's or the camera's own,
/// nor a ragdoll's part. Every layer, no sensors: a trigger volume does not
/// push a camera in.
#[derive(Debug, Clone, Copy)]
pub struct SpringArm<'p> {
    physics: &'p PhysicsWorld3D,
}

impl<'p> SpringArm<'p> {
    /// The arm cast among the colliders `physics` built.
    pub fn new(physics: &'p PhysicsWorld3D) -> Self {
        Self { physics }
    }
}

impl ArmCast for SpringArm<'_> {
    fn cast(&self, world: &World, from: Vec3, to: Vec3, radius: f32, ignore: &[Entity]) -> f32 {
        let length = from.distance(to);
        if !length.is_finite() || length <= 0.0 {
            return 0.0;
        }
        let ball = Ball::new(radius.max(THINNEST));
        let at = Pose::from_translation(from);
        let motion = to - from;
        let filter = ignore.first().map_or_else(QueryFilter::new, |first| {
            QueryFilter::new().excluding(*first)
        });
        let mut candidates = gather(
            world,
            self.physics.shapes(),
            &filter,
            Some(&swept(&ball, &at, motion, TOUCH)),
        );
        candidates
            .retain(|placed| !ignore.contains(&placed.entity) && !ignore.contains(&placed.owner));
        // A ragdoll's parts are cosmetic, and a stunned target's lie over
        // the pivot: the camera passes them as a character does (177a).
        crate::ragdoll::leave_out_parts(world, &mut candidates);
        match cast_among(&candidates, &ball, &at, motion) {
            // Already in a wall at the pivot: the camera comes in to it.
            Some(hit) if hit.depth > 0.0 => 0.0,
            Some(hit) => hit.distance.clamp(0.0, length),
            None => length,
        }
    }
}
