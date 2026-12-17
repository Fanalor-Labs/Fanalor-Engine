//! The ground under a foot: what a ray down from it may stand the foot on.
//!
//! The ray starts inside the player's own column — the foot's x and z
//! pulled in to its collider's radius — so it never starts inside a wall
//! or a crate the clip pokes a toe into: the capsule keeps those out, the
//! leg does not. What it meets is ground only if a character could stand
//! there: met past its start, not inside a solid; no steeper than the
//! body's `floor_max_angle`; and a static or kinematic body, not a crate
//! that is pushed about nor another player. Anything else, and the foot
//! is the clip's. Unreal's foot placement traces against the world's
//! static geometry for the same reason.

use fanalor_core::physics3d::query3d::{ray, RayHit3D};
use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_core::QueryFilter;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec3, Vec3Swizzles};
use fanalor_scene::hierarchy::drawn_matrix_3d;
use fanalor_scene::{BodyType, CharacterBody3D, Collider3D, ColliderShape3D, RigidBody3D};

/// How far along the ray a hit must be, metres, to be met from outside:
/// a ray that starts inside a solid meets it at zero.
const OUTSIDE: f32 = 1.0e-3;

/// A player's column: where its collider stands, and how far out it
/// reaches about it, if its shape says.
#[derive(Debug, Clone, Copy)]
pub(super) struct Column {
    centre: Vec3,
    radius: Option<f32>,
    /// The steepest a floor may be, as its normal's least `y`.
    flattest: f32,
    player: Entity,
}

impl Column {
    /// `player`'s column, as its collider and its body make it.
    pub(super) fn of(world: &World, player: Entity) -> Self {
        let matrix = drawn_matrix_3d(world, player);
        let (scale, _, centre) = matrix.to_scale_rotation_translation();
        let radius = world
            .get::<Collider3D>(player)
            .and_then(|collider| radius(&collider.shape))
            .map(|radius| radius * scale.x.abs().max(scale.z.abs()));
        let steepest = world
            .get::<CharacterBody3D>(player)
            .map_or(std::f32::consts::FRAC_PI_4, |body| body.floor_max_angle);
        Self {
            centre,
            radius,
            flattest: steepest.cos(),
            player,
        }
    }

    /// Where a ray for a foot at `foot` starts, `height` up: the foot's x
    /// and z pulled in to the column.
    fn start(&self, foot: Vec3, height: f32) -> Vec3 {
        let out = foot.xz() - self.centre.xz();
        let out = match self.radius {
            Some(radius) => out.clamp_length_max(radius),
            None => out,
        };
        let at = self.centre.xz() + out;
        Vec3::new(at.x, height, at.y)
    }

    /// The height of the ground under `foot`, a ray from `from` high down
    /// at most `reach` metres — `None` when what it meets is not ground.
    pub(super) fn ground(
        &self,
        world: &World,
        physics: &PhysicsWorld3D,
        foot: Vec3,
        from: f32,
        reach: f32,
    ) -> Option<f32> {
        let start = self.start(foot, from);
        // Not a fallen player's parts: a foot stands on what the
        // character's move meets ([`crate::layers::tag_mask`]).
        let filter = QueryFilter::new()
            .excluding(self.player)
            .looking_at(crate::layers::tag_mask());
        let hit = ray(world, physics, start, Vec3::NEG_Y, reach, filter)?;
        self.stands(world, &hit).then_some(hit.point.y)
    }

    /// Whether a character could stand on `hit`.
    fn stands(&self, world: &World, hit: &RayHit3D) -> bool {
        let moved = world
            .get::<RigidBody3D>(hit.body)
            .is_some_and(|body| body.body_type == BodyType::Dynamic);
        let someone = world.get::<CharacterBody3D>(hit.body).is_some();
        hit.distance > OUTSIDE && hit.normal.y >= self.flattest && !moved && !someone
    }
}

/// How far `shape` reaches out from its axis, if it is upright about one.
fn radius(shape: &ColliderShape3D) -> Option<f32> {
    match *shape {
        ColliderShape3D::Sphere { radius }
        | ColliderShape3D::Capsule { radius, .. }
        | ColliderShape3D::Cylinder { radius, .. } => Some(radius),
        ColliderShape3D::Box { half_extents } => Some(half_extents.x.min(half_extents.z)),
        _ => None,
    }
    .filter(|radius| radius.is_finite() && *radius >= 0.0)
}

#[cfg(test)]
mod tests;
