//! The shape a character is cast as: its collider grown by the skin.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D};
use parry3d::shape::SharedShape;

use crate::{shape, PhysicsWorld3D};

/// `entity`'s `collider` under `scale`, grown by `skin` all round, in
/// metres: a ball and a capsule by their radius, a box, a cylinder and a
/// hull rounded by it (parry's round shapes, the shape's Minkowski sum
/// with a ball) — so the collider is kept exactly a skin from every
/// surface along that surface's normal, whatever the angle of the move,
/// and one that ends nearer overlaps the grown shape and is pushed out.
/// A triangle mesh is refused: it has no inside to keep out of anything.
pub(super) fn inflated(
    world: &World,
    physics: &PhysicsWorld3D,
    entity: Entity,
    collider: &Collider3D,
    scale: Vec3,
    skin: f32,
) -> Result<SharedShape, String> {
    let built = match &collider.shape {
        ColliderShape3D::Mesh { convex: false, .. } => {
            return Err("its own collider is a triangle mesh; a character's must be convex".into());
        }
        // A hull of a model's mesh needs the store the physics was handed.
        ColliderShape3D::Mesh { convex: true, .. } => physics
            .shapes()
            .mesh_now(world, entity, collider, scale)
            .ok_or("its convex mesh collider cannot be built, or its model is not read yet")?,
        other => shape::build_unstored(other, scale)
            .expect("only a mesh needs the store")
            .map_err(|why| why.to_string())?,
    };
    if skin <= 0.0 {
        return Ok(built);
    }
    if let Some(ball) = built.as_ball() {
        return Ok(SharedShape::ball(ball.radius + skin));
    }
    if let Some(capsule) = built.as_capsule() {
        return Ok(SharedShape::capsule_y(
            capsule.half_height(),
            capsule.radius + skin,
        ));
    }
    if let Some(cuboid) = built.as_cuboid() {
        let half = cuboid.half_extents;
        return Ok(SharedShape::round_cuboid(half.x, half.y, half.z, skin));
    }
    if let Some(cylinder) = built.as_cylinder() {
        return Ok(SharedShape::round_cylinder(
            cylinder.half_height,
            cylinder.radius,
            skin,
        ));
    }
    if let Some(hull) = built.as_convex_polyhedron() {
        return SharedShape::round_convex_hull(hull.points(), skin)
            .ok_or_else(|| "its hull cannot be grown by the skin".into());
    }
    Err("its shape cannot be grown by the skin".into())
}
