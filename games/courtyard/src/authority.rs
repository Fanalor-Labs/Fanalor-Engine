//! The rules, run where the match is decided: on the server, or alone.
//!
//! A player per peer as it joins, gone as it leaves; each player's tag
//! tested where its shooter saw the world, then each player moved one step
//! by its own input; the gems taken by whoever walks into them. Physics —
//! the crates, the door — steps here as everywhere, and is the server's:
//! clients draw it (`remote.rs`).

use fanalor_assets::AssetPath;
use fanalor_core::net::{LobbyEvent, LobbyPhase, NetEvent, PeerId};
use fanalor_core::replication::{NetOwner, Pass};
use fanalor_core::{Net, Tick};
use fanalor_ecs::Entity;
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
                log::info!("courtyard: {peer} plays");
            }
            None => log::error!("courtyard: {PLAYER_PREFAB} spawned nothing"),
        },
        Err(error) => log::error!("courtyard: no player for {peer}: {error}"),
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
        log::info!("courtyard: {peer} left");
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
    // tag held goes off when its player is ready, as the client predicted.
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
    for target in tagged {
        tag::stun(tick.world, target);
    }

    let physics = tick.physics_3d;
    for (entity, _, steer) in &steers {
        walk(
            tick.world,
            physics,
            *entity,
            steer,
            tick.gravity_3d,
            tick.delta,
            Pass::First,
        );
    }
    gems::collect(tick.world, tick.events_3d);
}
