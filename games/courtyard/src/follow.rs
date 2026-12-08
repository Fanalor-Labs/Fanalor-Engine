//! The camera follows this run's own player: the player alone, the
//! host's, or a client's — whichever is spawned for it, whenever it is.

use fanalor_core::net::PeerId;
use fanalor_core::replication::NetOwner;
use fanalor_ecs::{Entity, World};
use fanalor_scene::{CameraFollow3D, SceneId};

/// The player `local` owns, if it has one here.
pub fn own_player(world: &World, local: PeerId) -> Option<Entity> {
    world
        .query::<NetOwner>()
        .filter(|(entity, owner)| owner.0 == local && world.get::<crate::Player>(*entity).is_some())
        .map(|(entity, _)| entity)
        .min_by_key(|entity| entity.index())
}

/// Points every `CameraFollow3D` with no target, or one that is gone, at
/// `player`. A camera following something else that is still there is
/// left alone: a scene may follow a prop on purpose.
pub fn follow(world: &mut World, player: Entity) {
    let Some(&id) = world.get::<SceneId>(player) else {
        return;
    };
    let present = |target: SceneId| world.query::<SceneId>().any(|(_, id)| *id == target);
    let cameras: Vec<Entity> = world
        .query::<CameraFollow3D>()
        .filter(|(_, follow)| {
            follow.target != Some(id) && follow.target.is_none_or(|t| !present(t))
        })
        .map(|(entity, _)| entity)
        .collect();
    for camera in cameras {
        if let Some(follow) = world.get_mut::<CameraFollow3D>(camera) {
            follow.target = Some(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_with_no_target_or_a_lost_one_follows_the_player() {
        let mut world = World::new();
        let player = world.spawn();
        let id = SceneId::new();
        world.insert(player, id);
        world.insert(player, crate::Player::default());
        world.insert(player, NetOwner(PeerId(2)));
        let idle = world.spawn();
        world.insert(idle, CameraFollow3D::default());
        let lost = world.spawn();
        world.insert(
            lost,
            CameraFollow3D {
                target: Some(SceneId::new()),
                ..CameraFollow3D::default()
            },
        );
        let prop = world.spawn();
        let prop_id = SceneId::new();
        world.insert(prop, prop_id);
        let busy = world.spawn();
        world.insert(
            busy,
            CameraFollow3D {
                target: Some(prop_id),
                ..CameraFollow3D::default()
            },
        );

        assert_eq!(own_player(&world, PeerId(2)), Some(player));
        assert_eq!(own_player(&world, PeerId(1)), None);
        follow(&mut world, player);
        let target = |e| world.get::<CameraFollow3D>(e).expect("a camera").target;
        assert_eq!(target(idle), Some(id));
        assert_eq!(target(lost), Some(id));
        assert_eq!(target(busy), Some(prop_id), "a scene's own choice kept");
    }
}
