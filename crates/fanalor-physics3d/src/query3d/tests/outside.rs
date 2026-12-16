//! A pointer's ray from an eye inside its own capsule.

use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D};

use super::{cube, spawn};
use crate::query3d::{ray, ray_from_outside, QueryFilter};
use crate::PhysicsWorld3D;

#[test]
fn a_ray_from_outside_passes_out_of_the_shape_it_starts_in() {
    let mut world = World::new();
    let physics = PhysicsWorld3D::new();
    // A first-person eye inside its own capsule, a box ahead of it.
    let capsule = spawn(
        &mut world,
        Vec3::ZERO,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.4,
        }),
    );
    let target = spawn(&mut world, Vec3::new(0.0, 0.0, -5.0), cube(0.5));
    let eye = Vec3::new(0.0, 0.6, 0.0);
    let forward = Vec3::new(0.0, -0.6, -4.5);
    let filter = QueryFilter::new();
    let met = ray(&world, &physics, eye, forward, 100.0, filter).expect("inside");
    assert_eq!((met.entity, met.distance), (capsule, 0.0));
    let hit = ray_from_outside(&world, &physics, eye, forward, 100.0, filter).expect("the box");
    assert_eq!(hit.entity, target);
    assert!(hit.distance > 4.0, "{}", hit.distance);
    // From outside it the capsule is met as any shape.
    let back = ray_from_outside(
        &world,
        &physics,
        Vec3::new(0.0, 0.0, 3.0),
        Vec3::NEG_Z,
        100.0,
        filter,
    );
    assert_eq!(back.map(|hit| hit.entity), Some(capsule));
}
