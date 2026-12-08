//! The server's physics on a client: the crates and the door are moved by
//! the server, so a client's copies of them are kinematic — drawn where
//! replication puts them, never stepped or shoved here.
//!
//! A dynamic copy would be integrated by the client's own step between
//! snapshots and pushed by its predicted player, then put back by the next
//! snapshot: two simulations fighting over one body. Unity's
//! `NetworkRigidbody` makes a body kinematic where it is not the authority
//! for the same reason, and Godot's multiplayer demos freeze theirs. The
//! predicted player still walks into them as it would a wall where they
//! are drawn; the server's push moves them, and the correction follows.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, Replicated, RigidBody3D};

/// Makes every replicated dynamic body of a client's `world` kinematic and
/// still. Per frame: a body that comes back into interest is spawned again
/// from the level's record of it, dynamic, and must be caught before the
/// next step. Answers how many it changed.
pub fn hold_remote_bodies(world: &mut World) -> usize {
    let dynamic: Vec<Entity> = world
        .query::<RigidBody3D>()
        .filter(|(entity, body)| {
            body.body_type == BodyType::Dynamic && world.get::<Replicated>(*entity).is_some()
        })
        .map(|(entity, _)| entity)
        .collect();
    for &entity in &dynamic {
        if let Some(body) = world.get_mut::<RigidBody3D>(entity) {
            body.body_type = BodyType::Kinematic;
            body.velocity = Vec3::ZERO;
            body.angular_velocity = Vec3::ZERO;
        }
    }
    dynamic.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_replicated_dynamic_bodies_are_held() {
        let mut world = World::new();
        let crate_ = world.spawn();
        let mut moving = RigidBody3D::new_dynamic(20.0);
        moving.velocity = Vec3::X;
        world.insert(crate_, moving);
        world.insert(crate_, Replicated::default());
        let local = world.spawn();
        world.insert(local, RigidBody3D::new_dynamic(1.0));
        let wall = world.spawn();
        world.insert(wall, RigidBody3D::default());
        world.insert(wall, Replicated::default());

        assert_eq!(hold_remote_bodies(&mut world), 1);
        let held = world.get::<RigidBody3D>(crate_).expect("a body");
        assert_eq!(
            (held.body_type, held.velocity),
            (BodyType::Kinematic, Vec3::ZERO)
        );
        let kept = |e| world.get::<RigidBody3D>(e).expect("a body").body_type;
        assert_eq!(kept(local), BodyType::Dynamic, "not the server's");
        assert_eq!(kept(wall), BodyType::Static);
        assert_eq!(hold_remote_bodies(&mut world), 0, "once is enough");
    }
}
