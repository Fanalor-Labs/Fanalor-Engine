//! The rules, run where the match is decided: on the server, or alone.
//!
//! A player per peer as it joins, gone as it leaves; each player's tag
//! tested where its shooter saw the world, then each player moved one step
//! by its own input; the gems taken by whoever walks into them. Physics —
//! the crates, the door — steps here as everywhere, and is the server's:
//! clients draw it (`remote.rs`).

use fanalor_assets::AssetPath;
use fanalor_core::net::{LobbyEvent, LobbyPhase, NetEvent, PeerId};
use fanalor_core::physics3d::PhysicsWorld3D;
use fanalor_core::replication::{NetOwner, Pass};
use fanalor_core::{Net, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{hierarchy, Transform3D};

use crate::{gems, tag, walk, Pilot, Player, Steer, PLAYER_PREFAB, SPAWN_POINTS};

/// Where `peer`'s player starts: a spawn point each, by its number.
pub fn spawn_point(peer: PeerId) -> Vec3 {
    SPAWN_POINTS[peer.0 as usize % SPAWN_POINTS.len()]
}

/// Spawns `peer`'s player from its prefab, owned by it.
pub(crate) fn spawn_player(tick: &mut Tick<'_>, peer: PeerId) {
    let path = AssetPath::new(PLAYER_PREFAB).expect("the prefab path is valid");
    let prefab = tick.prefab(&path);
    let at = Transform3D::from_translation(spawn_point(peer));
    match tick.spawn(prefab, at) {
        Ok(instance) => match instance.root() {
            Some(root) => {
                tick.world.insert(root, NetOwner(peer));
                log::info!("courtyard: {} plays", tick.net.who(peer));
            }
            None => log::error!("courtyard: {PLAYER_PREFAB} spawned nothing"),
        },
        Err(error) => log::error!("courtyard: no player for {}: {error}", tick.net.who(peer)),
    }
}

/// Joins and leaves: a player made or taken away. Per frame.
///
/// With a lobby, a player is made for each of its players when the match
/// starts, and for one joining it under way; without one — a session
/// started by someone else, the editor's network play — for each peer as
/// it connects.
pub(crate) fn follow_peers(tick: &mut Tick<'_>) {
    if let Some(lobby) = tick.net.lobby() {
        let playing = lobby.lobby().phase() == LobbyPhase::Playing;
        let everyone: Vec<PeerId> = lobby.lobby().entries().iter().map(|e| e.peer).collect();
        for event in tick.net.lobby_events().to_vec() {
            match event {
                LobbyEvent::Started => {
                    log::info!(
                        "courtyard: the match starts with {} players",
                        everyone.len()
                    );
                    for &peer in &everyone {
                        spawn_once(tick, peer);
                    }
                }
                LobbyEvent::Joined { peer, .. } if playing => spawn_once(tick, peer),
                LobbyEvent::Left { peer } => despawn(tick, peer),
                _ => {}
            }
        }
        return;
    }
    for event in tick.net.events().to_vec() {
        match event {
            NetEvent::Connected(peer) => spawn_once(tick, peer),
            NetEvent::Disconnected { peer, .. } => despawn(tick, peer),
        }
    }
}

/// `peer`'s player, unless it has one.
pub(crate) fn spawn_once(tick: &mut Tick<'_>, peer: PeerId) {
    if Net::owned_by(tick.world, peer).is_none() {
        spawn_player(tick, peer);
    }
}

/// Takes `peer`'s player away, if it has one.
fn despawn(tick: &mut Tick<'_>, peer: PeerId) {
    if let Some(player) = Net::owned_by(tick.world, peer) {
        hierarchy::despawn_recursive(tick.world, player);
        log::info!("courtyard: {} left", tick.net.who(peer));
    }
}

/// One fixed step of the rules. `pilot` steers this run's own player, the
/// host's (or the one alone), its tags numbered from `held`.
pub(crate) fn step(tick: &mut Tick<'_>, pilot: Pilot, held: &mut u16) {
    let players: Vec<(Entity, PeerId)> = tick
        .world
        .query::<NetOwner>()
        .filter(|(entity, _)| tick.world.get::<Player>(*entity).is_some())
        .map(|(entity, owner)| (entity, owner.0))
        .collect();
    let steers: Vec<(Entity, PeerId, Steer)> = players
        .iter()
        .filter_map(|&(entity, peer)| {
            let steer: Option<Steer> = if peer == PeerId::SERVER {
                Some(pilot.steer(tick.input, tick.world, entity, held))
            } else {
                // None in time: the client predicted no step either.
                tick.net.input(peer)
            };
            Some((entity, peer, steer?))
        })
        .collect();

    // Tags first, from where each shooter stood when it fired — before this
    // step's walk, as its client aimed — into the world as it saw it. A
    // tag held goes off when its player is ready, as the client predicted;
    // the players it meets are stunned after the walk (`walk_then_stun`).
    let mut tagged: Vec<Entity> = Vec::new();
    for &(shooter, peer, steer) in &steers {
        let Some(fired) = steer.tag else {
            continue;
        };
        let ready = tick
            .world
            .get::<Player>(shooter)
            .is_some_and(Player::can_tag);
        if !ready {
            continue;
        }
        if let Some(target) = tag::fire(tick, shooter, peer, fired) {
            tagged.push(target);
        }
    }
    let moves: Vec<(Entity, Steer)> = steers.iter().map(|&(e, _, steer)| (e, steer)).collect();
    walk_then_stun(
        tick.world,
        tick.physics_3d,
        &moves,
        &tagged,
        tick.gravity_3d,
        tick.delta,
    );
    gems::collect(tick.world, tick.events_3d);
}

/// Each player moved one step by its steer, then each player a tag met
/// this step stunned.
///
/// Stunned after the walk, not before: a shooter tagged in the very step
/// it fires has its tag counted — its reload started from the state it
/// fired in — and is stunned from the next step on. That is the order a
/// client sees it in too: its prediction fires the tag, and the stun
/// arrives later, by correction. Stunned first, a mutual tag would leave
/// both shooters stunned with no reload, able to tag again as soon as the
/// stun ends.
pub(crate) fn walk_then_stun(
    world: &mut World,
    physics: &PhysicsWorld3D,
    steers: &[(Entity, Steer)],
    tagged: &[Entity],
    gravity: Vec3,
    delta: f32,
) {
    for (entity, steer) in steers {
        walk(world, physics, *entity, steer, gravity, delta, Pass::First);
    }
    for &target in tagged {
        tag::stun(world, target);
    }
}

#[cfg(test)]
mod tests {
    use fanalor_scene::{CharacterBody3D, Collider3D, ColliderShape3D};

    use super::*;
    use crate::{Tag, STUN_SECONDS, TAG_COOLDOWN};

    fn player(world: &mut World, x: f32) -> Entity {
        let entity = world.spawn();
        world.insert(
            entity,
            Transform3D::from_translation(Vec3::new(x, 0.91, 0.0)),
        );
        world.insert(
            entity,
            Collider3D::new(ColliderShape3D::Capsule {
                half_height: 0.9,
                radius: 0.3,
            }),
        );
        world.insert(entity, CharacterBody3D::default());
        world.insert(entity, Player::default());
        entity
    }

    #[test]
    fn a_mutual_tag_starts_both_reloads_and_stuns_both() {
        let mut world = World::new();
        let floor = world.spawn();
        world.insert(
            floor,
            Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
        );
        world.insert(floor, Collider3D::cuboid(Vec3::new(20.0, 0.5, 20.0)));
        let (a, b) = (player(&mut world, -2.0), player(&mut world, 2.0));
        let mut physics = PhysicsWorld3D::default();
        let tick = 1.0 / 60.0;
        physics.step_once(
            &mut world,
            &fanalor_assets::Meshes::default(),
            Vec3::ZERO,
            tick,
        );

        // Both fire in the same step, and each meets the other.
        let at = |dir: Vec3| Steer::default().tagging(Tag::along(dir, 0));
        let steers = [(a, at(Vec3::X)), (b, at(Vec3::NEG_X))];
        walk_then_stun(&mut world, &physics, &steers, &[b, a], Vec3::ZERO, tick);
        for p in [a, b] {
            let p = *world.get::<Player>(p).expect("a player");
            assert_eq!(p.reload, TAG_COOLDOWN, "the tag counted: {p:?}");
            assert_eq!(p.stunned, STUN_SECONDS, "{p:?}");
        }
        // The stun over, neither can tag yet: once every cooldown.
        let still = [(a, at(Vec3::X)), (b, at(Vec3::NEG_X))];
        let mut steps = 0;
        while world.get::<Player>(a).is_some_and(|p| p.stunned > 0.0) {
            walk_then_stun(&mut world, &physics, &still, &[], Vec3::ZERO, tick);
            steps += 1;
        }
        let p = *world.get::<Player>(a).expect("a player");
        assert!(!p.can_tag(), "after {steps} steps: {p:?}");
        assert!(
            (p.reload - (TAG_COOLDOWN - STUN_SECONDS)).abs() < 2.0 * tick,
            "{p:?}"
        );
    }
}
