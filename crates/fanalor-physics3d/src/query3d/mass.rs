//! What a body weighs: the mass the step gives it, for a tool sizing a
//! force to it.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{BodyType, RigidBody3D};

use super::{gather, QueryFilter};
use crate::PhysicsWorld3D;

/// The mass, in kilograms, the step weighs the dynamic body `body` at —
/// a [`BodyMass3D::Total`](fanalor_scene::BodyMass3D::Total) as it is,
/// a density over its compound's solid colliders, as the step sums them
/// ([`crate::mass::of`]) — or `None` for an entity that is no dynamic body
/// or one nothing can push.
///
/// Walks every collider in the world to find the compound's: an answer
/// for a press, not for every frame.
pub fn mass(world: &World, physics: &PhysicsWorld3D, body: Entity) -> Option<f32> {
    let rigid = world.get::<RigidBody3D>(body)?;
    if rigid.body_type != BodyType::Dynamic {
        return None;
    }
    let placed = gather(world, physics.shapes(), &QueryFilter::new(), None);
    let compound: Vec<_> = placed
        .iter()
        .filter(|placed| placed.owner == body && !placed.sensor)
        .collect();
    let inverse = crate::mass::of(rigid.mass, &compound).inverse_mass;
    (inverse.is_finite() && inverse > 0.0).then_some(1.0 / inverse)
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;
    use fanalor_scene::{BodyMass3D, Collider3D, Sensor, Transform3D};

    use super::*;

    fn body(world: &mut World, mass: BodyMass3D) -> Entity {
        let entity = world.spawn();
        world.insert(entity, Transform3D::default());
        world.insert(entity, Collider3D::cuboid(Vec3::splat(0.5)));
        world.insert(
            entity,
            RigidBody3D {
                mass,
                ..RigidBody3D::new_dynamic(1.0)
            },
        );
        entity
    }

    #[test]
    fn a_body_weighs_its_total_or_its_density_over_its_volume() {
        let mut world = World::new();
        let physics = PhysicsWorld3D::new();
        let crate_ = body(&mut world, BodyMass3D::Total(3.0));
        assert!((mass(&world, &physics, crate_).expect("dynamic") - 3.0).abs() < 1e-5);
        // A metre cube of water.
        let block = body(&mut world, BodyMass3D::Density(1000.0));
        assert!((mass(&world, &physics, block).expect("dynamic") - 1000.0).abs() < 1e-2);
        // A sensor on it weighs nothing.
        let sensor = world.spawn();
        world.insert(sensor, Transform3D::default());
        world.insert(sensor, Collider3D::cuboid(Vec3::splat(5.0)));
        world.insert(sensor, Sensor);
        world.insert(
            sensor,
            fanalor_scene::Parent::resolved(fanalor_scene::SceneId::new(), block),
        );
        assert!((mass(&world, &physics, block).expect("dynamic") - 1000.0).abs() < 1e-2);
    }

    #[test]
    fn a_static_body_or_no_body_weighs_nothing_to_push() {
        let mut world = World::new();
        let physics = PhysicsWorld3D::new();
        let floor = body(&mut world, BodyMass3D::Total(3.0));
        world.insert(floor, RigidBody3D::new_static());
        assert_eq!(mass(&world, &physics, floor), None);
        let bare = world.spawn();
        assert_eq!(mass(&world, &physics, bare), None);
        let empty = body(&mut world, BodyMass3D::Density(0.0));
        assert_eq!(mass(&world, &physics, empty), None);
    }
}
