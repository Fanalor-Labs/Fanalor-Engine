//! A tag: a ray from a player's eyes at another player, which stuns the
//! one it meets for a moment — tested where the shooter saw its target,
//! not where the target has got to since.
//!
//! A client draws the other players a round trip and a jitter buffer
//! behind the server, so it aims at where they were. The server casts the
//! tag's ray in the 3D world as that client saw it (`tick.net.rewound_3d`,
//! stage 156): the players' capsules put back to the moment the shooter's
//! input says it was looking at, within the engine's bound. The shooter's
//! own place is its own, now: it predicted it. A wall in the way stops a
//! tag as it does a look.

use fanalor_core::net::PeerId;
use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_core::replication::NetOwner;
use fanalor_core::{Net, QueryFilter, Rewound3D, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::Transform3D;

use crate::{Player, Tag};

/// How far a tag reaches, in metres.
pub const TAG_RANGE: f32 = 10.0;

/// Seconds between one player's tags: twice a stun, so a tagged player
/// is on the move again before the next tag can come.
pub const TAG_COOLDOWN: f32 = 1.5;

/// Seconds a tagged player stands stunned.
pub const STUN_SECONDS: f32 = 0.75;

/// How far above its capsule's centre a player's eyes are, in metres: a
/// tag starts there.
pub const EYE_HEIGHT: f32 = 0.5;

/// Where a tag from `player` starts: its eyes, as `world` has it.
pub fn eye(world: &World, player: Entity) -> Option<Vec3> {
    let at = world.get::<Transform3D>(player)?.translation;
    let eye = at + Vec3::Y * EYE_HEIGHT;
    eye.is_finite().then_some(eye)
}

/// Every other player within [`TAG_RANGE`] of `player`'s eyes, nearest
/// first, with the way from its eyes to the middle of each, as `world`
/// draws them.
pub fn targets(world: &World, player: Entity) -> Vec<(Entity, Vec3)> {
    let Some(from) = eye(world, player) else {
        return Vec::new();
    };
    let mut near: Vec<(Entity, Vec3)> = world
        .query::<Player>()
        .filter(|(other, _)| *other != player)
        .filter_map(|(other, _)| {
            let to = world.get::<Transform3D>(other)?.translation - from;
            (to.is_finite() && to.length() <= TAG_RANGE && to != Vec3::ZERO).then_some((other, to))
        })
        .collect();
    near.sort_by(|a, b| a.1.length().total_cmp(&b.1.length()));
    near
}

/// The player a tag from `shooter` along `direction` meets in `seen`, if
/// it meets one before anything else: the shooter's own colliders,
/// sensors (the gems) and ragdolls' parts are passed through.
pub fn meets(seen: &Rewound3D<'_>, shooter: Entity, direction: Vec3) -> Option<Entity> {
    let world = seen.world();
    let from = eye(world, shooter)?;
    // Through the ragdolls: a fallen player is drawn on a screen, never
    // on the server.
    let filter = QueryFilter::new()
        .excluding(shooter)
        .looking_at(crate::layers::tag_mask());
    let hit = seen.ray(from, direction, TAG_RANGE, filter)?;
    [hit.entity, hit.body]
        .into_iter()
        .find(|&entity| entity != shooter && world.get::<Player>(entity).is_some())
}

/// What this end's world shows a tag from `shooter` along `direction`
/// meeting: on a client, the other players where it draws them — the
/// shooter's screen.
pub fn meets_here(
    world: &World,
    physics: &PhysicsWorld3D,
    shooter: Entity,
    direction: Vec3,
) -> Option<Entity> {
    meets(&Rewound3D::live(world, physics), shooter, direction)
}

/// Fires `peer`'s `tag` from `shooter`, on the server or alone: the player
/// it met in the world as `peer` saw it, said in the log with how far back
/// it was tested. The caller has checked [`Player::can_tag`]; stunning
/// the target is the caller's (this holds the world shared).
pub fn fire(tick: &Tick<'_>, shooter: Entity, peer: PeerId, tag: Tag) -> Option<Entity> {
    let shooter_name = tick.net.who(peer);
    let Some(direction) = tag.direction() else {
        log::warn!("courtyard: {shooter_name}'s tag {} aims nowhere", tag.shot);
        return None;
    };
    let world: &World = tick.world;
    let seen = tick.net.rewound_3d(world, tick.physics_3d, peer);
    let Some(target) = meets(&seen, shooter, direction) else {
        log::info!("courtyard: {shooter_name}'s tag {} misses", tag.shot);
        return None;
    };
    let newest = tick
        .net
        .pose_history_3d()
        .and_then(|history| history.newest())
        .map(f64::from);
    let back = match (newest, seen.tick()) {
        (Some(newest), Some(then)) => newest - then,
        _ => 0.0,
    };
    let now = meets_here(world, tick.physics_3d, shooter, direction);
    let name = world
        .get::<NetOwner>(target)
        .map_or_else(|| "a player".to_owned(), |owner| tick.net.who(owner.0));
    log::info!(
        "courtyard: {shooter_name}'s tag {} hits {name}, {back:.1} ticks back{}",
        tag.shot,
        if now == Some(target) {
            ""
        } else {
            " (where it is now, a miss)"
        }
    );
    Some(target)
}

/// Whose player a tag fired from `shooter` meets on this end's screen —
/// a client's own prediction of its shot, which the server's word on it
/// ([`fire`]) is matched with by number; `None` for a miss. The caller has
/// checked [`Player::can_tag`] in the step that fires it.
pub fn seen_on_screen(
    world: &World,
    physics: &PhysicsWorld3D,
    shooter: Entity,
    tag: Tag,
) -> Option<PeerId> {
    let met = tag
        .direction()
        .and_then(|aim| meets_here(world, physics, shooter, aim))?;
    world.get::<NetOwner>(met).map(|owner| owner.0)
}

/// Says in the log what `peer`'s tag met on this end's screen
/// ([`seen_on_screen`]), each peer named as `net`'s session sees it.
pub fn say_seen_on_screen(net: &Net, peer: PeerId, tag: Tag, met: Option<PeerId>) {
    let shooter = net.who(peer);
    match met {
        Some(target) => log::info!(
            "courtyard: {shooter}'s tag {} meets {} on its screen",
            tag.shot,
            net.who(target)
        ),
        None => log::info!(
            "courtyard: {shooter}'s tag {} misses on its screen",
            tag.shot
        ),
    }
}

/// Stuns `target` for [`STUN_SECONDS`].
pub fn stun(world: &mut World, target: Entity) {
    if let Some(player) = world.get_mut::<Player>(target) {
        player.stunned = STUN_SECONDS;
    }
}

#[cfg(test)]
mod tests {
    use fanalor_scene::{Collider3D, ColliderShape3D};

    use super::*;

    fn player(world: &mut World, at: Vec3) -> Entity {
        let entity = world.spawn();
        world.insert(entity, Transform3D::from_translation(at));
        world.insert(entity, Player::default());
        world.insert(
            entity,
            Collider3D::new(ColliderShape3D::Capsule {
                half_height: 0.9,
                radius: 0.3,
            }),
        );
        entity
    }

    fn built(world: &mut World) -> PhysicsWorld3D {
        let mut physics = PhysicsWorld3D::default();
        physics.step_once(
            world,
            &fanalor_assets::Meshes::default(),
            Vec3::ZERO,
            1.0 / 60.0,
        );
        physics
    }

    #[test]
    fn a_tag_meets_the_player_it_is_aimed_at_and_not_a_wall_s_far_side() {
        let mut world = World::new();
        let shooter = player(&mut world, Vec3::new(0.0, 0.9, 0.0));
        let near = player(&mut world, Vec3::new(0.0, 0.9, -4.0));
        let far = player(&mut world, Vec3::new(3.0, 0.9, 0.0));
        let wall = world.spawn();
        world.insert(
            wall,
            Transform3D::from_translation(Vec3::new(1.5, 1.0, 0.0)),
        );
        world.insert(wall, Collider3D::cuboid(Vec3::new(0.1, 2.0, 1.0)));
        let physics = built(&mut world);

        let aimed = targets(&world, shooter);
        assert_eq!(
            aimed.iter().map(|(e, _)| *e).collect::<Vec<_>>(),
            vec![far, near]
        );
        let (_, to_near) = aimed[1];
        assert_eq!(meets_here(&world, &physics, shooter, to_near), Some(near));
        // Behind the wall: not met.
        let (_, to_far) = aimed[0];
        assert_eq!(meets_here(&world, &physics, shooter, to_far), None);
        // Nobody that way.
        assert_eq!(meets_here(&world, &physics, shooter, Vec3::Z), None);
    }

    #[test]
    fn a_player_out_of_range_is_no_target() {
        let mut world = World::new();
        let shooter = player(&mut world, Vec3::ZERO);
        player(&mut world, Vec3::new(0.0, 0.0, -(TAG_RANGE + 1.0)));
        assert!(targets(&world, shooter).is_empty());
    }

    #[test]
    fn a_stun_is_the_stun_s_length() {
        let mut world = World::new();
        let target = player(&mut world, Vec3::ZERO);
        stun(&mut world, target);
        let p = world.get::<Player>(target).expect("a player");
        assert_eq!(p.stunned, STUN_SECONDS);
        assert!(!p.can_tag());
    }
}
